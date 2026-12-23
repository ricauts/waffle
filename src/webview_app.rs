//! Pure-Rust Native Windows Desktop Host (`tao` + `wry` WebView2 + Windows 11 Acrylic/Mica).
//!
//! Zero Electron, zero Node.js — embeds the modern minimalist Glass UI right inside `waffle.exe`
//! using Windows' built-in Edge WebView2 for razor-sharp DirectWrite typography & real frosted glass.

use crate::ai::apps::{find_apps, set_connected, FoundApp};
use crate::ai::connect::{connect, explain, plan, PlanState, Stage};
use crate::ai::catalog::{list_models, model_name, presets, ModelOption};
use crate::ai::{
    build_summary_prompt, build_title_prompt,
    clean_title, is_ai_configured, probe_connected_providers, run_ai_completion, strip_memory_tags_for_display,
    ConnectedProviderStatus,
};
use crate::ask::Exchange;
use crate::audio::{list_audio_devices, AudioPipelineMessage, CaptureSession};
use crate::autodetect::{detect_active_meeting, set_keep_awake, DetectedMeeting};
use crate::benchmark::{current_process_rss_mb, run_pipeline_benchmark, BenchmarkReport};
use crate::brand::{build_tao_window_icon, APP_NAME, APP_TAGLINE};
use crate::call_names::{CallNameWatcher, SpeakerNameTimeline};
use crate::config::{load_config, save_config};
use crate::echo_dedup::insert_with_echo_dedup;
use crate::glass::{apply_window_glass, brightness_behind, refit_bar, set_window_rect_win32, GlassStyle};
use crate::ics::{fetch_ics_url, find_current_scheduled_event, load_ics_file, ScheduledEvent};
use crate::language::MeetingLanguage;
use crate::memory::{MemoryKind, MemoryVault};
use crate::models::{
    AiProviderKind, AppConfig, AudioChannel, AudioDeviceList, CaptureMode, Meeting, PipelineEvent,
    ProviderKind, SummaryTemplate, TranscriptSegment,
};
use crate::paths::{app_data_dir, install_dir};
use crate::plugins::{
    delete_plugin, is_plugin_installed, plugin_catalog, spawn_plugin_download, DownloadUpdate,
    PluginSpec,
};
use crate::speakers::{assign, carry_names, Voices, PENDING};
use crate::speech_models::{HubFile, HubModel, SpeechInfo, SpeechTest};
use crate::startup::{install_windows_app, is_run_at_startup, set_run_at_startup};
use crate::storage::{
    delete_meeting, load_all_meetings, meeting_dir, open_in_explorer, render_meeting_markdown,
    save_meeting,
};
use crate::transcribe::{spawn_live_transcriber, spawn_wav_file_import};
use crate::tray::{TrayCommand, WaffleTray};
use crate::voiceprint::{length_ms, prints, stretches, People, Print, Stretch, MIN_SPEECH_MS};
use crate::updater::{
    check_for_updates, download_and_install_update, UpdateInfo, CURRENT_VERSION,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Window, WindowBuilder};
use tokio::sync::mpsc;
use wry::{MemoryUsageLevel, WebViewBuilder, WebViewExtWindows};

const INDEX_HTML: &str = include_str!("../ui/index.html");
const STYLES_CSS: &str = include_str!("../ui/styles.css");
const I18N_JS: &str = include_str!("../ui/i18n.js");
const APP_JS: &str = include_str!("../ui/app.js");

const UPDATE_CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(6 * 60 * 60);

/// Recorder bar size in logical pixels.
const PILL_SIZE: LogicalSize<f64> = LogicalSize::new(196.0, 34.0);

fn build_embedded_html() -> String {
    INDEX_HTML
        .replace("/*__WAFFLE_TOKENS__*/", &crate::ui_kit::render_theme_tokens_css())
        .replace(
            "/*__WAFFLE_CSS__*/",
            &format!("{}\n{}", crate::ui_kit::render_components_css(), STYLES_CSS),
        )
        .replace("/*__WAFFLE_JS__*/", &format!("{}\n{}", I18N_JS, APP_JS))
}

#[allow(dead_code)]
#[derive(Debug)]
enum UserEvent {
    IpcMessage(String),
    Tray(TrayCommand),
    EvalJs(String),
    PushFullState,
    CallDetected(DetectedMeeting),
    CallEnded,
    PipelineEv(PipelineEvent),
    /// Event from a background import/re-transcription, tagged with the job's cancel flag (its identity).
    JobEv(Arc<AtomicBool>, PipelineEvent),
    PluginDl(DownloadUpdate),
    /// Audio devices and AI plans found on this computer, and whether the plans were asked who is signed in.
    Probed(AudioDeviceList, Vec<ConnectedProviderStatus>, bool),
    /// A plan being connected got to another stage, and how it ended. Tagged with its cancel flag.
    ConnectStage(Arc<AtomicBool>, Stage),
    /// The AI apps on this computer that can read the meetings.
    AppsFound(Vec<FoundApp>),
    /// Id of an AI app that was connected or disconnected, whether that worked, and how all of them are now.
    AppChanged(String, bool, Vec<FoundApp>),
    Connected(Arc<AtomicBool>, Result<(), String>),
    /// Setup check that finished: which one, its sequence number, and the error if it failed.
    Checked(&'static str, u64, Result<Option<String>, String>),
    IcsResult(Result<Vec<ScheduledEvent>, String>),
    /// The models an AI provider offers.
    AiModels(AiProviderKind, Result<Vec<ModelOption>, String>),
    HubModels(Result<Vec<HubModel>, String>),
    HubFiles(String, Result<Vec<HubFile>, String>),
    /// Plugin id of a speech model that was timed on this computer, and how it did.
    SpeechTested(String, Result<SpeechTest, String>),
    AiFinished(Result<AiDone, String>),
    /// The AI's reply to a request to change the memory.
    MemoryAnswered(Result<String, String>),
    /// A recording was stopped and its last words have been transcribed.
    LiveFinished(String),
    /// Who spoke when in a meeting being recorded.
    LiveSpeakers(String, AudioChannel, Voices),
    /// Meeting id, whether the user asked for the name (then any title may be replaced), and the reply.
    MeetingNamed(String, bool, Result<String, String>),
    /// Prints of the unnamed speakers of a meeting, to compare with the voices Waffle remembers.
    VoicesHeard(String, Result<BTreeMap<String, Print>, String>),
    /// Name and print of a voice to remember.
    VoiceLearned(String, Result<Print, String>),
    UpdateChecked(Result<UpdateInfo, String>, bool),
    UpdateInstallDone(Result<(), String>),
}

/// What the chosen AI provider answered when asked for its models.
#[derive(Default, Serialize)]
struct AiModels {
    provider: Option<AiProviderKind>,
    loading: bool,
    models: Vec<ModelOption>,
    error: String,
}

#[derive(Debug)]
struct AiDone {
    output_markdown: String,
    extracted_raw: String,
    /// Name and version of the model that wrote it.
    model: String,
    latency_ms: u64,
    meeting_id: Option<String>,
    meeting_title: Option<String>,
    is_summary: bool,
}

/// Whether a transcription key or AI plan really works, tried with a real request.
#[derive(Serialize)]
struct SetupCheck {
    #[serde(skip)]
    seq: u64,
    provider: Value,
    state: &'static str, // checking | ok | failed
    message: String,
}

#[derive(Serialize)]
struct PluginView {
    id: String,
    name: String,
    category: String,
    size_label: String,
    description: String,
    install_rel_path: String,
    /// What is known about a speech model from Waffle's own list.
    speech: Option<&'static SpeechInfo>,
    installed: bool,
    progress_bytes: Option<u64>,
    progress_total: Option<u64>,
    progress_stage: Option<String>,
}

#[derive(Serialize)]
struct ConnectedProviderView {
    kind: AiProviderKind,
    label: String,
    detected: bool,
    state: PlanState,
    /// The app Waffle installs for a plan.
    app: &'static str,
}

/// A plan being connected.
struct Connecting {
    kind: AiProviderKind,
    stage: Stage,
    /// Stops it, and tells its events from those of an earlier attempt.
    cancel: Arc<AtomicBool>,
}

/// A background import / re-transcription. New segments are buffered here so the meeting's existing
/// transcript stays intact (in memory and on disk) until the job succeeds.
struct RetranscribeJob {
    meeting_id: String,
    cancel: Arc<AtomicBool>,
    provider: String,
    model: String,
    progress_pct: f32,
    processed_ms: u64,
    total_ms: u64,
    segments: Vec<TranscriptSegment>,
}

struct CoreState {
    rt: tokio::runtime::Runtime,
    config: AppConfig,
    devices: AudioDeviceList,
    window_mode: String, // "mini" | "dashboard"
    allow_exit: bool,

    meetings: Vec<Meeting>,
    selected_meeting_id: Option<String>,
    recording_meeting_id: Option<String>,
    recording_started_for_call: bool,
    /// Language of the meeting being recorded: what was chosen, and what the transcriber follows.
    recording_language: String,
    live_language: Arc<Mutex<MeetingLanguage>>,
    /// Channels of that meeting where several people have been heard.
    shared_channels: Vec<AudioChannel>,
    retranscribe: Option<RetranscribeJob>,

    scheduled_events: Vec<ScheduledEvent>,
    ics_syncing: bool,

    memory_vault: MemoryVault,
    /// Goes up with every change, so the Memory page knows when to ask for it again.
    memory_version: u64,
    /// The memory before the person last changed it.
    memory_before: Option<MemoryVault>,
    people: People,
    /// How much speech each speaker had when last compared with the voices Waffle remembers, by
    /// meeting and speaker id.
    voices_checked: BTreeMap<(String, String), u64>,
    voices_busy: bool,
    connected_providers: Vec<ConnectedProviderStatus>,
    connecting: Option<Connecting>,
    /// Why the last attempt to connect a plan failed.
    connect_error: Option<(AiProviderKind, String)>,
    ai_apps: Vec<FoundApp>,
    /// Ids of the AI app being connected or disconnected, and of the last one where that failed.
    ai_app_busy: Option<String>,
    ai_app_failed: Option<String>,
    /// The plan whose last answer was that it needs a new sign-in. Its app may still say it has one.
    signed_out: Option<AiProviderKind>,
    ai_models: AiModels,

    hub_models: Vec<HubModel>,
    hub_loading: bool,
    /// Versions of a Hugging Face model, by repository.
    hub_files: BTreeMap<String, Vec<HubFile>>,
    /// Results of timing speech models on this computer, by plugin id.
    speech_tests: BTreeMap<String, SpeechTest>,
    speech_testing: Option<String>,

    ai_busy: bool,
    /// The conversation on the Ask page.
    chat: Vec<Exchange>,

    plugin_specs: Vec<PluginSpec>,
    plugin_progress: BTreeMap<String, (u64, Option<u64>, String)>,

    capture_session: Option<CaptureSession>,
    speaker_timeline: Arc<SpeakerNameTimeline>,
    call_name_watcher: Option<CallNameWatcher>,
    interim_by_channel: BTreeMap<String, (String, String)>,

    auto_detect_enabled: Arc<AtomicBool>,
    detected_banner: Option<DetectedMeeting>,
    last_dismissed_window: Option<String>,

    status_line: String,
    last_error: Option<String>,
    /// Results of the setup checks, by "stt" / "ai". Only the newest request of each may answer.
    checks: BTreeMap<&'static str, SetupCheck>,
    check_seq: u64,
    benchmark_report: Option<BenchmarkReport>,

    run_at_startup: bool,
    is_installed_app: bool,
    data_dir: String,
    install_exe_path: String,
    update_info: Option<UpdateInfo>,
    update_checking: bool,
    update_installing: bool,
}

impl CoreState {
    fn new(start_mini: bool) -> Self {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(4)
            .build()
            .expect("failed to create tokio runtime");

        let config = load_config();
        let mut meetings = load_all_meetings();
        let _ = crate::storage::prune_expired_audio(&mut meetings, config.wav_retention_days);
        if meetings.is_empty() {
            meetings.push(Meeting::new(
                "Untitled Meeting".to_string(),
                config.provider.short_label(),
                config.active_model(),
                &config.local_user_name,
            ));
        }
        let selected_meeting_id = meetings.first().map(|m| m.id.clone());
        let mut plugin_specs = plugin_catalog();
        plugin_specs.extend(crate::speech_models::installed_custom_specs(&plugin_specs));
        let auto_detect_enabled = Arc::new(AtomicBool::new(config.auto_detect_meetings));
        let run_at_startup = is_run_at_startup();
        let installed_target = install_dir().join("waffle.exe");
        let is_installed_app = installed_target.exists();
        let data_dir = app_data_dir().display().to_string();
        let install_exe_path = installed_target.display().to_string();

        Self {
            rt,
            config,
            devices: AudioDeviceList::default(),
            window_mode: if start_mini { "mini" } else { "dashboard" }.to_string(),
            allow_exit: false,
            meetings,
            selected_meeting_id,
            recording_meeting_id: None,
            recording_started_for_call: false,
            recording_language: "auto".into(),
            live_language: Arc::new(Mutex::new(MeetingLanguage::new("auto", &[]))),
            shared_channels: Vec::new(),
            retranscribe: None,
            scheduled_events: Vec::new(),
            ics_syncing: false,
            memory_vault: MemoryVault::load(),
            memory_version: 1,
            memory_before: None,
            people: People::load(),
            voices_checked: BTreeMap::new(),
            voices_busy: false,
            connected_providers: Vec::new(),
            connecting: None,
            connect_error: None,
            ai_apps: Vec::new(),
            ai_app_busy: None,
            ai_app_failed: None,
            signed_out: None,
            ai_models: AiModels::default(),
            hub_models: Vec::new(),
            hub_loading: false,
            hub_files: BTreeMap::new(),
            speech_tests: crate::speech_models::load_tests(),
            speech_testing: None,
            ai_busy: false,
            chat: Vec::new(),
            plugin_specs,
            plugin_progress: BTreeMap::new(),
            capture_session: None,
            speaker_timeline: SpeakerNameTimeline::new(),
            call_name_watcher: None,
            interim_by_channel: BTreeMap::new(),
            auto_detect_enabled,
            detected_banner: None,
            last_dismissed_window: None,
            status_line: "Ready — click Record anytime.".to_string(),
            last_error: None,
            checks: BTreeMap::new(),
            check_seq: 0,
            benchmark_report: None,
            run_at_startup,
            is_installed_app,
            data_dir,
            install_exe_path,
            update_info: None,
            update_checking: false,
            update_installing: false,
        }
    }

