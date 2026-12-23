//! Real-time BYOK transcription orchestrator.
//!
//! Two ultra-optimized transport engines:
//! 1. **Chunked FLAC Engine** (Groq Whisper Turbo, OpenAI GPT-4o Mini Transcribe, Custom OpenAI):
//!    - Receives VAD-gated speech chunks (silence already dropped!)
//!    - Compresses 16kHz PCM -> lossless FLAC (~2.5x smaller than WAV, ~70x smaller than raw WASAPI)
//!    - Sends over HTTP/2 keep-alive with recent-words prompt context carryover
//!    - Runs pure-Rust online acoustic speaker diarizer for multi-speaker separation ($0 extra cost)
//!
//! 2. **Live WebSocket μ-law Engine** (Deepgram Nova-3 / Nova-2):
//!    - Compresses voiced 16kHz PCM -> ITU-T G.711 μ-law (50% wire bandwidth reduction, 0ms latency)
//!    - Suppresses silence with lightweight JSON `KeepAlive` frames (cuts billed airtime & bandwidth)
//!    - Streams interim live captions + native Deepgram `diarize=true` multi-speaker final turns!

pub mod engine;

use crate::audio::codec::{encode_flac_16k_mono, encode_mulaw, encode_wav_16k_mono, read_wav_as_16k_mono};
use crate::audio::vad::{SmartVadChunker, SpeechChunk};
use crate::audio::AudioPipelineMessage;
use crate::diarize::OnlineSpeakerDiarizer;
use crate::language::MeetingLanguage;
use crate::models::{
    format_timestamp, AppConfig, AudioChannel, PipelineEvent, ProviderKind, TranscriptSegment,
};
use crate::speakers::{self, LiveVoices, Voices};
use anyhow::{anyhow, Result};
use futures_util::{SinkExt, StreamExt};
use reqwest::multipart::{Form, Part};
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, Semaphore};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message;

/// Strict 1-at-a-time concurrency gate for `whisper-cli.exe` so Waffle NEVER spawns multiple
/// concurrent local Whisper processes (prevents 2–3× RAM multiplication and 100% CPU thrashing).
fn local_whisper_gate() -> &'static Semaphore {
    static GATE: OnceLock<Semaphore> = OnceLock::new();
    GATE.get_or_init(|| Semaphore::new(1))
}

/// Half the logical processors, so a call running at the same time stays smooth.
fn speech_threads() -> usize {
    (std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4) / 2).clamp(2, 12)
}

/// The voice model, if this configuration uses it. The simpler built-in one is then turned off.
fn voice_model(config: &mut AppConfig) -> Option<PathBuf> {
    let model = speakers::installed_model().filter(|_| config.separate_voices)?;
    config.diarize_mic_speakers = false;
    config.diarize_system_speakers = false;
    Some(model)
}

/// Start the background transcription worker for a live recording session. `language` may be changed
/// while it runs.
pub fn spawn_live_transcriber(
    rt: &tokio::runtime::Runtime,
    mut config: AppConfig,
    language: Arc<Mutex<MeetingLanguage>>,
    mut audio_rx: mpsc::UnboundedReceiver<AudioPipelineMessage>,
    ui_tx: mpsc::UnboundedSender<PipelineEvent>,
) -> tokio::task::JoinHandle<()> {
    rt.spawn(async move {
        let client = reqwest::Client::builder()
            .pool_idle_timeout(Duration::from_secs(90))
            .timeout(Duration::from_secs(45))
            .build()
            .unwrap_or_default();

        let api_key = config.active_api_key();
        let effective_provider = if config.provider != ProviderKind::DemoLocal
            && config.provider != ProviderKind::CustomOpenAI
            && config.provider != ProviderKind::LocalWhisper
            && api_key.is_empty()
        {
            let _ = ui_tx.send(PipelineEvent::StatusMessage(format!(
                "No {} API key set — running in Demo/Dry-Run mode (add key in Settings to transcribe)",
                config.provider.short_label()
            )));
            ProviderKind::DemoLocal
        } else {
            config.provider
        };

        let model = config.active_model().to_string();
        let cost_per_min = effective_provider.cost_per_minute_usd(&model);

        let sys_diarizer = Arc::new(Mutex::new(OnlineSpeakerDiarizer::new("speaker", 8)));
        let mic_diarizer = Arc::new(Mutex::new(OnlineSpeakerDiarizer::new("room", 6)));
        let mic_context = Arc::new(Mutex::new(String::new()));
        let sys_context = Arc::new(Mutex::new(String::new()));

        // If Deepgram is active, open real-time μ-law WebSocket streams per channel
        let mut dg_mic_tx: Option<mpsc::UnboundedSender<(u64, Vec<u8>)>> = None;
        let mut dg_sys_tx: Option<mpsc::UnboundedSender<(u64, Vec<u8>)>> = None;

        if effective_provider == ProviderKind::Deepgram {
            let (mtx, mrx) = mpsc::unbounded_channel();
            let (stx, srx) = mpsc::unbounded_channel();
            dg_mic_tx = Some(mtx);
            dg_sys_tx = Some(stx);

            spawn_deepgram_ws_channel(
                AudioChannel::Mic,
                api_key.clone(),
                model.clone(),
                config.language.clone(),
                config.diarize_mic_speakers,
                mrx,
                ui_tx.clone(),
            );
            spawn_deepgram_ws_channel(
                AudioChannel::System,
                api_key.clone(),
                model.clone(),
                config.language.clone(),
                config.diarize_system_speakers,
                srx,
                ui_tx.clone(),
            );
            let _ = ui_tx.send(PipelineEvent::StatsDelta {
                raw_capture_bytes: 0,
                downsampled_pcm_bytes: 0,
                compressed_upload_bytes: 0,
                speech_ms_sent: 0,
                silence_ms_gated: 0,
                chunks_sent: 0,
                api_errors: 0,
                estimated_cost_usd: 0.0,
                naive_unoptimized_cost_usd: 0.0,
                latency_ms: None,
                codec_name: Some("G.711 μ-law 16kHz (WS)".into()),
            });
        }

        let mut in_flight_handles = Vec::new();
        // Deepgram tells voices apart by itself.
        let voices = match effective_provider {
            ProviderKind::Deepgram | ProviderKind::DemoLocal => None,
            _ => voice_model(&mut config).map(|model| {
                let ui_tx = ui_tx.clone();
                LiveVoices::start(model, config.quick_voices, move |channel, voices| {
                    let _ = ui_tx.send(PipelineEvent::Speakers(channel, voices));
                })
            }),
        };

        while let Some(msg) = audio_rx.recv().await {
            match msg {
                AudioPipelineMessage::DspTelemetry {
                    raw_capture_bytes,
                    downsampled_pcm_bytes,
                    speech_ms,
                    silence_ms,
                } => {
                    let naive_channel_mins = (speech_ms + silence_ms) as f64 / 60_000.0;
                    let active_mins = speech_ms as f64 / 60_000.0;
                    let _ = ui_tx.send(PipelineEvent::StatsDelta {
                        raw_capture_bytes,
                        downsampled_pcm_bytes,
                        compressed_upload_bytes: 0,
                        speech_ms_sent: speech_ms,
                        silence_ms_gated: silence_ms,
                        chunks_sent: 0,
                        api_errors: 0,
                        estimated_cost_usd: active_mins * cost_per_min,
                        naive_unoptimized_cost_usd: naive_channel_mins * cost_per_min,
                        latency_ms: None,
                        codec_name: None,
                    });
                }
                AudioPipelineMessage::VoicedFrame {
                    channel,
                    wall_ms,
                    pcm_i16,
                } => {
                    if effective_provider == ProviderKind::Deepgram {
                        let mulaw = encode_mulaw(&pcm_i16);
                        let bytes = mulaw.len() as u64;
                        let tx = match channel {
                            AudioChannel::Mic => &dg_mic_tx,
                            AudioChannel::System => &dg_sys_tx,
                        };
                        if let Some(sender) = tx {
                            let _ = sender.send((wall_ms, mulaw));
                            let _ = ui_tx.send(PipelineEvent::StatsDelta {
                                raw_capture_bytes: 0,
                                downsampled_pcm_bytes: 0,
                                compressed_upload_bytes: bytes,
                                speech_ms_sent: 0,
                                silence_ms_gated: 0,
                                chunks_sent: 0,
                                api_errors: 0,
                                estimated_cost_usd: 0.0,
                                naive_unoptimized_cost_usd: 0.0,
                                latency_ms: None,
                                codec_name: None,
                            });
                        }
                    }
                }
                AudioPipelineMessage::CompletedChunk(chunk) => {
                    if effective_provider == ProviderKind::Deepgram {
                        // Deepgram already streamed live via VoicedFrame WebSocket
                        continue;
                    }
                    if let Some(voices) = &voices {
                        voices.push(chunk.channel, chunk.start_ms, &chunk.samples_i16);
                    }

                    let client = client.clone();
                    let cfg = config.clone();
                    let api_key = api_key.clone();
                    let model = model.clone();
                    let language = language.clone();
                    let ui_tx = ui_tx.clone();
                    let sys_diarizer = sys_diarizer.clone();
                    let mic_diarizer = mic_diarizer.clone();
                    let ctx_lock = match chunk.channel {
                        AudioChannel::Mic => mic_context.clone(),
                        AudioChannel::System => sys_context.clone(),
                    };

                    let handle = tokio::spawn(async move {
                        process_http_chunk(
                            client,
                            effective_provider,
                            &cfg,
                            &api_key,
                            &model,
                            &language,
                            chunk,
                            sys_diarizer,
                            mic_diarizer,
                            ctx_lock,
                            ui_tx,
                        )
                        .await;
                    });
                    in_flight_handles.retain(|h: &tokio::task::JoinHandle<()>| !h.is_finished());
                    in_flight_handles.push(handle);
                }
            }
        }

        // Drop WebSocket senders so Deepgram cleanly closes & flushes final words
        drop(dg_mic_tx);
        drop(dg_sys_tx);

        // Wait for any remaining HTTP chunks to finish transcribing
        for h in in_flight_handles {
            let _ = h.await;
        }
        if let Some(voices) = voices {
            let _ = tokio::task::spawn_blocking(move || voices.finish()).await;
        }
        let _ = ui_tx.send(PipelineEvent::StatusMessage(
            "Transcription finalized.".into(),
        ));
    })
}

