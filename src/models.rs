use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProviderKind {
    Groq,
    Deepgram,
    OpenAI,
    LocalWhisper,
    CustomOpenAI,
    DemoLocal,
}

impl ProviderKind {
    pub fn label(&self) -> &'static str {
        match self {
            ProviderKind::Groq => "Groq (Whisper Large v3 Turbo)",
            ProviderKind::Deepgram => "Deepgram (Nova-3 Live WebSocket)",
            ProviderKind::OpenAI => "OpenAI (GPT-4o Mini Transcribe)",
            ProviderKind::LocalWhisper => "On this computer (offline)",
            ProviderKind::CustomOpenAI => "Custom OpenAI-Compatible Endpoint",
            ProviderKind::DemoLocal => "Demo / Dry-Run (No API Key)",
        }
    }

    pub fn short_label(&self) -> &'static str {
        match self {
            ProviderKind::Groq => "Groq",
            ProviderKind::Deepgram => "Deepgram",
            ProviderKind::OpenAI => "OpenAI",
            ProviderKind::LocalWhisper => "This computer",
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
            ProviderKind::LocalWhisper => 0.0,
            ProviderKind::CustomOpenAI => 0.0,
            ProviderKind::DemoLocal => 0.0,
        }
    }

    pub fn default_model(&self) -> &'static str {
        match self {
            ProviderKind::Groq => "whisper-large-v3-turbo",
            ProviderKind::Deepgram => "nova-3",
            ProviderKind::OpenAI => "gpt-4o-mini-transcribe",
            ProviderKind::LocalWhisper => "cohere-transcribe-2.0-nano-Q8_0.gguf",
            ProviderKind::CustomOpenAI => "whisper-1",
            ProviderKind::DemoLocal => "vad-demo",
        }
    }

    pub fn available_models(&self) -> &'static [&'static str] {
        match self {
            ProviderKind::Groq => &["whisper-large-v3-turbo", "whisper-large-v3"],
            ProviderKind::Deepgram => &["nova-3", "nova-2"],
            ProviderKind::OpenAI => &["gpt-4o-mini-transcribe", "gpt-4o-transcribe", "whisper-1"],
            ProviderKind::LocalWhisper => &[], // shown as a list with sizes and speeds instead
            ProviderKind::CustomOpenAI => &["whisper-1"],
            ProviderKind::DemoLocal => &["vad-demo"],
        }
    }
}

/// Returns true if the selected speech-to-text model only supports English (cannot transcribe
/// Spanish or auto-detect other languages accurately).
pub fn is_english_only_stt_model(provider: ProviderKind, model: &str) -> bool {
    let m = model.trim().to_ascii_lowercase();
    match provider {
        ProviderKind::LocalWhisper => m.contains(".en.") || m.contains(".en-") || m.ends_with(".en"),
        ProviderKind::Groq | ProviderKind::OpenAI | ProviderKind::CustomOpenAI => {
            m.ends_with("-en") || m.contains(".en")
        }
        ProviderKind::Deepgram => m.ends_with("-en") || m.contains("english"),
        ProviderKind::DemoLocal => false,
    }
}

/// Unified AI intelligence provider for Summaries, Q&A, Action Items & Memory Extraction.
/// Supports Connected Subscriptions (T3 Code-style), BYOK Cloud APIs, and 100% Local Models!
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiProviderKind {
    // Connected Plan Subscriptions (zero API key needed — uses your logged-in CLI plan!)
    ClaudeSubscription,
    CodexSubscription,
    AntigravitySubscription,
    GeminiCliSubscription,
    // Bring Your Own Key (BYOK) Cloud LLM APIs
    OpenRouterApi,
    OpenAiApi,
    AnthropicApi,
    GroqLlmApi,
    GeminiApi,
    CustomOpenAiLlm,
    // 100% Local AI Models
    LocalLlamaCpp,
    OllamaLocal,
    LmStudioLocal,
}

impl Default for AiProviderKind {
    fn default() -> Self {
        AiProviderKind::ClaudeSubscription
    }
}