    /// A quick look only finds the apps of the plans, so it keeps what is known about who is signed in.
    fn set_providers(&mut self, mut providers: Vec<ConnectedProviderStatus>, asked_plans: bool) {
        for now in providers.iter_mut().filter(|p| !asked_plans && p.state == PlanState::Ready && plan(p.kind).is_some()) {
            if let Some(before) = self.connected_providers.iter().find(|p| p.kind == now.kind && p.state == PlanState::SignedOut) {
                now.state = before.state;
            }
        }
        self.connected_providers = providers;
    }

    /// Words an error of the AI for the person, and notes when it asks for a new sign-in.
    fn ai_error(&mut self, error: &str) -> String {
        let provider = self.config.ai_provider;
        let (text, sign_in) = explain(provider, error);
        if sign_in {
            self.signed_out = Some(provider);
        }
        text
    }

    fn ai_answered(&mut self) {
        self.signed_out = self.signed_out.filter(|kind| *kind != self.config.ai_provider);
    }

    /// Tries the chosen speech service or AI with a tiny real request.
    fn start_check(&mut self, what: &'static str, proxy: &EventLoopProxy<UserEvent>) {
        self.check_seq += 1;
        let seq = self.check_seq;
        let mut cfg = self.config.clone();
        cfg.share_meetings_dir_with_plan_cli = false;
        let provider = if what == "ai" { json!(cfg.ai_provider) } else { json!(cfg.provider) };
        self.checks.insert(what, SetupCheck { seq, provider, state: "checking", message: String::new() });
        let p = proxy.clone();
        self.rt.spawn(async move {
            let res = if what == "ai" { crate::ai::check_ai(&cfg).await } else { crate::transcribe::check_key(&cfg).await.map(|()| None) };
            let _ = p.send_event(UserEvent::Checked(what, seq, res));
        });
    }

    /// Changes what Waffle remembers at the person's request; it can be undone once.
    fn change_memory<T>(&mut self, change: impl FnOnce(&mut MemoryVault) -> T) -> T {
        self.memory_before = Some(self.memory_vault.clone());
        let result = change(&mut self.memory_vault);
        self.save_memory();
        result
    }

    fn save_memory(&mut self) {
        self.memory_version += 1;
        if let Err(e) = self.memory_vault.save() {
            self.last_error = Some(format!("Memory could not be saved: {e}"));
        }
    }

    /// Download a plugin in the background unless it is installed or already on its way.
    fn start_download(&mut self, id: &str, proxy: &EventLoopProxy<UserEvent>) -> bool {
        let Some(spec) = self.plugin_specs.iter().find(|p| p.id == id).cloned() else {
            return false;
        };
        if is_plugin_installed(&spec) || self.plugin_progress.contains_key(id) {
            return false;
        }
        self.plugin_progress.insert(id.to_string(), (0, None, "Starting download...".into()));
        let (tx, rx) = std::sync::mpsc::channel();
        spawn_plugin_download(&self.rt, spec, tx);
        let proxy = proxy.clone();
        std::thread::spawn(move || {
            while let Ok(update) = rx.recv() {
                let done = matches!(update, DownloadUpdate::Finished { .. } | DownloadUpdate::Failed { .. });
                let _ = proxy.send_event(UserEvent::PluginDl(update));
                if done {
                    break;
                }
            }
        });
        true
    }

    /// Transcribe with this model from now on, downloading it and its engine if needed.
    fn use_speech_model(&mut self, id: &str, proxy: &EventLoopProxy<UserEvent>) {
        let Some(file) = self
            .plugin_specs
            .iter()
            .find(|p| p.id == id && p.category == crate::plugins::PluginCategory::LocalSpeechModel)
            .and_then(|p| p.install_rel_path.rsplit('/').next())
        else {
            return;
        };
        self.config.provider = ProviderKind::LocalWhisper;
        self.config.model = file.to_string();
        self.last_error = None;
        let _ = save_config(&self.config);
        let engine = self.start_download(crate::speech_models::engine_id(file), proxy);
        let model = self.start_download(id, proxy);
        if self.config.separate_voices {
            self.get_voice_model(proxy);
        }
        self.status_line = if engine || model { "Downloading transcription…" } else { "Transcription is ready." }.into();
    }

    /// Download what is needed to tell voices apart.
    fn get_voice_model(&mut self, proxy: &EventLoopProxy<UserEvent>) {
        self.start_download("transcribe-cpp-engine", proxy);
        self.start_download(crate::speakers::MODEL_ID, proxy);
    }

    fn selected_meeting_mut(&mut self) -> Option<&mut Meeting> {
        let id = self.selected_meeting_id.as_deref()?;
        self.meetings.iter_mut().find(|m| m.id == id)
    }

    fn meeting_by_id_mut(&mut self, id: &str) -> Option<&mut Meeting> {
        self.meetings.iter_mut().find(|m| m.id == id)
    }

    /// End the current background job (finished, cancelled or superseded) and stop its worker.
    /// The new transcript replaces the old one only if the job completed; a partial result is kept
    /// only when there was no previous transcript to protect.
    fn end_retranscribe(&mut self, completed: bool) {
        let Some(job) = self.retranscribe.take() else {
            return;
        };
        job.cancel.store(true, Ordering::Relaxed);
        let local_name = self.config.local_user_name.clone();
        if let Some(m) = self.meeting_by_id_mut(&job.meeting_id) {
            if should_commit_transcript(completed, job.segments.len(), m.segments.len()) {
                // The new transcript numbers its voices again, so names follow the voice.
                let is_custom = |id: &str, name: &str| name != pretty_default_speaker(id, &local_name);
                let names = carry_names(&m.segments, &job.segments, &m.speakers, is_custom);
                for seg in job.segments.iter().filter(|s| !s.speaker_id.starts_with("uia_")) {
                    let id = &seg.speaker_id;
                    let name = names.get(id).cloned().unwrap_or_else(|| pretty_default_speaker(id, &local_name));
                    m.speakers.insert(id.clone(), name);
                }
                m.segments = job.segments;
                m.voice_guesses.clear();
                m.provider_used = job.provider;
                m.model_used = job.model;
                let _ = save_meeting(m);
                self.voices_checked.retain(|(meeting, _), _| *meeting != job.meeting_id);
            }
        }
    }

    /// Start transcribing `wav_path` into `meeting_id` in the background, replacing any running job.
    fn start_retranscribe(
        &mut self,
        meeting_id: String,
        total_ms: u64,
        wav_path: std::path::PathBuf,
        language: Option<String>,
        proxy: &EventLoopProxy<UserEvent>,
    ) {
        self.end_retranscribe(false);
        let cancel = Arc::new(AtomicBool::new(false));
        self.retranscribe = Some(RetranscribeJob {
            meeting_id,
            cancel: cancel.clone(),
            provider: self.config.provider.short_label().to_string(),
            model: self.config.active_model().to_string(),
            progress_pct: 1.0,
            processed_ms: 0,
            total_ms,
            segments: Vec::new(),
        });
        let (ui_tx, mut ui_rx) = mpsc::unbounded_channel();
        let mut config = self.config.clone();
        config.language = language.unwrap_or(config.language);
        spawn_wav_file_import(
            &self.rt,
            total_ms,
            wav_path,
            config,
            ui_tx,
            cancel.clone(),
        );
        let p_fwd = proxy.clone();
        self.rt.spawn(async move {
            while let Some(ev) = ui_rx.recv().await {
                let _ = p_fwd.send_event(UserEvent::JobEv(cancel.clone(), ev));
            }
        });
    }

    /// The chosen AI model, as people know it.
    fn ai_model_name(&self) -> String {
        let id = self.config.active_ai_model();
        let listed = self.ai_models.models.iter().filter(|_| self.ai_models.provider == Some(self.config.ai_provider));
        listed.into_iter().find(|m| m.id == id).map_or_else(|| model_name(&id), |m| m.name.clone())
    }

    fn snapshot_json(&self) -> Value {
        let plugins: Vec<PluginView> = self
            .plugin_specs
            .iter()
            .map(|spec| {
                let prog = self.plugin_progress.get(spec.id);
                PluginView {
                    id: spec.id.to_string(),
                    name: spec.name.to_string(),
                    category: spec.category.label().to_string(),
                    size_label: spec.size_label.to_string(),
                    description: spec.description.to_string(),
                    install_rel_path: spec.install_rel_path.to_string(),
                    speech: crate::speech_models::speech_info(spec.id),
                    installed: is_plugin_installed(spec),
                    progress_bytes: prog.map(|p| p.0),
                    progress_total: prog.and_then(|p| p.1),
                    progress_stage: prog.map(|p| p.2.clone()),
                }
            })
            .collect();

        let providers: Vec<ConnectedProviderView> = self
            .connected_providers
            .iter()
            .map(|p| ConnectedProviderView {
                kind: p.kind,
                label: p.kind.label().to_string(),
                detected: p.detected,
                state: if self.signed_out == Some(p.kind) && p.state == PlanState::Ready { PlanState::SignedOut } else { p.state },
                app: plan(p.kind).map_or("", |plan| plan.app),
            })
            .collect();

        let is_recording = self.capture_session.is_some();
        let is_paused = self
            .capture_session
            .as_ref()
            .map(|s| s.is_paused())
            .unwrap_or(false);
        let elapsed_ms = self
            .capture_session
            .as_ref()
            .map(|s| s.elapsed_ms())
            .unwrap_or(0);

        let stt_providers: Vec<Value> = [
            ProviderKind::Groq,
            ProviderKind::Deepgram,
            ProviderKind::OpenAI,
            ProviderKind::LocalWhisper,
            ProviderKind::CustomOpenAI,
            ProviderKind::DemoLocal,
        ]
        .iter()
        .map(|p| {
            json!({
                "id": p,
                "label": p.label(),
                "short": p.short_label(),
                "default_model": p.default_model(),
                "models": p.available_models(),
            })
        })
        .collect();

        let ai_providers: Vec<Value> = AiProviderKind::all()
            .iter()
            .map(|p| {
                json!({
                    "id": p,
                    "label": p.label(),
                    "default_model": p.default_model(),
                    "models": presets(*p),
                })
            })
            .collect();

        let templates: Vec<Value> = SummaryTemplate::all()
            .iter()
            .map(|t| json!({"id": t, "label": t.label()}))
            .collect();

        let active_speaker = if is_recording {
            self.speaker_timeline.latest_speaker()
        } else {
            None
        };

        let active_model_str = self.config.active_model();
        let model_english_only =
            crate::models::is_english_only_stt_model(self.config.provider, &active_model_str);
        let lang_norm = self.config.language.trim().to_ascii_lowercase();
        let language_warning: Option<String> = if model_english_only {
            if lang_norm.is_empty() || lang_norm == "auto" {
                Some(format!(
                    "'{}' only understands English. Switch to a model that knows your languages.",
                    active_model_str
                ))
            } else if !lang_norm.starts_with("en") {
                Some(format!(
                    "'{}' only supports English, so '{}' meetings won't transcribe properly. Switch to a model that knows your languages.",
                    active_model_str, self.config.language
                ))
            } else {
                None
            }
        } else {
            None
        };

        let sel_id = self.selected_meeting_id.as_deref();
        // Memory optimization: send full segments/notes ONLY for the active meeting;
        // non-selected meetings carry lightweight metadata so WebView2's V8 heap stays tiny.
        let slim_meetings: Vec<Value> = self
            .meetings
            .iter()
            .map(|m| {
                if sel_id == Some(m.id.as_str()) {
                    let mut v = serde_json::to_value(m).unwrap_or(Value::Null);
                    if let Some(job) = self.retranscribe.as_ref().filter(|j| j.meeting_id == m.id) {
                        v["segments"] = json!(job.segments);
                    }
                    v
                } else {
                    let preview: String = m
                        .segments
                        .iter()
                        .take(3)
                        .map(|seg| seg.text.as_str())
                        .collect::<Vec<_>>()
                        .join(" ")
                        .chars()
                        .take(180)
                        .collect();
                    json!({
                        "id": m.id,
                        "title": m.title,
                        "created_at": m.created_at,
                        "ended_at": m.ended_at,
                        "duration_ms": m.duration_ms,
                        "provider_used": m.provider_used,
                        "model_used": m.model_used,
                        "audio_file": m.audio_file,
                        "segment_count": m.segments.len(),
                        "preview": preview,
                        "speakers": m.speakers,
                        "segments": [],
                        "stats": m.stats,
                    })
                }
            })
            .collect();

        let retranscribe_progress = self.retranscribe.as_ref().map(|job| {
            json!({
                "meeting_id": job.meeting_id,
                "pct": job.progress_pct.round(),
                "processed_ms": job.processed_ms,
                "total_ms": job.total_ms,
                "segments": job.segments.len(),
            })
        });

        json!({
            "window_mode": self.window_mode,
            "config": self.config,
            "model_english_only": model_english_only,
            "language_warning": language_warning,
            "devices": self.devices,
            "meetings": slim_meetings,
            "selected_meeting_id": self.selected_meeting_id,
            "recording_meeting_id": self.recording_meeting_id,
            "retranscribing_meeting_id": self.retranscribe.as_ref().map(|j| j.meeting_id.as_str()),
            "retranscribe_progress": retranscribe_progress,
            "is_recording": is_recording,
            "is_paused": is_paused,
            "recording_language": self.recording_language,
            "elapsed_ms": elapsed_ms,
            "active_speaker_uia": active_speaker,
            "interim": self.interim_by_channel,
            "detected_banner": self.detected_banner.as_ref().map(|d| json!({
                "app_name": d.app_name,
                "window_title": d.window_title,
                "from_active_mic": d.from_active_mic
            })),
            "scheduled_events": self.scheduled_events,
            "ics_syncing": self.ics_syncing,
            "memory": json!({
                "version": self.memory_version,
                "open_tasks": self.memory_vault.entries.iter()
                    .filter(|e| e.kind == MemoryKind::ActionItem && !e.completed).count(),
                "can_undo": self.memory_before.is_some(),
            }),
            "known_voices": self.people.0.iter().map(|p| json!({
                "id": p.id,
                "name": p.name,
                "learned_at": p.learned_at,
                "speech_ms": p.print.speech_ms,
            })).collect::<Vec<_>>(),
            "plugins": plugins,
            "connected_providers": providers,
            "stt_providers": stt_providers,
            "ai_providers": ai_providers,
            "connecting": self.connecting.as_ref().map(|c| json!({ "kind": c.kind, "stage": c.stage })),
            "connect_error": self.connect_error.as_ref().map(|(kind, message)| json!({ "kind": kind, "message": message })),
            "ai_apps": self.ai_apps,
            "ai_app_busy": self.ai_app_busy,
            "ai_app_failed": self.ai_app_failed,
            "app_exe": std::env::current_exe().unwrap_or_default(),
            "summary_templates": templates,
            "ai_models": self.ai_models,
            "ai_model_name": self.ai_model_name(),
            "hub_models": self.hub_models,
            "hub_loading": self.hub_loading,
            "hub_files": self.hub_files,
            "speech_tests": self.speech_tests,
            "speech_testing": self.speech_testing,
            "recommended_speech": crate::speech_models::recommended(&self.config.spoken_languages).id,
            "accurate_speech": crate::speech_models::recommended_accurate(&self.config.spoken_languages).map(|m| m.id),
            "ai_busy": self.ai_busy,
            "chat": self.chat,
            "ai_summary_html": sel_id
                .and_then(|id| self.meetings.iter().find(|m| m.id == id))
                .map(|m| crate::markdown::to_html(&m.ai_summary)),
            "status_line": self.status_line,
            "last_error": self.last_error,
            "checks": self.checks,
            "rss_mb": current_process_rss_mb(),
            "benchmark_report": self.benchmark_report,
            "app_version": CURRENT_VERSION,
            "run_at_startup": self.run_at_startup,
            "is_installed_app": self.is_installed_app,
            "data_dir": self.data_dir,
            "install_exe_path": self.install_exe_path,
            "update_info": self.update_info,
            "update_checking": self.update_checking,
            "update_installing": self.update_installing,
            "palettes": crate::ui_kit::coolors_palettes(),
        })
    }
}

pub fn run_desktop_app(launch_mini: bool) -> anyhow::Result<()> {
    // Keep WebView2's Chromium footprint whisper-light on Windows (caps V8 heap & disables unused services)
    // --disable-gpu: on HiDPI the GPU process alone holds ~500 MB of surfaces while repainting; software
    // rendering needs ~30 MB and measured no extra CPU while recording.
    if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none() {
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "--disable-extensions --disable-background-networking --disable-component-update --disable-sync --disable-default-apps --js-flags=--max-old-space-size=128 --renderer-process-limit=1 --disable-gpu",
        );
    }

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let state = Arc::new(Mutex::new(CoreState::new(launch_mini)));
    let initial_dark = state.lock().unwrap().config.dark_mode;

