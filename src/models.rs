use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProviderKind {
    Groq,
    Deepgram,
    OpenAI,
    CustomOpenAI,
    DemoLocal,
}

impl ProviderKind {
    pub fn label(&self) -> &'static str {
        match self {
            ProviderKind::Groq => "Groq (Whisper Large v3 Turbo)",
            ProviderKind::Deepgram => "Deepgram (Nova-3 Live WebSocket)",
            ProviderKind::OpenAI => "OpenAI (GPT-4o Mini Transcribe)",
            ProviderKind::CustomOpenAI => "Custom OpenAI-Compatible Endpoint",
            ProviderKind::DemoLocal => "Demo / Dry-Run (No API Key)",
        }
    }

    pub fn short_label(&self) -> &'static str {
        match self {
            ProviderKind::Groq => "Groq",
            ProviderKind::Deepgram => "Deepgram",
            ProviderKind::OpenAI => "OpenAI",
            ProviderKind::CustomOpenAI => "Custom",
            ProviderKind::DemoLocal => "Demo",
        }
    }

    /// Published USD cost per minute of *billed* audio (as of 2026).
    pub fn cost_per_minute_usd(&self, model: &str) -> f64 {
        match self {
            ProviderKind::Groq => {
                if model.contains("turbo") {
                    0.04 / 60.0 // $0.04/hour = $0.000667/min
                } else {
                    0.111 / 60.0 // whisper-large-v3: $0.111/hour
                }
            }
            ProviderKind::Deepgram => {
                if model.contains("nova-2") {
                    0.0043
                } else {
                    0.0048 // Nova-3 streaming PAYG
                }
            }
            ProviderKind::OpenAI => {
                if model.contains("mini") {
                    0.003
                } else {
                    0.006 // whisper-1 / gpt-4o-transcribe
                }
            }
            ProviderKind::CustomOpenAI => 0.0,
            ProviderKind::DemoLocal => 0.0,
        }
    }

    pub fn default_model(&self) -> &'static str {
        match self {
            ProviderKind::Groq => "whisper-large-v3-turbo",
            ProviderKind::Deepgram => "nova-3",
            ProviderKind::OpenAI => "gpt-4o-mini-transcribe",
            ProviderKind::CustomOpenAI => "whisper-1",
            ProviderKind::DemoLocal => "vad-demo",
        }
    }

    pub fn available_models(&self) -> &'static [&'static str] {
        match self {
            ProviderKind::Groq => &["whisper-large-v3-turbo", "whisper-large-v3"],
            ProviderKind::Deepgram => &["nova-3", "nova-2"],
            ProviderKind::OpenAI => &["gpt-4o-mini-transcribe", "gpt-4o-transcribe", "whisper-1"],
            ProviderKind::CustomOpenAI => &["whisper-1"],
            ProviderKind::DemoLocal => &["vad-demo"],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaptureMode {
    MicAndSystem,
    MicOnly,
    SystemOnly,
}

impl CaptureMode {
    pub fn label(&self) -> &'static str {
        match self {
            CaptureMode::MicAndSystem => "Mic + System Audio (Calls)",
            CaptureMode::MicOnly => "Microphone Only (In-Person)",
            CaptureMode::SystemOnly => "System Audio Only (Media/Playback)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AudioChannel {
    Mic,
    System,
}

impl AudioChannel {
    pub fn as_str(&self) -> &'static str {
        match self {
            AudioChannel::Mic => "mic",
            AudioChannel::System => "system",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub provider: ProviderKind,
    pub model: String,
    pub language: String,
    pub groq_api_key: String,
    pub deepgram_api_key: String,
    pub openai_api_key: String,
    pub custom_endpoint_url: String,
    pub custom_api_key: String,
    pub custom_model: String,
    pub capture_mode: CaptureMode,
    pub selected_mic_device: Option<String>,
    pub selected_system_device: Option<String>,
    pub local_user_name: String,
    pub diarize_system_speakers: bool,
    pub diarize_mic_speakers: bool,
    pub save_local_audio: bool,
    pub vad_aggressiveness: f32, // 0.5 (sensitive) .. 2.5 (strict), default 1.0
    pub max_chunk_secs: f32,     // default 10.0s for low-latency realtime HTTP chunks
    pub echo_suppression: bool,
    #[serde(default = "default_true")]
    pub auto_detect_meetings: bool,
    #[serde(default)]
    pub auto_start_on_detect: bool,
    #[serde(default = "default_true")]
    pub auto_stop_on_call_end: bool,
    #[serde(default = "default_true")]
    pub read_speaker_names_uia: bool,
    #[serde(default = "default_true")]
    pub minimize_to_tray_on_close: bool,
    #[serde(default)]
    pub start_in_mini_popup: bool,
    #[serde(default)]
    pub ics_calendar_url: String,
}

fn default_true() -> bool {
    true
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            provider: ProviderKind::Groq,
            model: ProviderKind::Groq.default_model().to_string(),
            language: "en".to_string(),
            groq_api_key: String::new(),
            deepgram_api_key: String::new(),
            openai_api_key: String::new(),
            custom_endpoint_url: "http://127.0.0.1:8080/v1/audio/transcriptions".to_string(),
            custom_api_key: String::new(),
            custom_model: "whisper-1".to_string(),
            capture_mode: CaptureMode::MicAndSystem,
            selected_mic_device: None,
            selected_system_device: None,
            local_user_name: "You".to_string(),
            diarize_system_speakers: true,
            diarize_mic_speakers: false,
            save_local_audio: true,
            vad_aggressiveness: 1.0,
            max_chunk_secs: 8.0,
            echo_suppression: true,
            auto_detect_meetings: true,
            auto_start_on_detect: false,
            auto_stop_on_call_end: true,
            read_speaker_names_uia: true,
            minimize_to_tray_on_close: true,
            start_in_mini_popup: false,
            ics_calendar_url: String::new(),
        }
    }
}

impl AppConfig {
    pub fn active_api_key(&self) -> String {
        match self.provider {
            ProviderKind::Groq => {
                if !self.groq_api_key.trim().is_empty() {
                    self.groq_api_key.trim().to_string()
                } else {
                    std::env::var("GROQ_API_KEY").unwrap_or_default()
                }
            }
            ProviderKind::Deepgram => {
                if !self.deepgram_api_key.trim().is_empty() {
                    self.deepgram_api_key.trim().to_string()
                } else {
                    std::env::var("DEEPGRAM_API_KEY").unwrap_or_default()
                }
            }
            ProviderKind::OpenAI => {
                if !self.openai_api_key.trim().is_empty() {
                    self.openai_api_key.trim().to_string()
                } else {
                    std::env::var("OPENAI_API_KEY").unwrap_or_default()
                }
            }
            ProviderKind::CustomOpenAI => self.custom_api_key.trim().to_string(),
            ProviderKind::DemoLocal => String::new(),
        }
    }

    pub fn active_model(&self) -> &str {
        if self.provider == ProviderKind::CustomOpenAI {
            &self.custom_model
        } else {
            &self.model
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptSegment {
    pub id: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub channel: AudioChannel,
    pub speaker_id: String,
    pub text: String,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EfficiencyStats {
    pub raw_capture_bytes: u64,
    pub downsampled_pcm_bytes: u64,
    pub compressed_upload_bytes: u64,
    pub total_channel_ms: u64,
    pub speech_ms_sent: u64,
    pub silence_ms_gated: u64,
    pub chunks_sent: u64,
    pub api_errors: u64,
    #[serde(default)]
    pub echo_duplicates_dropped: u64,
    pub estimated_cost_usd: f64,
    pub naive_unoptimized_cost_usd: f64,
    pub latency_samples_ms: Vec<u64>,
    pub codec_name: String,
}

impl EfficiencyStats {
    pub fn bandwidth_saved_pct(&self) -> f64 {
        if self.raw_capture_bytes == 0 {
            return 0.0;
        }
        let saved = self.raw_capture_bytes.saturating_sub(self.compressed_upload_bytes);
        (saved as f64 / self.raw_capture_bytes as f64) * 100.0
    }

    pub fn compression_ratio(&self) -> f64 {
        if self.compressed_upload_bytes == 0 {
            return 0.0;
        }
        self.raw_capture_bytes as f64 / self.compressed_upload_bytes as f64
    }

    pub fn silence_gated_pct(&self) -> f64 {
        let total = self.speech_ms_sent + self.silence_ms_gated;
        if total == 0 {
            return 0.0;
        }
        (self.silence_ms_gated as f64 / total as f64) * 100.0
    }

    pub fn avg_latency_ms(&self) -> u64 {
        if self.latency_samples_ms.is_empty() {
            return 0;
        }
        let sum: u64 = self.latency_samples_ms.iter().sum();
        sum / self.latency_samples_ms.len() as u64
    }

    pub fn p95_latency_ms(&self) -> u64 {
        if self.latency_samples_ms.is_empty() {
            return 0;
        }
        let mut sorted = self.latency_samples_ms.clone();
        sorted.sort_unstable();
        let idx = ((sorted.len() as f64 * 0.95).ceil() as usize)
            .saturating_sub(1)
            .min(sorted.len() - 1);
        sorted[idx]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Meeting {
    pub schema_version: u32,
    pub id: String,
    pub title: String,
    pub created_at: DateTime<Local>,
    pub duration_ms: u64,
    pub provider_used: String,
    pub model_used: String,
    pub notes_markdown: String,
    pub speakers: BTreeMap<String, String>, // speaker_id -> display name
    pub segments: Vec<TranscriptSegment>,
    pub stats: EfficiencyStats,
    pub folder_name: String,
    pub audio_file: Option<String>,
}

impl Meeting {
    pub fn new(title: String, provider: &str, model: &str, local_user_name: &str) -> Self {
        let now = Local::now();
        let short_id = uuid::Uuid::new_v4().to_string()[..8].to_string();
        let slug = slugify(&title);
        let folder_name = format!(
            "{}_{}_{}",
            now.format("%Y-%m-%d_%H-%M"),
            slug,
            short_id
        );
        let mut speakers = BTreeMap::new();
        speakers.insert("you".to_string(), local_user_name.to_string());
        Self {
            schema_version: 1,
            id: short_id,
            title,
            created_at: now,
            duration_ms: 0,
            provider_used: provider.to_string(),
            model_used: model.to_string(),
            notes_markdown: String::new(),
            speakers,
            segments: Vec::new(),
            stats: EfficiencyStats::default(),
            folder_name,
            audio_file: None,
        }
    }

    pub fn speaker_display_name(&self, speaker_id: &str) -> String {
        self.speakers
            .get(speaker_id)
            .cloned()
            .unwrap_or_else(|| speaker_id.to_string())
    }
}

pub fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
        if out.len() >= 32 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "meeting".to_string()
    } else {
        trimmed
    }
}

pub fn format_timestamp(ms: u64) -> String {
    let total_secs = ms / 1000;
    let hours = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    if hours > 0 {
        format!("{:02}:{:02}:{:02}", hours, mins, secs)
    } else {
        format!("{:02}:{:02}", mins, secs)
    }
}

/// Real-time events pushed from the audio/transcription pipeline to the egui UI.
#[derive(Debug, Clone)]
pub enum PipelineEvent {
    AudioLevels {
        mic_rms: f32,
        system_rms: f32,
        mic_speaking: bool,
        system_speaking: bool,
        elapsed_ms: u64,
    },
    InterimTranscript {
        channel: AudioChannel,
        speaker_id: String,
        text: String,
    },
    FinalSegment(TranscriptSegment),
    StatsDelta {
        raw_capture_bytes: u64,
        downsampled_pcm_bytes: u64,
        compressed_upload_bytes: u64,
        speech_ms_sent: u64,
        silence_ms_gated: u64,
        chunks_sent: u64,
        api_errors: u64,
        estimated_cost_usd: f64,
        naive_unoptimized_cost_usd: f64,
        latency_ms: Option<u64>,
        codec_name: Option<String>,
    },
    StatusMessage(String),
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceList {
    pub input_devices: Vec<String>,
    pub output_loopback_devices: Vec<String>,
    pub default_input: Option<String>,
    pub default_output: Option<String>,
}
