pub mod codec;
pub mod dsp;
pub mod vad;

use crate::audio::dsp::{compute_rms, MonoResampler, TARGET_SAMPLE_RATE};
use crate::audio::vad::{SmartVadChunker, SpeechChunk};
use crate::models::{AppConfig, AudioChannel, AudioDeviceList, CaptureMode, PipelineEvent};
use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, SampleFormat, Stream, StreamConfig};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::sync::mpsc;

/// Enumerate Windows WASAPI microphones and output devices (captured via WASAPI loopback).
pub fn list_audio_devices() -> AudioDeviceList {
    let host = cpal::default_host();
    let default_input = host.default_input_device().and_then(|d| d.name().ok());
    let default_output = host.default_output_device().and_then(|d| d.name().ok());

    let input_devices = host
        .input_devices()
        .map(|devs| devs.filter_map(|d| d.name().ok()).collect())
        .unwrap_or_default();

    let output_loopback_devices = host
        .output_devices()
        .map(|devs| devs.filter_map(|d| d.name().ok()).collect())
        .unwrap_or_default();

    AudioDeviceList {
        input_devices,
        output_loopback_devices,
        default_input,
        default_output,
    }
}

/// Messages emitted from the real-time audio capture threads to the async transcription worker.
#[derive(Debug, Clone)]
pub enum AudioPipelineMessage {
    /// Voiced 16kHz PCM frame emitted immediately during speech (used by Deepgram Live WebSocket).
    VoicedFrame {
        channel: AudioChannel,
        wall_ms: u64,
        pcm_i16: Vec<i16>,
    },
    /// Completed VAD-gated speech utterance (used by Groq / OpenAI / Custom / Demo chunkers).
    CompletedChunk(SpeechChunk),
    /// Periodic stats from DSP/VAD stage (raw capture bytes + silence gating telemetry).
    DspTelemetry {
        raw_capture_bytes: u64,
        downsampled_pcm_bytes: u64,
        speech_ms: u64,
        silence_ms: u64,
    },
}

/// Active dual-channel Windows WASAPI recording session.
pub struct CaptureSession {
    _streams: Vec<Stream>,
    paused: Arc<AtomicBool>,
    stopped: Arc<AtomicBool>,
    start_instant: Instant,
    mic_vad: Arc<Mutex<SmartVadChunker>>,
    sys_vad: Arc<Mutex<SmartVadChunker>>,
    audio_tx: mpsc::UnboundedSender<AudioPipelineMessage>,
    wav_writer: Option<Arc<Mutex<hound::WavWriter<std::io::BufWriter<std::fs::File>>>>>,
}