    let mut wb = WindowBuilder::new()
        .with_title(format!("{} — {}", APP_NAME, APP_TAGLINE))
        .with_transparent(true)
        .with_decorations(false)
        .with_visible(false) // shown once it has been placed
        .with_resizable(true);

    #[cfg(target_os = "windows")]
    {
        use tao::platform::windows::WindowBuilderExtWindows;
        // Windows backs a newly shown window with an opaque white sheet, which hid the glass.
        wb = wb.with_no_redirection_bitmap(true);
    }

    if let Some(icon) = build_tao_window_icon() {
        wb = wb.with_window_icon(Some(icon));
    }

    if launch_mini {
        wb = wb
            .with_inner_size(PILL_SIZE)
            .with_min_inner_size(PILL_SIZE)
            .with_max_inner_size(PILL_SIZE)
            .with_always_on_top(true);
    } else {
        wb = wb
            .with_min_inner_size(LogicalSize::new(900.0, 600.0));
    }

    let window = wb.build(&event_loop)?;
    // A second launch (Start menu, desktop icon) asks this instance to open its window.
    {
        let show_proxy = proxy.clone();
        crate::startup::on_second_launch(move || {
            let _ = show_proxy.send_event(UserEvent::Tray(TrayCommand::ShowFullDashboard));
        });
    }
    if launch_mini {
        position_nano_pill(&window, true);
    } else {
        center_dashboard(&window, true);
    }
    apply_window_glass(
        &window,
        if launch_mini {
            GlassStyle::FrostedGlass
        } else {
            GlassStyle::DashboardMica
        },
        initial_dark,
    );

    // System tray wired straight into the tao EventLoopProxy (instant wakeup, zero polling!)
    let tray_proxy = proxy.clone();
    let tray = WaffleTray::init(move |cmd| {
        let _ = tray_proxy.send_event(UserEvent::Tray(cmd));
    });
    let mut tray_language = String::new();

    // Background WASAPI mic-session auto-detect & auto-stop thread
    {
        let auto_flag = state.lock().unwrap().auto_detect_enabled.clone();
        let det_proxy = proxy.clone();
        std::thread::spawn(move || {
            let mut active_call_key: Option<String> = None;
            let mut absence_streak: u32 = 0;
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3));
                if !auto_flag.load(Ordering::Relaxed) {
                    continue;
                }
                if let Some(found) = detect_active_meeting() {
                    absence_streak = 0;
                    let key = format!("{}::{}", found.app_name, found.window_title);
                    if active_call_key.as_deref() != Some(key.as_str()) {
                        active_call_key = Some(key);
                        let _ = det_proxy.send_event(UserEvent::CallDetected(found));
                    }
                } else if active_call_key.is_some() {
                    absence_streak += 1;
                    if absence_streak >= 4 {
                        active_call_key = None;
                        absence_streak = 0;
                        let _ = det_proxy.send_event(UserEvent::CallEnded);
                    }
                }
            }
        });
    }

    // Auto-sync `.ics` on startup if configured
    {
        let url = state.lock().unwrap().config.ics_calendar_url.trim().to_string();
        if !url.is_empty() {
            let p = proxy.clone();
            state.lock().unwrap().ics_syncing = true;
            state.lock().unwrap().rt.spawn(async move {
                let res = fetch_ics_url(&url).await.map_err(|e| e.to_string());
                let _ = p.send_event(UserEvent::IcsResult(res));
            });
        }
    }

    // Look for a new version now and then every few hours: Waffle can stay in the tray for days.
    {
        let p = proxy.clone();
        state.lock().unwrap().rt.spawn(async move {
            loop {
                let res = check_for_updates().await.map_err(|e| e.to_string());
                if p.send_event(UserEvent::UpdateChecked(res, false)).is_err() {
                    break;
                }
                tokio::time::sleep(UPDATE_CHECK_EVERY).await;
            }
        });
    }

    spawn_probe(&state, &proxy, false);

    let ipc_proxy = proxy.clone();
    let webview = WebViewBuilder::new()
        .with_transparent(true)
        .with_html(build_embedded_html())
        .with_ipc_handler(move |req| {
            let _ = ipc_proxy.send_event(UserEvent::IpcMessage(req.body().to_string()));
        })
        .build(&window)?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        if let Some(tray) = &tray {
            let language = &state.lock().unwrap().config.ui_language;
            if *language != tray_language {
                tray.set_language(language);
                tray_language.clone_from(language);
            }
        }

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                let minimize_tray = {
                    let s = state.lock().unwrap();
                    s.config.minimize_to_tray_on_close && !s.allow_exit && tray.is_some()
                };
                if minimize_tray {
                    window.set_visible(false);
                    set_webview_idle(&webview, true);
                } else {
                    stop_recording_core(&state);
                    *control_flow = ControlFlow::Exit;
                }
            }
            // Every way back from the tray (tray menu, call popup, second launch) focuses or shows the window.
            Event::WindowEvent {
                event: WindowEvent::Focused(true),
                ..
            } => set_webview_idle(&webview, false),
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } if state.lock().unwrap().window_mode == "mini" => refit_bar(&window),
            Event::UserEvent(user_ev) => match user_ev {
                UserEvent::EvalJs(script) => {
                    let _ = webview.evaluate_script(&script);
                }
                UserEvent::PushFullState => {
                    push_state(&webview, &state);
                }
                UserEvent::Tray(cmd) => {
                    handle_tray_command(cmd, &window, &state, &proxy, control_flow);
                    set_webview_idle(&webview, !window.is_visible());
                    push_state(&webview, &state);
                }
                UserEvent::CallDetected(det) => {
                    let mut should_pop = false;
                    let mut should_auto_start = false;
                    {
                        let mut s = state.lock().unwrap();
                        if s.capture_session.is_none()
                            && s.last_dismissed_window.as_deref()
                                != Some(det.window_title.as_str())
                        {
                            s.status_line = format!("Detected {} call", det.app_name);
                            s.detected_banner = Some(det);
                            should_pop = true;
                            should_auto_start = s.config.auto_start_on_detect;
                        }
                    }
                    if should_pop {
                        switch_window_mode(&window, &state, "mini", false);
                        set_webview_idle(&webview, false);
                        if should_auto_start {
                            start_recording_core(&state, &proxy);
                        }
                        push_state(&webview, &state);
                    }
                }
                UserEvent::CallEnded => {
                    let mut stopped = false;
                    {
                        let mut s = state.lock().unwrap();
                        s.detected_banner = None;
                        if s.capture_session.is_some()
                            && s.recording_started_for_call
                            && s.config.auto_stop_on_call_end
                        {
                            stopped = true;
                        }
                    }
                    if stopped {
                        stop_recording_core(&state);
                        state.lock().unwrap().status_line =
                            "Call ended — auto-stopped & saved!".into();
                    }
                    push_state(&webview, &state);
                }
                UserEvent::PipelineEv(pev) => {
                    match pev {
                        PipelineEvent::AudioLevels {
                            mic_rms,
                            system_rms,
                            mic_speaking,
                            system_speaking,
                            elapsed_ms,
                        } => {
                            {
                                let mut s = state.lock().unwrap();
                                let rec_id = s.recording_meeting_id.clone();
                                if let Some(id) = rec_id {
                                    if let Some(m) = s.meeting_by_id_mut(&id) {
                                        m.duration_ms = m.duration_ms.max(elapsed_ms);
                                    }
                                }
                            }
                            let js = format!(
                                "window.__waffleLevels && window.__waffleLevels({:.5},{:.5},{},{},{});",
                                mic_rms, system_rms, mic_speaking, system_speaking, elapsed_ms
                            );
                            let _ = webview.evaluate_script(&js);
                        }
                        PipelineEvent::StatsDelta { .. } => {
                            // Never trigger full DOM re-render on telemetry deltas (keeps all buttons & inputs 100% responsive while recording!)
                            apply_pipeline_event(&state, pev);
                            let stats_js = {
                                let s = state.lock().unwrap();
                                let tid = s
                                    .recording_meeting_id
                                    .as_deref()
                                    .or(s.selected_meeting_id.as_deref());
                                tid.and_then(|id| s.meetings.iter().find(|m| m.id == id))
                                    .map(|m| {
                                        let pct = if m.stats.raw_capture_bytes > 0 {
                                            (1.0 - m.stats.compressed_upload_bytes as f64
                                                / m.stats.raw_capture_bytes as f64)
                                                * 100.0
                                        } else {
                                            0.0
                                        };
                                        format!(
                                            "window.__waffleStats && window.__waffleStats({:.0},{:.4});",
                                            pct.clamp(0.0, 100.0),
                                            m.stats.estimated_cost_usd
                                        )
                                    })
                            };
                            if let Some(js) = stats_js {
                                let _ = webview.evaluate_script(&js);
                            }
                        }
                        PipelineEvent::StatusMessage(msg) => {
                            {
                                let mut s = state.lock().unwrap();
                                s.status_line = msg.clone();
                            }
                            let js = format!(
                                "window.__waffleStatus && window.__waffleStatus({});",
                                serde_json::to_string(&msg).unwrap_or_default()
                            );
                            let _ = webview.evaluate_script(&js);
                        }
                        PipelineEvent::FinalSegment(seg) => {
                            let is_visible = {
                                let s = state.lock().unwrap();
                                let tid = s.recording_meeting_id.as_deref();
                                tid.is_none() || tid == s.selected_meeting_id.as_deref()
                            };
                            apply_pipeline_event(&state, PipelineEvent::FinalSegment(seg));
                            if is_visible {
                                push_state(&webview, &state);
                            }
                        }
                        other => {
                            apply_pipeline_event(&state, other);
                            push_state(&webview, &state);
                        }
                    }
                }
                UserEvent::JobEv(job, ev) => handle_job_event(&webview, &state, &proxy, &job, ev),
                UserEvent::PluginDl(upd) => {
                    {
                        let mut s = state.lock().unwrap();
                        match upd {
                            DownloadUpdate::Progress {
                                plugin_id,
                                downloaded_bytes,
                                total_bytes,
                                stage,
                            } => {
                                // Only the bar moves: a full render each time would close menus and drop typed text.
                                let js = format!(
                                    "window.__waffleProgress && window.__waffleProgress({});",
                                    json!([plugin_id, downloaded_bytes, total_bytes, stage])
                                );
                                s.plugin_progress
                                    .insert(plugin_id, (downloaded_bytes, total_bytes, stage));
                                let _ = webview.evaluate_script(&js);
                                return;
                            }
                            DownloadUpdate::Finished { plugin_id, message } => {
                                s.plugin_progress.remove(&plugin_id);
                                let providers = probe_connected_providers(&s.config, false);
                                s.set_providers(providers, false);
                                s.status_line = message;
                            }
                            DownloadUpdate::Failed { plugin_id, error } => {
                                s.plugin_progress.remove(&plugin_id);
                                let name = s.plugin_specs.iter().find(|p| p.id == plugin_id).map_or("", |p| p.name);
                                let name = name.split(" (").next().unwrap_or(name);
                                s.last_error = Some(format!(
                                    "{} could not be downloaded. Check your internet connection and try again. ({})",
                                    name, error
                                ));
                            }
                        }
                    }
                    push_state(&webview, &state);
                }
                UserEvent::IcsResult(res) => {
                    {
                        let mut s = state.lock().unwrap();
                        s.ics_syncing = false;
                        match res {
                            Ok(evs) => {
                                let n = evs.len();
                                s.scheduled_events = evs;
                                s.status_line = format!("Synced {} .ics calendar events.", n);
                            }
                            Err(e) => s.last_error = Some(format!("ICS sync error: {}", e)),
                        }
                    }
                    push_state(&webview, &state);
                }
                UserEvent::HubModels(res) => {
                    {
                        let mut s = state.lock().unwrap();
                        s.hub_loading = false;
                        match res {
                            Ok(models) => s.hub_models = models,
                            Err(e) => s.last_error = Some(format!("Hugging Face could not be reached. ({e})")),
                        }
                    }
                    push_state(&webview, &state);
                }
                UserEvent::HubFiles(repo, res) => {
                    {
                        let mut s = state.lock().unwrap();
                        match res {
                            Ok(files) => {
                                s.hub_files.insert(repo, files);
                            }
                            Err(e) => s.last_error = Some(format!("Hugging Face could not be reached. ({e})")),
                        }
                    }
                    push_state(&webview, &state);
                }
                UserEvent::SpeechTested(id, res) => {
                    {
                        let mut s = state.lock().unwrap();
                        s.speech_testing = None;
                        match res {
                            Ok(test) => {
                                s.speech_tests.insert(id, test);
                                crate::speech_models::save_tests(&s.speech_tests);
                            }
                            Err(e) => s.last_error = Some(format!("The model could not be tested: {e}")),
                        }
                    }
                    push_state(&webview, &state);
                }
                UserEvent::AiModels(provider, res) => {
                    {
                        let mut s = state.lock().unwrap();
                        // The person may have changed provider while this one was answering.
                        if s.ai_models.provider != Some(provider) {
                            return;
                        }
                        let (models, error) = match res {
                            Ok(models) => (models, String::new()),
                            Err(e) => (Vec::new(), e),
                        };
                        s.ai_models = AiModels { provider: Some(provider), loading: false, models, error };
                    }
                    push_state(&webview, &state);
                }
                UserEvent::AiFinished(res) => {
                    {
                        let mut s = state.lock().unwrap();
                        s.ai_busy = false;
                        match res {
                            Ok(done) => {
                                s.ai_answered();
                                if done.is_summary {
                                    let added = if s.config.auto_extract_memory_on_summary {
                                        let meeting = done.meeting_id.as_deref().zip(done.meeting_title.as_deref());
                                        let n = meeting.map_or(0, |m| s.memory_vault.apply(&done.extracted_raw, Some(m)));
                                        if n > 0 {
                                            s.memory_before = None; // undoing would lose what was just learned
                                            s.save_memory();
                                        }
                                        n
                                    } else {
                                        0
                                    };
                                    if let Some(mid) = &done.meeting_id {
                                        if let Some(m) = s.meeting_by_id_mut(mid) {
                                            m.ai_summary = done.output_markdown.clone();
                                            m.ai_summary_provider = done.model.clone();
                                            let _ = save_meeting(m);
                                        }
                                    }
                                    s.status_line = format!(
                                        "Summary ready ({:.1}s). Changes in memory: {}",
                                        done.latency_ms as f64 / 1000.0,
                                        added
                                    );
                                } else {
                                    let meta =
                                        format!("{} · {:.1}s", done.model, done.latency_ms as f64 / 1000.0);
                                    s.status_line = meta.clone();
                                    // Gone if the person started a new conversation meanwhile.
                                    if let Some(e) = s.chat.last_mut().filter(|e| e.is_waiting()) {
                                        e.answer_html = crate::markdown::to_html(&done.output_markdown);
                                        e.answer = done.output_markdown;
                                        e.meta = meta;
                                    }
                                }
                            }
                            Err(e) => {
                                let e = s.ai_error(&e);
                                s.status_line = "The AI could not answer.".into();
                                match s.chat.last_mut().filter(|c| c.is_waiting()) {
                                    Some(asked) => asked.error = e,
                                    None => s.last_error = Some(e),
                                }
                            }
                        }
                    }
                    push_state(&webview, &state);
                }
                UserEvent::MemoryAnswered(res) => {
                    let changes = {
                        let mut s = state.lock().unwrap();
                        s.ai_busy = false;
                        match res {
                            Ok(reply) => {
                                let changes = s.change_memory(|memory| memory.apply(&reply, None));
                                s.status_line = if changes > 0 { "Memory updated." } else { "Nothing to change in memory." }.into();
                                Some(changes)
                            }
                            Err(e) => {
                                s.status_line = "The AI could not answer.".into();
                                s.last_error = Some(s.ai_error(&e));
                                None
                            }
                        }
                    };
                    push_state(&webview, &state);
                    if let Some(n) = changes {
                        let _ = webview.evaluate_script(&format!("window.__waffleMemoryChanged({n})"));
                    }
                }
                UserEvent::Probed(devices, providers, asked_plans) => {
                    {
                        let mut s = state.lock().unwrap();
                        s.devices = devices;
                        s.set_providers(providers, asked_plans);
                    }
                    push_state(&webview, &state);
                }
                UserEvent::ConnectStage(attempt, stage) => {
                    if let Some(c) = state.lock().unwrap().connecting.as_mut().filter(|c| Arc::ptr_eq(&c.cancel, &attempt)) {
                        c.stage = stage;
                    }
                    push_state(&webview, &state);
                }
                UserEvent::AppsFound(apps) => {
                    let mut s = state.lock().unwrap();
                    s.ai_apps = apps;
                    s.ai_app_failed = None;
                    drop(s);
                    push_state(&webview, &state);
                }
                UserEvent::AppChanged(id, worked, apps) => {
                    {
                        let mut s = state.lock().unwrap();
                        // Connecting an app is asking for this, so it needs no second switch.
                        if worked && !s.config.share_with_ai_apps && apps.iter().any(|app| app.id == id && app.connected) {
                            s.config.share_with_ai_apps = true;
                            let _ = save_config(&s.config);
                        }
                        s.ai_apps = apps;
                        s.ai_app_busy = None;
                        s.ai_app_failed = (!worked).then_some(id);
                    }
                    push_state(&webview, &state);
                }
                UserEvent::Connected(attempt, res) => {
                    {
                        let mut s = state.lock().unwrap();
                        let Some(done) = s.connecting.take_if(|c| Arc::ptr_eq(&c.cancel, &attempt)) else {
                            return;
                        };
                        match res {
                            Ok(()) => {
                                s.signed_out = None;
                                s.last_error = None;
                                if let Some(p) = s.connected_providers.iter_mut().find(|p| p.kind == done.kind) {
                                    p.state = PlanState::Ready;
                                }
                                if s.config.ai_provider != done.kind {
                                    s.config.ai_provider = done.kind;
                                    s.config.ai_model = done.kind.default_model().into();
                                }
                                // During setup, choosing an AI is what turns automatic names on.
                                s.config.auto_name_meetings |= !s.config.onboarding_completed;
                                let _ = save_config(&s.config);
                                s.start_check("ai", &proxy);
                            }
                            Err(e) => s.connect_error = Some((done.kind, e)),
                        }
                    }
                    spawn_probe(&state, &proxy, true);
                    push_state(&webview, &state);
                }
                UserEvent::Checked(what, seq, res) => {
                    {
                        let mut s = state.lock().unwrap();
                        if s.checks.get(what).is_none_or(|c| c.seq != seq) {
                            return;
                        }
                        let res = if what == "ai" { res.map_err(|e| s.ai_error(&e)) } else { res };
                        if what == "ai" && res.is_ok() {
                            s.ai_answered();
                        }
                        if let Ok(Some(model)) = &res {
                            s.config.ai_model = model.clone();
                            let _ = save_config(&s.config);
                        }
                        let Some(check) = s.checks.get_mut(what) else {
                            return;
                        };
                        match res {
                            Ok(_) => check.state = "ok",
                            Err(e) => {
                                check.state = "failed";
                                check.message = e;
                            }
                        }
                    }
                    push_state(&webview, &state);
                }
                UserEvent::LiveSpeakers(id, channel, voices) => {
                    apply_live_speakers(&state, &id, channel, &voices);
                    recognise_voices(&state, &proxy, &id);
                    push_state(&webview, &state);
                }
                UserEvent::LiveFinished(id) => {
                    settle_speakers(&state, &id);
                    recognise_voices(&state, &proxy, &id);
                    name_meeting(&state, &proxy, &id, false);
                }
                UserEvent::VoicesHeard(id, res) => {
                    suggest_names(&state, &id, res);
                    recognise_voices(&state, &proxy, &id); // someone may have spoken more meanwhile
                    push_state(&webview, &state);
                }
                UserEvent::VoiceLearned(name, res) => {
                    {
                        let mut s = state.lock().unwrap();
                        match res.and_then(|print| s.people.learn(&name, print).map_err(|e| e.to_string())) {
                            Ok(()) => s.status_line = format!("Waffle will recognise {name}."),
                            Err(e) => s.last_error = Some(e),
                        }
                    }
                    push_state(&webview, &state);
                }
                UserEvent::MeetingNamed(id, by_user, res) => {
                    {
                        let mut s = state.lock().unwrap();
                        match res {
                            Ok(title) => {
                                // The user may have typed a title while the model was thinking.
                                if let Some(m) = s
                                    .meeting_by_id_mut(&id)
                                    .filter(|m| by_user || m.has_placeholder_title())
                                {
                                    m.title = title;
                                    let _ = save_meeting(m);
                                    s.status_line = "Meeting named from its transcript.".into();
                                }
                            }
                            Err(e) if by_user => s.last_error = Some(s.ai_error(&e)),
                            Err(e) => s.status_line = s.ai_error(&e),
                        }
                    }
                    push_state(&webview, &state);
                }
                UserEvent::UpdateChecked(res, manual) => {
                    {
                        let mut s = state.lock().unwrap();
                        s.update_checking = false;
                        match res {
                            Ok(info) => {
                                let already_shown = s
                                    .update_info
                                    .as_ref()
                                    .is_some_and(|u| u.latest_version == info.latest_version);
                                if info.update_available && (manual || !already_shown) {
                                    s.status_line = format!("Update available: Waffle v{}", info.latest_version);
                                } else if manual {
                                    s.status_line = format!("You're up to date (Waffle v{}).", CURRENT_VERSION);
                                }
                                s.update_info = Some(info);
                            }
                            Err(e) => {
                                if manual {
                                    s.last_error = Some(format!("Update check failed: {}", e));
                                }
                            }
                        }
                    }
                    push_state(&webview, &state);
                }
                UserEvent::UpdateInstallDone(res) => {
                    match res {
                        Ok(()) => {
                            stop_recording_core(&state);
                            state.lock().unwrap().allow_exit = true;
                            *control_flow = ControlFlow::Exit;
                            return;
                        }
                        Err(e) => {
                            let mut s = state.lock().unwrap();
                            s.update_installing = false;
                            s.last_error = Some(format!("Auto-update failed: {}", e));
                        }
                    }
                    push_state(&webview, &state);
                }
                UserEvent::IpcMessage(raw) => {
                    handle_ipc(&raw, &window, &webview, &state, &proxy, control_flow);
                }
            },
            _ => {}
        }
    });
}

