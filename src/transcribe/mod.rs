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

use crate::audio::codec::{encode_flac_16k_mono, encode_mulaw, encode_wav_16k_mono, read_wav_as_16k_mono};
use crate::audio::vad::{SmartVadChunker, SpeechChunk};
use crate::audio::AudioPipelineMessage;
use crate::diarize::OnlineSpeakerDiarizer;
use crate::models::{
    format_timestamp, AppConfig, AudioChannel, PipelineEvent, ProviderKind, TranscriptSegment,
};
use anyhow::{anyhow, Result};
use futures_util::{SinkExt, StreamExt};
use reqwest::multipart::{Form, Part};
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message;

/// Start the background transcription worker for a live recording session.
pub fn spawn_live_transcriber(
    rt: &tokio::runtime::Runtime,
    config: AppConfig,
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

                    let client = client.clone();
                    let cfg = config.clone();
                    let api_key = api_key.clone();
                    let model = model.clone();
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
                            chunk,
                            sys_diarizer,
                            mic_diarizer,
                            ctx_lock,
                            ui_tx,
                        )
                        .await;
                    });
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
        let _ = ui_tx.send(PipelineEvent::StatusMessage(
            "Transcription finalized.".into(),
        ));
    })
}

/// Offline import of a `.wav` file through the exact same VAD + FLAC + diarization pipeline.
pub fn spawn_wav_file_import(
    rt: &tokio::runtime::Runtime,
    wav_path: PathBuf,
    config: AppConfig,
    ui_tx: mpsc::UnboundedSender<PipelineEvent>,
) {
    rt.spawn(async move {
        let _ = ui_tx.send(PipelineEvent::StatusMessage(format!(
            "Importing audio: {}",
            wav_path.display()
        )));

        let samples = match read_wav_as_16k_mono(&wav_path) {
            Ok(s) => s,
            Err(e) => {
                let _ = ui_tx.send(PipelineEvent::Error(format!("Failed to read WAV: {}", e)));
                return;
            }
        };

        let raw_bytes = std::fs::metadata(&wav_path).map(|m| m.len()).unwrap_or(0);
        let mut vad = SmartVadChunker::new(
            AudioChannel::System,
            config.vad_aggressiveness,
            config.max_chunk_secs,
        );

        let mut chunks = Vec::new();
        let mut speech_ms_total = 0u64;
        let mut silence_ms_total = 0u64;

        let step = 3200; // 200ms blocks
        let mut offset = 0usize;
        while offset < samples.len() {
            let end = (offset + step).min(samples.len());
            let wall_end_ms = (end as u64 * 1000) / 16_000;
            for out in vad.push_samples(&samples[offset..end], wall_end_ms, false) {
                speech_ms_total += out.speech_ms_delta;
                silence_ms_total += out.silence_ms_delta;
                if let Some(c) = out.completed_chunk {
                    chunks.push(c);
                }
            }
            offset = end;
        }
        if let Some(last) = vad.flush() {
            chunks.push(last);
        }

        let api_key = config.active_api_key();
        let effective_provider = if config.provider != ProviderKind::DemoLocal
            && config.provider != ProviderKind::CustomOpenAI
            && config.provider != ProviderKind::LocalWhisper
            && api_key.is_empty()
        {
            ProviderKind::DemoLocal
        } else if config.provider == ProviderKind::Deepgram {
            // For file import with Deepgram key, use pre-recorded REST or Demo if empty
            ProviderKind::Deepgram
        } else {
            config.provider
        };
        let model = config.active_model().to_string();
        let cost_per_min = effective_provider.cost_per_minute_usd(&model);

        let _ = ui_tx.send(PipelineEvent::StatsDelta {
            raw_capture_bytes: raw_bytes,
            downsampled_pcm_bytes: (samples.len() * 2) as u64,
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

        let client = reqwest::Client::new();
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

        for chunk in chunks {
            process_http_chunk(
                client.clone(),
                effective_provider,
                &config,
                &api_key,
                &model,
                chunk,
                sys_diarizer.clone(),
                mic_diarizer.clone(),
                ctx_lock.clone(),
                ui_tx.clone(),
            )
            .await;
        }

        let _ = ui_tx.send(PipelineEvent::StatusMessage(format!(
            "Import complete ({} segments processed).",
            total_chunks
        )));
    });
}

#[allow(clippy::too_many_arguments)]
async fn process_http_chunk(
    client: reqwest::Client,
    provider: ProviderKind,
    config: &AppConfig,
    api_key: &str,
    model: &str,
    chunk: SpeechChunk,
    sys_diarizer: Arc<Mutex<OnlineSpeakerDiarizer>>,
    mic_diarizer: Arc<Mutex<OnlineSpeakerDiarizer>>,
    ctx_lock: Arc<Mutex<String>>,
    ui_tx: mpsc::UnboundedSender<PipelineEvent>,
) {
    let t0 = Instant::now();

    // 1. Compress chunk using pure-Rust lossless FLAC (fallback to WAV if very tiny)
    let (audio_bytes, filename, mime, codec_label) = match encode_flac_16k_mono(&chunk.samples_i16) {
        Ok(flac) => (flac, "chunk.flac", "audio/flac", "FLAC 16kHz Mono"),
        Err(_) => match encode_wav_16k_mono(&chunk.samples_i16) {
            Ok(wav) => (wav, "chunk.wav", "audio/wav", "WAV 16kHz Mono"),
            Err(e) => {
                let _ = ui_tx.send(PipelineEvent::Error(format!("Encode error: {}", e)));
                return;
            }
        },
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

    // 3. Call provider API (or Demo mode)
    let prompt_hint = ctx_lock.lock().map(|s| s.clone()).unwrap_or_default();
    let result: Result<String> = match provider {
        ProviderKind::DemoLocal => {
            let dur_s = (chunk.end_ms.saturating_sub(chunk.start_ms)) as f64 / 1000.0;
            let raw_pcm = chunk.samples_i16.len() * 2;
            let ratio = raw_pcm as f64 / upload_len.max(1) as f64;
            Ok(format!(
                "[Demo speech segment · {:.1}s · {} -> {:.1}KB ({:.1}x FLAC compressed) — add an API key in Settings for live speech-to-text]",
                dur_s,
                format_timestamp(chunk.start_ms),
                upload_len as f64 / 1024.0,
                ratio
            ))
        }
        ProviderKind::Groq => {
            post_openai_compatible(
                &client,
                "https://api.groq.com/openai/v1/audio/transcriptions",
                api_key,
                model,
                &config.language,
                &prompt_hint,
                audio_bytes,
                filename,
                mime,
            )
            .await
        }
        ProviderKind::OpenAI => {
            post_openai_compatible(
                &client,
                "https://api.openai.com/v1/audio/transcriptions",
                api_key,
                model,
                &config.language,
                &prompt_hint,
                audio_bytes,
                filename,
                mime,
            )
            .await
        }
        ProviderKind::CustomOpenAI => {
            post_openai_compatible(
                &client,
                config.custom_endpoint_url.trim(),
                api_key,
                model,
                &config.language,
                &prompt_hint,
                audio_bytes,
                filename,
                mime,
            )
            .await
        }
        ProviderKind::LocalWhisper => match encode_wav_16k_mono(&chunk.samples_i16) {
            Ok(wav_bytes) => {
                let model_name = model.to_string();
                let lang = config.language.clone();
                match tokio::task::spawn_blocking(move || {
                    transcribe_with_local_whisper(&wav_bytes, &model_name, &lang)
                })
                .await
                {
                    Ok(res) => res,
                    Err(e) => Err(anyhow!("local whisper join error: {}", e)),
                }
            }
            Err(e) => Err(e),
        },
        ProviderKind::Deepgram => {
            post_deepgram_prerecorded(&client, api_key, model, &config.language, audio_bytes, mime)
                .await
        }
    };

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
    if !language.trim().is_empty() && language != "auto" {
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
        if !language.trim().is_empty() && language != "auto" {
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

fn clean_transcript_text(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Transcribe a VAD-gated 16kHz WAV speech chunk 100% locally via the downloaded `whisper.cpp` plugin.
fn transcribe_with_local_whisper(wav_bytes: &[u8], model_filename: &str, language: &str) -> Result<String> {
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

    let threads = (std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        / 2)
    .clamp(2, 12);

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

    if !language.trim().is_empty() && language.trim() != "auto" {
        cmd.arg("-l").arg(language.trim());
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd.output();
    let _ = std::fs::remove_file(&tmp_wav);

    let output = output.map_err(|e| anyhow!("Failed to run whisper-cli: {}", e))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("whisper-cli failed: {}", stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// Filter common Whisper silence-hallucination artifacts so the meeting document stays spotless.
fn is_whisper_hallucination(text: &str) -> bool {
    let lower = text.trim().to_ascii_lowercase();
    let trimmed = lower.trim_matches(|c: char| !c.is_ascii_alphanumeric());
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
    )
}
