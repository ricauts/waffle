//! Waffle v0.4 — Modern Minimalist Glass UI (Linear / Raycast / Granola / Zed inspired).
//!
//! - True Windows 11 translucent Acrylic frosted glass **Mini Recorder Popover** (borderless, draggable, live 24-bar waveform)
//! - Clean custom-chrome **Waffle Dashboard** with **Warm Paper (Light)** & **Obsidian Glass (Dark)** themes
//! - Native Windows 11 typography (`Segoe UI` + `Cascadia Mono`), Lucide-style vector icons, smooth pill toggles & segmented controls

use crate::ai::{
    apply_memories_from_ai_output, build_ask_prompt, build_summary_prompt, probe_connected_providers,
    run_ai_completion, strip_memory_tags_for_display, AiTaskResult, ConnectedProviderStatus,
};
use crate::audio::{list_audio_devices, AudioPipelineMessage, CaptureSession};
use crate::autodetect::{detect_active_meeting, set_keep_awake, DetectedMeeting};
use crate::benchmark::{
    current_process_rss_mb, render_benchmark_markdown, run_pipeline_benchmark, BenchmarkReport,
};
use crate::brand::{paint_waffle_logo, APP_NAME, APP_TAGLINE};
use crate::calendar::{render_teams_calendar, CalendarAction, CalendarState};
use crate::call_names::{CallNameWatcher, SpeakerNameTimeline};
use crate::config::{load_config, save_config};
use crate::design::{
    apply_modern_style, card_frame, ghost_icon_button, install_modern_fonts, nav_item, paint_icon,
    paint_live_waveform, pill_toggle, segmented_tabs, speaker_avatar, Icon, ThemePalette,
};
use crate::echo_dedup::insert_with_echo_dedup;
use crate::glass::{GlassStyle, NativeWindowHandle};
use crate::ics::{fetch_ics_url, find_current_scheduled_event, load_ics_file, ScheduledEvent};
use crate::memory::{MemoryKind, MemoryVault};
use crate::models::{
    format_timestamp, AiProviderKind, AppConfig, AudioChannel, AudioDeviceList, CaptureMode,
    Meeting, PipelineEvent, ProviderKind, SummaryTemplate, TranscriptSegment,
};
use crate::plugins::{
    delete_plugin, is_plugin_installed, plugin_catalog, spawn_plugin_download, DownloadUpdate,
    PluginCategory, PluginSpec,
};
use crate::storage::{
    collect_active_speakers, delete_meeting, load_all_meetings, meeting_dir, open_in_explorer,
    render_meeting_markdown, render_raw_transcript, save_meeting,
};
use crate::transcribe::{spawn_live_transcriber, spawn_wav_file_import};
use crate::tray::{TrayCommand, WaffleTray};
use egui::{
    Color32, CornerRadius, FontId, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2,
    ViewportCommand, WindowLevel,
};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc as std_mpsc, Arc};
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
enum CallWatchEvent {
    CallDetected(DetectedMeeting),
    CallEnded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowMode {
    MiniPopup,
    Dashboard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SidebarView {
    Meetings,
    Calendar,
    Memory,
    Plugins,
    Settings,
    Benchmarks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkspaceTab {
    DocumentAndNotes,
    AiSummary,
    RawTranscript,
    Efficiency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    AiAndPlans,
    SpeechAndKeys,
    AudioAndAuto,
}

pub struct TranscribeApp {
    rt: tokio::runtime::Runtime,
    config: AppConfig,
    devices: AudioDeviceList,

    native_window: Option<NativeWindowHandle>,
    window_mode: WindowMode,
    is_maximized: bool,
    allow_exit: bool,
    _tray: Option<WaffleTray>,
    tray_rx: Option<std_mpsc::Receiver<TrayCommand>>,

    // Background WASAPI mic-session meeting detector + auto-stop
    auto_detect_enabled: Arc<AtomicBool>,
    call_watch_rx: std_mpsc::Receiver<CallWatchEvent>,
    detected_meeting_banner: Option<DetectedMeeting>,
    last_dismissed_window: Option<String>,
    recording_started_for_call: bool,

    // Real speaker names via Windows UI Automation
    speaker_timeline: Arc<SpeakerNameTimeline>,
    call_name_watcher: Option<CallNameWatcher>,

    // Synced `.ics` calendar events
    scheduled_events: Vec<ScheduledEvent>,
    ics_rx: Option<std_mpsc::Receiver<Result<Vec<ScheduledEvent>, String>>>,
    ics_syncing: bool,

    // AI Summary, Q&A, Connected Plans, Memory Vault & Downloadable Plugins
    memory_vault: MemoryVault,
    memory_search: String,
    new_mem_kind: MemoryKind,
    new_mem_subject: String,
    new_mem_content: String,

    connected_providers: Vec<ConnectedProviderStatus>,
    ai_busy: bool,
    ai_rx: Option<std_mpsc::Receiver<Result<AiTaskResult, String>>>,
    ask_input: String,
    ask_all_meetings: bool,
    ask_answer: String,
    ask_meta: String,

    plugin_catalog: Vec<PluginSpec>,
    plugin_dl_tx: std_mpsc::Sender<DownloadUpdate>,
    plugin_dl_rx: std_mpsc::Receiver<DownloadUpdate>,
    plugin_progress: BTreeMap<String, (u64, Option<u64>, String)>,

    meetings: Vec<Meeting>,
    selected_meeting_idx: Option<usize>,
    search_query: String,

    sidebar_view: SidebarView,
    workspace_tab: WorkspaceTab,
    settings_tab: SettingsTab,
    calendar_state: CalendarState,
    raw_include_timestamps: bool,
    show_api_keys: bool,

    // Active recording state + rolling 24-bar waveform history
    capture_session: Option<CaptureSession>,
    ui_rx: Option<mpsc::UnboundedReceiver<PipelineEvent>>,
    mic_rms: f32,
    system_rms: f32,
    mic_speaking: bool,
    system_speaking: bool,
    mic_wave: VecDeque<f32>,
    sys_wave: VecDeque<f32>,
    interim_by_channel: BTreeMap<String, (String, String)>,

    // Speaker renaming inline editor
    renaming_speaker_id: Option<String>,
    rename_draft: String,

    status_line: String,
    last_error: Option<String>,
    benchmark_report: Option<BenchmarkReport>,
}

impl TranscribeApp {
    pub fn new(cc: &eframe::CreationContext<'_>, start_mini: bool) -> Self {
        install_modern_fonts(&cc.egui_ctx);

        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(4)
            .build()
            .expect("failed to start tokio runtime");

        let config = load_config();
        let palette = ThemePalette::for_mode(config.dark_mode);
        apply_modern_style(&cc.egui_ctx, &palette);

        let native_window = NativeWindowHandle::from_creation_context(cc);
        if let Some(nw) = native_window {
            nw.apply_glass(
                if start_mini {
                    GlassStyle::PopoverAcrylic
                } else {
                    GlassStyle::DashboardMica
                },
                config.dark_mode,
            );
        }

        let devices = list_audio_devices();
        let mut meetings = load_all_meetings();
        if meetings.is_empty() {
            let m = Meeting::new(
                "Untitled Meeting".to_string(),
                config.provider.short_label(),
                config.active_model(),
                &config.local_user_name,
            );
            meetings.push(m);
        }

        let (tray_handle, tray_rx) = match WaffleTray::init(cc.egui_ctx.clone()) {
            Some((t, rx)) => (Some(t), Some(rx)),
            None => (None, None),
        };

        let auto_detect_enabled = Arc::new(AtomicBool::new(config.auto_detect_meetings));
        let (call_watch_tx, call_watch_rx) = std_mpsc::channel::<CallWatchEvent>();
        {
            let flag = auto_detect_enabled.clone();
            let ctx = cc.egui_ctx.clone();
            std::thread::spawn(move || {
                let mut active_call_key: Option<String> = None;
                let mut absence_streak: u32 = 0;
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    if !flag.load(Ordering::Relaxed) {
                        continue;
                    }
                    if let Some(found) = detect_active_meeting() {
                        absence_streak = 0;
                        let key = format!("{}::{}", found.app_name, found.window_title);
                        if active_call_key.as_deref() != Some(key.as_str()) {
                            active_call_key = Some(key);
                            let _ = call_watch_tx.send(CallWatchEvent::CallDetected(found));
                            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                            ctx.request_repaint();
                        }
                    } else if active_call_key.is_some() {
                        absence_streak += 1;
                        if absence_streak >= 4 {
                            active_call_key = None;
                            absence_streak = 0;
                            let _ = call_watch_tx.send(CallWatchEvent::CallEnded);
                            ctx.request_repaint();
                        }
                    }
                }
            });
        }

        let connected_providers = probe_connected_providers(&config);
        let memory_vault = MemoryVault::load();
        let (plugin_dl_tx, plugin_dl_rx) = std_mpsc::channel();

        let mut app = Self {
            rt,
            config,
            devices,
            native_window,
            window_mode: if start_mini {
                WindowMode::MiniPopup
            } else {
                WindowMode::Dashboard
            },
            is_maximized: false,
            allow_exit: false,
            _tray: tray_handle,
            tray_rx,
            auto_detect_enabled,
            call_watch_rx,
            detected_meeting_banner: None,
            last_dismissed_window: None,
            recording_started_for_call: false,
            speaker_timeline: SpeakerNameTimeline::new(),
            call_name_watcher: None,
            scheduled_events: Vec::new(),
            ics_rx: None,
            ics_syncing: false,
            memory_vault,
            memory_search: String::new(),
            new_mem_kind: MemoryKind::Fact,
            new_mem_subject: String::new(),
            new_mem_content: String::new(),
            connected_providers,
            ai_busy: false,
            ai_rx: None,
            ask_input: String::new(),
            ask_all_meetings: false,
            ask_answer: String::new(),
            ask_meta: String::new(),
            plugin_catalog: plugin_catalog(),
            plugin_dl_tx,
            plugin_dl_rx,
            plugin_progress: BTreeMap::new(),
            meetings,
            selected_meeting_idx: Some(0),
            search_query: String::new(),
            sidebar_view: SidebarView::Meetings,
            workspace_tab: WorkspaceTab::DocumentAndNotes,
            settings_tab: SettingsTab::AiAndPlans,
            calendar_state: CalendarState::default(),
            raw_include_timestamps: true,
            show_api_keys: false,
            capture_session: None,
            ui_rx: None,
            mic_rms: 0.0,
            system_rms: 0.0,
            mic_speaking: false,
            system_speaking: false,
            mic_wave: VecDeque::from(vec![0.0; 24]),
            sys_wave: VecDeque::from(vec![0.0; 24]),
            interim_by_channel: BTreeMap::new(),
            renaming_speaker_id: None,
            rename_draft: String::new(),
            status_line: "Ready — lives quietly in your tray.".to_string(),
            last_error: None,
            benchmark_report: None,
        };

        if !app.config.ics_calendar_url.trim().is_empty() {
            app.sync_ics_calendar();
        }
        app
    }

    fn toggle_theme(&mut self, ctx: &egui::Context) {
        self.config.dark_mode = !self.config.dark_mode;
        let _ = save_config(&self.config);
        let p = ThemePalette::for_mode(self.config.dark_mode);
        apply_modern_style(ctx, &p);
        if let Some(nw) = self.native_window {
            let style = match self.window_mode {
                WindowMode::MiniPopup => GlassStyle::PopoverAcrylic,
                WindowMode::Dashboard => GlassStyle::DashboardMica,
            };
            nw.apply_glass(style, self.config.dark_mode);
        }
    }

    fn sync_ics_calendar(&mut self) {
        let url = self.config.ics_calendar_url.trim().to_string();
        if url.is_empty() {
            self.status_line = "Paste a Google / Outlook / Teams .ics URL first.".into();
            return;
        }
        let (tx, rx) = std_mpsc::channel();
        self.ics_rx = Some(rx);
        self.ics_syncing = true;
        self.status_line = "Syncing .ics calendar...".into();
        self.rt.spawn(async move {
            let res = fetch_ics_url(&url).await.map_err(|e| e.to_string());
            let _ = tx.send(res);
        });
    }

    fn load_local_ics_file(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("iCalendar (.ics)", &["ics"])
            .pick_file()
        {
            match load_ics_file(&path) {
                Ok(events) => {
                    let count = events.len();
                    self.scheduled_events = events;
                    self.status_line = format!("Loaded {} calendar events.", count);
                }
                Err(e) => {
                    self.last_error = Some(format!("Failed to load .ics: {}", e));
                }
            }
        }
    }

    fn switch_to_mini_popup(&mut self, ctx: &egui::Context, steal_focus: bool) {
        self.window_mode = WindowMode::MiniPopup;
        self.is_maximized = false;
        ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(380.0, 138.0)));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(436.0, 148.0)));
        if let Some(nw) = self.native_window {
            nw.apply_glass(GlassStyle::PopoverAcrylic, self.config.dark_mode);
        }
        if steal_focus {
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
    }

    fn switch_to_dashboard(&mut self, ctx: &egui::Context) {
        self.window_mode = WindowMode::Dashboard;
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(900.0, 600.0)));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(1240.0, 800.0)));
        if let Some(nw) = self.native_window {
            nw.apply_glass(GlassStyle::DashboardMica, self.config.dark_mode);
        }
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }

    fn hide_to_tray(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    }

    fn current_meeting_mut(&mut self) -> Option<&mut Meeting> {
        let idx = self.selected_meeting_idx?;
        self.meetings.get_mut(idx)
    }

    fn create_new_meeting_with_title(&mut self, title: String) {
        if self.capture_session.is_some() {
            self.stop_recording();
        }
        let m = Meeting::new(
            title,
            self.config.provider.short_label(),
            self.config.active_model(),
            &self.config.local_user_name,
        );
        self.meetings.insert(0, m);
        self.selected_meeting_idx = Some(0);
        self.sidebar_view = SidebarView::Meetings;
        self.workspace_tab = WorkspaceTab::DocumentAndNotes;
        self.last_error = None;
    }

    fn create_new_meeting(&mut self) {
        let title = format!("Meeting {}", chrono::Local::now().format("%b %d, %H:%M"));
        self.create_new_meeting_with_title(title);
    }

    fn start_recording(&mut self) {
        if self.capture_session.is_some() {
            return;
        }
        let needs_new = self
            .selected_meeting_idx
            .and_then(|i| self.meetings.get(i))
            .map(|m| !m.segments.is_empty() && m.duration_ms > 0)
            .unwrap_or(true);
        let active_ics = find_current_scheduled_event(&self.scheduled_events).cloned();
        let started_for_call = self.detected_meeting_banner.is_some();

        if needs_new {
            let title = if let Some(ev) = &active_ics {
                ev.title.clone()
            } else if let Some(d) = &self.detected_meeting_banner {
                format!("{} — {}", d.app_name, chrono::Local::now().format("%H:%M"))
            } else {
                format!("Meeting {}", chrono::Local::now().format("%b %d, %H:%M"))
            };
            self.create_new_meeting_with_title(title);
        } else if let Some(ev) = &active_ics {
            if let Some(m) = self.current_meeting_mut() {
                if m.title == "Untitled Meeting" {
                    m.title = ev.title.clone();
                }
            }
        }
        if let Some(ev) = &active_ics {
            if !ev.attendees.is_empty() {
                if let Some(m) = self.current_meeting_mut() {
                    if m.notes_markdown.trim().is_empty() {
                        m.notes_markdown = format!("Attendees: {}\n\n", ev.attendees.join(", "));
                    }
                }
            }
        }

        self.recording_started_for_call = started_for_call;
        self.detected_meeting_banner = None;
        self.last_error = None;
        self.interim_by_channel.clear();

        let (audio_tx, audio_rx) = mpsc::unbounded_channel::<AudioPipelineMessage>();
        let (ui_tx, ui_rx) = mpsc::unbounded_channel::<PipelineEvent>();

        let wav_path = if self.config.save_local_audio {
            self.selected_meeting_idx.and_then(|idx| {
                self.meetings
                    .get(idx)
                    .map(|m| meeting_dir(m).join("audio").join("mixed.wav"))
            })
        } else {
            None
        };

        let provider_label = self.config.provider.short_label().to_string();
        let active_model = self.config.active_model().to_string();
        let local_name = self.config.local_user_name.clone();
        if let Some(m) = self.current_meeting_mut() {
            m.provider_used = provider_label;
            m.model_used = active_model;
            m.speakers
                .entry("you".to_string())
                .or_insert_with(|| local_name);
            if wav_path.is_some() {
                m.audio_file = Some("audio/mixed.wav".to_string());
            }
        }

        match CaptureSession::start(&self.config, audio_tx, ui_tx.clone(), wav_path) {
            Ok(session) => {
                set_keep_awake(true);
                self.speaker_timeline = SpeakerNameTimeline::new();
                if self.config.read_speaker_names_uia {
                    self.call_name_watcher = Some(CallNameWatcher::start(
                        std::time::Instant::now(),
                        self.config.local_user_name.clone(),
                        self.speaker_timeline.clone(),
                    ));
                }
                spawn_live_transcriber(&self.rt, self.config.clone(), audio_rx, ui_tx);
                self.capture_session = Some(session);
                self.ui_rx = Some(ui_rx);
                self.status_line = format!(
                    "Recording · {} ({})",
                    self.config.provider.short_label(),
                    self.config.active_model()
                );
            }
            Err(e) => {
                self.last_error = Some(format!("Audio capture error: {}", e));
            }
        }
    }

    fn stop_recording(&mut self) {
        if let Some(watcher) = self.call_name_watcher.take() {
            watcher.stop();
        }
        set_keep_awake(false);
        self.recording_started_for_call = false;
        if let Some(session) = self.capture_session.take() {
            let elapsed = session.stop();
            if let Some(m) = self.current_meeting_mut() {
                m.duration_ms = m.duration_ms.max(elapsed);
                let _ = save_meeting(m);
            }
            self.mic_rms = 0.0;
            self.system_rms = 0.0;
            self.mic_speaking = false;
            self.system_speaking = false;
            self.mic_wave = VecDeque::from(vec![0.0; 24]);
            self.sys_wave = VecDeque::from(vec![0.0; 24]);
            self.interim_by_channel.clear();
            self.status_line = "Saved meeting.md & raw_transcript.txt".to_string();
        }
    }

    fn import_wav_file(&mut self) {
        if self.capture_session.is_some() {
            self.last_error = Some("Stop recording before importing a WAV file.".into());
            return;
        }
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("WAV Audio", &["wav"])
            .pick_file()
        {
            let title = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Imported Audio")
                .to_string();
            let m = Meeting::new(
                title,
                self.config.provider.short_label(),
                self.config.active_model(),
                &self.config.local_user_name,
            );
            self.meetings.insert(0, m);
            self.selected_meeting_idx = Some(0);
            self.sidebar_view = SidebarView::Meetings;
            self.last_error = None;

            let (ui_tx, ui_rx) = mpsc::unbounded_channel();
            self.ui_rx = Some(ui_rx);
            spawn_wav_file_import(&self.rt, path, self.config.clone(), ui_tx);
        }
    }

    fn seed_sample_calendar_week(&mut self) {
        let now = chrono::Local::now();
        let today = now.date_naive();
        let mon = crate::calendar::start_of_week(today);

        let samples = [
            (
                mon,
                9,
                30,
                35,
                "Weekly Engineering Standup",
                vec![
                    ("you", "Shipping Waffle v0.4 with native Windows 11 Acrylic glass today."),
                    ("speaker_1", "Love how clean the floating Mini Recorder looks now."),
                    ("speaker_2", "And 98.6% bandwidth saved with FLAC + VAD gating."),
                ],
            ),
            (
                mon + chrono::Duration::days(1),
                11,
                0,
                45,
                "Design Critique: Glass Popover",
                vec![
                    ("speaker_1", "Segoe UI typography + smooth pill toggles make a huge difference."),
                    ("you", "Agreed — feels like a native Raycast / Granola companion."),
                ],
            ),
            (
                today,
                14,
                0,
                50,
                "Customer Discovery — Acme Corp",
                vec![
                    ("speaker_1", "Connecting our existing Claude & Codex subscriptions with zero extra billing is huge."),
                    ("you", "Plus optional offline whisper.cpp & llama.cpp plugins whenever you want 100% local."),
                ],
            ),
            (
                mon + chrono::Duration::days(3),
                16,
                0,
                30,
                "Sprint Retro & Roadmap",
                vec![
                    ("you", "Memory Vault BM25 recall is down to 1.23 ms across 500 entries."),
                    ("speaker_1", "Ship it!"),
                ],
            ),
        ];

        for (day, hour, min, dur_mins, title, lines) in samples {
            let naive = day.and_hms_opt(hour, min, 0).unwrap();
            let dt = naive
                .and_local_timezone(chrono::Local)
                .single()
                .unwrap_or(now);
            let mut m = Meeting::new(
                title.to_string(),
                "Groq",
                "whisper-large-v3-turbo",
                &self.config.local_user_name,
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
                    channel: if sp == "you" {
                        AudioChannel::Mic
                    } else {
                        AudioChannel::System
                    },
                    speaker_id: sp.to_string(),
                    text: txt.to_string(),
                    latency_ms: 260,
                });
            }
            let _ = save_meeting(&m);
            self.meetings.push(m);
        }
        self.meetings.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        self.selected_meeting_idx = Some(0);
        self.status_line = "Loaded sample week into Calendar.".into();
    }

    fn process_background_commands(&mut self, ctx: &egui::Context) {
        let mut tray_cmds = Vec::new();
        if let Some(rx) = &self.tray_rx {
            while let Ok(cmd) = rx.try_recv() {
                tray_cmds.push(cmd);
            }
        }
        for cmd in tray_cmds {
            match cmd {
                TrayCommand::ShowMiniPopup => self.switch_to_mini_popup(ctx, true),
                TrayCommand::ShowFullDashboard => self.switch_to_dashboard(ctx),
                TrayCommand::ToggleRecording => {
                    if self.capture_session.is_some() {
                        self.stop_recording();
                    } else {
                        self.switch_to_mini_popup(ctx, true);
                        self.start_recording();
                    }
                }
                TrayCommand::HideToTray => self.hide_to_tray(ctx),
                TrayCommand::Quit => {
                    if self.capture_session.is_some() {
                        self.stop_recording();
                    }
                    self.allow_exit = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }

        let mut call_events = Vec::new();
        while let Ok(ev) = self.call_watch_rx.try_recv() {
            call_events.push(ev);
        }
        for ev in call_events {
            match ev {
                CallWatchEvent::CallDetected(detected) => {
                    if self.capture_session.is_none()
                        && self.last_dismissed_window.as_deref()
                            != Some(detected.window_title.as_str())
                    {
                        self.status_line = format!("Detected {} call", detected.app_name);
                        self.detected_meeting_banner = Some(detected);
                        self.switch_to_mini_popup(ctx, false);
                        if self.config.auto_start_on_detect {
                            self.start_recording();
                        }
                    }
                }
                CallWatchEvent::CallEnded => {
                    self.detected_meeting_banner = None;
                    if self.capture_session.is_some()
                        && self.recording_started_for_call
                        && self.config.auto_stop_on_call_end
                    {
                        self.stop_recording();
                        self.status_line = "Call ended — auto-stopped & saved!".into();
                    }
                }
            }
        }

        if let Some(rx) = &self.ics_rx {
            if let Ok(res) = rx.try_recv() {
                self.ics_syncing = false;
                self.ics_rx = None;
                match res {
                    Ok(events) => {
                        let count = events.len();
                        self.scheduled_events = events;
                        self.status_line = format!("Synced {} .ics calendar events.", count);
                    }
                    Err(e) => self.last_error = Some(format!("Calendar .ics error: {}", e)),
                }
            }
        }

        if let Some(rx) = &self.ai_rx {
            if let Ok(res) = rx.try_recv() {
                self.ai_busy = false;
                self.ai_rx = None;
                match res {
                    Ok(ai_res) => {
                        if ai_res.is_summary {
                            let added_mem = if self.config.auto_extract_memory_on_summary {
                                let n = apply_memories_from_ai_output(
                                    &ai_res.extracted_raw,
                                    &mut self.memory_vault,
                                    ai_res.meeting_id.clone(),
                                    ai_res.meeting_title.clone(),
                                );
                                if n > 0 {
                                    let _ = self.memory_vault.save();
                                }
                                n
                            } else {
                                0
                            };

                            if let Some(mid) = &ai_res.meeting_id {
                                if let Some(m) = self.meetings.iter_mut().find(|m| &m.id == mid) {
                                    m.ai_summary = ai_res.output_markdown.clone();
                                    m.ai_summary_provider = ai_res.provider_label.clone();
                                    let _ = save_meeting(m);
                                }
                            }
                            self.status_line = format!(
                                "Summary ready ({:.1}s · +{} memories)",
                                ai_res.latency_ms as f64 / 1000.0,
                                added_mem
                            );
                        } else {
                            self.ask_answer = ai_res.output_markdown;
                            self.ask_meta = format!(
                                "{} · {:.1}s",
                                ai_res.provider_label,
                                ai_res.latency_ms as f64 / 1000.0
                            );
                            self.status_line = self.ask_meta.clone();
                        }
                    }
                    Err(e) => self.last_error = Some(format!("AI error: {}", e)),
                }
            }
        }

        let mut dl_updates = Vec::new();
        while let Ok(u) = self.plugin_dl_rx.try_recv() {
            dl_updates.push(u);
        }
        for upd in dl_updates {
            match upd {
                DownloadUpdate::Progress {
                    plugin_id,
                    downloaded_bytes,
                    total_bytes,
                    stage,
                } => {
                    self.plugin_progress
                        .insert(plugin_id, (downloaded_bytes, total_bytes, stage));
                }
                DownloadUpdate::Finished { plugin_id, message } => {
                    self.plugin_progress.remove(&plugin_id);
                    self.connected_providers = probe_connected_providers(&self.config);
                    self.status_line = message;
                }
                DownloadUpdate::Failed { plugin_id, error } => {
                    self.plugin_progress.remove(&plugin_id);
                    self.last_error = Some(format!("Plugin '{}' failed: {}", plugin_id, error));
                }
            }
        }
    }

    fn trigger_ai_summary(&mut self, idx: usize) {
        if self.ai_busy || idx >= self.meetings.len() {
            return;
        }
        let meeting = self.meetings[idx].clone();
        let mem_ctx = if self.config.use_memory_in_ai {
            let query = format!("{} {}", meeting.title, meeting.notes_markdown);
            self.memory_vault
                .build_context_block(&query, &self.meetings, Some(&meeting.id))
        } else {
            String::new()
        };

        let (sys, usr) = build_summary_prompt(
            &meeting,
            self.config.default_summary_template,
            &mem_ctx,
            self.config.auto_extract_memory_on_summary,
        );
        let cfg = self.config.clone();
        let provider_label = cfg.ai_provider.label().to_string();

        let (tx, rx) = std_mpsc::channel();
        self.ai_rx = Some(rx);
        self.ai_busy = true;
        self.last_error = None;
        self.status_line = format!("Summarizing with {}...", provider_label);

        self.rt.spawn(async move {
            let res = run_ai_completion(&cfg, &sys, &usr)
                .await
                .map(|(raw, lat)| AiTaskResult {
                    output_markdown: strip_memory_tags_for_display(&raw),
                    extracted_raw: raw,
                    provider_label,
                    latency_ms: lat,
                    meeting_id: Some(meeting.id),
                    meeting_title: Some(meeting.title),
                    is_summary: true,
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });
    }

    fn trigger_ai_ask(&mut self, idx: Option<usize>) {
        let q = self.ask_input.trim().to_string();
        if self.ai_busy || q.is_empty() {
            return;
        }
        let current = idx.and_then(|i| self.meetings.get(i));
        let (sys, usr) = build_ask_prompt(
            &q,
            current,
            &self.meetings,
            &self.memory_vault,
            self.ask_all_meetings,
        );
        let cfg = self.config.clone();
        let provider_label = cfg.ai_provider.label().to_string();

        let (tx, rx) = std_mpsc::channel();
        self.ai_rx = Some(rx);
        self.ai_busy = true;
        self.last_error = None;
        self.status_line = format!("Asking {}...", provider_label);

        self.rt.spawn(async move {
            let res = run_ai_completion(&cfg, &sys, &usr)
                .await
                .map(|(raw, lat)| AiTaskResult {
                    output_markdown: raw.clone(),
                    extracted_raw: raw,
                    provider_label,
                    latency_ms: lat,
                    meeting_id: None,
                    meeting_title: None,
                    is_summary: false,
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });
    }

    fn drain_pipeline_events(&mut self) {
        let mut events = Vec::new();
        if let Some(rx) = &mut self.ui_rx {
            while let Ok(ev) = rx.try_recv() {
                events.push(ev);
            }
        }

        let mut should_save = false;
        for ev in events {
            match ev {
                PipelineEvent::AudioLevels {
                    mic_rms,
                    system_rms,
                    mic_speaking,
                    system_speaking,
                    elapsed_ms,
                } => {
                    self.mic_rms = mic_rms;
                    self.system_rms = system_rms;
                    self.mic_speaking = mic_speaking;
                    self.system_speaking = system_speaking;
                    if self.mic_wave.len() >= 24 {
                        self.mic_wave.pop_front();
                    }
                    self.mic_wave.push_back(mic_rms);
                    if self.sys_wave.len() >= 24 {
                        self.sys_wave.pop_front();
                    }
                    self.sys_wave.push_back(system_rms);
                    if let Some(m) = self.current_meeting_mut() {
                        m.duration_ms = m.duration_ms.max(elapsed_ms);
                    }
                }
                PipelineEvent::InterimTranscript {
                    channel,
                    speaker_id,
                    text,
                } => {
                    self.interim_by_channel
                        .insert(channel.as_str().to_string(), (speaker_id, text));
                }
                PipelineEvent::FinalSegment(mut seg) => {
                    self.interim_by_channel.remove(seg.channel.as_str());
                    let local_name = self.config.local_user_name.clone();
                    let uia_real_name = if seg.channel == AudioChannel::System
                        && self.config.read_speaker_names_uia
                    {
                        self.speaker_timeline
                            .resolve_speaker(seg.start_ms, seg.end_ms, &seg.speaker_id)
                    } else {
                        None
                    };

                    if let Some(real_name) = uia_real_name {
                        let stable_id = format!("uia_{}", crate::models::slugify(&real_name));
                        seg.speaker_id = stable_id.clone();
                        if let Some(m) = self.current_meeting_mut() {
                            m.speakers.insert(stable_id, real_name);
                        }
                    }

                    let echo_enabled = self.config.echo_suppression;
                    if let Some(m) = self.current_meeting_mut() {
                        m.duration_ms = m.duration_ms.max(seg.end_ms);
                        m.speakers
                            .entry(seg.speaker_id.clone())
                            .or_insert_with(|| pretty_default_speaker(&seg.speaker_id, &local_name));
                        if echo_enabled {
                            let (kept, dropped) = insert_with_echo_dedup(&mut m.segments, seg);
                            m.stats.echo_duplicates_dropped += dropped;
                            if kept || dropped > 0 {
                                should_save = true;
                            }
                        } else {
                            m.segments.push(seg);
                            m.segments.sort_by_key(|s| s.start_ms);
                            should_save = true;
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
                    if let Some(m) = self.current_meeting_mut() {
                        m.stats.raw_capture_bytes += raw_capture_bytes;
                        m.stats.downsampled_pcm_bytes += downsampled_pcm_bytes;
                        m.stats.compressed_upload_bytes += compressed_upload_bytes;
                        m.stats.speech_ms_sent += speech_ms_sent;
                        m.stats.silence_ms_gated += silence_ms_gated;
                        m.stats.total_channel_ms =
                            m.stats.speech_ms_sent + m.stats.silence_ms_gated;
                        m.stats.chunks_sent += chunks_sent;
                        m.stats.api_errors += api_errors;
                        m.stats.estimated_cost_usd += estimated_cost_usd;
                        m.stats.naive_unoptimized_cost_usd += naive_unoptimized_cost_usd;
                        if let Some(lat) = latency_ms {
                            m.stats.latency_samples_ms.push(lat);
                        }
                        if let Some(codec) = codec_name {
                            m.stats.codec_name = codec;
                        }
                    }
                }
                PipelineEvent::StatusMessage(msg) => self.status_line = msg,
                PipelineEvent::Error(err) => self.last_error = Some(err),
            }
        }

        if should_save {
            if let Some(m) = self.current_meeting_mut() {
                let _ = save_meeting(m);
            }
        }
    }
}

impl eframe::App for TranscribeApp {
    /// Transparent clear color is essential so Windows 11 Acrylic & Mica frosted glass shine through!
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_background_commands(ctx);
        self.drain_pipeline_events();

        if ctx.input(|i| i.viewport().close_requested()) {
            if self.config.minimize_to_tray_on_close && !self.allow_exit && self._tray.is_some() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.hide_to_tray(ctx);
                return;
            }
        }

        if self.capture_session.is_some()
            || self.ui_rx.is_some()
            || self.ai_busy
            || !self.plugin_progress.is_empty()
            || self.ics_syncing
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }

        let t = ThemePalette::for_mode(self.config.dark_mode);
        match self.window_mode {
            WindowMode::MiniPopup => self.render_mini_glass_popover(ctx, &t),
            WindowMode::Dashboard => self.render_full_dashboard(ctx, &t),
        }
    }
}

impl TranscribeApp {
    // ========================================================================
    // 1. Translucent Frosted Glass Mini Recorder Popover (Frameless Acrylic)
    // ========================================================================
    fn render_mini_glass_popover(&mut self, ctx: &egui::Context, t: &ThemePalette) {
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

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
            .show(ctx, |ui| {
                let outer_rect = ui.max_rect();
                let painter = ui.painter();

                // Translucent frosted glass capsule over Windows 11 Acrylic backdrop
                painter.rect_filled(outer_rect, CornerRadius::same(16), t.glass_popover);
                painter.rect_stroke(
                    outer_rect,
                    CornerRadius::same(16),
                    Stroke::new(1.0_f32, t.glass_popover_border),
                    StrokeKind::Inside,
                );
                // Delicate top specular highlight simulating light catching glass edge
                painter.line_segment(
                    [
                        Pos2::new(outer_rect.min.x + 18.0, outer_rect.min.y + 1.0),
                        Pos2::new(outer_rect.max.x - 18.0, outer_rect.min.y + 1.0),
                    ],
                    Stroke::new(1.0_f32, t.glass_specular),
                );

                // Drag strip across top of glass popover
                let drag_rect = Rect::from_min_max(
                    outer_rect.min,
                    Pos2::new(outer_rect.max.x - 104.0, outer_rect.min.y + 34.0),
                );
                let drag_resp = ui.interact(drag_rect, egui::Id::new("mini_drag"), Sense::drag());
                if drag_resp.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }

                egui::Frame::NONE
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        // Top bar: Waffle mascot + live pulse timer + theme / expand / tray
                        ui.horizontal(|ui| {
                            paint_waffle_logo(ui, 22.0);
                            ui.label(
                                RichText::new(APP_NAME)
                                    .size(14.0)
                                    .strong()
                                    .color(t.text_primary),
                            );

                            if is_recording {
                                let pulse = ((ctx.input(|i| i.time) * 3.0).sin() * 0.5 + 0.5) as f32;
                                let dot_col = if is_paused {
                                    t.amber
                                } else {
                                    t.berry.gamma_multiply(0.55 + 0.45 * pulse)
                                };
                                egui::Frame::NONE
                                    .fill(if is_paused { t.amber_soft } else { t.berry_soft })
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::symmetric(8, 2))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            let (dr, _) = ui.allocate_exact_size(
                                                Vec2::splat(7.0),
                                                Sense::hover(),
                                            );
                                            ui.painter().circle_filled(dr.center(), 3.2, dot_col);
                                            ui.label(
                                                RichText::new(format_timestamp(elapsed_ms))
                                                    .font(FontId::monospace(11.5))
                                                    .strong()
                                                    .color(if is_paused { t.amber } else { t.berry }),
                                            );
                                        });
                                    });
                            } else if let Some(det) = &self.detected_meeting_banner {
                                egui::Frame::NONE
                                    .fill(t.amber_soft)
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::symmetric(8, 2))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(format!("{} detected", det.app_name))
                                                .size(11.0)
                                                .strong()
                                                .color(t.amber),
                                        );
                                    });
                            }

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                if ghost_icon_button(
                                    ui,
                                    Icon::Minus,
                                    "Hide to system tray (keeps recording)",
                                    26.0,
                                    t,
                                    false,
                                )
                                .clicked()
                                {
                                    self.hide_to_tray(ctx);
                                }
                                if ghost_icon_button(
                                    ui,
                                    Icon::Expand,
                                    "Open full Waffle Dashboard",
                                    26.0,
                                    t,
                                    false,
                                )
                                .clicked()
                                {
                                    self.switch_to_dashboard(ctx);
                                }
                                if ghost_icon_button(
                                    ui,
                                    if t.dark { Icon::Sun } else { Icon::Moon },
                                    "Switch Light / Dark Glass",
                                    26.0,
                                    t,
                                    false,
                                )
                                .clicked()
                                {
                                    self.toggle_theme(ctx);
                                }
                            });
                        });

                        ui.add_space(10.0);

                        // Center Row: Sleek Transport Controls + Animated 24-Bar Waveform + Source Pill
                        ui.horizontal(|ui| {
                            if !is_recording {
                                let rec = egui::Button::new(
                                    RichText::new("●  Record")
                                        .size(13.0)
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(t.berry)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(18))
                                .min_size(Vec2::new(98.0, 34.0));
                                if ui.add(rec).clicked() {
                                    self.start_recording();
                                }
                            } else {
                                let pp = egui::Button::new(
                                    RichText::new(if is_paused { "▶" } else { "⏸" })
                                        .size(13.5)
                                        .color(t.text_primary),
                                )
                                .fill(t.surface)
                                .stroke(Stroke::new(1.0_f32, t.border))
                                .corner_radius(CornerRadius::same(17))
                                .min_size(Vec2::new(34.0, 34.0));
                                if ui.add(pp).on_hover_text("Pause / Resume").clicked() {
                                    if let Some(s) = &self.capture_session {
                                        s.set_paused(!is_paused);
                                    }
                                }

                                let stop = egui::Button::new(
                                    RichText::new("■  Save")
                                        .size(12.5)
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(if t.dark { t.amber } else { Color32::from_rgb(24, 22, 20) })
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(17))
                                .min_size(Vec2::new(78.0, 34.0));
                                if ui.add(stop).clicked() {
                                    self.stop_recording();
                                }
                            }

                            ui.add_space(6.0);
                            paint_live_waveform(
                                ui,
                                &self.mic_wave,
                                &self.sys_wave,
                                is_recording && !is_paused,
                                148.0,
                                30.0,
                                t,
                            );

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let source_lbl = match self.config.capture_mode {
                                    CaptureMode::MicAndSystem => "Mic + Spk",
                                    CaptureMode::MicOnly => "Mic",
                                    CaptureMode::SystemOnly => "Speakers",
                                };
                                let mode_btn = egui::Button::new(
                                    RichText::new(source_lbl)
                                        .size(11.0)
                                        .color(t.text_secondary),
                                )
                                .fill(t.surface_subtle)
                                .stroke(Stroke::new(1.0_f32, t.border))
                                .corner_radius(CornerRadius::same(12))
                                .min_size(Vec2::new(0.0, 26.0));
                                if ui
                                    .add_enabled(!is_recording, mode_btn)
                                    .on_hover_text("Click to cycle Mic + Speakers / Mic Only / Speakers Only")
                                    .clicked()
                                {
                                    self.config.capture_mode = match self.config.capture_mode {
                                        CaptureMode::MicAndSystem => CaptureMode::MicOnly,
                                        CaptureMode::MicOnly => CaptureMode::SystemOnly,
                                        CaptureMode::SystemOnly => CaptureMode::MicAndSystem,
                                    };
                                    let _ = save_config(&self.config);
                                }
                            });
                        });

                        ui.add_space(10.0);

                        // Bottom live caption ticker + savings pill
                        ui.horizontal(|ui| {
                            let ticker = self
                                .interim_by_channel
                                .values()
                                .next()
                                .map(|(_, txt)| txt.clone())
                                .or_else(|| {
                                    if is_recording {
                                        self.speaker_timeline
                                            .latest_speaker()
                                            .map(|n| format!("Talking: {}", n))
                                    } else {
                                        None
                                    }
                                })
                                .or_else(|| {
                                    self.selected_meeting_idx
                                        .and_then(|i| self.meetings.get(i))
                                        .and_then(|m| m.segments.last())
                                        .map(|s| format!("{}: {}", s.speaker_id, s.text))
                                })
                                .unwrap_or_else(|| self.status_line.clone());

                            let short: String = ticker.chars().take(48).collect();
                            ui.label(
                                RichText::new(short)
                                    .size(11.5)
                                    .color(t.text_secondary),
                            );

                            if let Some(m) =
                                self.selected_meeting_idx.and_then(|i| self.meetings.get(i))
                            {
                                if m.stats.raw_capture_bytes > 0 {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "{:.0}% saved · ${:.4}",
                                                    m.stats.bandwidth_saved_pct(),
                                                    m.stats.estimated_cost_usd
                                                ))
                                                .size(11.0)
                                                .strong()
                                                .color(t.matcha),
                                            );
                                        },
                                    );
                                }
                            }
                        });
                    });
            });
    }

    // ========================================================================
    // 2. Modern Minimalist Custom-Chrome Dashboard
    // ========================================================================
    fn render_full_dashboard(&mut self, ctx: &egui::Context, t: &ThemePalette) {
        // Sleek 40px Frameless Custom Titlebar (draggable, native-feeling controls)
        egui::TopBottomPanel::top("custom_titlebar")
            .exact_height(40.0)
            .frame(
                egui::Frame::NONE
                    .fill(t.sidebar_bg)
                    .stroke(Stroke::new(1.0_f32, t.border))
                    .inner_margin(Margin::symmetric(14, 0)),
            )
            .show(ctx, |ui| {
                let bar_rect = ui.max_rect();
                let drag_area = Rect::from_min_max(
                    bar_rect.min,
                    Pos2::new(bar_rect.max.x - 210.0, bar_rect.max.y),
                );
                let drag = ui.interact(drag_area, egui::Id::new("titlebar_drag"), Sense::click_and_drag());
                if drag.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if drag.double_clicked() {
                    self.is_maximized = !self.is_maximized;
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(self.is_maximized));
                }

                ui.horizontal_centered(|ui| {
                    paint_waffle_logo(ui, 22.0);
                    ui.label(
                        RichText::new(APP_NAME)
                            .size(14.5)
                            .strong()
                            .color(t.text_primary),
                    );
                    ui.label(
                        RichText::new("·")
                            .size(14.0)
                            .color(t.text_muted),
                    );
                    ui.label(
                        RichText::new(&self.status_line)
                            .size(11.5)
                            .color(t.text_secondary),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        if ghost_icon_button(
                            ui,
                            Icon::Close,
                            "Hide to system tray",
                            28.0,
                            t,
                            true,
                        )
                        .clicked()
                        {
                            self.hide_to_tray(ctx);
                        }
                        if ghost_icon_button(
                            ui,
                            Icon::Expand,
                            "Maximize / Restore",
                            28.0,
                            t,
                            false,
                        )
                        .clicked()
                        {
                            self.is_maximized = !self.is_maximized;
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(self.is_maximized));
                        }
                        if ghost_icon_button(ui, Icon::Minus, "Minimize", 28.0, t, false).clicked()
                        {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                        }
                        ui.add_space(6.0);
                        if ghost_icon_button(
                            ui,
                            if t.dark { Icon::Sun } else { Icon::Moon },
                            "Toggle Warm Paper / Obsidian Glass theme",
                            28.0,
                            t,
                            false,
                        )
                        .clicked()
                        {
                            self.toggle_theme(ctx);
                        }
                        if ghost_icon_button(
                            ui,
                            Icon::Popout,
                            "Switch to Floating Glass Mini Recorder",
                            28.0,
                            t,
                            false,
                        )
                        .clicked()
                        {
                            self.switch_to_mini_popup(ctx, true);
                        }
                    });
                });
            });

        // Frosted Translucent Left Sidebar
        egui::SidePanel::left("sidebar")
            .resizable(true)
            .default_width(248.0)
            .min_width(220.0)
            .max_width(320.0)
            .frame(
                egui::Frame::NONE
                    .fill(t.sidebar_bg)
                    .stroke(Stroke::new(1.0_f32, t.border))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                self.render_sidebar(ui, t);
            });

        // Clean Central Canvas
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(t.canvas_bg)
                    .inner_margin(Margin::symmetric(28, 22)),
            )
            .show(ctx, |ui| {
                if let Some(err) = self.last_error.clone() {
                    egui::Frame::NONE
                        .fill(t.berry_soft)
                        .stroke(Stroke::new(1.0_f32, t.berry))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&err).color(t.berry).size(12.5));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("Dismiss").clicked() {
                                            self.last_error = None;
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(12.0);
                }

                match self.sidebar_view {
                    SidebarView::Meetings => self.render_meeting_workspace(ui, ctx, t),
                    SidebarView::Calendar => self.render_calendar_view(ui, t),
                    SidebarView::Memory => self.render_memory_view(ui, t),
                    SidebarView::Plugins => self.render_plugins_view(ui, t),
                    SidebarView::Settings => self.render_settings_view(ui, t),
                    SidebarView::Benchmarks => self.render_benchmarks_view(ui, t),
                }
            });
    }

    fn render_sidebar(&mut self, ui: &mut egui::Ui, t: &ThemePalette) {
        // Primary CTA: New Meeting
        let new_btn = egui::Button::new(
            RichText::new("+  New Meeting")
                .size(13.0)
                .strong()
                .color(Color32::WHITE),
        )
        .fill(t.amber)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(9))
        .min_size(Vec2::new(ui.available_width(), 34.0));
        if ui.add(new_btn).clicked() {
            self.create_new_meeting();
        }

        ui.add_space(12.0);

        // Clean Icon Navigation
        if nav_item(
            ui,
            Icon::Document,
            "Meetings",
            None,
            self.sidebar_view == SidebarView::Meetings,
            t,
        )
        .clicked()
        {
            self.sidebar_view = SidebarView::Meetings;
        }
        if nav_item(
            ui,
            Icon::Calendar,
            "Calendar",
            None,
            self.sidebar_view == SidebarView::Calendar,
            t,
        )
        .clicked()
        {
            self.sidebar_view = SidebarView::Calendar;
        }
        let mem_badge = if self.memory_vault.entries.is_empty() {
            None
        } else {
            Some(self.memory_vault.entries.len().to_string())
        };
        if nav_item(
            ui,
            Icon::Brain,
            "Memory Vault",
            mem_badge,
            self.sidebar_view == SidebarView::Memory,
            t,
        )
        .clicked()
        {
            self.sidebar_view = SidebarView::Memory;
        }
        if nav_item(
            ui,
            Icon::Plug,
            "Plugins & Models",
            None,
            self.sidebar_view == SidebarView::Plugins,
            t,
        )
        .clicked()
        {
            self.sidebar_view = SidebarView::Plugins;
        }

        ui.add_space(10.0);

        // Minimal Search Input
        egui::Frame::NONE
            .fill(t.surface)
            .stroke(Stroke::new(1.0_f32, t.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    paint_icon(ui, Icon::Search, 13.0, t.text_muted);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.search_query)
                            .hint_text("Search transcripts...")
                            .frame(false)
                            .desired_width(ui.available_width()),
                    );
                });
            });

        ui.add_space(8.0);
        ui.label(
            RichText::new("RECENT")
                .size(10.5)
                .strong()
                .color(t.text_muted),
        );
        ui.add_space(4.0);

        let query = self.search_query.to_ascii_lowercase();
        let mut clicked_idx = None;
        let mut delete_idx = None;

        egui::ScrollArea::vertical()
            .id_salt("meeting_list")
            .max_height((ui.available_height() - 88.0).max(100.0))
            .show(ui, |ui| {
                for (idx, m) in self.meetings.iter().enumerate() {
                    if !query.is_empty()
                        && !m.title.to_ascii_lowercase().contains(&query)
                        && !m
                            .segments
                            .iter()
                            .any(|s| s.text.to_ascii_lowercase().contains(&query))
                    {
                        continue;
                    }

                    let selected = self.sidebar_view == SidebarView::Meetings
                        && self.selected_meeting_idx == Some(idx);

                    let resp = egui::Frame::NONE
                        .fill(if selected { t.surface } else { Color32::TRANSPARENT })
                        .stroke(if selected {
                            Stroke::new(1.0_f32, t.border)
                        } else {
                            Stroke::NONE
                        })
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(10, 7))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(&m.title)
                                    .size(12.5)
                                    .strong()
                                    .color(if selected { t.text_primary } else { t.text_secondary }),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} · {}",
                                    m.created_at.format("%b %d, %H:%M"),
                                    format_timestamp(m.duration_ms)
                                ))
                                .size(11.0)
                                .color(t.text_muted),
                            );
                        })
                        .response
                        .interact(Sense::click());

                    if resp.clicked() {
                        clicked_idx = Some(idx);
                    }
                    resp.context_menu(|ui| {
                        if ui.button("Open Folder").clicked() {
                            open_in_explorer(&meeting_dir(m));
                            ui.close_menu();
                        }
                        if ui.button("Delete Meeting").clicked() {
                            delete_idx = Some(idx);
                            ui.close_menu();
                        }
                    });
                    ui.add_space(2.0);
                }
            });

        if let Some(idx) = clicked_idx {
            self.selected_meeting_idx = Some(idx);
            self.sidebar_view = SidebarView::Meetings;
        }
        if let Some(idx) = delete_idx {
            if self.capture_session.is_none() && idx < self.meetings.len() {
                let removed = self.meetings.remove(idx);
                let _ = delete_meeting(&removed);
                self.selected_meeting_idx = if self.meetings.is_empty() {
                    None
                } else {
                    Some(0)
                };
            }
        }

        // Bottom utility navigation
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            if nav_item(
                ui,
                Icon::Chart,
                "Benchmarks",
                None,
                self.sidebar_view == SidebarView::Benchmarks,
                t,
            )
            .clicked()
            {
                self.sidebar_view = SidebarView::Benchmarks;
            }
            if nav_item(
                ui,
                Icon::Sliders,
                "Settings & Plans",
                None,
                self.sidebar_view == SidebarView::Settings,
                t,
            )
            .clicked()
            {
                self.connected_providers = probe_connected_providers(&self.config);
                self.sidebar_view = SidebarView::Settings;
            }
            ui.add_space(4.0);
            ui.separator();
        });
    }

    // ========================================================================
    // 3. Editorial Meeting Workspace (Granola-Style Clean Layout)
    // ========================================================================
    fn render_meeting_workspace(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        t: &ThemePalette,
    ) {
        let Some(idx) = self.selected_meeting_idx else {
            ui.centered_and_justified(|ui| {
                if ui.button("+ Start a New Meeting").clicked() {
                    self.create_new_meeting();
                }
            });
            return;
        };
        if idx >= self.meetings.len() {
            return;
        }

        let is_recording = self.capture_session.is_some();
        let is_paused = self
            .capture_session
            .as_ref()
            .map(|s| s.is_paused())
            .unwrap_or(false);

        let mut title_changed = false;
        let mut trigger_import = false;
        let mut trigger_mini = false;
        {
            let m = &mut self.meetings[idx];
            ui.horizontal(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut m.title)
                        .font(FontId::proportional(25.0))
                        .frame(false)
                        .desired_width((ui.available_width() - 120.0).max(200.0)),
                );
                if resp.changed() {
                    title_changed = true;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if ghost_icon_button(ui, Icon::Folder, "Open meeting folder on disk", 30.0, t, false).clicked() {
                        let _ = save_meeting(m);
                        open_in_explorer(&meeting_dir(m));
                    }
                    if ghost_icon_button(ui, Icon::Upload, "Import .WAV audio recording", 30.0, t, false).clicked() {
                        trigger_import = true;
                    }
                    if ghost_icon_button(ui, Icon::Popout, "Pop out Floating Glass Recorder", 30.0, t, false).clicked() {
                        trigger_mini = true;
                    }
                });
            });

            if let Some(m) = self.meetings.get(idx) {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{}  ·  {}  ·  {}",
                            m.created_at.format("%a, %b %d · %H:%M"),
                            format_timestamp(m.duration_ms),
                            m.provider_used
                        ))
                        .size(12.0)
                        .color(t.text_muted),
                    );
                    if m.stats.raw_capture_bytes > 0 {
                        ui.add_space(8.0);
                        egui::Frame::NONE
                            .fill(t.matcha_soft)
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(9, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{:.1}% saved · ${:.4} · {}ms",
                                        m.stats.bandwidth_saved_pct(),
                                        m.stats.estimated_cost_usd,
                                        m.stats.avg_latency_ms()
                                    ))
                                    .size(11.0)
                                    .strong()
                                    .color(t.matcha),
                                );
                            });
                    }
                });
            }
        }

        if title_changed {
            if let Some(m) = self.meetings.get(idx) {
                let _ = save_meeting(m);
            }
        }
        if trigger_import {
            self.import_wav_file();
            return;
        }
        if trigger_mini {
            self.switch_to_mini_popup(ctx, true);
            return;
        }

        ui.add_space(12.0);

        // Sleek Recording Bar with Live 24-Bar Waveform
        card_frame(t, 12).show(ui, |ui| {
            ui.horizontal(|ui| {
                if !is_recording {
                    let rec = egui::Button::new(
                        RichText::new("●  Record")
                            .size(13.0)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(t.berry)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(18))
                    .min_size(Vec2::new(106.0, 34.0));
                    if ui.add(rec).clicked() {
                        self.start_recording();
                    }
                } else {
                    let stop = egui::Button::new(
                        RichText::new("■  Stop & Save")
                            .size(13.0)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(if t.dark { t.amber } else { Color32::from_rgb(24, 22, 20) })
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(18))
                    .min_size(Vec2::new(118.0, 34.0));
                    if ui.add(stop).clicked() {
                        self.stop_recording();
                    }

                    let pp = egui::Button::new(
                        RichText::new(if is_paused { "▶ Resume" } else { "⏸ Pause" })
                            .size(12.5)
                            .color(t.text_primary),
                    )
                    .fill(t.surface_subtle)
                    .stroke(Stroke::new(1.0_f32, t.border))
                    .corner_radius(CornerRadius::same(17))
                    .min_size(Vec2::new(82.0, 34.0));
                    if ui.add(pp).clicked() {
                        if let Some(s) = &self.capture_session {
                            s.set_paused(!is_paused);
                        }
                    }
                }

                ui.add_space(10.0);
                paint_live_waveform(
                    ui,
                    &self.mic_wave,
                    &self.sys_wave,
                    is_recording && !is_paused,
                    190.0,
                    28.0,
                    t,
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(!is_recording, |ui| {
                        egui::ComboBox::from_id_salt("capture_mode_bar")
                            .selected_text(match self.config.capture_mode {
                                CaptureMode::MicAndSystem => "Mic + Speakers",
                                CaptureMode::MicOnly => "Mic Only",
                                CaptureMode::SystemOnly => "Speakers Only",
                            })
                            .width(126.0)
                            .show_ui(ui, |ui| {
                                for mode in [
                                    CaptureMode::MicAndSystem,
                                    CaptureMode::MicOnly,
                                    CaptureMode::SystemOnly,
                                ] {
                                    if ui
                                        .selectable_value(
                                            &mut self.config.capture_mode,
                                            mode,
                                            mode.label(),
                                        )
                                        .clicked()
                                    {
                                        let _ = save_config(&self.config);
                                    }
                                }
                            });
                    });

                    // Subtle Mic / Speaker activity indicators
                    let spk_col = if self.system_speaking { t.amber } else { t.text_muted };
                    paint_icon(ui, Icon::Speaker, 15.0, spk_col);
                    let mic_col = if self.mic_speaking { t.matcha } else { t.text_muted };
                    paint_icon(ui, Icon::Mic, 15.0, mic_col);
                });
            });
        });

        ui.add_space(12.0);

        // Segmented Pill Tabs + Clickable Speaker Pills on the right
        let speaker_ids: Vec<(String, String)> = self.meetings[idx]
            .speakers
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();

        ui.horizontal_wrapped(|ui| {
            segmented_tabs(
                ui,
                &mut self.workspace_tab,
                &[
                    (WorkspaceTab::DocumentAndNotes, "Document"),
                    (WorkspaceTab::AiSummary, "AI Summary & Ask"),
                    (WorkspaceTab::RawTranscript, "Raw Transcript"),
                    (WorkspaceTab::Efficiency, "Telemetry"),
                ],
                t,
            );

            ui.add_space(10.0);

            for (sid, sname) in speaker_ids {
                if self.renaming_speaker_id.as_deref() == Some(sid.as_str()) {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.rename_draft).desired_width(110.0),
                    );
                    if ui.small_button("Save").clicked()
                        || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    {
                        let trimmed = self.rename_draft.trim().to_string();
                        if !trimmed.is_empty() {
                            self.meetings[idx].speakers.insert(sid.clone(), trimmed);
                            let _ = save_meeting(&self.meetings[idx]);
                        }
                        self.renaming_speaker_id = None;
                    }
                    if ui.small_button("×").clicked() {
                        self.renaming_speaker_id = None;
                    }
                } else {
                    let (bg, fg) = t.speaker_colors(&sid);
                    let chip =
                        egui::Button::new(RichText::new(&sname).size(11.5).strong().color(fg))
                            .fill(bg)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(12));
                    if ui.add(chip).on_hover_text("Click to rename speaker").clicked() {
                        self.renaming_speaker_id = Some(sid);
                        self.rename_draft = sname;
                    }
                }
            }
        });

        ui.add_space(12.0);

        match self.workspace_tab {
            WorkspaceTab::DocumentAndNotes => self.render_document_tab(ui, idx, t),
            WorkspaceTab::AiSummary => self.render_ai_summary_tab(ui, idx, t),
            WorkspaceTab::RawTranscript => self.render_raw_tab(ui, idx, t),
            WorkspaceTab::Efficiency => self.render_efficiency_tab(ui, idx, t),
        }
    }

    fn render_document_tab(&mut self, ui: &mut egui::Ui, idx: usize, t: &ThemePalette) {
        let avail_h = ui.available_height();

        // Editorial Notes Pad
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Notes")
                    .size(12.5)
                    .strong()
                    .color(t.text_secondary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Copy Markdown").clicked() {
                    ui.ctx().copy_text(render_meeting_markdown(&self.meetings[idx]));
                    self.status_line = "Copied meeting.md to clipboard".into();
                }
                if ui.small_button("Save").clicked() {
                    let _ = save_meeting(&self.meetings[idx]);
                    self.status_line = "Saved meeting files".into();
                }
            });
        });
        ui.add_space(4.0);

        let notes_changed = card_frame(t, 12)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("notes_scroll")
                    .max_height((avail_h * 0.22).clamp(70.0, 145.0))
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.meetings[idx].notes_markdown)
                                .hint_text("Jot quick bullets while Waffle listens... AI Summary will expand these using the transcript.")
                                .frame(false)
                                .desired_width(ui.available_width())
                                .desired_rows(3),
                        )
                        .changed()
                    })
                    .inner
            })
            .inner;

        if notes_changed {
            let _ = save_meeting(&self.meetings[idx]);
        }

        ui.add_space(12.0);
        ui.label(
            RichText::new("Transcript")
                .size(12.5)
                .strong()
                .color(t.text_secondary),
        );
        ui.add_space(4.0);

        let meeting = &self.meetings[idx];
        card_frame(t, 18).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("formatted_transcript")
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if meeting.segments.is_empty() && self.interim_by_channel.is_empty() {
                        ui.add_space(34.0);
                        ui.vertical_centered(|ui| {
                            paint_waffle_logo(ui, 46.0);
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(APP_TAGLINE)
                                    .size(15.0)
                                    .strong()
                                    .color(t.text_primary),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new("Press Record to transcribe your mic and speakers live, or pop out the translucent Glass Bar.")
                                    .size(12.5)
                                    .color(t.text_muted),
                            );
                        });
                        return;
                    }

                    let mut grouped: Vec<(String, String, u64, String)> = Vec::new();
                    for seg in &meeting.segments {
                        let display = meeting.speaker_display_name(&seg.speaker_id);
                        if let Some(last) = grouped.last_mut() {
                            if last.0 == seg.speaker_id
                                && seg.start_ms.saturating_sub(last.2) <= 20_000
                            {
                                last.3.push(' ');
                                last.3.push_str(seg.text.trim());
                                continue;
                            }
                        }
                        grouped.push((
                            seg.speaker_id.clone(),
                            display,
                            seg.start_ms,
                            seg.text.trim().to_string(),
                        ));
                    }

                    for (sid, display, start_ms, text) in grouped {
                        let (bg, fg) = t.speaker_colors(&sid);
                        ui.horizontal_top(|ui| {
                            speaker_avatar(ui, &display, bg, fg, 26.0);
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&display)
                                            .size(13.0)
                                            .strong()
                                            .color(t.text_primary),
                                    );
                                    ui.label(
                                        RichText::new(format_timestamp(start_ms))
                                            .font(FontId::monospace(11.0))
                                            .color(t.text_muted),
                                    );
                                });
                                ui.add_space(2.0);
                                ui.label(
                                    RichText::new(text)
                                        .size(13.8)
                                        .color(t.text_primary),
                                );
                            });
                        });
                        ui.add_space(14.0);
                    }

                    for (_ch, (sid, text)) in &self.interim_by_channel {
                        let display = meeting.speaker_display_name(sid);
                        ui.label(
                            RichText::new(format!("{} (live): {}", display, text))
                                .size(13.0)
                                .italics()
                                .color(t.amber),
                        );
                        ui.add_space(6.0);
                    }
                });
        });
    }

    fn render_ai_summary_tab(&mut self, ui: &mut egui::Ui, idx: usize, t: &ThemePalette) {
        let mut trigger_sum = false;
        let mut trigger_ask = false;

        card_frame(t, 12).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("sum_tpl_combo")
                    .selected_text(self.config.default_summary_template.label())
                    .width(215.0)
                    .show_ui(ui, |ui| {
                        for &tpl in SummaryTemplate::all() {
                            if ui
                                .selectable_value(
                                    &mut self.config.default_summary_template,
                                    tpl,
                                    tpl.label(),
                                )
                                .clicked()
                            {
                                let _ = save_config(&self.config);
                            }
                        }
                    });

                let prev_ai = self.config.ai_provider;
                egui::ComboBox::from_id_salt("sum_ai_provider_combo")
                    .selected_text(self.config.ai_provider.label())
                    .width(245.0)
                    .show_ui(ui, |ui| {
                        for &p in AiProviderKind::all() {
                            ui.selectable_value(&mut self.config.ai_provider, p, p.label());
                        }
                    });
                if self.config.ai_provider != prev_ai {
                    self.config.ai_model = self.config.ai_provider.default_model().to_string();
                    let _ = save_config(&self.config);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let btn = egui::Button::new(
                        RichText::new(if self.ai_busy {
                            "Generating..."
                        } else {
                            "Generate Summary"
                        })
                        .strong()
                        .color(Color32::WHITE),
                    )
                    .fill(t.matcha)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(8))
                    .min_size(Vec2::new(136.0, 30.0));
                    if ui.add_enabled(!self.ai_busy, btn).clicked() {
                        trigger_sum = true;
                    }
                });
            });
        });

        if trigger_sum {
            self.trigger_ai_summary(idx);
        }

        ui.add_space(10.0);

        ui.horizontal(|ui| {
            paint_icon(ui, Icon::Sparkles, 14.0, t.matcha);
            ui.label(
                RichText::new("Meeting Summary")
                    .size(13.0)
                    .strong()
                    .color(t.text_primary),
            );
            if !self.meetings[idx].ai_summary_provider.is_empty() {
                ui.label(
                    RichText::new(&self.meetings[idx].ai_summary_provider)
                        .size(11.5)
                        .color(t.text_muted),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.meetings[idx].ai_summary.is_empty()
                    && ghost_icon_button(ui, Icon::Copy, "Copy Summary", 26.0, t, false).clicked()
                {
                    ui.ctx().copy_text(self.meetings[idx].ai_summary.clone());
                    self.status_line = "Copied summary".into();
                }
            });
        });
        ui.add_space(4.0);

        let sum_changed = card_frame(t, 14)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("ai_summary_scroll")
                    .max_height((ui.available_height() * 0.50).clamp(130.0, 320.0))
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.meetings[idx].ai_summary)
                                .hint_text("Generate a Granola-style summary using your connected Claude / Codex / Antigravity plan, BYOK API key, or local llama.cpp model.")
                                .frame(false)
                                .desired_width(ui.available_width())
                                .desired_rows(7),
                        )
                        .changed()
                    })
                    .inner
            })
            .inner;

        if sum_changed {
            let _ = save_meeting(&self.meetings[idx]);
        }

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Ask Waffle")
                    .size(13.0)
                    .strong()
                    .color(t.text_primary),
            );
            ui.add_space(8.0);
            pill_toggle(ui, &mut self.ask_all_meetings, "All meetings + Memory", t);
        });
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.ask_input)
                    .hint_text("Ask anything about this meeting or across your Memory Vault...")
                    .desired_width((ui.available_width() - 88.0).max(200.0)),
            );
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                trigger_ask = true;
            }
            let ask_btn = egui::Button::new(RichText::new("Ask").strong().color(Color32::WHITE))
                .fill(t.amber)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(8))
                .min_size(Vec2::new(76.0, 28.0));
            if ui.add_enabled(!self.ai_busy, ask_btn).clicked() {
                trigger_ask = true;
            }
        });

        if trigger_ask {
            self.trigger_ai_ask(Some(idx));
        }

        if !self.ask_answer.is_empty() {
            ui.add_space(8.0);
            card_frame(t, 14).show(ui, |ui| {
                if !self.ask_meta.is_empty() {
                    ui.label(RichText::new(&self.ask_meta).size(11.0).color(t.matcha));
                    ui.add_space(4.0);
                }
                egui::ScrollArea::vertical()
                    .id_salt("ask_answer_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(RichText::new(&self.ask_answer).size(13.0).color(t.text_primary));
                    });
            });
        }
    }

    fn render_raw_tab(&mut self, ui: &mut egui::Ui, idx: usize, t: &ThemePalette) {
        let mut raw_text = render_raw_transcript(&self.meetings[idx], self.raw_include_timestamps);

        ui.horizontal(|ui| {
            pill_toggle(ui, &mut self.raw_include_timestamps, "Timestamps", t);
            ui.add_space(10.0);
            if ui.button("Copy Text").clicked() {
                ui.ctx().copy_text(raw_text.clone());
                self.status_line = "Copied raw transcript".into();
            }
            if ui.button("Copy JSON").clicked() {
                if let Ok(json) = serde_json::to_string_pretty(&self.meetings[idx]) {
                    ui.ctx().copy_text(json);
                    self.status_line = "Copied transcript.json".into();
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let speakers = collect_active_speakers(&self.meetings[idx]);
                ui.label(
                    RichText::new(format!(
                        "{} lines · {} speakers",
                        self.meetings[idx].segments.len(),
                        speakers.len()
                    ))
                    .size(12.0)
                    .color(t.text_muted),
                );
            });
        });

        ui.add_space(8.0);
        card_frame(t, 14).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("raw_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut raw_text)
                            .font(FontId::monospace(12.5))
                            .frame(false)
                            .desired_width(ui.available_width())
                            .interactive(true),
                    );
                });
        });
    }

    fn render_efficiency_tab(&mut self, ui: &mut egui::Ui, idx: usize, t: &ThemePalette) {
        let s = &self.meetings[idx].stats;
        let mb = |b: u64| b as f64 / (1024.0 * 1024.0);

        ui.horizontal_wrapped(|ui| {
            metric_tile(
                ui,
                "Bandwidth Saved",
                &format!("{:.1}%", s.bandwidth_saved_pct()),
                &format!("{:.1}x reduction", s.compression_ratio()),
                t.matcha,
                t,
            );
            metric_tile(
                ui,
                "Silence Gated",
                &format!("{:.0}%", s.silence_gated_pct()),
                &format!("{:.1}s dropped", s.silence_ms_gated as f64 / 1000.0),
                t.amber,
                t,
            );
            metric_tile(
                ui,
                "Estimated Cost",
                &format!("${:.4}", s.estimated_cost_usd),
                &format!("vs ${:.4} naive", s.naive_unoptimized_cost_usd),
                t.indigo,
                t,
            );
            metric_tile(
                ui,
                "Avg Latency",
                &format!("{} ms", s.avg_latency_ms()),
                &format!("p95 {} ms · {} echoes cut", s.p95_latency_ms(), s.echo_duplicates_dropped),
                t.text_primary,
                t,
            );
        });

        ui.add_space(12.0);
        card_frame(t, 16).show(ui, |ui| {
            egui::Grid::new("efficiency_grid")
                .num_columns(2)
                .spacing([36.0, 10.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Wire Codec").color(t.text_secondary));
                    ui.strong(if s.codec_name.is_empty() {
                        "FLAC 16kHz / G.711 μ-law"
                    } else {
                        &s.codec_name
                    });
                    ui.end_row();

                    ui.label(RichText::new("Raw WASAPI Capture").color(t.text_secondary));
                    ui.strong(format!("{:.2} MB", mb(s.raw_capture_bytes)));
                    ui.end_row();

                    ui.label(RichText::new("Compressed Upload").color(t.text_secondary));
                    ui.strong(format!("{:.2} MB", mb(s.compressed_upload_bytes)));
                    ui.end_row();

                    ui.label(RichText::new("Chunks / Errors").color(t.text_secondary));
                    ui.strong(format!("{} chunks · {} errors", s.chunks_sent, s.api_errors));
                    ui.end_row();
                });
        });
    }

    // ========================================================================
    // 4. Calendar, Memory Vault, Plugins & Organized 3-Tab Settings
    // ========================================================================
    fn render_calendar_view(&mut self, ui: &mut egui::Ui, t: &ThemePalette) {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.config.ics_calendar_url)
                    .hint_text("Paste Google / Outlook / Teams .ics URL to sync schedule...")
                    .desired_width(330.0),
            );
            if ui
                .add_enabled(
                    !self.ics_syncing,
                    egui::Button::new(if self.ics_syncing { "Syncing..." } else { "Sync .ICS" }),
                )
                .clicked()
            {
                let _ = save_config(&self.config);
                self.sync_ics_calendar();
            }
            if ui.button("Load File").clicked() {
                self.load_local_ics_file();
            }
            if self.meetings.len() <= 1
                && self
                    .meetings
                    .first()
                    .map(|m| m.segments.is_empty())
                    .unwrap_or(true)
            {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Preview Sample Week").clicked() {
                        self.seed_sample_calendar_week();
                    }
                });
            }
        });
        ui.add_space(8.0);

        if let Some(action) = render_teams_calendar(
            ui,
            &mut self.calendar_state,
            &self.meetings,
            &self.scheduled_events,
            t,
        ) {
            match action {
                CalendarAction::OpenMeeting(clicked_idx) => {
                    self.selected_meeting_idx = Some(clicked_idx);
                    self.sidebar_view = SidebarView::Meetings;
                    self.workspace_tab = WorkspaceTab::DocumentAndNotes;
                }
                CalendarAction::StartScheduled(ev) => {
                    self.create_new_meeting_with_title(ev.title.clone());
                    if !ev.attendees.is_empty() {
                        if let Some(m) = self.current_meeting_mut() {
                            m.notes_markdown =
                                format!("Attendees: {}\n\n", ev.attendees.join(", "));
                        }
                    }
                    self.status_line = format!("Ready to record '{}'", ev.title);
                }
            }
        }
    }

    fn render_memory_view(&mut self, ui: &mut egui::Ui, t: &ThemePalette) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Memory Vault")
                    .size(22.0)
                    .strong()
                    .color(t.text_primary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{} memories · memory.json", self.memory_vault.entries.len()))
                        .size(12.0)
                        .color(t.text_muted),
                );
            });
        });
        ui.label(
            RichText::new("Portable cross-meeting memory injected automatically into your Claude, Codex, Antigravity, BYOK, or local AI prompts.")
                .size(12.5)
                .color(t.text_secondary),
        );
        ui.add_space(12.0);

        card_frame(t, 12).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("new_mem_kind")
                    .selected_text(self.new_mem_kind.label())
                    .width(120.0)
                    .show_ui(ui, |ui| {
                        for k in [
                            MemoryKind::Person,
                            MemoryKind::Decision,
                            MemoryKind::ActionItem,
                            MemoryKind::Fact,
                        ] {
                            ui.selectable_value(&mut self.new_mem_kind, k, k.label());
                        }
                    });
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_mem_subject)
                        .hint_text("Person or topic")
                        .desired_width(160.0),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_mem_content)
                        .hint_text("What should Waffle remember?")
                        .desired_width((ui.available_width() - 95.0).max(180.0)),
                );
                let add = egui::Button::new(RichText::new("+ Add").strong().color(Color32::WHITE))
                    .fill(t.amber)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(8));
                if ui.add(add).clicked() && !self.new_mem_content.trim().is_empty() {
                    let subj = if self.new_mem_subject.trim().is_empty() {
                        self.new_mem_kind.label().to_string()
                    } else {
                        self.new_mem_subject.clone()
                    };
                    self.memory_vault.add_entry(
                        self.new_mem_kind,
                        subj,
                        self.new_mem_content.clone(),
                        None,
                        Some("Manual".into()),
                    );
                    let _ = self.memory_vault.save();
                    self.new_mem_subject.clear();
                    self.new_mem_content.clear();
                }
            });
        });

        ui.add_space(10.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.memory_search)
                .hint_text("Filter memories...")
                .desired_width(ui.available_width()),
        );
        ui.add_space(8.0);

        let q = self.memory_search.to_ascii_lowercase();
        let mut delete_id = None;
        let mut vault_changed = false;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for entry in &mut self.memory_vault.entries {
                    if !q.is_empty()
                        && !entry.subject.to_ascii_lowercase().contains(&q)
                        && !entry.content.to_ascii_lowercase().contains(&q)
                    {
                        continue;
                    }
                    let (bg, fg) = match entry.kind {
                        MemoryKind::Person => (t.indigo_soft, t.indigo),
                        MemoryKind::Decision => (t.amber_soft, t.amber),
                        MemoryKind::ActionItem => (t.berry_soft, t.berry),
                        MemoryKind::Fact => (t.matcha_soft, t.matcha),
                    };
                    card_frame(t, 10).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if entry.kind == MemoryKind::ActionItem {
                                if ui.checkbox(&mut entry.completed, "").changed() {
                                    vault_changed = true;
                                }
                            }
                            egui::Frame::NONE
                                .fill(bg)
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::symmetric(8, 2))
                                .show(ui, |ui| {
                                    ui.label(RichText::new(entry.kind.label()).size(10.5).strong().color(fg));
                                });
                            ui.strong(&entry.subject);
                            ui.label(RichText::new(&entry.content).color(t.text_secondary));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("×").clicked() {
                                    delete_id = Some(entry.id.clone());
                                }
                                if let Some(src) = &entry.source_meeting_title {
                                    ui.label(RichText::new(src).size(10.5).color(t.text_muted));
                                }
                            });
                        });
                    });
                    ui.add_space(5.0);
                }
            });

        if let Some(id) = delete_id {
            self.memory_vault.entries.retain(|e| e.id != id);
            vault_changed = true;
        }
        if vault_changed {
            let _ = self.memory_vault.save();
        }
    }

    fn render_plugins_view(&mut self, ui: &mut egui::Ui, t: &ThemePalette) {
        ui.label(
            RichText::new("Plugins & Local Models")
                .size(22.0)
                .strong()
                .color(t.text_primary),
        );
        ui.label(
            RichText::new("Download offline whisper.cpp & llama.cpp runtimes and models on demand while keeping Waffle a crisp 10 MB native app.")
                .size(12.5)
                .color(t.text_secondary),
        );
        ui.add_space(12.0);

        let specs = self.plugin_catalog.clone();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for cat in [
                PluginCategory::LocalSpeechEngine,
                PluginCategory::LocalSpeechModel,
                PluginCategory::LocalLlmEngine,
                PluginCategory::LocalLlmModel,
            ] {
                ui.label(
                    RichText::new(cat.label().to_uppercase())
                        .size(11.0)
                        .strong()
                        .color(t.text_muted),
                );
                ui.add_space(6.0);

                for spec in specs.iter().filter(|s| s.category == cat) {
                    let installed = is_plugin_installed(spec);
                    let progress = self.plugin_progress.get(spec.id).cloned();

                    card_frame(t, 14).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(spec.name)
                                            .size(13.5)
                                            .strong()
                                            .color(t.text_primary),
                                    );
                                    ui.label(RichText::new(spec.size_label).size(11.5).color(t.text_muted));
                                    if installed {
                                        egui::Frame::NONE
                                            .fill(t.matcha_soft)
                                            .corner_radius(CornerRadius::same(8))
                                            .inner_margin(Margin::symmetric(7, 1))
                                            .show(ui, |ui| {
                                                ui.label(RichText::new("Installed").size(10.5).strong().color(t.matcha));
                                            });
                                    }
                                });
                                ui.label(RichText::new(spec.description).size(12.0).color(t.text_secondary));
                            });

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if progress.is_some() {
                                    ui.label(RichText::new("Downloading...").size(12.0).color(t.amber));
                                } else if installed {
                                    if ui.small_button("Remove").clicked() {
                                        let _ = delete_plugin(spec);
                                    }
                                    if spec.category == PluginCategory::LocalSpeechModel
                                        && ui.button("Use for STT").clicked()
                                    {
                                        let fname = std::path::Path::new(spec.install_rel_path)
                                            .file_name()
                                            .and_then(|s| s.to_str())
                                            .unwrap_or("ggml-base.en.bin")
                                            .to_string();
                                        self.config.provider = ProviderKind::LocalWhisper;
                                        self.config.model = fname;
                                        let _ = save_config(&self.config);
                                        self.status_line = format!("Switched STT to {}", spec.name);
                                    } else if spec.category == PluginCategory::LocalLlmModel
                                        && ui.button("Use for AI").clicked()
                                    {
                                        let fname = std::path::Path::new(spec.install_rel_path)
                                            .file_name()
                                            .and_then(|s| s.to_str())
                                            .unwrap_or("Qwen2.5-1.5B-Instruct-Q4_K_M.gguf")
                                            .to_string();
                                        self.config.ai_provider = AiProviderKind::LocalLlamaCpp;
                                        self.config.ai_model = fname;
                                        let _ = save_config(&self.config);
                                        self.status_line = format!("Switched AI to {}", spec.name);
                                    }
                                } else {
                                    let dl = egui::Button::new(
                                        RichText::new("Download").strong().color(Color32::WHITE),
                                    )
                                    .fill(t.amber)
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(8));
                                    if ui.add(dl).clicked() {
                                        self.plugin_progress.insert(
                                            spec.id.to_string(),
                                            (0, None, "Starting...".into()),
                                        );
                                        spawn_plugin_download(
                                            &self.rt,
                                            spec.clone(),
                                            self.plugin_dl_tx.clone(),
                                        );
                                    }
                                }
                            });
                        });

                        if let Some((done, total, stage)) = progress {
                            ui.add_space(6.0);
                            let frac = total
                                .map(|tot| (done as f32 / tot.max(1) as f32).clamp(0.0, 1.0))
                                .unwrap_or(0.2);
                            let lbl = match total {
                                Some(tot) => format!(
                                    "{} ({:.1} / {:.1} MB)",
                                    stage,
                                    done as f64 / 1_048_576.0,
                                    tot as f64 / 1_048_576.0
                                ),
                                None => format!("{} ({:.1} MB)", stage, done as f64 / 1_048_576.0),
                            };
                            ui.add(egui::ProgressBar::new(frac).text(lbl).fill(t.matcha));
                        }
                    });
                    ui.add_space(6.0);
                }
                ui.add_space(8.0);
            }
        });
    }

    fn render_settings_view(&mut self, ui: &mut egui::Ui, t: &ThemePalette) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Settings & Providers")
                    .size(22.0)
                    .strong()
                    .color(t.text_primary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                segmented_tabs(
                    ui,
                    &mut self.settings_tab,
                    &[
                        (SettingsTab::AiAndPlans, "Connected Plans & AI"),
                        (SettingsTab::SpeechAndKeys, "Speech & API Keys"),
                        (SettingsTab::AudioAndAuto, "Audio & Automation"),
                    ],
                    t,
                );
            });
        });
        ui.add_space(14.0);

        let mut changed = false;

        egui::ScrollArea::vertical().show(ui, |ui| match self.settings_tab {
            SettingsTab::AiAndPlans => {
                card_frame(t, 16).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Connected Subscriptions & Local Runtimes").size(14.5).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Rescan").clicked() {
                                self.connected_providers = probe_connected_providers(&self.config);
                            }
                        });
                    });
                    ui.add_space(8.0);

                    ui.horizontal_wrapped(|ui| {
                        for st in self.connected_providers.clone() {
                            let active = self.config.ai_provider == st.kind;
                            egui::Frame::NONE
                                .fill(if active { t.matcha_soft } else { t.surface_subtle })
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if active { t.matcha } else { t.border },
                                ))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(12, 8))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let dot = if st.detected { t.matcha } else { t.text_muted };
                                        let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                        ui.painter().circle_filled(dr.center(), 3.8, dot);
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(st.kind.label()).size(12.0).strong());
                                            ui.label(RichText::new(&st.detail).size(10.5).color(t.text_secondary));
                                        });
                                        if ui.small_button(if active { "Active" } else { "Use" }).clicked() {
                                            self.config.ai_provider = st.kind;
                                            self.config.ai_model = st.kind.default_model().to_string();
                                            changed = true;
                                        }
                                    });
                                });
                        }
                    });
                });

                ui.add_space(12.0);
                card_frame(t, 16).show(ui, |ui| {
                    ui.label(RichText::new("Active AI Provider & Memory Behavior").size(14.5).strong());
                    ui.add_space(8.0);
                    egui::Grid::new("ai_cfg_grid").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                        ui.label("AI Engine");
                        let prev = self.config.ai_provider;
                        egui::ComboBox::from_id_salt("settings_ai_provider")
                            .selected_text(self.config.ai_provider.label())
                            .width(340.0)
                            .show_ui(ui, |ui| {
                                for &p in AiProviderKind::all() {
                                    ui.selectable_value(&mut self.config.ai_provider, p, p.label());
                                }
                            });
                        if self.config.ai_provider != prev {
                            self.config.ai_model = self.config.ai_provider.default_model().to_string();
                            changed = true;
                        }
                        ui.end_row();

                        ui.label("Model Override");
                        if ui
                            .add(egui::TextEdit::singleline(&mut self.config.ai_model).desired_width(340.0))
                            .changed()
                        {
                            changed = true;
                        }
                        ui.end_row();

                        ui.label("Ollama / LM Studio");
                        ui.horizontal(|ui| {
                            if ui.add(egui::TextEdit::singleline(&mut self.config.ollama_url).desired_width(166.0)).changed() {
                                changed = true;
                            }
                            if ui.add(egui::TextEdit::singleline(&mut self.config.lm_studio_url).desired_width(166.0)).changed() {
                                changed = true;
                            }
                        });
                        ui.end_row();
                    });

                    ui.add_space(10.0);
                    if pill_toggle(ui, &mut self.config.use_memory_in_ai, "Inject Cross-Meeting Memory Vault context into AI summaries", t) {
                        changed = true;
                    }
                    if pill_toggle(ui, &mut self.config.auto_extract_memory_on_summary, "Auto-extract People, Decisions & Action Items into memory.json", t) {
                        changed = true;
                    }
                    if pill_toggle(ui, &mut self.config.share_meetings_dir_with_plan_cli, "Share meetings/ directory with connected plan CLI (--add-dir)", t) {
                        changed = true;
                    }
                });
            }

            SettingsTab::SpeechAndKeys => {
                card_frame(t, 16).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Speech-to-Text Engine & BYOK Keys").size(14.5).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            pill_toggle(ui, &mut self.show_api_keys, "Reveal keys", t);
                        });
                    });
                    ui.add_space(8.0);
                    let masked = !self.show_api_keys;

                    egui::Grid::new("stt_keys_grid").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                        ui.label("Transcription Engine");
                        let prev = self.config.provider;
                        egui::ComboBox::from_id_salt("provider_combo")
                            .selected_text(self.config.provider.label())
                            .width(340.0)
                            .show_ui(ui, |ui| {
                                for p in [
                                    ProviderKind::Groq,
                                    ProviderKind::Deepgram,
                                    ProviderKind::OpenAI,
                                    ProviderKind::LocalWhisper,
                                    ProviderKind::CustomOpenAI,
                                    ProviderKind::DemoLocal,
                                ] {
                                    ui.selectable_value(&mut self.config.provider, p, p.label());
                                }
                            });
                        if self.config.provider != prev {
                            self.config.model = self.config.provider.default_model().to_string();
                            changed = true;
                        }
                        ui.end_row();

                        ui.label("STT Model");
                        egui::ComboBox::from_id_salt("model_combo")
                            .selected_text(&self.config.model)
                            .width(240.0)
                            .show_ui(ui, |ui| {
                                for &m in self.config.provider.available_models() {
                                    if ui.selectable_value(&mut self.config.model, m.to_string(), m).clicked() {
                                        changed = true;
                                    }
                                }
                            });
                        ui.end_row();

                        ui.label("Language");
                        if ui.add(egui::TextEdit::singleline(&mut self.config.language).desired_width(90.0)).changed() {
                            changed = true;
                        }
                        ui.end_row();

                        ui.label("Groq API Key");
                        if ui.add(egui::TextEdit::singleline(&mut self.config.groq_api_key).password(masked).hint_text("gsk_... ($0.04/hr STT + fast Llama LLM)").desired_width(340.0)).changed() {
                            changed = true;
                        }
                        ui.end_row();

                        ui.label("Deepgram API Key");
                        if ui.add(egui::TextEdit::singleline(&mut self.config.deepgram_api_key).password(masked).hint_text("Live WebSocket μ-law + native diarization").desired_width(340.0)).changed() {
                            changed = true;
                        }
                        ui.end_row();

                        ui.label("OpenAI API Key");
                        if ui.add(egui::TextEdit::singleline(&mut self.config.openai_api_key).password(masked).hint_text("sk-...").desired_width(340.0)).changed() {
                            changed = true;
                        }
                        ui.end_row();

                        ui.label("Anthropic API Key");
                        if ui.add(egui::TextEdit::singleline(&mut self.config.anthropic_api_key).password(masked).hint_text("sk-ant-...").desired_width(340.0)).changed() {
                            changed = true;
                        }
                        ui.end_row();

                        ui.label("Google Gemini Key");
                        if ui.add(egui::TextEdit::singleline(&mut self.config.gemini_api_key).password(masked).hint_text("AIza...").desired_width(340.0)).changed() {
                            changed = true;
                        }
                        ui.end_row();

                        ui.label("Custom STT URL");
                        if ui.add(egui::TextEdit::singleline(&mut self.config.custom_endpoint_url).desired_width(340.0)).changed() {
                            changed = true;
                        }
                        ui.end_row();

                        ui.label("Custom LLM URL");
                        if ui.add(egui::TextEdit::singleline(&mut self.config.custom_llm_url).desired_width(340.0)).changed() {
                            changed = true;
                        }
                        ui.end_row();
                    });
                });
            }

            SettingsTab::AudioAndAuto => {
                card_frame(t, 16).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Audio Devices & Signal Optimization").size(14.5).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Refresh Devices").clicked() {
                                self.devices = list_audio_devices();
                            }
                        });
                    });
                    ui.add_space(8.0);

                    egui::Grid::new("audio_grid").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                        ui.label("Your Name");
                        if ui.add(egui::TextEdit::singleline(&mut self.config.local_user_name).desired_width(220.0)).changed() {
                            changed = true;
                        }
                        ui.end_row();

                        ui.label("Microphone");
                        let mic_lbl = self.config.selected_mic_device.clone().unwrap_or_else(|| {
                            format!("Default ({})", self.devices.default_input.as_deref().unwrap_or("None"))
                        });
                        egui::ComboBox::from_id_salt("mic_dev_combo").selected_text(mic_lbl).width(320.0).show_ui(ui, |ui| {
                            if ui.selectable_label(self.config.selected_mic_device.is_none(), "System Default").clicked() {
                                self.config.selected_mic_device = None;
                                changed = true;
                            }
                            for dev in &self.devices.input_devices {
                                if ui.selectable_label(self.config.selected_mic_device.as_deref() == Some(dev.as_str()), dev).clicked() {
                                    self.config.selected_mic_device = Some(dev.clone());
                                    changed = true;
                                }
                            }
                        });
                        ui.end_row();

                        ui.label("Speakers Loopback");
                        let sys_lbl = self.config.selected_system_device.clone().unwrap_or_else(|| {
                            format!("Default ({})", self.devices.default_output.as_deref().unwrap_or("None"))
                        });
                        egui::ComboBox::from_id_salt("sys_dev_combo").selected_text(sys_lbl).width(320.0).show_ui(ui, |ui| {
                            if ui.selectable_label(self.config.selected_system_device.is_none(), "System Default").clicked() {
                                self.config.selected_system_device = None;
                                changed = true;
                            }
                            for dev in &self.devices.output_loopback_devices {
                                if ui.selectable_label(self.config.selected_system_device.as_deref() == Some(dev.as_str()), dev).clicked() {
                                    self.config.selected_system_device = Some(dev.clone());
                                    changed = true;
                                }
                            }
                        });
                        ui.end_row();

                        ui.label("VAD Strictness");
                        if ui.add(egui::Slider::new(&mut self.config.vad_aggressiveness, 0.5..=2.2)).changed() {
                            changed = true;
                        }
                        ui.end_row();

                        ui.label("Chunk Window");
                        if ui.add(egui::Slider::new(&mut self.config.max_chunk_secs, 4.0..=18.0).suffix(" s")).changed() {
                            changed = true;
                        }
                        ui.end_row();
                    });
                });

                ui.add_space(12.0);
                card_frame(t, 16).show(ui, |ui| {
                    ui.label(RichText::new("Background Tray & Call Automation").size(14.5).strong());
                    ui.add_space(8.0);
                    if pill_toggle(ui, &mut self.config.auto_detect_meetings, "Auto-detect Zoom / Teams / Meet / Slack calls & pop up Glass Bar", t) {
                        self.auto_detect_enabled.store(self.config.auto_detect_meetings, Ordering::Relaxed);
                        changed = true;
                    }
                    if pill_toggle(ui, &mut self.config.auto_stop_on_call_end, "Auto-stop & save when call releases microphone", t) {
                        changed = true;
                    }
                    if pill_toggle(ui, &mut self.config.read_speaker_names_uia, "Read real speaker names via Windows UI Automation", t) {
                        changed = true;
                    }
                    if pill_toggle(ui, &mut self.config.echo_suppression, "Two-stage acoustic + text echo deduplication", t) {
                        changed = true;
                    }
                    if pill_toggle(ui, &mut self.config.diarize_system_speakers, "Local speaker clustering on system audio ($0 extra cost)", t) {
                        changed = true;
                    }
                    if pill_toggle(ui, &mut self.config.minimize_to_tray_on_close, "Keep running silently in Windows system tray on close", t) {
                        changed = true;
                    }
                    if pill_toggle(ui, &mut self.config.start_in_mini_popup, "Launch directly into Translucent Glass Mini Popover", t) {
                        changed = true;
                    }
                    if pill_toggle(ui, &mut self.config.save_local_audio, "Archive 16kHz audio locally (audio/mixed.wav)", t) {
                        changed = true;
                    }
                });
            }
        });

        if changed {
            let _ = save_config(&self.config);
            self.status_line = "Settings saved".into();
        }
    }

    fn render_benchmarks_view(&mut self, ui: &mut egui::Ui, t: &ThemePalette) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Benchmarks")
                    .size(22.0)
                    .strong()
                    .color(t.text_primary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let run_btn = egui::Button::new(
                    RichText::new("Run Live 5-Min Benchmark")
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(t.amber)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(8));
                if ui.add(run_btn).clicked() {
                    let report = run_pipeline_benchmark();
                    let _ = std::fs::write("BENCHMARKS.md", render_benchmark_markdown(&report));
                    self.status_line = format!(
                        "Benchmark: {:.0}x RT · {:.1}% saved",
                        report.realtime_speed_factor, report.flac_bandwidth_saved_pct
                    );
                    self.benchmark_report = Some(report);
                }
            });
        });
        ui.add_space(12.0);

        if self.benchmark_report.is_none() {
            self.benchmark_report = Some(run_pipeline_benchmark());
        }

        if let Some(r) = &self.benchmark_report {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    metric_tile(
                        ui,
                        "Pipeline Speed",
                        &format!("{:.0}x RT", r.realtime_speed_factor),
                        &format!("{:.0} ms CPU / 5 min", r.total_pipeline_wall_ms),
                        t.matcha,
                        t,
                    );
                    metric_tile(
                        ui,
                        "Bandwidth Saved",
                        &format!("{:.1}%", r.flac_bandwidth_saved_pct),
                        &format!("{:.1}x FLAC reduction", r.flac_total_compression_ratio),
                        t.amber,
                        t,
                    );
                    metric_tile(
                        ui,
                        "Memory BM25 (500)",
                        &format!("{:.2} ms", r.memory_bm25_500_query_ms),
                        "Pure-Rust local recall",
                        t.indigo,
                        t,
                    );
                    metric_tile(
                        ui,
                        "RAM Footprint",
                        &format!("{:.0} MB", current_process_rss_mb()),
                        "vs 400MB-4GB Yogurt",
                        t.text_primary,
                        t,
                    );
                });

                ui.add_space(14.0);
                card_frame(t, 16).show(ui, |ui| {
                    egui::Grid::new("bench_compare_grid")
                        .num_columns(5)
                        .spacing([22.0, 9.0])
                        .striped(true)
                        .show(ui, |ui| {
                            ui.strong("App / Engine");
                            ui.strong("AI & STT Flexibility");
                            ui.strong("RAM");
                            ui.strong("Cost / Hour");
                            ui.strong("30 hrs / Month");
                            ui.end_row();

                            ui.strong("Waffle (Groq + Plans)");
                            ui.label("BYOK + Plugins + Plans");
                            ui.label(format!("~{:.0} MB", r.process_rss_mb));
                            ui.strong(format!("${:.4}/hr", r.groq_optimized_usd_hr));
                            ui.strong(format!("$0 – ${:.2}/mo", r.groq_optimized_usd_hr * 30.0));
                            ui.end_row();

                            ui.strong("Waffle (Local whisper.cpp)");
                            ui.label("100% Offline Plugin");
                            ui.label(format!("~{:.0} MB + model", r.process_rss_mb));
                            ui.strong("$0.00/hr");
                            ui.strong("$0.00/mo");
                            ui.end_row();

                            ui.label("FrigadeHQ / Yogurt");
                            ui.label("Local whisper/llama only");
                            ui.label("400MB–4GB");
                            ui.label("$0.00/hr");
                            ui.label("$0.00/mo");
                            ui.end_row();

                            ui.label("Granola Business");
                            ui.label("Managed Cloud Only");
                            ui.label("150–350MB");
                            ui.label("~$0.47/hr");
                            ui.label("$14.00/mo");
                            ui.end_row();

                            ui.label("Otter.ai Pro");
                            ui.label("Cloud + Call Bot");
                            ui.label("200–400MB");
                            ui.label("~$0.85/hr");
                            ui.label("$16.99/mo");
                            ui.end_row();

                            ui.label("Fireflies.ai Pro");
                            ui.label("Cloud + Call Bot");
                            ui.label("150–250MB");
                            ui.label("~$0.60/hr");
                            ui.label("$18.00/mo");
                            ui.end_row();
                        });
                });
            });
        }
    }
}

fn metric_tile(
    ui: &mut egui::Ui,
    title: &str,
    big: &str,
    sub: &str,
    accent: Color32,
    t: &ThemePalette,
) {
    card_frame(t, 14).show(ui, |ui| {
        ui.set_min_width(150.0);
        ui.label(RichText::new(title).size(11.0).color(t.text_muted));
        ui.add_space(2.0);
        ui.label(RichText::new(big).size(20.0).strong().color(accent));
        ui.label(RichText::new(sub).size(11.0).color(t.text_secondary));
    });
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