/// Let WebView2 swap out and drop caches while the window is hidden in the tray.
fn set_webview_idle(webview: &wry::WebView, idle: bool) {
    let _ = webview.set_memory_usage_level(if idle {
        MemoryUsageLevel::Low
    } else {
        MemoryUsageLevel::Normal
    });
}

/// Look for audio devices and AI plans. Takes about a second, so it must not hold up the window.
/// `ask_plans` also finds out whether the plans are signed in.
fn spawn_probe(state: &Arc<Mutex<CoreState>>, proxy: &EventLoopProxy<UserEvent>, ask_plans: bool) {
    let config = state.lock().unwrap().config.clone();
    let proxy = proxy.clone();
    std::thread::spawn(move || {
        let _ = proxy.send_event(UserEvent::AppsFound(find_apps()));
        let found = UserEvent::Probed(list_audio_devices(), probe_connected_providers(&config, ask_plans), ask_plans);
        let _ = proxy.send_event(found);
    });
}

fn copy_and_report(window: &Window, webview: &wry::WebView, text: &str) {
    #[cfg(target_os = "windows")]
    let owner = tao::platform::windows::WindowExtWindows::hwnd(window);
    #[cfg(not(target_os = "windows"))]
    let owner = 0;
    let message = match crate::clipboard::copy_text(owner, text) {
        Ok(()) => "Copied".to_string(),
        Err(e) => format!("Could not copy: {e}"),
    };
    let _ = webview.evaluate_script(&format!("window.__waffleToast && window.__waffleToast({});", json!(message)));
}

fn push_state(webview: &wry::WebView, state: &Arc<Mutex<CoreState>>) {
    let payload = {
        let s = state.lock().unwrap();
        serde_json::to_string(&s.snapshot_json()).unwrap_or_else(|_| "{}".to_string())
    };
    let script = format!("window.__waffleState && window.__waffleState({});", payload);
    let _ = webview.evaluate_script(&script);
}

fn position_nano_pill(window: &Window, steal_focus: bool) {
    let scale = window.scale_factor();
    let phys_w = (PILL_SIZE.width * scale).round() as i32;
    let phys_h = (PILL_SIZE.height * scale).round() as i32;
    let (x, y) = if let Some(mon) = window.current_monitor().or_else(|| window.primary_monitor()) {
        let sz = mon.size();
        let pos = mon.position();
        // Float cleanly at top-center (Dynamic Island style), draggable anywhere
        let cx = pos.x + ((sz.width as i32 - phys_w) / 2).max(16);
        let cy = pos.y + (16.0 * scale).round() as i32;
        (cx, cy)
    } else {
        (420, 20)
    };
    set_window_rect_win32(window, x, y, phys_w, phys_h, true, steal_focus);
}

/// Show the main window centred on its monitor, shrunk to fit small screens.
fn center_dashboard(window: &Window, steal_focus: bool) {
    let scale = window.scale_factor();
    let px = |logical: f64| (logical * scale).round() as i32;
    let (mut w, mut h) = (px(1240.0), px(800.0));
    let (mut x, mut y) = (px(40.0), px(40.0));
    if let Some(mon) = window.current_monitor().or_else(|| window.primary_monitor()) {
        let taskbar = px(48.0);
        let (mw, mh) = (mon.size().width as i32, mon.size().height as i32 - taskbar);
        w = w.min(mw - px(32.0));
        h = h.min(mh - px(32.0));
        x = mon.position().x + (mw - w) / 2;
        y = mon.position().y + (mh - h) / 2;
    }
    set_window_rect_win32(window, x, y, w, h, false, steal_focus);
}

fn switch_window_mode(
    window: &Window,
    state: &Arc<Mutex<CoreState>>,
    mode: &str,
    steal_focus: bool,
) {
    let (dark, already) = {
        let mut s = state.lock().unwrap();
        let already = s.window_mode == mode;
        s.window_mode = mode.to_string();
        (s.config.dark_mode, already)
    };

    window.set_visible(true);
    window.set_minimized(false);

    // Already in this size: bring it back where the user left it.
    if already {
        if steal_focus {
            window.set_focus();
        }
        return;
    }

    if mode == "mini" {
        window.set_maximized(false);
        window.set_always_on_top(true);
        window.set_min_inner_size(Some(PILL_SIZE));
        window.set_max_inner_size(Some(PILL_SIZE));
        window.set_inner_size(PILL_SIZE);
        position_nano_pill(window, steal_focus);
        apply_window_glass(window, GlassStyle::FrostedGlass, dark);
    } else {
        window.set_always_on_top(false);
        window.set_max_inner_size::<LogicalSize<f64>>(None);
        window.set_min_inner_size(Some(LogicalSize::new(900.0, 600.0)));
        center_dashboard(window, steal_focus);
        apply_window_glass(window, GlassStyle::DashboardMica, dark);
    }

    if steal_focus {
        window.set_focus();
    }
}