impl CaptureSession {
    pub fn start(
        config: &AppConfig,
        audio_tx: mpsc::UnboundedSender<AudioPipelineMessage>,
        ui_tx: mpsc::UnboundedSender<PipelineEvent>,
        wav_archive_path: Option<PathBuf>,
    ) -> Result<Self> {
        let host = cpal::default_host();
        let paused = Arc::new(AtomicBool::new(false));
        let stopped = Arc::new(AtomicBool::new(false));
        let start_instant = Instant::now();

        let mic_rms_bits = Arc::new(AtomicU32::new(0));
        let sys_rms_bits = Arc::new(AtomicU32::new(0));
        let mic_speaking = Arc::new(AtomicBool::new(false));
        let sys_speaking = Arc::new(AtomicBool::new(false));
        let last_ui_emit = Arc::new(AtomicU64::new(0));

        let mic_vad = Arc::new(Mutex::new(SmartVadChunker::new(
            AudioChannel::Mic,
            config.vad_aggressiveness,
            config.max_chunk_secs,
        )));
        let sys_vad = Arc::new(Mutex::new(SmartVadChunker::new(
            AudioChannel::System,
            config.vad_aggressiveness,
            config.max_chunk_secs,
        )));

        let wav_writer = if let Some(path) = wav_archive_path {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let spec = hound::WavSpec {
                channels: 1,
                sample_rate: TARGET_SAMPLE_RATE,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            };
            match hound::WavWriter::create(&path, spec) {
                Ok(w) => Some(Arc::new(Mutex::new(w))),
                Err(e) => {
                    let _ = ui_tx.send(PipelineEvent::StatusMessage(format!(
                        "Audio archive skipped: {}",
                        e
                    )));
                    None
                }
            }
        } else {
            None
        };

        let mut streams = Vec::new();
        let echo_suppression = config.echo_suppression;

        // 1. Microphone Capture ("You")
        if matches!(config.capture_mode, CaptureMode::MicAndSystem | CaptureMode::MicOnly) {
            let device = find_input_device(&host, config.selected_mic_device.as_deref())?;
            let dev_name = device.name().unwrap_or_else(|_| "Default Mic".into());
            let stream = spawn_channel_stream(
                device,
                AudioChannel::Mic,
                paused.clone(),
                stopped.clone(),
                start_instant,
                mic_vad.clone(),
                mic_rms_bits.clone(),
                sys_rms_bits.clone(),
                mic_speaking.clone(),
                sys_speaking.clone(),
                last_ui_emit.clone(),
                echo_suppression,
                audio_tx.clone(),
                ui_tx.clone(),
                wav_writer.clone(),
            )?;
            stream.play()?;
            streams.push(stream);
            let _ = ui_tx.send(PipelineEvent::StatusMessage(format!(
                "Mic active: {}",
                dev_name
            )));
        }

        // 2. Windows System Audio WASAPI Loopback ("Others")
        if matches!(config.capture_mode, CaptureMode::MicAndSystem | CaptureMode::SystemOnly) {
            match find_output_device(&host, config.selected_system_device.as_deref()) {
                Ok(device) => {
                    let dev_name = device.name().unwrap_or_else(|_| "System Audio".into());
                    match spawn_channel_stream(
                        device,
                        AudioChannel::System,
                        paused.clone(),
                        stopped.clone(),
                        start_instant,
                        sys_vad.clone(),
                        mic_rms_bits.clone(),
                        sys_rms_bits.clone(),
                        mic_speaking.clone(),
                        sys_speaking.clone(),
                        last_ui_emit.clone(),
                        false,
                        audio_tx.clone(),
                        ui_tx.clone(),
                        wav_writer.clone(),
                    ) {
                        Ok(stream) => {
                            stream.play()?;
                            streams.push(stream);
                            let _ = ui_tx.send(PipelineEvent::StatusMessage(format!(
                                "System loopback active: {}",
                                dev_name
                            )));
                        }
                        Err(e) => {
                            let _ = ui_tx.send(PipelineEvent::StatusMessage(format!(
                                "System loopback unavailable ({}): continuing with mic",
                                e
                            )));
                        }
                    }
                }
                Err(e) => {
                    let _ = ui_tx.send(PipelineEvent::StatusMessage(format!(
                        "No system output loopback found ({}): continuing",
                        e
                    )));
                }
            }
        }

        if streams.is_empty() {
            return Err(anyhow!("Could not open any audio capture stream"));
        }

        Ok(Self {
            _streams: streams,
            paused,
            stopped,
            start_instant,
            mic_vad,
            sys_vad,
            audio_tx,
            wav_writer,
        })
    }