/// True for Waffle's own stereo recordings (left = mic, right = system), not for imported files.
fn is_stereo_archive(path: &std::path::Path) -> bool {
    path.starts_with(crate::paths::meetings_dir())
        && hound::WavReader::open(path).is_ok_and(|r| {
            let spec = r.spec();
            spec.channels == 2 && spec.sample_rate == 16_000 && spec.bits_per_sample == 16
        })
}

struct VadChunks {
    chunks: Vec<SpeechChunk>,
    samples: u64,
    speech_ms: u64,
    silence_ms: u64,
}

/// Split a WAV into speech chunks. Waffle recordings are streamed and split per channel; other
/// files are downmixed and treated as system audio.
fn vad_chunk_wav(path: &std::path::Path, config: &AppConfig) -> Result<VadChunks> {
    const STEP: usize = 3200; // 200ms blocks
    let mut out = VadChunks { chunks: Vec::new(), samples: 0, speech_ms: 0, silence_ms: 0 };
    let new_vad = |ch| SmartVadChunker::new(ch, config.vad_aggressiveness, config.max_chunk_secs);
    let feed = |vad: &mut SmartVadChunker, block: &[f32], end_ms: u64, out: &mut VadChunks| {
        out.samples += block.len() as u64;
        for frame in vad.push_samples(block, end_ms, false) {
            out.speech_ms += frame.speech_ms_delta;
            out.silence_ms += frame.silence_ms_delta;
            out.chunks.extend(frame.completed_chunk);
        }
    };

    if is_stereo_archive(path) {
        let mut vads = [new_vad(AudioChannel::Mic), new_vad(AudioChannel::System)];
        let mut reader = hound::WavReader::open(path)?;
        let mut samples = reader.samples::<i16>();
        let mut frames = 0u64;
        loop {
            let mut blocks = [Vec::with_capacity(STEP), Vec::with_capacity(STEP)];
            for (i, s) in samples.by_ref().take(STEP * 2).enumerate() {
                blocks[i % 2].push(s? as f32 / 32768.0);
            }
            if blocks[0].is_empty() {
                break;
            }
            frames += blocks[0].len() as u64;
            for (vad, block) in vads.iter_mut().zip(&blocks) {
                feed(vad, block, frames * 1000 / 16_000, &mut out);
            }
        }
        out.chunks.extend(vads.iter_mut().filter_map(|v| v.flush()));
        out.chunks.sort_by_key(|c| c.start_ms);
    } else {
        let samples = read_wav_as_16k_mono(path)?;
        let mut vad = new_vad(AudioChannel::System);
        let mut done = 0u64;
        for block in samples.chunks(STEP) {
            done += block.len() as u64;
            feed(&mut vad, block, done * 1000 / 16_000, &mut out);
        }
        out.chunks.extend(vad.flush());
    }
    Ok(out)
}

/// Who spoke when in a saved recording, on the channels where someone did.
fn voices_in_wav(
    path: &std::path::Path,
    model: &std::path::Path,
    channels: &[AudioChannel],
    mut heard: impl FnMut(u64) -> Result<()>,
) -> Result<Vec<(AudioChannel, Voices)>> {
    let mut done = 0usize;
    let mut step = |samples: usize| {
        done += samples;
        heard(done as u64 / 16)
    };
    if !is_stereo_archive(path) {
        let samples = read_wav_as_16k_mono(path)?;
        let blocks = samples.chunks(speakers::FEED_SAMPLES).map(|b| {
            step(b.len())?;
            Ok(vec![b.iter().map(|s| (s.clamp(-1.0, 1.0) * 32767.0) as i16).collect()])
        });
        return speakers::voices_in(model, channels, blocks);
    }
    let mut reader = hound::WavReader::open(path)?;
    let mut samples = reader.samples::<i16>();
    let blocks = std::iter::from_fn(|| {
        let read: Result<Vec<i16>, _> = samples.by_ref().take(speakers::FEED_SAMPLES * 2).collect();
        let frames = match read {
            Ok(f) if f.is_empty() => return None,
            Ok(f) => f,
            Err(e) => return Some(Err(e.into())),
        };
        let side = |c: &AudioChannel| {
            frames.iter().skip((*c == AudioChannel::System) as usize).step_by(2).copied().collect()
        };
        Some(step(frames.len() / 2).map(|_| channels.iter().map(side).collect()))
    });
    speakers::voices_in(model, channels, blocks)
}