fn handle_tray_command(
    cmd: TrayCommand,
    window: &Window,
    state: &Arc<Mutex<CoreState>>,
    proxy: &EventLoopProxy<UserEvent>,
    control_flow: &mut ControlFlow,
) {
    match cmd {
        TrayCommand::Show => {
            let mode = state.lock().unwrap().window_mode.clone();
            switch_window_mode(window, state, &mode, true)
        }
        TrayCommand::ShowMiniPopup => switch_window_mode(window, state, "mini", true),
        TrayCommand::ShowFullDashboard => switch_window_mode(window, state, "dashboard", true),
        TrayCommand::ToggleRecording => {
            let is_rec = state.lock().unwrap().capture_session.is_some();
            if is_rec {
                stop_recording_core(state);
            } else {
                switch_window_mode(window, state, "mini", true);
                start_recording_core(state, proxy);
            }
        }
        TrayCommand::HideToTray => window.set_visible(false),
        TrayCommand::Quit => {
            stop_recording_core(state);
            state.lock().unwrap().allow_exit = true;
            *control_flow = ControlFlow::Exit;
        }
    }
}

/// Ask the configured AI model for a title. Unless the user asked, only placeholder titles are replaced.
fn name_meeting(state: &Arc<Mutex<CoreState>>, proxy: &EventLoopProxy<UserEvent>, id: &str, by_user: bool) {
    let mut s = state.lock().unwrap();
    if !by_user && !s.config.auto_name_meetings {
        return;
    }
    let language = s.config.ai_language.clone();
    let Some((sys, usr)) = s
        .meeting_by_id_mut(id)
        .filter(|m| by_user || m.has_placeholder_title())
        .and_then(|m| build_title_prompt(m, &language))
    else {
        if by_user {
            s.last_error = Some("There isn't enough speech in this meeting to name it.".into());
        }
        return;
    };
    let mut cfg = s.config.clone();
    cfg.share_meetings_dir_with_plan_cli = false; // a title needs only this transcript
    if by_user {
        s.status_line = "Naming the meeting…".into();
    }
    let (p, id) = (proxy.clone(), id.to_string());
    s.rt.spawn(async move {
        if !by_user && !is_ai_configured(&cfg) {
            return;
        }
        let res = match run_ai_completion(&cfg, &sys, &usr).await {
            Ok(done) => clean_title(&done.text).ok_or_else(|| "empty reply".to_string()),
            Err(e) => Err(e.to_string()),
        };
        let _ = p.send_event(UserEvent::MeetingNamed(id, by_user, res));
    });
}

fn start_recording_core(state: &Arc<Mutex<CoreState>>, proxy: &EventLoopProxy<UserEvent>) {
    let mut s = state.lock().unwrap();
    if s.capture_session.is_some() {
        return;
    }

    // Local models handle one phrase at a time, so a long background job would stall live text.
    if s.config.provider == ProviderKind::LocalWhisper {
        s.end_retranscribe(false);
    }

    let active_ics = find_current_scheduled_event(&s.scheduled_events).cloned();
    let started_for_call = s.detected_banner.is_some();
    let now = chrono::Local::now();

    let needs_new = s
        .selected_meeting_id
        .as_deref()
        .and_then(|id| s.meetings.iter().find(|m| m.id == id))
        // Only reuse a blank meeting: recording into one with audio would overwrite its WAV.
        .map(|m| !m.segments.is_empty() || m.duration_ms > 0 || m.audio_file.is_some())
        .unwrap_or(true);

    if needs_new {
        let title = if let Some(ev) = &active_ics {
            ev.title.clone()
        } else if let Some(d) = &s.detected_banner {
            format!("{} — {}", d.app_name, now.format("%H:%M"))
        } else {
            Meeting::default_title(now)
        };
        let m = Meeting::new(
            title,
            s.config.provider.short_label(),
            s.config.active_model(),
            &s.config.local_user_name,
        );
        let new_id = m.id.clone();
        s.meetings.insert(0, m);
        s.selected_meeting_id = Some(new_id);
    }

    let target_id = s.selected_meeting_id.clone().unwrap();
    let wav_path = if s.config.save_local_audio {
        s.meetings
            .iter()
            .find(|m| m.id == target_id)
            .map(|m| meeting_dir(m).join("audio").join("mixed.wav"))
    } else {
        None
    };

    let provider_lbl = s.config.provider.short_label().to_string();
    let active_model = s.config.active_model().to_string();
    let local_name = s.config.local_user_name.clone();
    if let Some(m) = s.meeting_by_id_mut(&target_id) {
        m.mark_started(now);
        m.provider_used = provider_lbl;
        m.model_used = active_model;
        m.speakers.entry("you".into()).or_insert(local_name);
        if let Some(ev) = &active_ics {
            if m.title == "Untitled Meeting" {
                m.title = ev.title.clone();
            }
            if !ev.attendees.is_empty() && m.notes_markdown.trim().is_empty() {
                m.notes_markdown = format!("Attendees: {}\n\n", ev.attendees.join(", "));
            }
        }
        if wav_path.is_some() {
            m.audio_file = Some("audio/mixed.wav".into());
        }
        let _ = save_meeting(m);
    }
    s.meetings.sort_by(|a, b| b.created_at.cmp(&a.created_at));

    s.recording_meeting_id = Some(target_id.clone());
    s.recording_started_for_call = started_for_call;
    s.detected_banner = None;
    s.last_error = None;
    s.interim_by_channel.clear();
    s.shared_channels.clear();
    s.recording_language = s.config.language.clone();
    s.live_language = Arc::new(Mutex::new(MeetingLanguage::new(&s.config.language, &s.config.spoken_languages)));

    let (audio_tx, audio_rx) = mpsc::unbounded_channel::<AudioPipelineMessage>();
    let (ui_tx, mut ui_rx) = mpsc::unbounded_channel::<PipelineEvent>();

    match CaptureSession::start(&s.config, audio_tx, ui_tx.clone(), wav_path) {
        Ok(session) => {
            set_keep_awake(true);
            s.speaker_timeline = SpeakerNameTimeline::new();
            if s.config.read_speaker_names_uia {
                s.call_name_watcher = Some(CallNameWatcher::start(
                    std::time::Instant::now(),
                    s.config.local_user_name.clone(),
                    s.speaker_timeline.clone(),
                ));
            }
            spawn_live_transcriber(&s.rt, s.config.clone(), s.live_language.clone(), audio_rx, ui_tx);
            let p_fwd = proxy.clone();
            s.rt.spawn(async move {
                while let Some(ev) = ui_rx.recv().await {
                    let _ = p_fwd.send_event(match ev {
                        PipelineEvent::Speakers(channel, voices) => {
                            UserEvent::LiveSpeakers(target_id.clone(), channel, voices)
                        }
                        ev => UserEvent::PipelineEv(ev),
                    });
                }
                let _ = p_fwd.send_event(UserEvent::LiveFinished(target_id));
            });
            s.capture_session = Some(session);
            s.status_line = format!(
                "Recording · {} ({})",
                s.config.provider.short_label(),
                s.config.active_model()
            );
        }
        Err(e) => {
            s.last_error = Some(format!("Audio capture error: {}", e));
        }
    }
}

fn stop_recording_core(state: &Arc<Mutex<CoreState>>) {
    let mut s = state.lock().unwrap();
    if let Some(w) = s.call_name_watcher.take() {
        w.stop();
    }
    set_keep_awake(false);
    s.recording_started_for_call = false;
    if let Some(session) = s.capture_session.take() {
        let elapsed = session.stop();
        let rec_id = s.recording_meeting_id.clone();
        if let Some(id) = rec_id {
            if let Some(m) = s.meeting_by_id_mut(&id) {
                m.duration_ms = m.duration_ms.max(elapsed);
                m.ended_at = Some(chrono::Local::now());
                let _ = save_meeting(m);
            }
        }
        s.interim_by_channel.clear();
        s.status_line = "Finalizing speech chunks & saving...".into();
    }
}

fn apply_pipeline_event(state: &Arc<Mutex<CoreState>>, ev: PipelineEvent) {
    let mut s = state.lock().unwrap();
    let target_id = s
        .recording_meeting_id
        .clone()
        .or_else(|| s.selected_meeting_id.clone());

    match ev {
        PipelineEvent::AudioLevels { .. } => {}
        PipelineEvent::InterimTranscript {
            channel,
            speaker_id,
            text,
        } => {
            s.interim_by_channel
                .insert(channel.as_str().to_string(), (speaker_id, text));
        }
        PipelineEvent::FinalSegment(mut seg) => {
            s.interim_by_channel.remove(seg.channel.as_str());
            let local_name = s.config.local_user_name.clone();
            let echo_on = s.config.echo_suppression;
            let uia_real = if seg.channel == AudioChannel::System && s.config.read_speaker_names_uia
            {
                s.speaker_timeline
                    .resolve_speaker(seg.start_ms, seg.end_ms, &seg.speaker_id)
            } else {
                None
            };

            // Voices are known a little after the words.
            if uia_real.is_none() && s.shared_channels.contains(&seg.channel) {
                seg.speaker_id = PENDING.into();
            }

            if let Some(id) = target_id {
                if let Some(real_name) = uia_real {
                    let stable = format!("uia_{}", crate::models::slugify(&real_name));
                    seg.speaker_id = stable.clone();
                    if let Some(m) = s.meeting_by_id_mut(&id) {
                        m.speakers.insert(stable, real_name);
                    }
                }
                if let Some(m) = s.meeting_by_id_mut(&id) {
                    m.duration_ms = m.duration_ms.max(seg.end_ms);
                    m.speakers
                        .entry(seg.speaker_id.clone())
                        .or_insert_with(|| pretty_default_speaker(&seg.speaker_id, &local_name));
                    if echo_on {
                        let (_, dropped) = insert_with_echo_dedup(&mut m.segments, seg);
                        m.stats.echo_duplicates_dropped += dropped;
                    } else {
                        m.segments.push(seg);
                        m.segments.sort_by_key(|x| x.start_ms);
                    }
                    let _ = save_meeting(m);
                }
            }
        }
        PipelineEvent::StatsDelta {
            raw_capture_bytes,
            downsampled_pcm_bytes,
            compressed_upload_bytes,
            speech_ms_sent,
            silence_ms_gated,
            chunks_sent,
            api_errors,
            estimated_cost_usd,
            naive_unoptimized_cost_usd,
            latency_ms,
            codec_name,
        } => {
            if let Some(id) = target_id {
                if let Some(m) = s.meeting_by_id_mut(&id) {
                    m.stats.raw_capture_bytes += raw_capture_bytes;
                    m.stats.downsampled_pcm_bytes += downsampled_pcm_bytes;
                    m.stats.compressed_upload_bytes += compressed_upload_bytes;
                    m.stats.speech_ms_sent += speech_ms_sent;
                    m.stats.silence_ms_gated += silence_ms_gated;
                    m.stats.total_channel_ms = m.stats.speech_ms_sent + m.stats.silence_ms_gated;
                    m.stats.chunks_sent += chunks_sent;
                    m.stats.api_errors += api_errors;
                    m.stats.estimated_cost_usd += estimated_cost_usd;
                    m.stats.naive_unoptimized_cost_usd += naive_unoptimized_cost_usd;
                    if let Some(lat) = latency_ms {
                        m.stats.latency_samples_ms.push(lat);
                    }
                    if let Some(c) = codec_name {
                        m.stats.codec_name = c;
                    }
                }
            }
        }
        PipelineEvent::StatusMessage(msg) => s.status_line = msg,
        // Only background jobs emit these; see `handle_job_event`. Live speakers have their own event.
        PipelineEvent::ImportProgress { .. } | PipelineEvent::ImportFinished { .. } | PipelineEvent::Speakers(..) => {}
        PipelineEvent::Error(err) => s.last_error = Some(err),
    }
}

/// Name the speakers of the phrases heard so far in a meeting being recorded.
fn apply_live_speakers(state: &Arc<Mutex<CoreState>>, id: &str, channel: AudioChannel, voices: &Voices) {
    let mut s = state.lock().unwrap();
    let local_name = s.config.local_user_name.clone();
    let Some(m) = s.meeting_by_id_mut(id) else { return };
    let people = assign(&mut m.segments, channel, voices);
    for seg in m.segments.iter().filter(|x| x.channel == channel) {
        let name = || pretty_default_speaker(&seg.speaker_id, &local_name);
        m.speakers.entry(seg.speaker_id.clone()).or_insert_with(name);
    }
    let _ = save_meeting(m);
    if people > 1 && s.recording_meeting_id.as_deref() == Some(id) && !s.shared_channels.contains(&channel) {
        s.shared_channels.push(channel);
    }
}

/// Where a meeting's audio is, if it was kept.
fn meeting_audio(m: &Meeting) -> Option<std::path::PathBuf> {
    m.audio_file.as_ref().map(|f| meeting_dir(m).join(f)).filter(|p| p.exists())
}

/// Compare the speakers of a meeting who have no name yet with the voices Waffle remembers, those
/// who have spoken enough, and again each time they have spoken twice as much.
fn recognise_voices(state: &Arc<Mutex<CoreState>>, proxy: &EventLoopProxy<UserEvent>, id: &str) {
    let mut s = state.lock().unwrap();
    if !s.config.voice_memory || s.voices_busy || s.people.0.is_empty() {
        return;
    }
    let Some(model) = crate::voiceprint::installed_model() else { return };
    let local_name = s.config.local_user_name.clone();
    let Some(m) = s.meetings.iter().find(|m| m.id == id) else { return };
    let Some(wav) = meeting_audio(m) else { return };
    let unnamed = m.speakers.iter().filter(|(sid, name)| {
        *sid != "you" && *sid != PENDING && !m.voice_guesses.contains_key(*sid)
            && **name == pretty_default_speaker(sid, &local_name)
    });
    let speakers: Vec<(String, Vec<Stretch>)> = unnamed
        .map(|(sid, _)| (sid.clone(), stretches(&m.segments, sid)))
        .filter(|(sid, found)| {
            let last = s.voices_checked.get(&(id.to_string(), sid.clone())).copied().unwrap_or(0);
            length_ms(found) >= MIN_SPEECH_MS.max(last * 2)
        })
        .collect();
    if speakers.is_empty() {
        return;
    }
    for (sid, found) in &speakers {
        s.voices_checked.insert((id.to_string(), sid.clone()), length_ms(found));
    }
    s.voices_busy = true;
    let (proxy, id) = (proxy.clone(), id.to_string());
    std::thread::spawn(move || {
        let found = prints(&model, &wav, speakers).map_err(|e| e.to_string());
        let _ = proxy.send_event(UserEvent::VoicesHeard(id, found));
    });
}