    pub fn set_paused(&self, is_paused: bool) {
        self.paused.store(is_paused, Ordering::Relaxed);
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    pub fn elapsed_ms(&self) -> u64 {
        self.start_instant.elapsed().as_millis() as u64
    }

    /// Stop streams, flush any in-progress speech chunks, and finalize local WAV archive.
    pub fn stop(mut self) -> u64 {
        self.stopped.store(true, Ordering::Relaxed);
        self._streams.clear();

        if let Ok(mut vad) = self.mic_vad.lock() {
            if let Some(chunk) = vad.flush() {
                let _ = self.audio_tx.send(AudioPipelineMessage::CompletedChunk(chunk));
            }
        }
        if let Ok(mut vad) = self.sys_vad.lock() {
            if let Some(chunk) = vad.flush() {
                let _ = self.audio_tx.send(AudioPipelineMessage::CompletedChunk(chunk));
            }
        }
        if let Some(writer_arc) = self.wav_writer.take() {
            if let Ok(mutex) = Arc::try_unwrap(writer_arc) {
                if let Ok(writer) = mutex.into_inner() {
                    let _ = writer.finalize();
                }
            }
        }
        self.elapsed_ms()
    }
}

fn find_input_device(host: &cpal::Host, preferred: Option<&str>) -> Result<Device> {
    if let Some(name) = preferred {
        if let Ok(mut devs) = host.input_devices() {
            if let Some(d) = devs.find(|d| d.name().ok().as_deref() == Some(name)) {
                return Ok(d);
            }
        }
    }
    host.default_input_device()
        .ok_or_else(|| anyhow!("No default microphone device found"))
}

fn find_output_device(host: &cpal::Host, preferred: Option<&str>) -> Result<Device> {
    if let Some(name) = preferred {
        if let Ok(mut devs) = host.output_devices() {
            if let Some(d) = devs.find(|d| d.name().ok().as_deref() == Some(name)) {
                return Ok(d);
            }
        }
    }
    host.default_output_device()
        .ok_or_else(|| anyhow!("No default output device found for WASAPI loopback"))
}

#[allow(clippy::too_many_arguments)]
fn spawn_channel_stream(
    device: Device,
    channel: AudioChannel,
    paused: Arc<AtomicBool>,
    stopped: Arc<AtomicBool>,
    start_instant: Instant,
    vad: Arc<Mutex<SmartVadChunker>>,
    mic_rms_bits: Arc<AtomicU32>,
    sys_rms_bits: Arc<AtomicU32>,
    mic_speaking: Arc<AtomicBool>,
    sys_speaking: Arc<AtomicBool>,
    last_ui_emit: Arc<AtomicU64>,
    echo_suppression: bool,
    audio_tx: mpsc::UnboundedSender<AudioPipelineMessage>,
    ui_tx: mpsc::UnboundedSender<PipelineEvent>,
    wav_writer: Option<Arc<Mutex<hound::WavWriter<std::io::BufWriter<std::fs::File>>>>>,
) -> Result<Stream> {
    let supported = match channel {
        AudioChannel::Mic => device.default_input_config()?,
        // On Windows WASAPI, an output device's default_output_config is used to open a loopback input stream
        AudioChannel::System => device.default_output_config()?,
    };

    let sample_format = supported.sample_format();
    let sample_rate = supported.sample_rate().0;
    let channels = supported.channels() as usize;
    let stream_config: StreamConfig = supported.into();

    let resampler = Arc::new(Mutex::new(MonoResampler::new(
        sample_rate,
        channels,
        TARGET_SAMPLE_RATE,
    )));

    let err_ui_tx = ui_tx.clone();
    let err_fn = move |err| {
        let _ = err_ui_tx.send(PipelineEvent::StatusMessage(format!(
            "Audio stream ({}) warning: {}",
            channel.as_str(),
            err
        )));
    };

    let process_f32 = {
        let resampler = resampler.clone();
        let telem_raw = Arc::new(AtomicU64::new(0));
        let telem_pcm = Arc::new(AtomicU64::new(0));
        let telem_speech = Arc::new(AtomicU64::new(0));
        let telem_silence = Arc::new(AtomicU64::new(0));
        let last_telem_emit = Arc::new(AtomicU64::new(0));
        move |interleaved: &[f32], raw_bytes: u64| {
            if stopped.load(Ordering::Relaxed) || paused.load(Ordering::Relaxed) {
                return;
            }
            let elapsed_ms = start_instant.elapsed().as_millis() as u64;

            let mut mono_16k = Vec::with_capacity(interleaved.len() / channels.max(1) + 16);
            if let Ok(mut rs) = resampler.lock() {
                rs.process_interleaved_f32(interleaved, &mut mono_16k);
            }
            if mono_16k.is_empty() {
                return;
            }

            let rms = compute_rms(&mono_16k);
            match channel {
                AudioChannel::Mic => mic_rms_bits.store(rms.to_bits(), Ordering::Relaxed),
                AudioChannel::System => sys_rms_bits.store(rms.to_bits(), Ordering::Relaxed),
            }

            // Cross-channel acoustic echo/bleed suppression:
            // If system audio is loud and mic is much quieter than system bleed, duck mic VAD trigger.
            let ducked = if echo_suppression && channel == AudioChannel::Mic {
                let sys_rms = f32::from_bits(sys_rms_bits.load(Ordering::Relaxed));
                sys_rms > 0.03 && rms < sys_rms * 0.42
            } else {
                false
            };

            let downsampled_pcm_bytes = (mono_16k.len() * 2) as u64;
            let mut speech_ms_acc = 0u64;
            let mut silence_ms_acc = 0u64;

            if let Ok(mut vad_guard) = vad.lock() {
                let frames = vad_guard.push_samples(&mono_16k, elapsed_ms, ducked);
                for f in frames {
                    speech_ms_acc += f.speech_ms_delta;
                    silence_ms_acc += f.silence_ms_delta;
                    if let Some(pcm_i16) = f.voiced_frame_i16 {
                        if let Some(ref writer_arc) = wav_writer {
                            if let Ok(mut w) = writer_arc.lock() {
                                for &s in &pcm_i16 {
                                    let _ = w.write_sample(s);
                                }
                            }
                        }
                        let _ = audio_tx.send(AudioPipelineMessage::VoicedFrame {
                            channel,
                            wall_ms: elapsed_ms,
                            pcm_i16,
                        });
                    }
                    if let Some(chunk) = f.completed_chunk {
                        let _ = audio_tx.send(AudioPipelineMessage::CompletedChunk(chunk));
                    }
                }
                let speaking_now = vad_guard.is_speaking();
                match channel {
                    AudioChannel::Mic => mic_speaking.store(speaking_now, Ordering::Relaxed),
                    AudioChannel::System => sys_speaking.store(speaking_now, Ordering::Relaxed),
                }
            }

            // Batch DSP telemetry & emit at 2 Hz instead of 100 Hz so the UI stays butter-smooth
            telem_raw.fetch_add(raw_bytes, Ordering::Relaxed);
            telem_pcm.fetch_add(downsampled_pcm_bytes, Ordering::Relaxed);
            telem_speech.fetch_add(speech_ms_acc, Ordering::Relaxed);
            telem_silence.fetch_add(silence_ms_acc, Ordering::Relaxed);

            let prev_t = last_telem_emit.load(Ordering::Relaxed);
            if elapsed_ms.saturating_sub(prev_t) >= 500
                && last_telem_emit
                    .compare_exchange(prev_t, elapsed_ms, Ordering::Relaxed, Ordering::Relaxed)
                    .is_ok()
            {
                let _ = audio_tx.send(AudioPipelineMessage::DspTelemetry {
                    raw_capture_bytes: telem_raw.swap(0, Ordering::Relaxed),
                    downsampled_pcm_bytes: telem_pcm.swap(0, Ordering::Relaxed),
                    speech_ms: telem_speech.swap(0, Ordering::Relaxed),
                    silence_ms: telem_silence.swap(0, Ordering::Relaxed),
                });
            }

            // Throttle UI meter updates to ~20 FPS
            let prev_emit = last_ui_emit.load(Ordering::Relaxed);
            if elapsed_ms.saturating_sub(prev_emit) >= 50
                && last_ui_emit
                    .compare_exchange(prev_emit, elapsed_ms, Ordering::Relaxed, Ordering::Relaxed)
                    .is_ok()
            {
                let _ = ui_tx.send(PipelineEvent::AudioLevels {
                    mic_rms: f32::from_bits(mic_rms_bits.load(Ordering::Relaxed)),
                    system_rms: f32::from_bits(sys_rms_bits.load(Ordering::Relaxed)),
                    mic_speaking: mic_speaking.load(Ordering::Relaxed),
                    system_speaking: sys_speaking.load(Ordering::Relaxed),
                    elapsed_ms,
                });
            }
        }
    };

    let stream = match sample_format {
        SampleFormat::F32 => {
            let proc = process_f32;
            device.build_input_stream(
                &stream_config,
                move |data: &[f32], _: &cpal::InputCallbackInfo| {
                    proc(data, (data.len() * 4) as u64);
                },
                err_fn,
                None,
            )?
        }
        SampleFormat::I16 => {
            let proc = process_f32;
            device.build_input_stream(
                &stream_config,
                move |data: &[i16], _: &cpal::InputCallbackInfo| {
                    let f: Vec<f32> = data.iter().map(|&s| s as f32 / 32768.0).collect();
                    proc(&f, (data.len() * 2) as u64);
                },
                err_fn,
                None,
            )?
        }
        SampleFormat::U16 => {
            let proc = process_f32;
            device.build_input_stream(
                &stream_config,
                move |data: &[u16], _: &cpal::InputCallbackInfo| {
                    let f: Vec<f32> = data
                        .iter()
                        .map(|&s| (s as f32 / 32768.0) - 1.0)
                        .collect();
                    proc(&f, (data.len() * 2) as u64);
                },
                err_fn,
                None,
            )?
        }
        other => return Err(anyhow!("Unsupported sample format: {:?}", other)),
    };

    Ok(stream)
}