/// Pieces of a saved recording, given as channel, start and end.
pub fn clips(path: &std::path::Path, stretches: &[crate::voiceprint::Stretch]) -> Result<Vec<Vec<f32>>> {
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    let channels = spec.channels as usize;
    let direct = spec.sample_rate == 16_000 && spec.bits_per_sample == 16 && spec.sample_format == hound::SampleFormat::Int;
    if !direct || (channels > 1 && !is_stereo_archive(path)) {
        let samples = read_wav_as_16k_mono(path)?;
        let at = |ms: u64| (ms as usize * 16).min(samples.len());
        return Ok(stretches.iter().map(|&(_, start, end)| samples[at(start)..at(end)].to_vec()).collect());
    }
    let cut = |&(channel, start, end): &crate::voiceprint::Stretch| {
        reader.seek((start as u32 * 16).min(reader.duration()))?;
        let frames = reader.samples::<i16>().take((end - start) as usize * 16 * channels);
        let side = if channels == 2 && channel == AudioChannel::System { 1 } else { 0 };
        frames.skip(side).step_by(channels).map(|s| Ok(s? as f32 / 32768.0)).collect()
    };
    stretches.iter().map(cut).collect()
}

/// Divide a chunk where the speaker changes, so that each phrase belongs to one person.
fn split_by_speaker(chunk: SpeechChunk, voices: &[(AudioChannel, Voices)]) -> Vec<SpeechChunk> {
    let turns = voices.iter().find(|(c, _)| *c == chunk.channel).map_or(&[][..], |(_, v)| &v.turns);
    let mut parts = Vec::new();
    let mut rest = chunk;
    for cut in speakers::cuts(turns, rest.start_ms, rest.end_ms) {
        let at = ((cut - rest.start_ms) as usize * 16).min(rest.samples_i16.len());
        let tail = SpeechChunk {
            channel: rest.channel,
            start_ms: cut,
            end_ms: rest.end_ms,
            samples_i16: rest.samples_i16.split_off(at),
            samples_f32: rest.samples_f32.split_off(at),
        };
        rest.end_ms = cut;
        parts.push(std::mem::replace(&mut rest, tail));
    }
    parts.push(rest);
    parts
}

/// Offline import / re-transcription of a `.wav` file.
/// For LocalWhisper, runs a single streaming `whisper-cli.exe` pass (1 model load instead of hundreds)
/// so segments appear live in the UI immediately. Supports cooperative cancellation via `cancel_flag`.
pub fn spawn_wav_file_import(
    rt: &tokio::runtime::Runtime,
    total_duration_ms: u64,
    wav_path: PathBuf,
    mut config: AppConfig,
    ui_tx: mpsc::UnboundedSender<PipelineEvent>,
    cancel_flag: Arc<std::sync::atomic::AtomicBool>,
) {
    rt.spawn(async move {
        let _ = crate::audio::codec::repair_wav_header_if_needed(&wav_path);
        let inferred_ms = if total_duration_ms > 0 {
            total_duration_ms
        } else {
            crate::audio::codec::wav_duration_ms(&wav_path)
        };
        let _ = ui_tx.send(PipelineEvent::ImportProgress {
            progress_pct: 2.0,
            processed_ms: 0,
            total_ms: inferred_ms,
        });
        let _ = ui_tx.send(PipelineEvent::StatusMessage(format!(
            "Transcribing saved audio with {} ({})...",
            config.provider.short_label(),
            config.active_model()
        )));

        // Listen for voices first. If that fails, the text still gets written, with no names.
        const VOICES_PCT: f32 = 30.0;
        let voice_model = voice_model(&mut config).filter(|_| config.provider != ProviderKind::DemoLocal);
        let text_from_pct = if voice_model.is_some() { VOICES_PCT } else { 0.0 };
        let find_voices = {
            let (wav, tx, cancel) = (wav_path.clone(), ui_tx.clone(), cancel_flag.clone());
            move |channels: Vec<AudioChannel>| async move {
                let Some(model) = voice_model else { return Vec::new() };
                let _ = tx.send(PipelineEvent::StatusMessage("Telling voices apart…".into()));
                let found = tokio::task::spawn_blocking(move || {
                    voices_in_wav(&wav, &model, &channels, |processed_ms| {
                        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                            return Err(anyhow!("stopped"));
                        }
                        let _ = tx.send(PipelineEvent::ImportProgress {
                            progress_pct: (processed_ms as f32 / inferred_ms.max(1) as f32).min(1.0) * VOICES_PCT,
                            processed_ms: 0,
                            total_ms: inferred_ms,
                        });
                        Ok(())
                    })
                });
                found.await.map_err(anyhow::Error::from).and_then(|r| r).unwrap_or_else(|e| {
                    eprintln!("voices: {e}");
                    Vec::new()
                })
            }
        };

        // Fast single-pass streaming path for LocalWhisper (loads model ONCE, streams lines live!)
        // GGUF models go through the chunked path below; their engine keeps the model loaded.
        if config.provider == ProviderKind::LocalWhisper && !config.active_model().ends_with(".gguf") {
            // Whisper writes the text by itself, so its lines get a speaker but are not divided.
            let channels = match is_stereo_archive(&wav_path) {
                true => vec![AudioChannel::Mic, AudioChannel::System],
                false => vec![AudioChannel::System],
            };
            let voices = find_voices(channels).await;
            let _permit = local_whisper_gate().acquire().await;
            if cancel_flag.load(std::sync::atomic::Ordering::Relaxed) {
                return;
            }
            let model_name = config.active_model().to_string();
            let language = config.language.clone();
            let wav_clone = wav_path.clone();
            let tx_clone = ui_tx.clone();
            let cancel_clone = cancel_flag.clone();
            let res = tokio::task::spawn_blocking(move || {
                stream_local_whisper_wav(
                    inferred_ms,
                    &wav_clone,
                    &model_name,
                    &language,
                    text_from_pct,
                    &tx_clone,
                    &cancel_clone,
                )
            })
            .await;

            match res {
                Ok(Ok(count)) => {
                    for (channel, voices) in voices {
                        let _ = ui_tx.send(PipelineEvent::Speakers(channel, voices));
                    }
                    let _ = ui_tx.send(PipelineEvent::ImportFinished {
                        segments_added: count,
                    });
                }
                Ok(Err(e)) => {
                    let _ = ui_tx.send(PipelineEvent::Error(format!("Local Whisper error: {}", e)));
                    let _ = ui_tx.send(PipelineEvent::ImportFinished {
                        segments_added: 0,
                    });
                }
                Err(e) => {
                    let _ = ui_tx.send(PipelineEvent::Error(format!("Transcription worker error: {}", e)));
                    let _ = ui_tx.send(PipelineEvent::ImportFinished {
                        segments_added: 0,
                    });
                }
            }
            return;
        }

        let (wav_for_read, cfg_for_read) = (wav_path.clone(), config.clone());
        let vad_result =
            tokio::task::spawn_blocking(move || vad_chunk_wav(&wav_for_read, &cfg_for_read)).await;
        let VadChunks {
            chunks,
            samples: sample_count,
            speech_ms: speech_ms_total,
            silence_ms: silence_ms_total,
        } = match vad_result.map_err(anyhow::Error::from).and_then(|r| r) {
            Ok(v) => v,
            Err(e) => {
                let _ = ui_tx.send(PipelineEvent::Error(format!("Failed to read WAV: {}", e)));
                let _ = ui_tx.send(PipelineEvent::ImportFinished { segments_added: 0 });
                return;
            }
        };
        let raw_bytes = std::fs::metadata(&wav_path).map(|m| m.len()).unwrap_or(0);

        let api_key = config.active_api_key();
        // Never fall back to demo text here: it would replace a real transcript with made-up lines.
        if api_key.is_empty()
            && !matches!(config.provider, ProviderKind::DemoLocal | ProviderKind::CustomOpenAI | ProviderKind::LocalWhisper)
        {
            let _ = ui_tx.send(PipelineEvent::Error(format!(
                "Add your {} API key in Settings → Speech, or transcribe on this computer.",
                config.provider.short_label()
            )));
            let _ = ui_tx.send(PipelineEvent::ImportFinished { segments_added: 0 });
            return;
        }
        let effective_provider = config.provider;
        let model = config.active_model().to_string();
        let cost_per_min = effective_provider.cost_per_minute_usd(&model);

        let _ = ui_tx.send(PipelineEvent::StatsDelta {
            raw_capture_bytes: raw_bytes,
            downsampled_pcm_bytes: sample_count * 2,
            compressed_upload_bytes: 0,
            speech_ms_sent: speech_ms_total,
            silence_ms_gated: silence_ms_total,
            chunks_sent: 0,
            api_errors: 0,
            estimated_cost_usd: (speech_ms_total as f64 / 60_000.0) * cost_per_min,
            naive_unoptimized_cost_usd: ((speech_ms_total + silence_ms_total) as f64 / 60_000.0)
                * cost_per_min,
            latency_ms: None,
            codec_name: Some("FLAC 16kHz Mono".into()),
        });

        let mut spoken: Vec<AudioChannel> = Vec::new();
        for c in &chunks {
            if !spoken.contains(&c.channel) {
                spoken.push(c.channel);
            }
        }
        let voices = if spoken.is_empty() { Vec::new() } else { find_voices(spoken).await };
        let chunks: Vec<SpeechChunk> = chunks.into_iter().flat_map(|c| split_by_speaker(c, &voices)).collect();

        let client = reqwest::Client::new();
        let language = Mutex::new(MeetingLanguage::new(&config.language, &config.spoken_languages));
        let sys_diarizer = Arc::new(Mutex::new(OnlineSpeakerDiarizer::new("speaker", 8)));
        let mic_diarizer = Arc::new(Mutex::new(OnlineSpeakerDiarizer::new("room", 6)));
        let ctx_lock = Arc::new(Mutex::new(String::new()));

        let total_chunks = chunks.len();
        let _ = ui_tx.send(PipelineEvent::StatusMessage(format!(
            "Transcribing {} VAD speech segments ({:.0}% silence removed)...",
            total_chunks,
            if speech_ms_total + silence_ms_total > 0 {
                (silence_ms_total as f64 / (speech_ms_total + silence_ms_total) as f64) * 100.0
            } else {
                0.0
            }
        )));

        let mut processed = 0usize;
        for chunk in chunks {
            if cancel_flag.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = ui_tx.send(PipelineEvent::ImportFinished {
                    segments_added: processed,
                });
                return;
            }
            let chunk_end = chunk.end_ms;
            process_http_chunk(
                client.clone(),
                effective_provider,
                &config,
                &api_key,
                &model,
                &language,
                chunk,
                sys_diarizer.clone(),
                mic_diarizer.clone(),
                ctx_lock.clone(),
                ui_tx.clone(),
            )
            .await;
            processed += 1;
            let pct = if total_chunks > 0 {
                (text_from_pct + (processed as f32 / total_chunks as f32) * (100.0 - text_from_pct)).clamp(1.0, 99.0)
            } else {
                50.0
            };
            let _ = ui_tx.send(PipelineEvent::ImportProgress {
                progress_pct: pct,
                processed_ms: chunk_end,
                total_ms: inferred_ms,
            });
        }

        for (channel, voices) in voices {
            let _ = ui_tx.send(PipelineEvent::Speakers(channel, voices));
        }
        let _ = ui_tx.send(PipelineEvent::StatusMessage(format!(
            "Transcription complete ({} segments processed).",
            total_chunks
        )));
        let _ = ui_tx.send(PipelineEvent::ImportFinished {
            segments_added: processed,
        });
    });
}