/// Keep who each voice sounds like, for the user to confirm.
fn suggest_names(state: &Arc<Mutex<CoreState>>, id: &str, found: Result<BTreeMap<String, Print>, String>) {
    let mut s = state.lock().unwrap();
    s.voices_busy = false;
    let s = &mut *s;
    let voices = match found {
        Ok(v) => v,
        Err(e) => {
            s.last_error = Some(format!("Voices could not be compared: {e}"));
            return;
        }
    };
    let Some(m) = s.meetings.iter_mut().find(|m| m.id == id) else { return };
    let guessed = s.people.0.iter().filter(|p| m.voice_guesses.values().any(|g| *g == p.id)).map(|p| p.name.as_str());
    let present: Vec<&str> = m.speakers.values().map(String::as_str).chain(guessed).collect();
    let guesses = s.people.suggest(&voices, &present);
    if !guesses.is_empty() {
        m.voice_guesses.extend(guesses);
        let _ = save_meeting(m);
    }
}

/// Learn the voice of a speaker of the open meeting under the name they have there.
fn remember_voice(s: &mut CoreState, speaker_id: &str, proxy: &EventLoopProxy<UserEvent>) {
    let Some(m) = s.selected_meeting_id.as_ref().and_then(|id| s.meetings.iter().find(|m| m.id == *id)) else { return };
    let (Some(name), Some(model)) = (m.speakers.get(speaker_id).cloned(), crate::voiceprint::installed_model()) else { return };
    let Some(wav) = meeting_audio(m) else {
        s.last_error = Some("This meeting's audio is no longer kept, so the voice cannot be learned from it.".into());
        return;
    };
    let found = stretches(&m.segments, speaker_id);
    if length_ms(&found) < MIN_SPEECH_MS {
        s.last_error = Some(format!("{name} speaks too little in this meeting to learn the voice."));
        return;
    }
    let (proxy, speaker) = (proxy.clone(), speaker_id.to_string());
    std::thread::spawn(move || {
        let print = prints(&model, &wav, vec![(speaker.clone(), found)])
            .and_then(|mut all| all.remove(&speaker).ok_or_else(|| anyhow::anyhow!("The audio could not be read.")));
        let _ = proxy.send_event(UserEvent::VoiceLearned(name, print.map_err(|e| e.to_string())));
    });
}

/// Phrases still waiting for a speaker when a recording ends, because listening for voices failed,
/// get the usual ones.
fn settle_speakers(state: &Arc<Mutex<CoreState>>, id: &str) {
    let mut s = state.lock().unwrap();
    let local_name = s.config.local_user_name.clone();
    let Some(m) = s.meeting_by_id_mut(id) else { return };
    if m.speakers.remove(PENDING).is_none() {
        return;
    }
    for seg in m.segments.iter_mut().filter(|x| x.speaker_id == PENDING) {
        seg.speaker_id = if seg.channel == AudioChannel::Mic { "you" } else { "speaker_1" }.into();
        let name = || pretty_default_speaker(&seg.speaker_id, &local_name);
        m.speakers.entry(seg.speaker_id.clone()).or_insert_with(name);
    }
    let _ = save_meeting(m);
}

fn should_commit_transcript(completed: bool, new_segments: usize, old_segments: usize) -> bool {
    new_segments > 0 && (completed || old_segments == 0)
}

/// Apply an event from a background import/re-transcription. Events from a job that was cancelled
/// or superseded are dropped, so they can never land in another meeting.
fn handle_job_event(
    webview: &wry::WebView,
    state: &Arc<Mutex<CoreState>>,
    proxy: &EventLoopProxy<UserEvent>,
    job_id: &Arc<AtomicBool>,
    ev: PipelineEvent,
) {
    let mut s = state.lock().unwrap();
    let Some(mut job) = s.retranscribe.take() else {
        return;
    };
    if !Arc::ptr_eq(&job.cancel, job_id) {
        s.retranscribe = Some(job);
        return;
    }
    let mid = job.meeting_id.clone();
    let visible = s.selected_meeting_id.as_deref() == Some(mid.as_str());

    match ev {
        PipelineEvent::FinalSegment(seg) => {
            let local_name = s.config.local_user_name.clone();
            if let Some(m) = s.meeting_by_id_mut(&mid) {
                m.duration_ms = m.duration_ms.max(seg.end_ms);
                m.speakers
                    .entry(seg.speaker_id.clone())
                    .or_insert_with(|| pretty_default_speaker(&seg.speaker_id, &local_name));
            }
            if s.config.echo_suppression {
                insert_with_echo_dedup(&mut job.segments, seg);
            } else {
                job.segments.push(seg);
                job.segments.sort_by_key(|x| x.start_ms);
            }
            s.retranscribe = Some(job);
            drop(s);
            if visible {
                push_state(webview, state);
            }
        }
        PipelineEvent::ImportProgress {
            progress_pct,
            processed_ms,
            total_ms,
        } => {
            job.progress_pct = progress_pct;
            job.processed_ms = processed_ms;
            job.total_ms = total_ms;
            let js = format!(
                "window.__waffleRetranscribeProgress && window.__waffleRetranscribeProgress({},{:.0},{},{},{});",
                serde_json::to_string(&mid).unwrap_or_default(),
                progress_pct.round(),
                processed_ms,
                total_ms,
                job.segments.len()
            );
            s.retranscribe = Some(job);
            drop(s);
            let _ = webview.evaluate_script(&js);
        }
        PipelineEvent::ImportFinished { segments_added } => {
            let count = job.segments.len();
            s.retranscribe = Some(job);
            s.end_retranscribe(segments_added > 0);
            s.status_line = if segments_added > 0 {
                format!("Transcription complete ({} segments).", count)
            } else {
                "Transcription produced no text; any previous transcript was kept.".into()
            };
            drop(s);
            recognise_voices(state, proxy, &mid);
            push_state(webview, state);
        }
        PipelineEvent::StatusMessage(msg) => {
            s.status_line = msg.clone();
            s.retranscribe = Some(job);
            drop(s);
            let js = format!(
                "window.__waffleStatus && window.__waffleStatus({});",
                serde_json::to_string(&msg).unwrap_or_default()
            );
            let _ = webview.evaluate_script(&js);
        }
        PipelineEvent::Error(err) => {
            s.last_error = Some(err);
            s.retranscribe = Some(job);
            drop(s);
            push_state(webview, state);
        }
        PipelineEvent::Speakers(channel, voices) => {
            assign(&mut job.segments, channel, &voices);
            s.retranscribe = Some(job);
        }
        // Live-capture telemetry; not meaningful for a background job.
        _ => s.retranscribe = Some(job),
    }
}

#[derive(Deserialize)]
struct IpcReq {
    cmd: String,
    #[serde(default)]
    payload: Value,
}

