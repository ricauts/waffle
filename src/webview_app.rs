//! Pure-Rust Native Windows Desktop Host (`tao` + `wry` WebView2 + Windows 11 Acrylic/Mica).
//!
//! Zero Electron, zero Node.js — embeds the modern minimalist Glass UI right inside `waffle.exe`
//! using Windows' built-in Edge WebView2 for razor-sharp DirectWrite typography & real frosted glass.

use crate::ai::{
    apply_memories_from_ai_output, build_ask_prompt, build_summary_prompt, fetch_openrouter_models,
    probe_connected_providers, run_ai_completion, strip_memory_tags_for_display,
    ConnectedProviderStatus, ModelOption,
};
use crate::audio::{list_audio_devices, AudioPipelineMessage, CaptureSession};
use crate::autodetect::{detect_active_meeting, set_keep_awake, DetectedMeeting};
use crate::benchmark::{current_process_rss_mb, render_benchmark_markdown, run_pipeline_benchmark, BenchmarkReport};
use crate::brand::{build_tao_window_icon, APP_NAME, APP_TAGLINE};
use crate::call_names::{CallNameWatcher, SpeakerNameTimeline};
use crate::config::{load_config, save_config};
use crate::echo_dedup::insert_with_echo_dedup;
use crate::glass::{apply_window_glass, set_window_rect_win32, GlassStyle};
use crate::ics::{fetch_ics_url, find_current_scheduled_event, load_ics_file, ScheduledEvent};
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
use crate::startup::{install_windows_app, is_run_at_startup, set_run_at_startup};
use crate::storage::{
    delete_meeting, load_all_meetings, meeting_dir, open_in_explorer, render_meeting_markdown,
    render_raw_transcript, save_meeting,
};
use crate::transcribe::{spawn_live_transcriber, spawn_wav_file_import};
use crate::tray::{TrayCommand, WaffleTray};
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
use wry::WebViewBuilder;

const INDEX_HTML: &str = include_str!("../ui/index.html");
const STYLES_CSS: &str = include_str!("../ui/styles.css");
const APP_JS: &str = include_str!("../ui/app.js");

fn build_embedded_html() -> String {
    INDEX_HTML
        .replace("/*__WAFFLE_TOKENS__*/", &crate::ui_kit::render_theme_tokens_css())
        .replace(
            "/*__WAFFLE_CSS__*/",
            &format!("{}\n{}", STYLES_CSS, crate::ui_kit::render_funky_components_css()),
        )
        .replace("/*__WAFFLE_JS__*/", APP_JS)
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
    PluginDl(DownloadUpdate),
    IcsResult(Result<Vec<ScheduledEvent>, String>),
    OpenRouterModels(Result<Vec<ModelOption>, String>),
    AiFinished(Result<AiDone, String>),
    UpdateChecked(Result<UpdateInfo, String>, bool),
    UpdateInstallDone(Result<(), String>),
}

#[derive(Debug)]
struct AiDone {
    output_markdown: String,
    extracted_raw: String,
    provider_label: String,
    latency_ms: u64,
    meeting_id: Option<String>,
    meeting_title: Option<String>,
    is_summary: bool,
}

#[derive(Serialize)]
struct PluginView {
    id: String,
    name: String,
    category: String,
    size_label: String,
    description: String,
    install_rel_path: String,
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
    detail: String,
}

struct CoreState {
    rt: tokio::runtime::Runtime,
    config: AppConfig,
    devices: AudioDeviceList,
    window_mode: String, // "mini" | "dashboard"
    is_maximized: bool,
    allow_exit: bool,

    meetings: Vec<Meeting>,
    selected_meeting_id: Option<String>,
    recording_meeting_id: Option<String>,
    recording_started_for_call: bool,

    scheduled_events: Vec<ScheduledEvent>,
    ics_syncing: bool,

    memory_vault: MemoryVault,
    connected_providers: Vec<ConnectedProviderStatus>,
    openrouter_models: Vec<ModelOption>,
    openrouter_loading: bool,