#[allow(clippy::too_many_arguments)]
async fn process_http_chunk(
    client: reqwest::Client,
    provider: ProviderKind,
    config: &AppConfig,
    api_key: &str,
    model: &str,
    language: &Mutex<MeetingLanguage>,
    chunk: SpeechChunk,
    sys_diarizer: Arc<Mutex<OnlineSpeakerDiarizer>>,
    mic_diarizer: Arc<Mutex<OnlineSpeakerDiarizer>>,
    ctx_lock: Arc<Mutex<String>>,
    ui_tx: mpsc::UnboundedSender<PipelineEvent>,
) {
    let t0 = Instant::now();

    // 1. Compress chunk using pure-Rust lossless FLAC (skip redundant FLAC for LocalWhisper)
    let (audio_bytes, filename, mime, codec_label) = if provider == ProviderKind::LocalWhisper {
        match encode_wav_16k_mono(&chunk.samples_i16) {
            Ok(wav) => (wav, "chunk.wav", "audio/wav", "Local WAV 16kHz"),
            Err(e) => {
                let _ = ui_tx.send(PipelineEvent::Error(format!("Encode error: {}", e)));
                return;
            }
        }
    } else {
        match encode_flac_16k_mono(&chunk.samples_i16) {
            Ok(flac) => (flac, "chunk.flac", "audio/flac", "FLAC 16kHz Mono"),
            Err(_) => match encode_wav_16k_mono(&chunk.samples_i16) {
                Ok(wav) => (wav, "chunk.wav", "audio/wav", "WAV 16kHz Mono"),
                Err(e) => {
                    let _ = ui_tx.send(PipelineEvent::Error(format!("Encode error: {}", e)));
                    return;
                }
            },
        }
    };
    let upload_len = audio_bytes.len() as u64;

    // 2. Pure-Rust local speaker attribution ($0 extra cost)
    let speaker_id = match chunk.channel {
        AudioChannel::Mic => {
            if config.diarize_mic_speakers {
                mic_diarizer
                    .lock()
                    .map(|mut d| d.identify(&chunk.samples_f32))
                    .unwrap_or_else(|_| "you".into())
            } else {
                "you".to_string()
            }
        }
        AudioChannel::System => {
            if config.diarize_system_speakers {
                sys_diarizer
                    .lock()
                    .map(|mut d| d.identify(&chunk.samples_f32))
                    .unwrap_or_else(|_| "speaker_1".into())
            } else {
                "speaker_1".to_string()
            }
        }
    };

    // 3. Call provider API (or Demo mode). Local models take one phrase at a time, in order.
    let _permit = match provider {
        ProviderKind::LocalWhisper => Some(local_whisper_gate().acquire().await),
        _ => None,
    };
    let prompt_hint = ctx_lock.lock().map(|s| s.clone()).unwrap_or_default();
    let phrase_ms = chunk.end_ms.saturating_sub(chunk.start_ms);
    let read_in = |lang: String| {
        let (client, prompt_hint, audio) = (&client, &prompt_hint, audio_bytes.clone());
        let chunk = &chunk;
        async move {
            recognize(client, provider, config, api_key, model, &lang, prompt_hint, chunk, audio, filename, mime).await
        }
    };
    let hint = language.lock().unwrap().hint(phrase_ms);
    let mut result = read_in(hint).await;
    if let Ok(text) = &result {
        // It came out in a language nobody in this meeting speaks: listen again in the meeting's.
        let again = language.lock().unwrap().check(text, phrase_ms);
        if let Some(lang) = again {
            result = read_in(lang).await.or(result);
        }
    }

    let latency_ms = t0.elapsed().as_millis() as u64;

    match result {
        Ok(raw_text) => {
            let text = clean_transcript_text(&raw_text);
            let _ = ui_tx.send(PipelineEvent::StatsDelta {
                raw_capture_bytes: 0,
                downsampled_pcm_bytes: 0,
                compressed_upload_bytes: upload_len,
                speech_ms_sent: 0,
                silence_ms_gated: 0,
                chunks_sent: 1,
                api_errors: 0,
                estimated_cost_usd: 0.0,
                naive_unoptimized_cost_usd: 0.0,
                latency_ms: Some(latency_ms),
                codec_name: Some(codec_label.into()),
            });

            if !text.is_empty() && !is_whisper_hallucination(&text) {
                // Keep last ~24 words as prompt continuity hint for next chunk
                if let Ok(mut ctx) = ctx_lock.lock() {
                    let words: Vec<&str> = text.split_whitespace().collect();
                    let tail = if words.len() > 24 {
                        &words[words.len() - 24..]
                    } else {
                        &words[..]
                    };
                    *ctx = tail.join(" ");
                }

                let _ = ui_tx.send(PipelineEvent::FinalSegment(TranscriptSegment {
                    id: uuid::Uuid::new_v4().to_string()[..8].to_string(),
                    start_ms: chunk.start_ms,
                    end_ms: chunk.end_ms,
                    channel: chunk.channel,
                    speaker_id,
                    text,
                    latency_ms,
                }));
            }
        }
        Err(e) => {
            let _ = ui_tx.send(PipelineEvent::StatsDelta {
                raw_capture_bytes: 0,
                downsampled_pcm_bytes: 0,
                compressed_upload_bytes: upload_len,
                speech_ms_sent: 0,
                silence_ms_gated: 0,
                chunks_sent: 1,
                api_errors: 1,
                estimated_cost_usd: 0.0,
                naive_unoptimized_cost_usd: 0.0,
                latency_ms: Some(latency_ms),
                codec_name: Some(codec_label.into()),
            });
            let _ = ui_tx.send(PipelineEvent::Error(format!(
                "{} error: {}",
                provider.short_label(),
                e
            )));
        }
    }
}