fn handle_ipc(
    raw: &str,
    window: &Window,
    webview: &wry::WebView,
    state: &Arc<Mutex<CoreState>>,
    proxy: &EventLoopProxy<UserEvent>,
    control_flow: &mut ControlFlow,
) {
    let Ok(req) = serde_json::from_str::<IpcReq>(raw) else {
        return;
    };

    match req.cmd.as_str() {
        "get_state" => push_state(webview, state),
        "drag_window" => {
            let _ = window.drag_window();
        }
        "minimize_window" => window.set_minimized(true),
        "toggle_maximize" => {
            // Ask the window itself: Windows can also restore it by dragging or snapping.
            window.set_maximized(!window.is_maximized());
        }
        "hide_to_tray" => {
            window.set_visible(false);
            set_webview_idle(webview, true);
        }
        "quit_app" => {
            stop_recording_core(state);
            {
                let mut s = state.lock().unwrap();
                s.end_retranscribe(false);
                s.allow_exit = true;
            }
            *control_flow = ControlFlow::Exit;
        }
        "set_window_mode" => {
            let mode = req
                .payload
                .get("mode")
                .and_then(|v| v.as_str())
                .unwrap_or("dashboard");
            switch_window_mode(window, state, mode, true);
            push_state(webview, state);
        }
        "toggle_theme" => {
            let (mode, dark) = {
                let mut s = state.lock().unwrap();
                s.config.dark_mode = !s.config.dark_mode;
                let _ = save_config(&s.config);
                (s.window_mode.clone(), s.config.dark_mode)
            };
            apply_window_glass(
                window,
                if mode == "mini" {
                    GlassStyle::FrostedGlass
                } else {
                    GlassStyle::DashboardMica
                },
                dark,
            );
            push_state(webview, state);
        }
        "dismiss_error" => {
            state.lock().unwrap().last_error = None;
            push_state(webview, state);
        }
        "dismiss_detected" => {
            let mut s = state.lock().unwrap();
            if let Some(d) = s.detected_banner.take() {
                s.last_dismissed_window = Some(d.window_title);
            }
            drop(s);
            push_state(webview, state);
        }
        "start_recording" => {
            start_recording_core(state, proxy);
            push_state(webview, state);
        }
        "toggle_pause" => {
            if let Some(sess) = &state.lock().unwrap().capture_session {
                sess.set_paused(!sess.is_paused());
            }
            push_state(webview, state);
        }
        // For this meeting only; the usual language stays as it is in Settings.
        "set_recording_language" => {
            if let Some(code) = req.payload.get("language").and_then(|v| v.as_str()) {
                let mut s = state.lock().unwrap();
                *s.live_language.lock().unwrap() = MeetingLanguage::new(code, &s.config.spoken_languages);
                s.recording_language = code.to_string();
            }
            push_state(webview, state);
        }
        "get_voice_model" => {
            state.lock().unwrap().get_voice_model(proxy);
            push_state(webview, state);
        }
        "stop_recording" => {
            stop_recording_core(state);
            push_state(webview, state);
        }
        "cycle_capture_mode" => {
            {
                let mut s = state.lock().unwrap();
                if s.capture_session.is_none() {
                    s.config.capture_mode = match s.config.capture_mode {
                        CaptureMode::MicAndSystem => CaptureMode::MicOnly,
                        CaptureMode::MicOnly => CaptureMode::SystemOnly,
                        CaptureMode::SystemOnly => CaptureMode::MicAndSystem,
                    };
                    let _ = save_config(&s.config);
                }
            }
            push_state(webview, state);
        }
        "new_meeting" => {
            stop_recording_core(state);
            {
                let mut s = state.lock().unwrap();
                let title = req
                    .payload
                    .get("title")
                    .and_then(|v| v.as_str())
                    .map(|t| t.to_string())
                    .unwrap_or_else(|| {
                        Meeting::default_title(chrono::Local::now())
                    });
                let mut m = Meeting::new(
                    title,
                    s.config.provider.short_label(),
                    s.config.active_model(),
                    &s.config.local_user_name,
                );
                if let Some(notes) = req.payload.get("notes").and_then(|v| v.as_str()) {
                    m.notes_markdown = notes.to_string();
                }
                let id = m.id.clone();
                s.meetings.insert(0, m);
                s.selected_meeting_id = Some(id);
            }
            push_state(webview, state);
        }
        "select_meeting" => {
            if let Some(id) = req.payload.get("id").and_then(|v| v.as_str()) {
                state.lock().unwrap().selected_meeting_id = Some(id.to_string());
            }
            push_state(webview, state);
        }
        "delete_meeting" => {
            if let Some(id) = req.payload.get("id").and_then(|v| v.as_str()) {
                let mut s = state.lock().unwrap();
                if s.retranscribe.as_ref().is_some_and(|j| j.meeting_id == id) {
                    // Whisper still has the WAV open, so Windows would refuse to delete the folder.
                    s.last_error = Some("Stop this meeting's transcription before deleting it.".into());
                } else if s.capture_session.is_none() {
                    if let Some(pos) = s.meetings.iter().position(|m| m.id == id) {
                        let removed = s.meetings.remove(pos);
                        let _ = delete_meeting(&removed);
                        s.selected_meeting_id = s.meetings.first().map(|m| m.id.clone());
                    }
                }
            }
            push_state(webview, state);
        }
        "update_meeting" => {
            let mut s = state.lock().unwrap();
            let id = req
                .payload
                .get("id")
                .and_then(|v| v.as_str())
                .map(|x| x.to_string())
                .or_else(|| s.selected_meeting_id.clone());
            if let Some(mid) = id {
                if let Some(m) = s.meeting_by_id_mut(&mid) {
                    if let Some(t) = req.payload.get("title").and_then(|v| v.as_str()) {
                        m.title = t.to_string();
                    }
                    if let Some(n) = req.payload.get("notes_markdown").and_then(|v| v.as_str()) {
                        m.notes_markdown = n.to_string();
                    }
                    if let Some(sum) = req.payload.get("ai_summary").and_then(|v| v.as_str()) {
                        m.ai_summary = sum.to_string();
                    }
                    let _ = save_meeting(m);
                }
            }
        }
        "rename_speaker" => {
            let sid = req.payload.get("speaker_id").and_then(|v| v.as_str());
            let name = req.payload.get("name").and_then(|v| v.as_str());
            if let (Some(sid), Some(name)) = (sid, name) {
                let trimmed = name.trim();
                if !trimmed.is_empty() {
                    let mut s = state.lock().unwrap();
                    if let Some(m) = s.selected_meeting_mut() {
                        m.speakers.insert(sid.to_string(), trimmed.to_string());
                        m.voice_guesses.remove(sid);
                        let _ = save_meeting(m);
                    }
                }
            }
            push_state(webview, state);
        }
        "open_meeting_folder" => {
            let s = state.lock().unwrap();
            if let Some(id) = s.selected_meeting_id.as_deref() {
                if let Some(m) = s.meetings.iter().find(|m| m.id == id) {
                    let _ = save_meeting(m);
                    open_in_explorer(&meeting_dir(m));
                }
            }
        }
        "import_wav" => {
            if state.lock().unwrap().capture_session.is_some() {
                state.lock().unwrap().last_error = Some("Stop recording before importing WAV.".into());
                push_state(webview, state);
                return;
            }
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("WAV Audio", &["wav"])
                .pick_file()
            {
                let mut s = state.lock().unwrap();
                let title = path
                    .file_stem()
                    .and_then(|x| x.to_str())
                    .unwrap_or("Imported Audio")
                    .to_string();
                let mut m = Meeting::new(
                    title,
                    s.config.provider.short_label(),
                    s.config.active_model(),
                    &s.config.local_user_name,
                );
                // A recorder last writes the file when the recording ends.
                if let Ok(modified) = std::fs::metadata(&path).and_then(|f| f.modified()) {
                    let ended = chrono::DateTime::<chrono::Local>::from(modified);
                    m.duration_ms = crate::audio::codec::wav_duration_ms(&path);
                    m.created_at = ended - chrono::Duration::milliseconds(m.duration_ms as i64);
                    m.ended_at = Some(ended);
                }
                let id = m.id.clone();
                s.meetings.insert(0, m);
                s.selected_meeting_id = Some(id.clone());
                s.start_retranscribe(id, 0, path, None, proxy);
            }
            push_state(webview, state);
        }
        "cancel_retranscribe" => {
            {
                let mut s = state.lock().unwrap();
                s.end_retranscribe(false);
                s.status_line = "Transcription stopped.".into();
            }
            push_state(webview, state);
        }
        "retranscribe_saved_audio" => {
            let language = req.payload.get("language").and_then(|v| v.as_str()).map(String::from);
            let mut s = state.lock().unwrap();
            if s.capture_session.is_some() {
                s.last_error = Some("Stop active recording first.".into());
                drop(s);
                push_state(webview, state);
                return;
            }
            let target = s
                .selected_meeting_id
                .as_deref()
                .and_then(|id| s.meetings.iter().find(|m| m.id == id))
                .map(|m| (m.id.clone(), m.duration_ms, meeting_dir(m).join("audio").join("mixed.wav")));
            if let Some((mid, dur_ms, wav_path)) = target {
                if wav_path.exists() {
                    s.last_error = None;
                    s.status_line = format!(
                        "Re-transcribing with {} ({})...",
                        s.config.provider.short_label(),
                        s.config.active_model()
                    );
                    s.start_retranscribe(mid, dur_ms, wav_path, language, proxy);
                } else {
                    s.last_error = Some("No saved audio/mixed.wav found for this meeting.".into());
                }
            }
            drop(s);
            push_state(webview, state);
        }
        "sense_backdrop" => {
            if let Some(level) = brightness_behind(window) {
                let _ = webview.evaluate_script(&format!("window.__waffleBackdrop({level})"));
            }
        }
        "save_config" => {
            if let Ok(new_cfg) = serde_json::from_value::<AppConfig>(req.payload.clone()) {
                let mut s = state.lock().unwrap();
                let dark_changed = s.config.dark_mode != new_cfg.dark_mode;
                let retention_changed = s.config.wav_retention_days != new_cfg.wav_retention_days;
                s.auto_detect_enabled
                    .store(new_cfg.auto_detect_meetings, Ordering::Relaxed);
                s.config = new_cfg;
                let _ = save_config(&s.config);
                if retention_changed {
                    let days = s.config.wav_retention_days;
                    let _ = crate::storage::prune_expired_audio(&mut s.meetings, days);
                }
                s.status_line = "Settings saved".into();
                let mode = s.window_mode.clone();
                let dark = s.config.dark_mode;
                drop(s);
                if dark_changed {
                    apply_window_glass(
                        window,
                        if mode == "mini" {
                            GlassStyle::FrostedGlass
                        } else {
                            GlassStyle::DashboardMica
                        },
                        dark,
                    );
                }
            }
            push_state(webview, state);
        }
        "refresh_devices" => {
            spawn_probe(state, proxy, false);
        }
        "copy_text" => {
            if let Some(text) = req.payload.get("text").and_then(|v| v.as_str()) {
                copy_and_report(window, webview, text);
            }
        }
        "check_stt" | "check_ai" => {
            state.lock().unwrap().start_check(if req.cmd == "check_ai" { "ai" } else { "stt" }, proxy);
            push_state(webview, state);
        }
        "connect_ai" => {
            let kind = req.payload.get("kind").and_then(|v| serde_json::from_value::<AiProviderKind>(v.clone()).ok());
            let terminal = req.payload.get("terminal").and_then(|v| v.as_bool()).unwrap_or(false);
            let Some(kind) = kind else { return };
            let mut s = state.lock().unwrap();
            if let Some(before) = s.connecting.take() {
                before.cancel.store(true, Ordering::Relaxed);
            }
            let cancel = Arc::new(AtomicBool::new(false));
            let missing = s.connected_providers.iter().any(|p| p.kind == kind && p.state == PlanState::Missing);
            let stage = if missing { Stage::Installing } else { Stage::Browser };
            s.connecting = Some(Connecting { kind, stage, cancel: cancel.clone() });
            s.connect_error = None;
            let p = proxy.clone();
            s.rt.spawn_blocking(move || {
                let on_stage = |stage| drop(p.send_event(UserEvent::ConnectStage(cancel.clone(), stage)));
                let res = connect(kind, terminal, &cancel, on_stage).map_err(|e| e.to_string());
                let _ = p.send_event(UserEvent::Connected(cancel.clone(), res));
            });
            drop(s);
            push_state(webview, state);
        }
        // Connects or disconnects an AI app that wants to read the meetings.
        "set_ai_app" => {
            let id = req.payload.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let on = req.payload.get("on").and_then(|v| v.as_bool()).unwrap_or(false);
            let mut s = state.lock().unwrap();
            if s.ai_app_busy.is_some() {
                return;
            }
            s.ai_app_busy = Some(id.clone());
            s.ai_app_failed = None;
            drop(s);
            let proxy = proxy.clone();
            std::thread::spawn(move || {
                let worked = set_connected(&id, on).is_ok();
                let _ = proxy.send_event(UserEvent::AppChanged(id, worked, find_apps()));
            });
            push_state(webview, state);
        }
        "cancel_connect" => {
            if let Some(attempt) = state.lock().unwrap().connecting.take() {
                attempt.cancel.store(true, Ordering::Relaxed);
            }
            spawn_probe(state, proxy, true); // it may have got as far as installing the app
            push_state(webview, state);
        }
        "open_key_page" => {
            let kind = req.payload.get("kind").and_then(|v| v.as_str()).unwrap_or("");
            let page = match kind {
                "OpenRouterApi" => "https://openrouter.ai/keys",
                "AnthropicApi" => "https://console.anthropic.com/settings/keys",
                "OpenAiApi" | "OpenAI" => "https://platform.openai.com/api-keys",
                "GeminiApi" => "https://aistudio.google.com/apikey",
                "GroqLlmApi" | "Groq" => "https://console.groq.com/keys",
                "Deepgram" => "https://console.deepgram.com",
                _ => return,
            };
            open_in_explorer(std::path::Path::new(page));
        }
        "rescan_providers" => {
            spawn_probe(state, proxy, true);
        }
        "list_ai_models" => {
            let mut s = state.lock().unwrap();
            let cfg = s.config.clone();
            let provider = cfg.ai_provider;
            s.ai_models = AiModels { provider: Some(provider), loading: true, ..Default::default() };
            let p = proxy.clone();
            s.rt.spawn(async move {
                let res = list_models(&cfg).await.map_err(|e| e.to_string());
                let _ = p.send_event(UserEvent::AiModels(provider, res));
            });
            drop(s);
            push_state(webview, state);
        }
        "name_meeting" => {
            let id = state.lock().unwrap().selected_meeting_id.clone();
            if let Some(id) = id {
                name_meeting(state, proxy, &id, true);
                push_state(webview, state);
            }
        }
        "generate_summary" => {
            let mut s = state.lock().unwrap();
            if s.ai_busy {
                return;
            }
            let Some(mid) = s.selected_meeting_id.clone() else {
                return;
            };
            let Some(meeting) = s.meetings.iter().find(|m| m.id == mid).cloned() else {
                return;
            };
            let mem_ctx = if s.config.use_memory_in_ai {
                s.memory_vault.context_for(&meeting, &s.meetings)
            } else {
                String::new()
            };
            let (sys, usr) = build_summary_prompt(
                &meeting,
                s.config.default_summary_template,
                &mem_ctx,
                s.config.auto_extract_memory_on_summary,
                &s.config.ai_language,
                s.config.ai_provider,
            );
            let cfg = s.config.clone();
            s.ai_busy = true;
            s.last_error = None;
            s.status_line = format!("Writing the summary with {}…", s.ai_model_name());
            let p = proxy.clone();
            s.rt.spawn(async move {
                let res = run_ai_completion(&cfg, &sys, &usr)
                    .await
                    .map(|done| AiDone {
                        output_markdown: strip_memory_tags_for_display(&done.text),
                        extracted_raw: done.text,
                        model: done.model,
                        latency_ms: done.latency_ms,
                        meeting_id: Some(meeting.id),
                        meeting_title: Some(meeting.title),
                        is_summary: true,
                    })
                    .map_err(|e| e.to_string());
                let _ = p.send_event(UserEvent::AiFinished(res));
            });
            drop(s);
            push_state(webview, state);
        }
        "ask_ai" => {
            let question = req
                .payload
                .get("question")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let attached: Vec<String> =
                req.payload.get("meetings").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
            if question.is_empty() {
                return;
            }
            let mut s = state.lock().unwrap();
            if s.ai_busy {
                return;
            }
            // Asking again after an error replaces the failed attempt.
            s.chat.retain(|e| e.error.is_empty());
            let memory = s.config.use_memory_in_ai.then_some(&s.memory_vault);
            let (sys, usr, sources) = crate::ask::build_prompt(
                &question,
                &attached,
                &s.chat,
                &s.meetings,
                memory,
                &s.config.ai_language,
                s.config.ai_provider,
            );
            s.chat.push(Exchange { question, attached, sources, ..Default::default() });
            let mut cfg = s.config.clone();
            cfg.share_meetings_dir_with_plan_cli = false; // the prompt already has what the search found
            s.ai_busy = true;
            s.last_error = None;
            s.status_line = format!("Asking {}…", s.ai_model_name());
            let p = proxy.clone();
            s.rt.spawn(async move {
                let res = run_ai_completion(&cfg, &sys, &usr)
                    .await
                    .map(|done| AiDone {
                        output_markdown: done.text,
                        extracted_raw: String::new(),
                        model: done.model,
                        latency_ms: done.latency_ms,
                        meeting_id: None,
                        meeting_title: None,
                        is_summary: false,
                    })
                    .map_err(|e| e.to_string());
                let _ = p.send_event(UserEvent::AiFinished(res));
            });
            drop(s);
            push_state(webview, state);
        }
        "clear_chat" => {
            state.lock().unwrap().chat.clear();
            push_state(webview, state);
        }
        "list_memory" => {
            let page = {
                let s = state.lock().unwrap();
                json!({ "version": s.memory_version, "topics": s.memory_vault.topics() }).to_string()
            };
            let _ = webview.evaluate_script(&format!("window.__waffleMemory({page})"));
        }
        "add_memory" | "edit_memory" | "toggle_memory_done" | "delete_memory" | "rename_topic" | "forget_topic"
        | "clear_done_tasks" => {
            let text = |name: &str| req.payload.get(name).and_then(|v| v.as_str()).unwrap_or("").trim();
            let kind = req.payload.get("kind").and_then(|v| serde_json::from_value(v.clone()).ok());
            state.lock().unwrap().change_memory(|memory| match req.cmd.as_str() {
                "add_memory" => {
                    memory.add(kind.unwrap_or(MemoryKind::Fact), text("subject"), text("content"), None);
                }
                "edit_memory" => memory.edit(text("id"), text("content")),
                "toggle_memory_done" => {
                    if let Some(e) = memory.entries.iter_mut().find(|e| e.id == text("id")) {
                        e.completed = !e.completed;
                    }
                }
                "delete_memory" => memory.entries.retain(|e| e.id != text("id")),
                "rename_topic" => memory.rename_topic(text("from"), text("to")),
                "forget_topic" => memory.forget_topic(text("name")),
                _ => memory.entries.retain(|e| !e.completed),
            });
            push_state(webview, state);
        }
        "undo_memory" => {
            let mut s = state.lock().unwrap();
            if let Some(before) = s.memory_before.take() {
                s.memory_vault = before;
                s.save_memory();
            }
            drop(s);
            push_state(webview, state);
        }
        "change_memory" => {
            let request = req.payload.get("request").and_then(|v| v.as_str()).unwrap_or("").trim();
            let mut s = state.lock().unwrap();
            if request.is_empty() || s.ai_busy {
                return;
            }
            let (sys, usr) = s.memory_vault.change_prompt(request);
            let mut cfg = s.config.clone();
            cfg.share_meetings_dir_with_plan_cli = false; // it only needs the memory in the prompt
            s.ai_busy = true;
            s.last_error = None;
            s.status_line = format!("Asking {}…", s.ai_model_name());
            let p = proxy.clone();
            s.rt.spawn(async move {
                let res = run_ai_completion(&cfg, &sys, &usr).await.map(|done| done.text).map_err(|e| e.to_string());
                let _ = p.send_event(UserEvent::MemoryAnswered(res));
            });
            drop(s);
            push_state(webview, state);
        }
        "remember_voice" => {
            if let Some(sid) = req.payload.get("speaker_id").and_then(|v| v.as_str()) {
                remember_voice(&mut state.lock().unwrap(), sid, proxy);
            }
            push_state(webview, state);
        }
        "answer_voice" => {
            if let Some(sid) = req.payload.get("speaker_id").and_then(|v| v.as_str()) {
                let mut s = state.lock().unwrap();
                let s = &mut *s;
                let open = s.selected_meeting_id.clone();
                if let Some(m) = s.meetings.iter_mut().find(|m| Some(&m.id) == open.as_ref()) {
                    let guess = m.voice_guesses.remove(sid);
                    let person = s.people.0.iter().find(|p| Some(&p.id) == guess.as_ref());
                    let yes = req.payload.get("yes").and_then(|v| v.as_bool()).unwrap_or(false);
                    if let Some(p) = person.filter(|_| yes) {
                        m.speakers.insert(sid.to_string(), p.name.clone());
                    }
                    let _ = save_meeting(m);
                    if yes {
                        remember_voice(s, sid, proxy); // each confirmed meeting makes the print better
                    } else if let Some(id) = open {
                        s.voices_checked.insert((id, sid.to_string()), u64::MAX / 2); // do not ask again
                    }
                }
            }
            push_state(webview, state);
        }
        "forget_voice" => {
            {
                let mut s = state.lock().unwrap();
                let id = req.payload.get("id").and_then(|v| v.as_str());
                s.people.0.retain(|p| id.is_some_and(|id| p.id != id)); // without an id, everyone
                if let Err(e) = s.people.save() {
                    s.last_error = Some(format!("The voice could not be deleted: {e}"));
                }
            }
            push_state(webview, state);
        }
        "download_plugin" => {
            if let Some(pid) = req.payload.get("id").and_then(|v| v.as_str()) {
                state.lock().unwrap().start_download(pid, proxy);
            }
            push_state(webview, state);
        }
        "remove_plugin" => {
            if let Some(pid) = req.payload.get("id").and_then(|v| v.as_str()) {
                let mut s = state.lock().unwrap();
                if let Some(spec) = s.plugin_specs.iter().find(|p| p.id == pid).cloned() {
                    match delete_plugin(&spec) {
                        Ok(()) => {
                            s.status_line = format!("Removed {}", spec.name);
                            s.speech_tests.remove(pid);
                            crate::speech_models::save_tests(&s.speech_tests);
                            if pid.starts_with("hub:") {
                                s.plugin_specs.retain(|p| p.id != pid);
                            }
                        }
                        Err(e) => s.last_error = Some(format!("{} could not be removed: {}", spec.name, e)),
                    }
                }
            }
            push_state(webview, state);
        }
        "use_plugin" => {
            if let Some(pid) = req.payload.get("id").and_then(|v| v.as_str()) {
                let mut s = state.lock().unwrap();
                if let Some(spec) = s.plugin_specs.iter().find(|p| p.id == pid).cloned() {
                    let fname = std::path::Path::new(spec.install_rel_path)
                        .file_name()
                        .and_then(|x| x.to_str())
                        .unwrap_or("")
                        .to_string();
                    match spec.category {
                        crate::plugins::PluginCategory::LocalSpeechModel => s.use_speech_model(pid, proxy),
                        crate::plugins::PluginCategory::LocalLlmModel => {
                            s.config.ai_provider = AiProviderKind::LocalLlamaCpp;
                            s.config.ai_model = fname;
                            s.config.auto_name_meetings |= !s.config.onboarding_completed;
                            let _ = save_config(&s.config);
                            s.start_download("llama-cpp-engine", proxy);
                            s.start_download(pid, proxy);
                        }
                        _ => {}
                    }
                }
            }
            push_state(webview, state);
        }
        "sync_ics" => {
            let mut s = state.lock().unwrap();
            if let Some(u) = req.payload.get("url").and_then(|v| v.as_str()) {
                s.config.ics_calendar_url = u.to_string();
                let _ = save_config(&s.config);
            }
            let url = s.config.ics_calendar_url.trim().to_string();
            if !url.is_empty() {
                s.ics_syncing = true;
                s.status_line = "Syncing .ics calendar...".into();
                let p = proxy.clone();
                s.rt.spawn(async move {
                    let res = fetch_ics_url(&url).await.map_err(|e| e.to_string());
                    let _ = p.send_event(UserEvent::IcsResult(res));
                });
            }
            drop(s);
            push_state(webview, state);
        }
        "load_ics_file" => {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("iCalendar (.ics)", &["ics"])
                .pick_file()
            {
                let mut s = state.lock().unwrap();
                match load_ics_file(&path) {
                    Ok(evs) => {
                        let n = evs.len();
                        s.scheduled_events = evs;
                        s.status_line = format!("Loaded {} calendar events.", n);
                    }
                    Err(e) => s.last_error = Some(format!("Failed to load .ics: {}", e)),
                }
            }
            push_state(webview, state);
        }
        "seed_sample_week" => {
            seed_sample_week_core(state);
            push_state(webview, state);
        }
        "run_benchmark" => {
            let report = run_pipeline_benchmark();
            {
                let mut s = state.lock().unwrap();
                s.status_line = format!(
                    "Benchmark: {:.0}x RT · {:.1}% saved · {:.2}ms BM25",
                    report.realtime_speed_factor,
                    report.flac_bandwidth_saved_pct,
                    report.memory_bm25_500_query_ms
                );
                s.benchmark_report = Some(report);
            }
            push_state(webview, state);
        }
        "check_updates" => {
            let mut s = state.lock().unwrap();
            if !s.update_checking {
                s.update_checking = true;
                s.last_error = None;
                s.status_line = "Checking GitHub Releases for updates...".into();
                let p = proxy.clone();
                s.rt.spawn(async move {
                    let res = check_for_updates().await.map_err(|e| e.to_string());
                    let _ = p.send_event(UserEvent::UpdateChecked(res, true));
                });
            }
            drop(s);
            push_state(webview, state);
        }
        "install_update" => {
            let mut s = state.lock().unwrap();
            let dl_url = s
                .update_info
                .as_ref()
                .and_then(|u| u.download_url.clone());
            if s.capture_session.is_some() {
                // Updating restarts Waffle, which would cut the recording short.
                s.last_error = Some("Stop the recording before updating.".into());
            } else if let Some(url) = dl_url {
                if !s.update_installing {
                    s.update_installing = true;
                    s.last_error = None;
                    s.status_line = "Downloading Waffle update & restarting...".into();
                    let p = proxy.clone();
                    s.rt.spawn(async move {
                        let res = download_and_install_update(&url)
                            .await
                            .map_err(|e| e.to_string());
                        let _ = p.send_event(UserEvent::UpdateInstallDone(res));
                    });
                }
            } else {
                s.last_error = Some("No Windows .exe asset found on latest release.".into());
            }
            drop(s);
            push_state(webview, state);
        }
        "set_run_at_startup" => {
            let enabled = req
                .payload
                .get("enabled")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let mut s = state.lock().unwrap();
            match set_run_at_startup(enabled) {
                Ok(()) => {
                    s.run_at_startup = enabled;
                    s.status_line = if enabled {
                        "Waffle will launch silently in your Windows tray at login.".into()
                    } else {
                        "Disabled automatic Windows startup.".into()
                    };
                }
                Err(e) => s.last_error = Some(format!("Startup setting failed: {}", e)),
            }
            drop(s);
            push_state(webview, state);
        }
        "install_app_shortcuts" => {
            let mut s = state.lock().unwrap();
            let startup_on = s.run_at_startup;
            match install_windows_app(true, startup_on) {
                Ok(path) => {
                    s.is_installed_app = true;
                    s.install_exe_path = path.display().to_string();
                    s.status_line = "Installed Waffle to Start Menu, Desktop & Add/Remove Programs!".into();
                }
                Err(e) => s.last_error = Some(format!("App install failed: {}", e)),
            }
            drop(s);
            push_state(webview, state);
        }
        "open_data_folder" => {
            open_in_explorer(&app_data_dir());
        }
        // The recommended model for the person's languages, unless the page names another one.
        "setup_speech" => {
            let mut s = state.lock().unwrap();
            let recommended = crate::speech_models::recommended(&s.config.spoken_languages).id;
            let id = req.payload.get("model_id").and_then(|v| v.as_str()).unwrap_or(recommended);
            // One language is told to the model; with several it listens for which one is spoken.
            s.config.language = match s.config.spoken_languages.as_slice() {
                [only] => only.clone(),
                _ => "auto".into(),
            };
            s.use_speech_model(id, proxy);
            drop(s);
            push_state(webview, state);
        }
        "search_hub" => {
            let query = req.payload.get("query").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let newest = req.payload.get("newest").and_then(|v| v.as_bool()).unwrap_or(false);
            let mut s = state.lock().unwrap();
            s.hub_loading = true;
            let p = proxy.clone();
            s.rt.spawn(async move {
                let res = crate::speech_models::search_hub(&query, newest).await;
                let _ = p.send_event(UserEvent::HubModels(res.map_err(|e| e.to_string())));
            });
            drop(s);
            push_state(webview, state);
        }
        "hub_files" => {
            if let Some(repo) = req.payload.get("repo").and_then(|v| v.as_str()).map(String::from) {
                let p = proxy.clone();
                state.lock().unwrap().rt.spawn(async move {
                    let res = crate::speech_models::hub_files(&repo).await;
                    let _ = p.send_event(UserEvent::HubFiles(repo, res.map_err(|e| e.to_string())));
                });
            }
        }
        "use_hub_model" => {
            let field = |name: &str| req.payload.get(name).and_then(|v| v.as_str()).unwrap_or("");
            let size = req.payload.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
            let mut s = state.lock().unwrap();
            match crate::speech_models::hub_spec(field("repo"), field("file"), size) {
                Ok(spec) => {
                    // The same file may already be in the list, built in or from an earlier download.
                    let known = s.plugin_specs.iter().find(|p| p.install_rel_path == spec.install_rel_path).map(|p| p.id);
                    let id = known.unwrap_or(spec.id);
                    if known.is_none() {
                        s.plugin_specs.push(spec);
                    }
                    s.use_speech_model(id, proxy);
                }
                Err(e) => s.last_error = Some(e.to_string()),
            }
            drop(s);
            push_state(webview, state);
        }
        "open_hub_page" => {
            if let Some(repo) = req.payload.get("repo").and_then(|v| v.as_str()) {
                if crate::speech_models::hub_spec(repo, "x.gguf", 0).is_ok() {
                    open_in_explorer(std::path::Path::new(&format!("https://huggingface.co/{repo}")));
                }
            }
        }
        "test_speech_model" => {
            let mut s = state.lock().unwrap();
            let target = req
                .payload
                .get("id")
                .and_then(|v| v.as_str())
                .and_then(|id| s.plugin_specs.iter().find(|p| p.id == id))
                .and_then(|p| Some((p.id.to_string(), p.install_rel_path.rsplit('/').next()?.to_string())));
            if s.capture_session.is_some() {
                s.last_error = Some("Stop recording before testing a model.".into());
            } else if let (Some((id, file)), None) = (target, &s.speech_testing) {
                s.speech_testing = Some(id.clone());
                let (p, use_gpu) = (proxy.clone(), s.config.speech_on_gpu);
                std::thread::spawn(move || {
                    let res = crate::speech_models::test_model(&file, use_gpu).map_err(|e| e.to_string());
                    let _ = p.send_event(UserEvent::SpeechTested(id, res));
                });
            }
            drop(s);
            push_state(webview, state);
        }
        // Leave an English-only model for one that knows the person's languages.
        "switch_multilingual_stt" => {
            let mut s = state.lock().unwrap();
            s.config.language = "auto".into();
            if s.config.provider == ProviderKind::LocalWhisper {
                let id = crate::speech_models::recommended(&s.config.spoken_languages).id;
                s.use_speech_model(id, proxy);
            } else {
                s.config.model = s.config.provider.default_model().to_string();
                let _ = save_config(&s.config);
                s.status_line = format!("Switched to {} (Auto-detect).", s.config.model);
            }
            drop(s);
            push_state(webview, state);
        }
        "export_markdown" => {
            let s = state.lock().unwrap();
            if let Some(id) = s.selected_meeting_id.as_deref() {
                if let Some(m) = s.meetings.iter().find(|m| m.id == id) {
                    let md = render_meeting_markdown(m);
                    let _ = save_meeting(m);
                    copy_and_report(window, webview, &md);
                }
            }
        }
        _ => {}
    }
}