    ai_busy: bool,
    ask_answer: String,
    ask_meta: String,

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
        let devices = list_audio_devices();
        let mut meetings = load_all_meetings();
        if meetings.is_empty() {
            meetings.push(Meeting::new(
                "Untitled Meeting".to_string(),
                config.provider.short_label(),
                config.active_model(),
                &config.local_user_name,
            ));
        }
        let selected_meeting_id = meetings.first().map(|m| m.id.clone());
        let connected_providers = probe_connected_providers(&config);
        let auto_detect_enabled = Arc::new(AtomicBool::new(config.auto_detect_meetings));
        let run_at_startup = is_run_at_startup();
        let installed_target = install_dir().join("waffle.exe");
        let is_installed_app = installed_target.exists();
        let data_dir = app_data_dir().display().to_string();
        let install_exe_path = installed_target.display().to_string();

        Self {
            rt,
            config,
            devices,
            window_mode: if start_mini { "mini" } else { "dashboard" }.to_string(),
            is_maximized: false,
            allow_exit: false,
            meetings,
            selected_meeting_id,
            recording_meeting_id: None,
            recording_started_for_call: false,
            scheduled_events: Vec::new(),
            ics_syncing: false,
            memory_vault: MemoryVault::load(),
            connected_providers,
            openrouter_models: default_openrouter_models(),
            openrouter_loading: false,
            ai_busy: false,
            ask_answer: String::new(),
            ask_meta: String::new(),
            plugin_specs: plugin_catalog(),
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

    fn selected_meeting_mut(&mut self) -> Option<&mut Meeting> {
        let id = self.selected_meeting_id.as_deref()?;
        self.meetings.iter_mut().find(|m| m.id == id)
    }

    fn meeting_by_id_mut(&mut self, id: &str) -> Option<&mut Meeting> {
        self.meetings.iter_mut().find(|m| m.id == id)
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
                detail: p.detail.clone(),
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
                    "category": p.category(),
                    "default_model": p.default_model(),
                    "models": curated_models_for_ai(*p),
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

        json!({
            "window_mode": self.window_mode,
            "is_maximized": self.is_maximized,
            "config": self.config,
            "devices": self.devices,
            "meetings": self.meetings,
            "selected_meeting_id": self.selected_meeting_id,
            "recording_meeting_id": self.recording_meeting_id,
            "is_recording": is_recording,
            "is_paused": is_paused,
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
            "memory_entries": self.memory_vault.entries,
            "plugins": plugins,
            "connected_providers": providers,
            "stt_providers": stt_providers,
            "ai_providers": ai_providers,
            "summary_templates": templates,
            "openrouter_models": self.openrouter_models,
            "openrouter_loading": self.openrouter_loading,
            "ai_busy": self.ai_busy,
            "ask_answer": self.ask_answer,
            "ask_meta": self.ask_meta,
            "status_line": self.status_line,
            "last_error": self.last_error,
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

fn default_openrouter_models() -> Vec<ModelOption> {
    vec![
        ModelOption { id: "anthropic/claude-sonnet-4.6".into(), name: "Claude Sonnet 4.6".into(), pricing: "$3.00/1M".into() },
        ModelOption { id: "anthropic/claude-haiku-4.5".into(), name: "Claude Haiku 4.5".into(), pricing: "$0.80/1M".into() },
        ModelOption { id: "openai/gpt-4o-mini".into(), name: "OpenAI GPT-4o Mini".into(), pricing: "$0.15/1M".into() },
        ModelOption { id: "openai/gpt-4.1-mini".into(), name: "OpenAI GPT-4.1 Mini".into(), pricing: "$0.40/1M".into() },
        ModelOption { id: "google/gemini-2.5-flash".into(), name: "Google Gemini 2.5 Flash".into(), pricing: "$0.15/1M".into() },
        ModelOption { id: "google/gemini-2.5-pro".into(), name: "Google Gemini 2.5 Pro".into(), pricing: "$1.25/1M".into() },
        ModelOption { id: "deepseek/deepseek-chat-v3-0324".into(), name: "DeepSeek V3".into(), pricing: "$0.27/1M".into() },
        ModelOption { id: "meta-llama/llama-3.3-70b-instruct".into(), name: "Llama 3.3 70B Instruct".into(), pricing: "$0.12/1M".into() },
    ]
}

fn curated_models_for_ai(kind: AiProviderKind) -> Vec<&'static str> {
    match kind {
        AiProviderKind::ClaudeSubscription => vec!["sonnet", "opus", "haiku"],
        AiProviderKind::CodexSubscription => vec!["", "gpt-5.4", "gpt-5.3-codex", "o4-mini"],
        AiProviderKind::AntigravitySubscription => vec!["", "gemini-2.5-pro", "gemini-2.5-flash"],
        AiProviderKind::GeminiCliSubscription => vec!["", "gemini-2.5-pro", "gemini-2.5-flash"],
        AiProviderKind::OpenRouterApi => vec![
            "anthropic/claude-sonnet-4.6",
            "openai/gpt-4o-mini",
            "google/gemini-2.5-flash",
            "deepseek/deepseek-chat-v3-0324",
            "meta-llama/llama-3.3-70b-instruct",
        ],
        AiProviderKind::OpenAiApi => vec!["gpt-4o-mini", "gpt-4.1-mini", "gpt-4o"],
        AiProviderKind::AnthropicApi => vec!["claude-sonnet-4-6", "claude-haiku-4-5"],
        AiProviderKind::GroqLlmApi => vec!["llama-3.3-70b-versatile", "llama-3.1-8b-instant"],
        AiProviderKind::GeminiApi => vec!["gemini-2.5-flash", "gemini-2.5-pro"],
        AiProviderKind::CustomOpenAiLlm => vec!["gpt-4o-mini"],
        AiProviderKind::LocalLlamaCpp => vec![
            "Qwen2.5-1.5B-Instruct-Q4_K_M.gguf",
            "Qwen2.5-3B-Instruct-Q4_K_M.gguf",
        ],
        AiProviderKind::OllamaLocal => vec!["llama3.2", "qwen2.5:3b", "mistral"],
        AiProviderKind::LmStudioLocal => vec!["local-model"],
    }
}

pub fn run_desktop_app(launch_mini: bool) -> anyhow::Result<()> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let state = Arc::new(Mutex::new(CoreState::new(launch_mini)));
    let initial_dark = state.lock().unwrap().config.dark_mode;

    let mut wb = WindowBuilder::new()
        .with_title(format!("{} — {}", APP_NAME, APP_TAGLINE))
        .with_transparent(true)
        .with_decorations(false)
        .with_resizable(true);

    if let Some(icon) = build_tao_window_icon() {
        wb = wb.with_window_icon(Some(icon));
    }

    if launch_mini {
        wb = wb
            .with_inner_size(LogicalSize::new(392.0, 62.0))
            .with_min_inner_size(LogicalSize::new(392.0, 62.0))
            .with_max_inner_size(LogicalSize::new(392.0, 62.0))
            .with_resizable(false)
            .with_always_on_top(true);
    } else {
        wb = wb
            .with_inner_size(LogicalSize::new(1240.0, 800.0))
            .with_min_inner_size(LogicalSize::new(900.0, 600.0));
    }

    let window = wb.build(&event_loop)?;
    if launch_mini {
        position_nano_pill(&window, true);
    }
    apply_window_glass(
        &window,
        if launch_mini {
            GlassStyle::PopoverAcrylic
        } else {
            GlassStyle::DashboardMica
        },
        initial_dark,
    );

    // System tray wired straight into the tao EventLoopProxy (instant wakeup, zero polling!)
    let tray_proxy = proxy.clone();
    let _tray = WaffleTray::init(move |cmd| {
        let _ = tray_proxy.send_event(UserEvent::Tray(cmd));
    });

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

    // Silent background check for newer Waffle GitHub releases on startup
    {
        let p = proxy.clone();
        state.lock().unwrap().rt.spawn(async move {
            let res = check_for_updates().await.map_err(|e| e.to_string());
            let _ = p.send_event(UserEvent::UpdateChecked(res, false));
        });
    }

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

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                let minimize_tray = {
                    let s = state.lock().unwrap();
                    s.config.minimize_to_tray_on_close && !s.allow_exit && _tray.is_some()
                };
                if minimize_tray {
                    window.set_visible(false);
                } else {
                    stop_recording_core(&state);
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(user_ev) => match user_ev {
                UserEvent::EvalJs(script) => {
                    let _ = webview.evaluate_script(&script);
                }
                UserEvent::PushFullState => {
                    push_state(&webview, &state);
                }
                UserEvent::Tray(cmd) => {
                    handle_tray_command(cmd, &window, &state, &proxy, control_flow);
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
                        other => {
                            apply_pipeline_event(&state, other);
                            push_state(&webview, &state);
                        }
                    }
                }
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
                                s.plugin_progress
                                    .insert(plugin_id, (downloaded_bytes, total_bytes, stage));
                            }
                            DownloadUpdate::Finished { plugin_id, message } => {
                                s.plugin_progress.remove(&plugin_id);
                                s.connected_providers = probe_connected_providers(&s.config);
                                s.status_line = message;
                            }
                            DownloadUpdate::Failed { plugin_id, error } => {
                                s.plugin_progress.remove(&plugin_id);
                                s.last_error = Some(format!("Plugin '{}' failed: {}", plugin_id, error));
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
                UserEvent::OpenRouterModels(res) => {
                    {
                        let mut s = state.lock().unwrap();
                        s.openrouter_loading = false;
                        match res {
                            Ok(models) => {
                                let n = models.len();
                                s.openrouter_models = models;
                                s.status_line = format!("Loaded {} live OpenRouter models.", n);
                            }
                            Err(e) => s.last_error = Some(format!("OpenRouter models error: {}", e)),
                        }
                    }
                    push_state(&webview, &state);
                }
                UserEvent::AiFinished(res) => {
                    {
                        let mut s = state.lock().unwrap();
                        s.ai_busy = false;
                        match res {
                            Ok(done) => {
                                if done.is_summary {
                                    let added = if s.config.auto_extract_memory_on_summary {
                                        let n = apply_memories_from_ai_output(
                                            &done.extracted_raw,
                                            &mut s.memory_vault,
                                            done.meeting_id.clone(),
                                            done.meeting_title.clone(),
                                        );
                                        if n > 0 {
                                            let _ = s.memory_vault.save();
                                        }
                                        n
                                    } else {
                                        0
                                    };
                                    if let Some(mid) = &done.meeting_id {
                                        if let Some(m) = s.meeting_by_id_mut(mid) {
                                            m.ai_summary = done.output_markdown.clone();
                                            m.ai_summary_provider = done.provider_label.clone();
                                            let _ = save_meeting(m);
                                        }
                                    }
                                    s.status_line = format!(
                                        "Summary ready ({:.1}s · +{} memories)",
                                        done.latency_ms as f64 / 1000.0,
                                        added
                                    );
                                } else {
                                    s.ask_answer = done.output_markdown;
                                    s.ask_meta = format!(
                                        "{} · {:.1}s",
                                        done.provider_label,
                                        done.latency_ms as f64 / 1000.0
                                    );
                                    s.status_line = s.ask_meta.clone();
                                }
                            }
                            Err(e) => s.last_error = Some(format!("AI error: {}", e)),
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
                                if info.update_available {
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
    let phys_w = (392.0 * scale).round() as i32;
    let phys_h = (62.0 * scale).round() as i32;
    let (x, y) = if let Some(mon) = window.current_monitor().or_else(|| window.primary_monitor()) {
        let sz = mon.size();
        let pos = mon.position();
        // Float cleanly at top-center (Dynamic Island style), draggable anywhere
        let cx = pos.x + ((sz.width as i32 - phys_w) / 2).max(16);
        let cy = pos.y + (18.0 * scale).round() as i32;
        (cx, cy)
    } else {
        (420, 24)
    };
    set_window_rect_win32(window, x, y, phys_w, phys_h, true, steal_focus);
}

fn switch_window_mode(
    window: &Window,
    state: &Arc<Mutex<CoreState>>,
    mode: &str,
    steal_focus: bool,
) {
    let dark = {
        let mut s = state.lock().unwrap();
        s.window_mode = mode.to_string();
        if mode == "mini" {
            s.is_maximized = false;
        }
        s.config.dark_mode
    };

    window.set_visible(true);
    window.set_minimized(false);

    if mode == "mini" {
        window.set_maximized(false);
        window.set_resizable(false);
        window.set_always_on_top(true);
        window.set_min_inner_size(Some(LogicalSize::new(392.0, 62.0)));
        window.set_max_inner_size(Some(LogicalSize::new(392.0, 62.0)));
        window.set_inner_size(LogicalSize::new(392.0, 62.0));
        position_nano_pill(window, steal_focus);
        apply_window_glass(window, GlassStyle::PopoverAcrylic, dark);
    } else {
        window.set_always_on_top(false);
        window.set_resizable(true);
        window.set_max_inner_size::<LogicalSize<f64>>(None);
        window.set_min_inner_size(Some(LogicalSize::new(900.0, 600.0)));
        let scale = window.scale_factor();
        let phys_w = (1220.0 * scale).round() as i32;
        let phys_h = (780.0 * scale).round() as i32;
        let (x, y) = if let Some(mon) = window.current_monitor().or_else(|| window.primary_monitor()) {
            let sz = mon.size();
            let pos = mon.position();
            let cx = pos.x + ((sz.width as i32 - phys_w) / 2).max(20);
            let cy = pos.y + ((sz.height as i32 - phys_h) / 2).max(20);
            (cx, cy)
        } else {
            (80, 60)
        };
        window.set_inner_size(LogicalSize::new(1220.0, 780.0));
        set_window_rect_win32(window, x, y, phys_w, phys_h, false, steal_focus);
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

fn start_recording_core(state: &Arc<Mutex<CoreState>>, proxy: &EventLoopProxy<UserEvent>) {
    let mut s = state.lock().unwrap();
    if s.capture_session.is_some() {
        return;
    }

    let active_ics = find_current_scheduled_event(&s.scheduled_events).cloned();
    let started_for_call = s.detected_banner.is_some();

    let needs_new = s
        .selected_meeting_id
        .as_deref()
        .and_then(|id| s.meetings.iter().find(|m| m.id == id))
        .map(|m| !m.segments.is_empty() && m.duration_ms > 0)
        .unwrap_or(true);

    if needs_new {
        let title = if let Some(ev) = &active_ics {
            ev.title.clone()
        } else if let Some(d) = &s.detected_banner {
            format!("{} — {}", d.app_name, chrono::Local::now().format("%H:%M"))
        } else {
            format!("Meeting {}", chrono::Local::now().format("%b %d, %H:%M"))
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
    }

    s.recording_meeting_id = Some(target_id);
    s.recording_started_for_call = started_for_call;
    s.detected_banner = None;
    s.last_error = None;
    s.interim_by_channel.clear();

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
            spawn_live_transcriber(&s.rt, s.config.clone(), audio_rx, ui_tx);
            let p_fwd = proxy.clone();
            s.rt.spawn(async move {
                while let Some(ev) = ui_rx.recv().await {
                    let _ = p_fwd.send_event(UserEvent::PipelineEv(ev));
                }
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
        PipelineEvent::Error(err) => s.last_error = Some(err),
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
            let mut s = state.lock().unwrap();
            s.is_maximized = !s.is_maximized;
            window.set_maximized(s.is_maximized);
            drop(s);
            push_state(webview, state);
        }
        "hide_to_tray" => window.set_visible(false),
        "quit_app" => {
            stop_recording_core(state);
            state.lock().unwrap().allow_exit = true;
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
                    GlassStyle::PopoverAcrylic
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
                        format!("Meeting {}", chrono::Local::now().format("%b %d, %H:%M"))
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
                if s.capture_session.is_none() {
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
                let m = Meeting::new(
                    title,
                    s.config.provider.short_label(),
                    s.config.active_model(),
                    &s.config.local_user_name,
                );
                let id = m.id.clone();
                s.meetings.insert(0, m);
                s.selected_meeting_id = Some(id.clone());
                s.recording_meeting_id = Some(id);
                let (ui_tx, mut ui_rx) = mpsc::unbounded_channel();
                spawn_wav_file_import(&s.rt, path, s.config.clone(), ui_tx);
                let p_fwd = proxy.clone();
                s.rt.spawn(async move {
                    while let Some(ev) = ui_rx.recv().await {
                        let _ = p_fwd.send_event(UserEvent::PipelineEv(ev));
                    }
                });
            }
            push_state(webview, state);
        }
        "retranscribe_saved_audio" => {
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
                .map(|m| (m.id.clone(), meeting_dir(m).join("audio").join("mixed.wav")));
            if let Some((mid, wav_path)) = target {
                if wav_path.exists() {
                    let prov_lbl = s.config.provider.short_label().to_string();
                    let mod_lbl = s.config.active_model().to_string();
                    if let Some(m) = s.meeting_by_id_mut(&mid) {
                        m.segments.clear();
                        m.provider_used = prov_lbl;
                        m.model_used = mod_lbl;
                    }
                    s.recording_meeting_id = Some(mid);
                    let (ui_tx, mut ui_rx) = mpsc::unbounded_channel();
                    spawn_wav_file_import(&s.rt, wav_path, s.config.clone(), ui_tx);
                    let p_fwd = proxy.clone();
                    s.rt.spawn(async move {
                        while let Some(ev) = ui_rx.recv().await {
                            let _ = p_fwd.send_event(UserEvent::PipelineEv(ev));
                        }
                    });
                } else {
                    s.last_error = Some("No saved audio/mixed.wav found for this meeting.".into());
                }
            }
            drop(s);
            push_state(webview, state);
        }
        "save_config" => {
            if let Ok(new_cfg) = serde_json::from_value::<AppConfig>(req.payload.clone()) {
                let mut s = state.lock().unwrap();
                let dark_changed = s.config.dark_mode != new_cfg.dark_mode;
                s.auto_detect_enabled
                    .store(new_cfg.auto_detect_meetings, Ordering::Relaxed);
                s.config = new_cfg;
                let _ = save_config(&s.config);
                s.status_line = "Settings saved".into();
                let mode = s.window_mode.clone();
                let dark = s.config.dark_mode;
                drop(s);
                if dark_changed {
                    apply_window_glass(
                        window,
                        if mode == "mini" {
                            GlassStyle::PopoverAcrylic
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
            state.lock().unwrap().devices = list_audio_devices();
            push_state(webview, state);
        }
        "rescan_providers" => {
            {
                let mut s = state.lock().unwrap();
                s.connected_providers = probe_connected_providers(&s.config);
                s.status_line = "Rescanned connected subscriptions & local runtimes.".into();
            }
            push_state(webview, state);
        }
        "fetch_openrouter_models" => {
            let mut s = state.lock().unwrap();
            let key = s.config.openrouter_api_key.clone();
            s.openrouter_loading = true;
            s.status_line = "Fetching OpenRouter model catalog...".into();
            let p = proxy.clone();
            s.rt.spawn(async move {
                let res = fetch_openrouter_models(&key).await.map_err(|e| e.to_string());
                let _ = p.send_event(UserEvent::OpenRouterModels(res));
            });
            drop(s);
            push_state(webview, state);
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
                let q = format!("{} {}", meeting.title, meeting.notes_markdown);
                s.memory_vault
                    .build_context_block(&q, &s.meetings, Some(&meeting.id))
            } else {
                String::new()
            };
            let (sys, usr) = build_summary_prompt(
                &meeting,
                s.config.default_summary_template,
                &mem_ctx,
                s.config.auto_extract_memory_on_summary,
            );
            let cfg = s.config.clone();
            let label = format!(
                "{} ({})",
                cfg.ai_provider.label(),
                if cfg.active_ai_model().is_empty() {
                    "default".into()
                } else {
                    cfg.active_ai_model()
                }
            );
            s.ai_busy = true;
            s.last_error = None;
            s.status_line = format!("Generating summary via {}...", label);
            let p = proxy.clone();
            s.rt.spawn(async move {
                let res = run_ai_completion(&cfg, &sys, &usr)
                    .await
                    .map(|(raw, lat)| AiDone {
                        output_markdown: strip_memory_tags_for_display(&raw),
                        extracted_raw: raw,
                        provider_label: label,
                        latency_ms: lat,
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
            let all_meetings = req
                .payload
                .get("all_meetings")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if question.is_empty() {
                return;
            }
            let mut s = state.lock().unwrap();
            if s.ai_busy {
                return;
            }
            let current = s
                .selected_meeting_id
                .as_deref()
                .and_then(|id| s.meetings.iter().find(|m| m.id == id));
            let (sys, usr) = build_ask_prompt(
                &question,
                current,
                &s.meetings,
                &s.memory_vault,
                all_meetings,
            );
            let cfg = s.config.clone();
            let label = cfg.ai_provider.label().to_string();
            s.ai_busy = true;
            s.last_error = None;
            s.status_line = format!("Asking {}...", label);
            let p = proxy.clone();
            s.rt.spawn(async move {
                let res = run_ai_completion(&cfg, &sys, &usr)
                    .await
                    .map(|(raw, lat)| AiDone {
                        output_markdown: raw.clone(),
                        extracted_raw: raw,
                        provider_label: label,
                        latency_ms: lat,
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
        "add_memory" => {
            let kind: MemoryKind = req
                .payload
                .get("kind")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or(MemoryKind::Fact);
            let subject = req
                .payload
                .get("subject")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let content = req
                .payload
                .get("content")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if !content.trim().is_empty() {
                let mut s = state.lock().unwrap();
                let subj = if subject.trim().is_empty() {
                    kind.label().to_string()
                } else {
                    subject
                };
                s.memory_vault
                    .add_entry(kind, subj, content, None, Some("Manual".into()));
                let _ = s.memory_vault.save();
            }
            push_state(webview, state);
        }
        "toggle_memory_done" => {
            if let Some(id) = req.payload.get("id").and_then(|v| v.as_str()) {
                let mut s = state.lock().unwrap();
                if let Some(e) = s.memory_vault.entries.iter_mut().find(|e| e.id == id) {
                    e.completed = !e.completed;
                }
                let _ = s.memory_vault.save();
            }
            push_state(webview, state);
        }
        "delete_memory" => {
            if let Some(id) = req.payload.get("id").and_then(|v| v.as_str()) {
                let mut s = state.lock().unwrap();
                s.memory_vault.entries.retain(|e| e.id != id);
                let _ = s.memory_vault.save();
            }
            push_state(webview, state);
        }
        "download_plugin" => {
            if let Some(pid) = req.payload.get("id").and_then(|v| v.as_str()) {
                let mut s = state.lock().unwrap();
                if let Some(spec) = s.plugin_specs.iter().find(|p| p.id == pid).cloned() {
                    s.plugin_progress
                        .insert(pid.to_string(), (0, None, "Starting download...".into()));
                    let (tx, rx) = std::sync::mpsc::channel();
                    spawn_plugin_download(&s.rt, spec, tx);
                    let p_fwd = proxy.clone();
                    std::thread::spawn(move || {
                        while let Ok(u) = rx.recv() {
                            let done = matches!(
                                u,
                                DownloadUpdate::Finished { .. } | DownloadUpdate::Failed { .. }
                            );
                            let _ = p_fwd.send_event(UserEvent::PluginDl(u));
                            if done {
                                break;
                            }
                        }
                    });
                }
            }
            push_state(webview, state);
        }
        "remove_plugin" => {
            if let Some(pid) = req.payload.get("id").and_then(|v| v.as_str()) {
                let mut s = state.lock().unwrap();
                if let Some(spec) = s.plugin_specs.iter().find(|p| p.id == pid).cloned() {
                    let _ = delete_plugin(&spec);
                    s.status_line = format!("Removed {}", spec.name);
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
                        crate::plugins::PluginCategory::LocalSpeechModel => {
                            s.config.provider = ProviderKind::LocalWhisper;
                            s.config.model = fname;
                            let _ = save_config(&s.config);
                            s.status_line = format!("Switched transcription to {}", spec.name);
                        }
                        crate::plugins::PluginCategory::LocalLlmModel => {
                            s.config.ai_provider = AiProviderKind::LocalLlamaCpp;
                            s.config.ai_model = fname;
                            let _ = save_config(&s.config);
                            s.status_line = format!("Switched AI summaries to {}", spec.name);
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
            let _ = std::fs::write(
                app_data_dir().join("BENCHMARKS.md"),
                render_benchmark_markdown(&report),
            );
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
            if let Some(url) = dl_url {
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
        "quick_setup_offline_whisper" => {
            let mut s = state.lock().unwrap();
            s.config.provider = ProviderKind::LocalWhisper;
            s.config.model = "ggml-base.en.bin".into();
            let _ = save_config(&s.config);

            let mut queued = 0usize;
            for pid in ["whisper-cpp-engine", "whisper-base-en"] {
                if let Some(spec) = s.plugin_specs.iter().find(|p| p.id == pid).cloned() {
                    if !is_plugin_installed(&spec) && !s.plugin_progress.contains_key(pid) {
                        queued += 1;
                        s.plugin_progress
                            .insert(pid.to_string(), (0, None, "Starting download...".into()));
                        let (tx, rx) = std::sync::mpsc::channel();
                        spawn_plugin_download(&s.rt, spec, tx);
                        let p_fwd = proxy.clone();
                        std::thread::spawn(move || {
                            while let Ok(u) = rx.recv() {
                                let done = matches!(
                                    u,
                                    DownloadUpdate::Finished { .. } | DownloadUpdate::Failed { .. }
                                );
                                let _ = p_fwd.send_event(UserEvent::PluginDl(u));
                                if done {
                                    break;
                                }
                            }
                        });
                    }
                }
            }
            s.status_line = if queued > 0 {
                "Downloading free offline Whisper engine + model (~153 MB)...".into()
            } else {
                "Offline Local Whisper is ready — click Record!".into()
            };
            drop(s);
            push_state(webview, state);
        }
        "export_markdown" => {
            let s = state.lock().unwrap();
            if let Some(id) = s.selected_meeting_id.as_deref() {
                if let Some(m) = s.meetings.iter().find(|m| m.id == id) {
                    let md = render_meeting_markdown(m);
                    let raw = render_raw_transcript(m, true);
                    let _ = save_meeting(m);
                    let js = format!(
                        "window.__waffleCopied && window.__waffleCopied({},{});",
                        serde_json::to_string(&md).unwrap_or_default(),
                        serde_json::to_string(&raw).unwrap_or_default()
                    );
                    let _ = webview.evaluate_script(&js);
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
        return format!("Room Speaker {}", num);
    }
    speaker_id.to_string()
}