/// Turn one phrase into text with the chosen provider. `language` is a code, or "auto".
#[allow(clippy::too_many_arguments)]
async fn recognize(
    client: &reqwest::Client,
    provider: ProviderKind,
    config: &AppConfig,
    api_key: &str,
    model: &str,
    language: &str,
    prompt_hint: &str,
    chunk: &SpeechChunk,
    audio_bytes: Vec<u8>,
    filename: &'static str,
    mime: &'static str,
) -> Result<String> {
    match provider {
        ProviderKind::DemoLocal => {
            let dur_s = (chunk.end_ms.saturating_sub(chunk.start_ms)) as f64 / 1000.0;
            let raw_pcm = chunk.samples_i16.len() * 2;
            let ratio = raw_pcm as f64 / audio_bytes.len().max(1) as f64;
            Ok(format!(
                "[Demo speech segment · {:.1}s · {} -> {:.1}KB ({:.1}x FLAC compressed) — add an API key in Settings for live speech-to-text]",
                dur_s,
                format_timestamp(chunk.start_ms),
                audio_bytes.len() as f64 / 1024.0,
                ratio
            ))
        }
        ProviderKind::Groq => {
            post_openai_compatible(
                client,
                "https://api.groq.com/openai/v1/audio/transcriptions",
                api_key,
                model,
                language,
                prompt_hint,
                audio_bytes,
                filename,
                mime,
            )
            .await
        }
        ProviderKind::OpenAI => {
            post_openai_compatible(
                client,
                "https://api.openai.com/v1/audio/transcriptions",
                api_key,
                model,
                language,
                prompt_hint,
                audio_bytes,
                filename,
                mime,
            )
            .await
        }
        ProviderKind::CustomOpenAI => {
            post_openai_compatible(
                client,
                config.custom_endpoint_url.trim(),
                api_key,
                model,
                language,
                prompt_hint,
                audio_bytes,
                filename,
                mime,
            )
            .await
        }
        ProviderKind::LocalWhisper => {
            let model_name = model.to_string();
            let lang = language.to_string();
            let use_gpu = config.speech_on_gpu;
            let pcm = chunk.samples_i16.clone();
            match tokio::task::spawn_blocking(move || {
                if model_name.ends_with(".gguf") {
                    let path = crate::plugins::local_model_path(&model_name);
                    if !path.exists() {
                        return Err(anyhow!("{model_name} is not installed. Download it in Settings → Speech."));
                    }
                    let hint = if lang.trim().eq_ignore_ascii_case("auto") { "" } else { lang.trim() };
                    return engine::transcribe(&path, use_gpu, &pcm, hint);
                }
                transcribe_with_local_whisper(&audio_bytes, &model_name, &lang).map(|(text, _)| text)
            })
            .await
            {
                Ok(res) => res,
                Err(e) => Err(anyhow!("local whisper join error: {}", e)),
            }
        }
        ProviderKind::Deepgram => {
            post_deepgram_prerecorded(client, api_key, model, language, audio_bytes, mime)
                .await
        }
    }
}

#[derive(Deserialize)]
struct OpenAiTranscribeResponse {
    text: String,
}

#[allow(clippy::too_many_arguments)]
async fn post_openai_compatible(
    client: &reqwest::Client,
    url: &str,
    api_key: &str,
    model: &str,
    language: &str,
    prompt_hint: &str,
    audio_bytes: Vec<u8>,
    filename: &'static str,
    mime: &'static str,
) -> Result<String> {
    let file_part = Part::bytes(audio_bytes)
        .file_name(filename)
        .mime_str(mime)?;

    let mut form = Form::new()
        .part("file", file_part)
        .text("model", model.to_string())
        .text("response_format", "json")
        .text("temperature", "0");

    if !language.trim().is_empty() && language != "auto" {
        form = form.text("language", language.trim().to_string());
    }
    if !prompt_hint.trim().is_empty() {
        form = form.text("prompt", prompt_hint.to_string());
    }

    let mut req = client.post(url).multipart(form);
    if !api_key.is_empty() {
        req = req.bearer_auth(api_key);
    }

    let resp = req.send().await?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(anyhow!("HTTP {}: {}", status.as_u16(), body));
    }

    let parsed: OpenAiTranscribeResponse = resp.json().await?;
    Ok(parsed.text)
}

#[derive(Deserialize)]
struct DeepgramRestResp {
    results: Option<DeepgramRestResults>,
}

#[derive(Deserialize)]
struct DeepgramRestResults {
    channels: Vec<DeepgramChannel>,
}

#[derive(Deserialize)]
struct DeepgramChannel {
    alternatives: Vec<DeepgramAlternative>,
}

#[derive(Deserialize)]
struct DeepgramAlternative {
    transcript: String,
    #[serde(default)]
    words: Vec<DeepgramWord>,
}

#[derive(Deserialize)]
struct DeepgramWord {
    speaker: Option<u32>,
}

async fn post_deepgram_prerecorded(
    client: &reqwest::Client,
    api_key: &str,
    model: &str,
    language: &str,
    audio_bytes: Vec<u8>,
    mime: &'static str,
) -> Result<String> {
    let mut url = format!(
        "https://api.deepgram.com/v1/listen?model={}&smart_format=true&punctuate=true",
        urlencoding::encode(model)
    );
    if language.trim().is_empty() || language.trim().eq_ignore_ascii_case("auto") {
        url.push_str("&detect_language=true");
    } else {
        url.push_str(&format!("&language={}", urlencoding::encode(language.trim())));
    }

    let resp = client
        .post(&url)
        .header("Authorization", format!("Token {}", api_key))
        .header("Content-Type", mime)
        .body(audio_bytes)
        .send()
        .await?;

    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(anyhow!("HTTP {}: {}", status.as_u16(), body));
    }

    let parsed: DeepgramRestResp = resp.json().await?;
    let text = parsed
        .results
        .and_then(|r| r.channels.into_iter().next())
        .and_then(|c| c.alternatives.into_iter().next())
        .map(|a| a.transcript)
        .unwrap_or_default();
    Ok(text)
}