fn seed_sample_week_core(state: &Arc<Mutex<CoreState>>) {
    let mut s = state.lock().unwrap();
    let now = chrono::Local::now();
    let today = now.date_naive();
    let offset = chrono::Datelike::weekday(&today).num_days_from_monday() as i64;
    let mon = today - chrono::Duration::days(offset);

    let samples = [
        (mon, 9, 30, 35, "Weekly Engineering Standup", vec![
            ("you", "Shipping Waffle v0.5 with native WebView2 Acrylic Glass UI today."),
            ("speaker_1", "Way cleaner than immediate-mode toolkits — feels like Granola + Raycast."),
            ("speaker_2", "And 98.6% bandwidth saved with FLAC + VAD silence gating."),
        ]),
        (mon + chrono::Duration::days(1), 11, 0, 45, "Product & OpenRouter Review", vec![
            ("speaker_1", "Having OpenRouter live model search right in Settings is super smooth."),
            ("you", "Plus local whisper.cpp now catches quiet laptop mic voices cleanly."),
        ]),
        (today, 14, 0, 50, "Customer Discovery — Acme", vec![
            ("speaker_1", "We want bot-free mic + speaker capture with our existing Claude & Codex plans."),
            ("you", "Waffle auto-detects those plans and adds cross-meeting BM25 memory in 1.2ms."),
        ]),
        (mon + chrono::Duration::days(3), 16, 0, 30, "Sprint Retro & Benchmarks", vec![
            ("you", "10 MB pure-Rust binary vs 180+ MB Electron apps."),
            ("speaker_1", "Ship it!"),
        ]),
    ];

    for (day, hour, min, dur_mins, title, lines) in samples {
        let naive = day.and_hms_opt(hour, min, 0).unwrap();
        let dt = naive.and_local_timezone(chrono::Local).single().unwrap_or(now);
        let mut m = Meeting::new(
            title.to_string(),
            "Groq",
            "whisper-large-v3-turbo",
            &s.config.local_user_name,
        );
        m.created_at = dt;
        m.duration_ms = dur_mins * 60_000;
        m.speakers.insert("speaker_1".into(), "Alex Chen".into());
        m.speakers.insert("speaker_2".into(), "Maya Patel".into());
        m.notes_markdown = format!("- Key notes for {}", title);
        for (i, (sp, txt)) in lines.into_iter().enumerate() {
            m.segments.push(TranscriptSegment {
                id: uuid::Uuid::new_v4().to_string()[..8].to_string(),
                start_ms: (i as u64) * 45_000 + 5_000,
                end_ms: (i as u64) * 45_000 + 38_000,
                channel: if sp == "you" { AudioChannel::Mic } else { AudioChannel::System },
                speaker_id: sp.to_string(),
                text: txt.to_string(),
                latency_ms: 240,
            });
        }
        let _ = save_meeting(&m);
        s.meetings.push(m);
    }
    s.meetings.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    s.selected_meeting_id = s.meetings.first().map(|m| m.id.clone());
    s.status_line = "Loaded sample week into Calendar.".into();
}

fn pretty_default_speaker(speaker_id: &str, local_name: &str) -> String {
    if speaker_id == "you" {
        return local_name.to_string();
    }
    if let Some(num) = speaker_id.strip_prefix("speaker_") {
        return format!("Speaker {}", num);
    }
    if let Some(num) = speaker_id.strip_prefix("room_") {
        return format!("Person {}", num);
    }
    if speaker_id == PENDING {
        return "Identifying…".into();
    }
    speaker_id.to_string()
}

#[cfg(test)]
mod tests {
    use super::should_commit_transcript;

    #[test]
    fn retranscription_never_discards_an_existing_transcript() {
        assert!(should_commit_transcript(true, 5, 10)); // success replaces
        assert!(!should_commit_transcript(true, 0, 10)); // empty result keeps old
        assert!(!should_commit_transcript(false, 5, 10)); // cancelled keeps old
        assert!(should_commit_transcript(false, 5, 0)); // nothing to protect: keep partial
        assert!(!should_commit_transcript(false, 0, 0));
    }
}