impl AiProviderKind {
    pub fn label(&self) -> &'static str {
        match self {
            AiProviderKind::ClaudeSubscription => "Claude Subscription (claude CLI · Plan)",
            AiProviderKind::CodexSubscription => "OpenAI Codex Subscription (codex CLI · Plan)",
            AiProviderKind::AntigravitySubscription => "Google Antigravity Plan (agy CLI · Plan)",
            AiProviderKind::GeminiCliSubscription => "Google Gemini CLI (gemini · Plan)",
            AiProviderKind::OpenRouterApi => "OpenRouter API (BYOK · 300+ Models)",
            AiProviderKind::OpenAiApi => "OpenAI API (BYOK)",
            AiProviderKind::AnthropicApi => "Anthropic API (BYOK)",
            AiProviderKind::GroqLlmApi => "Groq LLM API (BYOK · Fast & Cheap)",
            AiProviderKind::GeminiApi => "Google Gemini API (BYOK)",
            AiProviderKind::CustomOpenAiLlm => "Custom OpenAI-Compatible LLM",
            AiProviderKind::LocalLlamaCpp => "llama.cpp (offline)",
            AiProviderKind::OllamaLocal => "Ollama Local Server (127.0.0.1:11434)",
            AiProviderKind::LmStudioLocal => "LM Studio Local Server (127.0.0.1:1234)",
        }
    }

    #[allow(dead_code)]
    pub fn category(&self) -> &'static str {
        match self {
            AiProviderKind::ClaudeSubscription
            | AiProviderKind::CodexSubscription
            | AiProviderKind::AntigravitySubscription
            | AiProviderKind::GeminiCliSubscription => "Connected Plan",
            AiProviderKind::OpenRouterApi
            | AiProviderKind::OpenAiApi
            | AiProviderKind::AnthropicApi
            | AiProviderKind::GroqLlmApi
            | AiProviderKind::GeminiApi
            | AiProviderKind::CustomOpenAiLlm => "BYOK API",
            AiProviderKind::LocalLlamaCpp
            | AiProviderKind::OllamaLocal
            | AiProviderKind::LmStudioLocal => "Local Model",
        }
    }

    /// Models on this computer, which read slowly and remember less.
    pub fn runs_here(&self) -> bool {
        matches!(self, AiProviderKind::LocalLlamaCpp | AiProviderKind::OllamaLocal | AiProviderKind::LmStudioLocal)
    }

    /// A line of models, not a version: `ai::catalog` finds the newest one.
    pub fn default_model(&self) -> &'static str {
        match self {
            AiProviderKind::ClaudeSubscription => "sonnet",
            AiProviderKind::CodexSubscription => "",
            AiProviderKind::AntigravitySubscription => "",
            AiProviderKind::GeminiCliSubscription => "",
            AiProviderKind::OpenRouterApi => "~anthropic/claude-sonnet-latest",
            AiProviderKind::OpenAiApi => "gpt-sol-latest",
            AiProviderKind::AnthropicApi => "claude-sonnet-latest",
            AiProviderKind::GroqLlmApi => "gpt-oss-latest",
            AiProviderKind::GeminiApi => "gemini-neon-latest",
            AiProviderKind::CustomOpenAiLlm => "",
            AiProviderKind::LocalLlamaCpp => "gemma-4-E2B-it-Q4_0.gguf",
            AiProviderKind::OllamaLocal => "",
            AiProviderKind::LmStudioLocal => "",
        }
    }

    pub fn all() -> &'static [AiProviderKind] {
        &[
            AiProviderKind::ClaudeSubscription,
            AiProviderKind::CodexSubscription,
            AiProviderKind::AntigravitySubscription,
            AiProviderKind::GeminiCliSubscription,
            AiProviderKind::OpenRouterApi,
            AiProviderKind::GroqLlmApi,
            AiProviderKind::OpenAiApi,
            AiProviderKind::AnthropicApi,
            AiProviderKind::GeminiApi,
            AiProviderKind::CustomOpenAiLlm,
            AiProviderKind::LocalLlamaCpp,
            AiProviderKind::OllamaLocal,
            AiProviderKind::LmStudioLocal,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SummaryTemplate {
    ExecutiveBrief,
    ActionItemsAndOwners,
    EngineeringDecisions,
    CustomerDiscovery,
    CleanNotesEnhance,
}

impl Default for SummaryTemplate {
    fn default() -> Self {
        SummaryTemplate::CleanNotesEnhance
    }
}

impl SummaryTemplate {
    pub fn label(&self) -> &'static str {
        match self {
            SummaryTemplate::CleanNotesEnhance => "Enhanced Notes",
            SummaryTemplate::ExecutiveBrief => "Executive Brief & Key Takeaways",
            SummaryTemplate::ActionItemsAndOwners => "Action Items, Owners & Deadlines",
            SummaryTemplate::EngineeringDecisions => "Engineering Specs & Architecture Decisions",
            SummaryTemplate::CustomerDiscovery => "Sales / Customer Discovery Insights",
        }
    }

    pub fn all() -> &'static [SummaryTemplate] {
        &[
            SummaryTemplate::CleanNotesEnhance,
            SummaryTemplate::ExecutiveBrief,
            SummaryTemplate::ActionItemsAndOwners,
            SummaryTemplate::EngineeringDecisions,
            SummaryTemplate::CustomerDiscovery,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaptureMode {
    MicAndSystem,
    MicOnly,
    SystemOnly,
}

impl CaptureMode {
    #[allow(dead_code)]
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

fn default_ai_language() -> String {
    "auto".into()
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
    #[serde(default = "default_wav_retention_days")]
    pub wav_retention_days: u32, // 0 = keep forever, default 7 days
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

    // AI Summary, Q&A & Connected Plan Subscription settings (T3 Code-style)
    #[serde(default)]
    pub ai_provider: AiProviderKind,
    #[serde(default)]
    pub ai_model: String,
    #[serde(default)]
    pub openrouter_api_key: String,
    #[serde(default)]
    pub anthropic_api_key: String,
    #[serde(default)]
    pub gemini_api_key: String,
    #[serde(default)]
    pub custom_llm_url: String,
    #[serde(default)]
    pub custom_llm_api_key: String,
    #[serde(default)]
    pub ollama_url: String,
    #[serde(default)]
    pub lm_studio_url: String,
    #[serde(default = "default_true")]
    pub use_memory_in_ai: bool,
    #[serde(default = "default_true")]
    pub auto_extract_memory_on_summary: bool,
    #[serde(default = "default_true")]
    pub auto_name_meetings: bool,
    /// Language of AI titles and summaries: "auto" follows the transcript, otherwise a code such as "es".
    #[serde(default = "default_ai_language")]
    pub ai_language: String,
    #[serde(default = "default_true")]
    pub share_meetings_dir_with_plan_cli: bool,
    #[serde(default)]
    pub default_summary_template: SummaryTemplate,
    #[serde(default)]
    pub dark_mode: bool,
    #[serde(default = "default_theme_palette")]
    pub theme_palette: String,
    #[serde(default)]
    pub onboarding_completed: bool,
    /// Language of the app itself, such as "es"; empty follows Windows.
    #[serde(default)]
    pub ui_language: String,
    /// Languages the person speaks in meetings, main one first. Used to recommend a speech model.
    #[serde(default)]
    pub spoken_languages: Vec<String>,
    /// Tell apart several people at one microphone, once the voice model is installed.
    #[serde(default = "default_true")]
    pub separate_voices: bool,
    /// Say who is speaking within a second instead of half a minute, at a much higher cost.
    #[serde(default)]
    pub quick_voices: bool,
    /// Suggest who is speaking from the voices of people the person asked Waffle to remember.
    #[serde(default)]
    pub voice_memory: bool,
    /// Run the speech model on the graphics chip instead of the processor.
    #[serde(default)]
    pub speech_on_gpu: bool,
}

fn default_true() -> bool {
    true
}

fn default_wav_retention_days() -> u32 {
    7
}

fn default_theme_palette() -> String {
    "apricot".to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            // A cloud provider without a key only produces demo text.
            provider: ProviderKind::LocalWhisper,
            model: ProviderKind::LocalWhisper.default_model().to_string(),
            language: "auto".to_string(),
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
            wav_retention_days: default_wav_retention_days(),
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
            ai_provider: AiProviderKind::ClaudeSubscription,
            ai_model: AiProviderKind::ClaudeSubscription.default_model().to_string(),
            openrouter_api_key: String::new(),
            anthropic_api_key: String::new(),
            gemini_api_key: String::new(),
            custom_llm_url: "https://openrouter.ai/api/v1/chat/completions".to_string(),
            custom_llm_api_key: String::new(),
            ollama_url: "http://127.0.0.1:11434".to_string(),
            lm_studio_url: "http://127.0.0.1:1234".to_string(),
            use_memory_in_ai: true,
            auto_extract_memory_on_summary: true,
            auto_name_meetings: false, // switched on when the user picks an AI in setup
            ai_language: default_ai_language(),
            share_meetings_dir_with_plan_cli: true,
            default_summary_template: SummaryTemplate::CleanNotesEnhance,
            dark_mode: true,
            theme_palette: default_theme_palette(),
            onboarding_completed: false,
            ui_language: String::new(),
            spoken_languages: Vec::new(),
            separate_voices: true,
            quick_voices: false,
            voice_memory: false,
            speech_on_gpu: false,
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
            ProviderKind::LocalWhisper => String::new(),
            ProviderKind::CustomOpenAI => self.custom_api_key.trim().to_string(),
            ProviderKind::DemoLocal => String::new(),
        }
    }

    pub fn active_ai_api_key(&self) -> String {
        match self.ai_provider {
            AiProviderKind::OpenRouterApi => {
                if !self.openrouter_api_key.trim().is_empty() {
                    self.openrouter_api_key.trim().to_string()
                } else {
                    std::env::var("OPENROUTER_API_KEY").unwrap_or_default()
                }
            }
            AiProviderKind::OpenAiApi => {
                if !self.openai_api_key.trim().is_empty() {
                    self.openai_api_key.trim().to_string()
                } else {
                    std::env::var("OPENAI_API_KEY").unwrap_or_default()
                }
            }
            AiProviderKind::AnthropicApi => {
                if !self.anthropic_api_key.trim().is_empty() {
                    self.anthropic_api_key.trim().to_string()
                } else {
                    std::env::var("ANTHROPIC_API_KEY").unwrap_or_default()
                }
            }
            AiProviderKind::GroqLlmApi => {
                if !self.groq_api_key.trim().is_empty() {
                    self.groq_api_key.trim().to_string()
                } else {
                    std::env::var("GROQ_API_KEY").unwrap_or_default()
                }
            }
            AiProviderKind::GeminiApi => {
                if !self.gemini_api_key.trim().is_empty() {
                    self.gemini_api_key.trim().to_string()
                } else {
                    std::env::var("GEMINI_API_KEY").unwrap_or_default()
                }
            }
            AiProviderKind::CustomOpenAiLlm => self.custom_llm_api_key.trim().to_string(),
            _ => String::new(),
        }
    }

    pub fn active_ai_model(&self) -> String {
        if !self.ai_model.trim().is_empty() {
            self.ai_model.trim().to_string()
        } else {
            self.ai_provider.default_model().to_string()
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

    #[allow(dead_code)]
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
    /// When recording started (for a blank note: when it was created).
    pub created_at: DateTime<Local>,
    /// When recording stopped. `None` while recording, and in files saved by older versions.
    #[serde(default)]
    pub ended_at: Option<DateTime<Local>>,
    pub duration_ms: u64,
    pub provider_used: String,
    pub model_used: String,
    pub notes_markdown: String,
    #[serde(default)]
    pub ai_summary: String,
    #[serde(default)]
    pub ai_summary_provider: String,
    pub speakers: BTreeMap<String, String>, // speaker_id -> display name
    /// Who a speaker sounds like, by speaker id: a voiceprint::Person id, until the user answers.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub voice_guesses: BTreeMap<String, String>,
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
            ended_at: None,
            duration_ms: 0,
            provider_used: provider.to_string(),
            model_used: model.to_string(),
            notes_markdown: String::new(),
            ai_summary: String::new(),
            ai_summary_provider: String::new(),
            speakers,
            voice_guesses: BTreeMap::new(),
            segments: Vec::new(),
            stats: EfficiencyStats::default(),
            folder_name,
            audio_file: None,
        }
    }

    pub fn default_title(at: DateTime<Local>) -> String {
        format!("Meeting {}", at.format("%b %d, %H:%M"))
    }

    /// True while the title is still one Waffle made up, i.e. not typed by the user or taken from
    /// their calendar.
    pub fn has_placeholder_title(&self) -> bool {
        self.title.trim().is_empty()
            || self.title == "Untitled Meeting"
            || self.title == Self::default_title(self.created_at)
            || self.title.ends_with(&self.created_at.format(" — %H:%M").to_string())
    }

    /// Recording starts at `at`. A blank note may have been created long before, so its creation
    /// time (and the default title derived from it) must not be kept as the start time.
    pub fn mark_started(&mut self, at: DateTime<Local>) {
        if self.title == Self::default_title(self.created_at) {
            self.title = Self::default_title(at);
        }
        self.created_at = at;
        self.ended_at = None;
    }

    pub fn end_time(&self) -> DateTime<Local> {
        self.ended_at
            .unwrap_or_else(|| self.created_at + chrono::Duration::milliseconds(self.duration_ms as i64))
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
    /// Who spoke when on one channel, as far as is known.
    Speakers(AudioChannel, crate::speakers::Voices),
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
    ImportProgress {
        progress_pct: f32,
        processed_ms: u64,
        total_ms: u64,
    },
    ImportFinished {
        segments_added: usize,
    },
    Error(String),
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceList {
    pub input_devices: Vec<String>,
    pub output_loopback_devices: Vec<String>,
    pub default_input: Option<String>,
    pub default_output: Option<String>,
}