#[derive(Deserialize)]
struct DeepgramWsMessage {
    #[serde(rename = "type")]
    msg_type: Option<String>,
    is_final: Option<bool>,
    duration: Option<f64>,
    channel: Option<DeepgramChannel>,
}

/// Real-time Deepgram WebSocket streaming task using 16kHz G.711 μ-law compression + KeepAlive silence gating.
fn spawn_deepgram_ws_channel(
    channel: AudioChannel,
    api_key: String,
    model: String,
    language: String,
    diarize: bool,
    mut rx: mpsc::UnboundedReceiver<(u64, Vec<u8>)>,
    ui_tx: mpsc::UnboundedSender<PipelineEvent>,
) {
    tokio::spawn(async move {
        let mut url = format!(
            "wss://api.deepgram.com/v1/listen?model={}&encoding=mulaw&sample_rate=16000&channels=1&smart_format=true&punctuate=true&interim_results=true&endpointing=350",
            urlencoding::encode(&model)
        );
        if diarize {
            url.push_str("&diarize=true");
        }
        if language.trim().is_empty() || language.trim().eq_ignore_ascii_case("auto") {
            // Deepgram Nova-3/Nova-2 live multilingual code-switching (EN, ES, FR, DE, PT, etc.)
            url.push_str("&language=multi");
        } else {
            url.push_str(&format!("&language={}", urlencoding::encode(language.trim())));
        }

        let mut req = match url.into_client_request() {
            Ok(r) => r,
            Err(e) => {
                let _ = ui_tx.send(PipelineEvent::Error(format!("Deepgram WS URL error: {}", e)));
                return;
            }
        };
        if let Ok(val) = format!("Token {}", api_key).parse() {
            req.headers_mut().insert("Authorization", val);
        }

        // Lazy connect: wait for the first voiced frame on this channel so idle channels cost $0!
        let Some((first_wall_ms, first_bytes)) = rx.recv().await else {
            return;
        };

        let ws_stream = match tokio_tungstenite::connect_async(req).await {
            Ok((ws, _)) => ws,
            Err(e) => {
                let _ = ui_tx.send(PipelineEvent::Error(format!(
                    "Deepgram WS ({}) connect failed: {}",
                    channel.as_str(),
                    e
                )));
                return;
            }
        };

        let _ = ui_tx.send(PipelineEvent::StatusMessage(format!(
            "Deepgram live μ-law stream connected ({})",
            channel.as_str()
        )));

        let (mut write, mut read) = ws_stream.split();
        let last_wall_ms = Arc::new(std::sync::atomic::AtomicU64::new(first_wall_ms));
        let last_send_instant = Arc::new(Mutex::new(Instant::now()));

        // Send initial voiced frame
        let _ = write.send(Message::Binary(first_bytes.into())).await;

        let last_wall_reader = last_wall_ms.clone();
        let last_send_reader = last_send_instant.clone();
        let ui_tx_reader = ui_tx.clone();

        let reader_task = tokio::spawn(async move {
            while let Some(Ok(msg)) = read.next().await {
                if let Message::Text(txt) = msg {
                    if let Ok(parsed) = serde_json::from_str::<DeepgramWsMessage>(&txt) {
                        if parsed.msg_type.as_deref() == Some("Results") {
                            if let Some(ch) = parsed.channel {
                                if let Some(alt) = ch.alternatives.into_iter().next() {
                                    let text = clean_transcript_text(&alt.transcript);
                                    if text.is_empty() {
                                        continue;
                                    }

                                    let speaker_id = if channel == AudioChannel::Mic && !diarize {
                                        "you".to_string()
                                    } else if let Some(sp) = alt.words.iter().find_map(|w| w.speaker) {
                                        if channel == AudioChannel::Mic {
                                            format!("room_{}", sp + 1)
                                        } else {
                                            format!("speaker_{}", sp + 1)
                                        }
                                    } else if channel == AudioChannel::Mic {
                                        "you".to_string()
                                    } else {
                                        "speaker_1".to_string()
                                    };

                                    let now_wall = last_wall_reader
                                        .load(std::sync::atomic::Ordering::Relaxed);
                                    let seg_dur_ms = (parsed.duration.unwrap_or(1.0) * 1000.0) as u64;
                                    let latency_ms = last_send_reader
                                        .lock()
                                        .map(|t| t.elapsed().as_millis() as u64)
                                        .unwrap_or(0)
                                        .min(5000);

                                    if parsed.is_final.unwrap_or(false) {
                                        let _ = ui_tx_reader.send(PipelineEvent::StatsDelta {
                                            raw_capture_bytes: 0,
                                            downsampled_pcm_bytes: 0,
                                            compressed_upload_bytes: 0,
                                            speech_ms_sent: 0,
                                            silence_ms_gated: 0,
                                            chunks_sent: 1,
                                            api_errors: 0,
                                            estimated_cost_usd: 0.0,
                                            naive_unoptimized_cost_usd: 0.0,
                                            latency_ms: Some(latency_ms),
                                            codec_name: None,
                                        });
                                        let _ = ui_tx_reader.send(PipelineEvent::FinalSegment(
                                            TranscriptSegment {
                                                id: uuid::Uuid::new_v4().to_string()[..8]
                                                    .to_string(),
                                                start_ms: now_wall.saturating_sub(seg_dur_ms),
                                                end_ms: now_wall,
                                                channel,
                                                speaker_id,
                                                text,
                                                latency_ms,
                                            },
                                        ));
                                    } else {
                                        let _ = ui_tx_reader.send(
                                            PipelineEvent::InterimTranscript {
                                                channel,
                                                speaker_id,
                                                text,
                                            },
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        });

        // Writer loop: forward voiced μ-law bytes; during silence send KeepAlive every 4s instead of audio!
        let mut keepalive = tokio::time::interval(Duration::from_secs(4));
        loop {
            tokio::select! {
                maybe_frame = rx.recv() => {
                    match maybe_frame {
                        Some((wall_ms, bytes)) => {
                            last_wall_ms.store(wall_ms, std::sync::atomic::Ordering::Relaxed);
                            if let Ok(mut t) = last_send_instant.lock() {
                                *t = Instant::now();
                            }
                            if write.send(Message::Binary(bytes.into())).await.is_err() {
                                break;
                            }
                        }
                        None => {
                            let _ = write.send(Message::Text(r#"{"type":"CloseStream"}"#.into())).await;
                            break;
                        }
                    }
                }
                _ = keepalive.tick() => {
                    if write.send(Message::Text(r#"{"type":"KeepAlive"}"#.into())).await.is_err() {
                        break;
                    }
                }
            }
        }

        let _ = tokio::time::timeout(Duration::from_secs(3), reader_task).await;
    });
}

/// Tidies spaces, and undoes the loops speech models fall into on unclear audio ("to to to to…",
/// a hundred times): one to four words said eight times or more in a row are kept once.
fn clean_transcript_text(raw: &str) -> String {
    let mut words: Vec<&str> = raw.split_whitespace().collect();
    for size in 1..=4 {
        let mut i = 0;
        while i + size * 8 <= words.len() {
            let times = words[i..].chunks_exact(size).take_while(|c| *c == &words[i..i + size]).count();
            if times >= 8 {
                words.drain(i + size..i + size * times);
            }
            i += 1;
        }
    }
    words.join(" ")
}

/// Transcribe a VAD-gated 16kHz WAV speech chunk 100% locally via the downloaded `whisper.cpp` plugin.
/// Also returns the most memory it used, in MB.
pub fn transcribe_with_local_whisper(wav_bytes: &[u8], model_filename: &str, language: &str) -> Result<(String, u64)> {
    let exe = crate::plugins::find_whisper_cli_exe().ok_or_else(|| {
        anyhow!("whisper.cpp plugin not installed — download it in the Plugins tab first")
    })?;
    let model_path = crate::plugins::local_model_path(model_filename);
    if !model_path.exists() {
        return Err(anyhow!(
            "Whisper model '{}' not installed — download it in the Plugins tab first",
            model_filename
        ));
    }

    let tmp_wav = std::env::temp_dir().join(format!(
        "waffle_chunk_{}.wav",
        uuid::Uuid::new_v4()
    ));
    std::fs::write(&tmp_wav, wav_bytes)?;

    let threads = speech_threads();

    let mut cmd = std::process::Command::new(&exe);
    if let Some(exe_dir) = exe.parent() {
        cmd.current_dir(exe_dir);
    }
    let abs_model = std::fs::canonicalize(&model_path).unwrap_or(model_path);
    cmd.arg("-m")
        .arg(&abs_model)
        .arg("-f")
        .arg(&tmp_wav)
        .arg("-t")
        .arg(threads.to_string())
        .arg("-nt")
        .arg("-np");

    let lang_arg = if crate::models::is_english_only_stt_model(
        ProviderKind::LocalWhisper,
        model_filename,
    ) {
        // English-only `.en.bin` models cannot run `-l auto` or `-l es`
        "en"
    } else if language.trim().is_empty() || language.trim().eq_ignore_ascii_case("auto") {
        // Explicitly pass `-l auto` — omitting `-l` makes whisper.cpp default to English!
        "auto"
    } else {
        language.trim()
    };
    cmd.arg("-l").arg(lang_arg);

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut run = || -> std::io::Result<(std::process::Output, u64)> {
        use std::io::Read;
        cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
        let mut child = cmd.spawn()?;
        // Its messages are read on another thread, because a full pipe would block it.
        let mut messages = child.stderr.take().unwrap();
        let reader = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = messages.read_to_end(&mut bytes);
            bytes
        });
        let mut stdout = Vec::new();
        child.stdout.take().unwrap().read_to_end(&mut stdout)?;
        let status = child.wait()?;
        let peak_mb = engine::peak_memory_mb(&child);
        Ok((std::process::Output { status, stdout, stderr: reader.join().unwrap_or_default() }, peak_mb))
    };
    let output = run();
    let _ = std::fs::remove_file(&tmp_wav);

    let (output, peak_mb) = output.map_err(|e| anyhow!("Failed to run whisper-cli: {}", e))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("whisper-cli failed: {}", stderr.trim()));
    }
    Ok((String::from_utf8_lossy(&output.stdout).to_string(), peak_mb))
}

/// Parse a `whisper-cli.exe` timestamped stdout line like:
/// `[00:00:04.200 --> 00:00:09.120]   Hola, ¿cómo estás?`
fn parse_whisper_timestamped_line(line: &str) -> Option<(u64, u64, String)> {
    let trimmed = line.trim();
    if !trimmed.starts_with('[') {
        return None;
    }
    let close = trimmed.find(']')?;
    let ts_part = &trimmed[1..close];
    let text_part = trimmed[close + 1..].trim();
    let (start_s, end_s) = ts_part.split_once("-->")?;
    let start_ms = parse_hms_ms(start_s.trim())?;
    let end_ms = parse_hms_ms(end_s.trim())?;
    Some((start_ms, end_ms, clean_transcript_text(text_part)))
}

/// Strip the `(speaker N)` prefix added by `--diarize`; returns whether the mic channel spoke.
fn split_whisper_speaker(text: &str) -> (bool, &str) {
    for (prefix, from_mic) in [("(speaker 0)", true), ("(speaker 1)", false), ("(speaker ?)", false)] {
        if let Some(rest) = text.strip_prefix(prefix) {
            return (from_mic, rest.trim_start());
        }
    }
    (false, text)
}

fn parse_hms_ms(s: &str) -> Option<u64> {
    let norm = s.replace(',', ".");
    let (hms, ms_str) = norm.split_once('.').unwrap_or((&norm, "0"));
    let parts: Vec<u64> = hms.split(':').filter_map(|p| p.parse::<u64>().ok()).collect();
    let base_secs = match parts.as_slice() {
        [h, m, sec] => h * 3600 + m * 60 + sec,
        [m, sec] => m * 60 + sec,
        [sec] => *sec,
        _ => return None,
    };
    let ms = ms_str.chars().take(3).collect::<String>().parse::<u64>().unwrap_or(0);
    Some(base_secs * 1000 + ms)
}

/// Put a child in a job object that Windows kills when Waffle exits for any reason, so a crashed or
/// closed app never leaves a ~1 GB whisper process behind.
#[cfg(target_os = "windows")]
pub fn kill_with_parent(child: &std::process::Child) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    // The handle is deliberately kept open for the app's lifetime; closing it kills the children.
    static JOB: OnceLock<usize> = OnceLock::new();
    unsafe {
        let job = *JOB.get_or_init(|| {
            let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                h,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                std::mem::size_of_val(&info) as u32,
            );
            h as usize
        });
        AssignProcessToJobObject(job as _, child.as_raw_handle() as _);
    }
}

/// Single-pass streaming `whisper-cli.exe` transcription for saved WAV files.
/// Loads the Whisper model ONCE and streams decoded segments to the UI in real time.
fn stream_local_whisper_wav(
    total_duration_ms: u64,
    wav_path: &std::path::Path,
    model_filename: &str,
    language: &str,
    from_pct: f32,
    ui_tx: &mpsc::UnboundedSender<PipelineEvent>,
    cancel_flag: &Arc<std::sync::atomic::AtomicBool>,
) -> Result<usize> {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    use std::sync::atomic::Ordering;

    let exe = crate::plugins::find_whisper_cli_exe().ok_or_else(|| {
        anyhow!("whisper.cpp runtime not installed — download it in Settings → Speech")
    })?;
    let model_path = crate::plugins::local_model_path(model_filename);
    if !model_path.exists() {
        return Err(anyhow!(
            "Whisper model '{}' not installed — download it in Settings → Speech",
            model_filename
        ));
    }

    let threads = speech_threads();

    let mut cmd = std::process::Command::new(&exe);
    if let Some(exe_dir) = exe.parent() {
        cmd.current_dir(exe_dir);
    }
    let abs_model = std::fs::canonicalize(&model_path).unwrap_or(model_path);
    let abs_wav = std::fs::canonicalize(wav_path).unwrap_or_else(|_| wav_path.to_path_buf());
    let lang_arg = if crate::models::is_english_only_stt_model(
        ProviderKind::LocalWhisper,
        model_filename,
    ) {
        "en"
    } else if language.trim().is_empty() || language.trim().eq_ignore_ascii_case("auto") {
        "auto"
    } else {
        language.trim()
    };

    cmd.arg("-m")
        .arg(&abs_model)
        .arg("-f")
        .arg(&abs_wav)
        .arg("-t")
        .arg(threads.to_string())
        .arg("-l")
        .arg(lang_arg)
        .arg("--no-prints")
        // Don't feed previous output back in: on silence or music that locks whisper into
        // repeating one sentence for the rest of the file.
        .arg("-mc")
        .arg("0")
        .stdout(Stdio::piped())
        // Never read, so piping it could fill the buffer and hang whisper.
        .stderr(Stdio::null());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let stereo = is_stereo_archive(wav_path);
    if stereo {
        cmd.arg("--diarize"); // labels each line by its louder channel: 0 = mic, 1 = system
    }

    let t0 = Instant::now();
    let mut child = cmd
        .spawn()
        .map_err(|e| anyhow!("Failed to start whisper-cli: {}", e))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| anyhow!("Failed to capture whisper-cli stdout"))?;
    #[cfg(target_os = "windows")]
    kill_with_parent(&child);

    // Whisper can go many seconds between lines, so cancellation is watched from its own thread.
    let child = Arc::new(Mutex::new(child));
    let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    {
        let (child, done, cancel) = (child.clone(), done.clone(), cancel_flag.clone());
        std::thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                if cancel.load(Ordering::Relaxed) {
                    let _ = child.lock().unwrap().kill();
                    return;
                }
                std::thread::sleep(Duration::from_millis(150));
            }
        });
    }

    let reader = BufReader::new(stdout);
    let mut count = 0usize;
    let mut last_text = String::new();
    let mut repeats = 0usize;

    for line_res in reader.lines() {
        let Ok(line) = line_res else { break };
        if let Some((start_ms, end_ms, text)) = parse_whisper_timestamped_line(&line) {
            let (from_mic, text) = split_whisper_speaker(&text);
            if text.is_empty() || is_whisper_hallucination(text) {
                continue;
            }
            // People do say "yes. yes."; a third identical line in a row is whisper looping.
            repeats = if text == last_text { repeats + 1 } else { 0 };
            if repeats >= 2 {
                continue;
            }
            last_text = text.to_string();
            count += 1;
            let mic = stereo && from_mic;
            let seg_end = end_ms.max(start_ms + 400);
            let _ = ui_tx.send(PipelineEvent::FinalSegment(TranscriptSegment {
                id: uuid::Uuid::new_v4().to_string(),
                start_ms,
                end_ms: seg_end,
                channel: if mic { AudioChannel::Mic } else { AudioChannel::System },
                speaker_id: if mic { "you" } else { "speaker_1" }.to_string(),
                text: text.to_string(),
                latency_ms: t0.elapsed().as_millis() as u64,
            }));
            let pct = if total_duration_ms > 0 {
                (from_pct + (seg_end as f32 / total_duration_ms as f32) * (100.0 - from_pct)).clamp(2.0, 99.0)
            } else {
                50.0
            };
            let _ = ui_tx.send(PipelineEvent::ImportProgress {
                progress_pct: pct,
                processed_ms: seg_end,
                total_ms: total_duration_ms,
            });
            let _ = ui_tx.send(PipelineEvent::StatusMessage(format!(
                "Re-transcribing ({})… {:.0}% ({} segments · {:.0}s)",
                model_filename,
                pct,
                count,
                t0.elapsed().as_secs_f32()
            )));
        }
    }

    done.store(true, Ordering::Relaxed);
    let status = child.lock().unwrap().wait();
    if !cancel_flag.load(Ordering::Relaxed) {
        if let Ok(st) = status {
            if !st.success() {
                return Err(anyhow!("whisper-cli exited with status {}", st));
            }
        }
    }
    Ok(count)
}

/// Filter common Whisper silence-hallucination artifacts (English & Spanish) cleanly with Unicode support.
fn is_whisper_hallucination(text: &str) -> bool {
    let t = text.trim();
    // Sound annotations such as `[BLANK_AUDIO]` or `(music)` are not speech.
    if (t.starts_with('[') && t.ends_with(']')) || (t.starts_with('(') && t.ends_with(')')) {
        return true;
    }
    let lower = t.to_lowercase();
    let trimmed = lower.trim_matches(|c: char| !c.is_alphanumeric());
    matches!(
        trimmed,
        "" | "thank you"
            | "thanks for watching"
            | "thank you for watching"
            | "subscribe"
            | "you"
            | "bye"
            | "mbc"
            | "amara org"
            | "subtitles by the amara org community"
            | "gracias por ver"
            | "gracias por ver el video"
            | "gracias por ver este video"
            | "suscríbete"
            | "subtítulos realizados por la comunidad de amara"
    )
}

/// Ask the cloud provider whether the key is valid. Lists account data only, so it costs nothing.
pub async fn check_key(config: &AppConfig) -> Result<(), String> {
    let name = config.provider.short_label();
    let (url, scheme) = match config.provider {
        ProviderKind::Groq => ("https://api.groq.com/openai/v1/models", "Bearer"),
        ProviderKind::OpenAI => ("https://api.openai.com/v1/models", "Bearer"),
        ProviderKind::Deepgram => ("https://api.deepgram.com/v1/projects", "Token"),
        _ => return Ok(()),
    };
    let request = reqwest::Client::new()
        .get(url)
        .header("Authorization", format!("{scheme} {}", config.active_api_key()))
        .timeout(std::time::Duration::from_secs(20));
    match request.send().await.map(|r| r.status()) {
        Ok(status) if status.is_success() => Ok(()),
        Ok(status) if matches!(status.as_u16(), 401 | 403) => {
            Err(format!("{name} rejected this key. Check that it is complete and still active."))
        }
        Ok(status) => Err(format!("{name} answered with an error ({status}). Try again in a moment.")),
        Err(_) => Err(format!("Could not reach {name}. Check your internet connection.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::is_english_only_stt_model;

    #[test]
    fn detects_english_only_vs_multilingual_models() {
        assert!(is_english_only_stt_model(ProviderKind::LocalWhisper, "ggml-base.en.bin"));
        assert!(is_english_only_stt_model(ProviderKind::LocalWhisper, "ggml-tiny.en.bin"));
        assert!(is_english_only_stt_model(ProviderKind::LocalWhisper, "whisper-base.en-Q8_0.gguf"));
        assert!(!is_english_only_stt_model(ProviderKind::LocalWhisper, "ggml-base.bin"));
        assert!(!is_english_only_stt_model(ProviderKind::LocalWhisper, "ggml-small.bin"));
        assert!(!is_english_only_stt_model(ProviderKind::LocalWhisper, "ggml-large-v3-turbo-q5_0.bin"));
        assert!(!is_english_only_stt_model(ProviderKind::Groq, "whisper-large-v3-turbo"));
    }

    #[test]
    fn preserves_short_spanish_words_with_accents() {
        assert!(!is_whisper_hallucination("¿Sí?"));
        assert!(!is_whisper_hallucination("Hola, qué tal"));
        assert!(is_whisper_hallucination("Gracias por ver el video."));
    }

    #[test]
    fn undoes_loops_but_keeps_what_people_repeat() {
        assert_eq!(clean_transcript_text(&format!("we should be able {}do it", "to ".repeat(130))), "we should be able to do it");
        assert_eq!(clean_transcript_text(&"y entonces la ".repeat(20)), "y entonces la");
        assert_eq!(clean_transcript_text("no no  no no, espera"), "no no no no, espera");
    }

    #[test]
    fn reads_whisper_speaker_labels_and_drops_sound_annotations() {
        assert_eq!(split_whisper_speaker("(speaker 0) Hola"), (true, "Hola"));
        assert_eq!(split_whisper_speaker("(speaker 1)Hola"), (false, "Hola"));
        assert_eq!(split_whisper_speaker("Hola"), (false, "Hola"));
        assert!(is_whisper_hallucination("[BLANK_AUDIO]"));
        assert!(!is_whisper_hallucination("Hola (de nuevo)"));
    }

    #[test]
    fn parses_whisper_cli_timestamped_lines() {
        let parsed = parse_whisper_timestamped_line(
            "[00:01:04.250 --> 00:01:09.800]   Hola, ¿cómo están todos hoy?",
        )
        .unwrap();
        assert_eq!(parsed.0, 64_250);
        assert_eq!(parsed.1, 69_800);
        assert_eq!(parsed.2, "Hola, ¿cómo están todos hoy?");
        assert!(parse_whisper_timestamped_line("not a timestamp").is_none());
    }
}
