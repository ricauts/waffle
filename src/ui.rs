//! Waffle — Clean, minimalist native Windows desktop UI + floating Mini Recorder pop-up +
//! Microsoft Teams-style Meeting Calendar + System Tray + Meeting Auto-Detector.

use crate::ai::{
    apply_memories_from_ai_output, build_ask_prompt, build_summary_prompt, probe_connected_providers,
    run_ai_completion, strip_memory_tags_for_display, AiTaskResult, ConnectedProviderStatus,
};
use crate::audio::{list_audio_devices, AudioPipelineMessage, CaptureSession};
use crate::autodetect::{detect_active_meeting, set_keep_awake, DetectedMeeting};
use crate::benchmark::{
    current_process_rss_mb, render_benchmark_markdown, run_pipeline_benchmark, BenchmarkReport,
};
use crate::brand::{
    apply_waffle_theme, paint_waffle_logo, ACCENT_AMBER, ACCENT_AMBER_LIGHT, ACCENT_BERRY,
    ACCENT_BERRY_LIGHT, ACCENT_BLUEBERRY, ACCENT_BLUEBERRY_LIGHT, ACCENT_MATCHA,
    ACCENT_MATCHA_LIGHT, APP_NAME, APP_TAGLINE, BG_CANVAS, BG_CARD, BG_SIDEBAR, BG_SUBTLE,
    BORDER_WARM, INK_MUTED, INK_PRIMARY, INK_SECONDARY,
};
use crate::calendar::{render_teams_calendar, CalendarAction, CalendarState};
use crate::call_names::{CallNameWatcher, SpeakerNameTimeline};
use crate::config::{load_config, save_config};
use crate::echo_dedup::insert_with_echo_dedup;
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
use egui::{Color32, CornerRadius, FontId, Margin, RichText, Stroke, Vec2, ViewportCommand, WindowLevel};
use std::collections::BTreeMap;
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
    Calendar,
    Meetings,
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

pub struct TranscribeApp {
    rt: tokio::runtime::Runtime,
    config: AppConfig,
    devices: AudioDeviceList,

    window_mode: WindowMode,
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

    // Synced `.ics` calendar events (Google Calendar / Outlook / Teams)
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
    calendar_state: CalendarState,
    raw_include_timestamps: bool,
    show_api_keys: bool,

    // Active recording state
    capture_session: Option<CaptureSession>,
    ui_rx: Option<mpsc::UnboundedReceiver<PipelineEvent>>,
    mic_rms: f32,
    system_rms: f32,
    mic_speaking: bool,
    system_speaking: bool,
    interim_by_channel: BTreeMap<String, (String, String)>,

    // Speaker renaming inline editor
    renaming_speaker_id: Option<String>,
    rename_draft: String,

    // Status & benchmarks
    status_line: String,
    last_error: Option<String>,
    benchmark_report: Option<BenchmarkReport>,
}

impl TranscribeApp {
    pub fn new(cc: &eframe::CreationContext<'_>, start_mini: bool) -> Self {
        apply_waffle_theme(&cc.egui_ctx);

        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(4)
            .build()
            .expect("failed to start tokio runtime");

        let config = load_config();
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

        // Background WASAPI mic-session + window meeting detector thread (scans every 3s)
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
                            // Non-activating wake: make Mini Recorder visible WITHOUT stealing keyboard focus
                            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                            ctx.request_repaint();
                        }
                    } else if active_call_key.is_some() {
                        absence_streak += 1;
                        // 4 consecutive misses (~12s grace period) -> call ended cleanly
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
            window_mode: if start_mini {
                WindowMode::MiniPopup
            } else {
                WindowMode::Dashboard
            },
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
            calendar_state: CalendarState::default(),
            raw_include_timestamps: true,
            show_api_keys: false,
            capture_session: None,
            ui_rx: None,
            mic_rms: 0.0,
            system_rms: 0.0,
            mic_speaking: false,
            system_speaking: false,
            interim_by_channel: BTreeMap::new(),
            renaming_speaker_id: None,
            rename_draft: String::new(),
            status_line: "Ready — running in background tray. Click Record anytime.".to_string(),
            last_error: None,
            benchmark_report: None,
        };

        if !app.config.ics_calendar_url.trim().is_empty() {
            app.sync_ics_calendar();
        }
        app
    }

    fn sync_ics_calendar(&mut self) {
        let url = self.config.ics_calendar_url.trim().to_string();
        if url.is_empty() {
            self.status_line = "Enter an .ics calendar URL in Calendar or Settings first.".into();
            return;
        }
        let (tx, rx) = std_mpsc::channel();
        self.ics_rx = Some(rx);
        self.ics_syncing = true;
        self.status_line = "Syncing .ics calendar feed...".into();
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
                    self.status_line = format!("Loaded {} calendar events from .ics file.", count);
                }
                Err(e) => {
                    self.last_error = Some(format!("Failed to load .ics file: {}", e));
                }
            }
        }
    }

    fn switch_to_mini_popup(&mut self, ctx: &egui::Context, steal_focus: bool) {
        self.window_mode = WindowMode::MiniPopup;
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(380.0, 182.0)));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(450.0, 212.0)));
        if steal_focus {
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
    }

    fn switch_to_dashboard(&mut self, ctx: &egui::Context) {
        self.window_mode = WindowMode::Dashboard;
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(880.0, 580.0)));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(1220.0, 790.0)));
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
        // If current meeting already has segments from an older meeting, start a fresh meeting automatically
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
        // Pre-seed notes header with scheduled calendar attendees if available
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
                    "Recording live ({} · {})",
                    self.config.capture_mode.label(),
                    self.config.provider.short_label()
                );
            }
            Err(e) => {
                self.last_error = Some(format!("Failed to start audio capture: {}", e));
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
            self.interim_by_channel.clear();
            self.status_line = "Saved meeting.md & raw_transcript.txt!".to_string();
        }
    }

    fn import_wav_file(&mut self) {
        if self.capture_session.is_some() {
            self.last_error =
                Some("Stop the current recording before importing a WAV file.".into());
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

    /// Optional helper so users can immediately preview the Teams-style calendar layout with sample transcripts.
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
                    ("you", "Morning everyone! Shipping the pure-Rust WASAPI loopback today."),
                    ("speaker_1", "Nice — how is the compression ratio looking on Groq Turbo?"),
                    ("speaker_2", "About 98% bandwidth saved with FLAC + VAD silence gating."),
                ],
            ),
            (
                mon + chrono::Duration::days(1),
                11,
                0,
                45,
                "Design Review: Waffle Branding",
                vec![
                    ("speaker_1", "Let's keep the palette warm oat milk, maple amber, and matcha teal."),
                    ("you", "Love it — way friendlier than plain gray enterprise apps."),
                ],
            ),
            (
                today,
                14,
                0,
                50,
                "Customer Discovery Call — Acme",
                vec![
                    ("speaker_1", "We hate when a meeting bot joins our customer calls."),
                    ("you", "Waffle captures both mic and speakers locally with zero bots."),
                    ("speaker_2", "And bringing our own Groq key drops cost from $18/mo to under $1."),
                ],
            ),
            (
                mon + chrono::Duration::days(3),
                16,
                0,
                30,
                "Sprint Retro & Roadmap",
                vec![
                    ("you", "Next up: optional AI summaries and action-item extraction on top of transcript.json."),
                    ("speaker_1", "Clean separation between raw transcripts and future AI tools makes that trivial."),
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
            m.speakers.insert("speaker_1".into(), "Alex".into());
            m.speakers.insert("speaker_2".into(), "Maya".into());
            m.notes_markdown = format!("- Sample meeting note for {}", title);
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
                    latency_ms: 280,
                });
            }
            let _ = save_meeting(&m);
            self.meetings.push(m);
        }
        self.meetings.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        self.selected_meeting_idx = Some(0);
        self.status_line = "Added 4 sample meetings to preview the Teams-style calendar.".into();
    }

    fn process_background_commands(&mut self, ctx: &egui::Context) {
        // 1. Handle Windows system tray clicks & menu commands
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

        // 2. Handle WASAPI mic-session auto-detect AND auto-stop on call end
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
                        self.status_line = format!(
                            "Detected {} {}!",
                            detected.app_name,
                            if detected.from_active_mic { "(mic active)" } else { "window" }
                        );
                        self.detected_meeting_banner = Some(detected);
                        // Pop up Mini Recorder WITHOUT stealing keyboard focus from the call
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
                        self.status_line =
                            "Call ended — Waffle auto-stopped & saved meeting.md + raw_transcript.txt!"
                                .into();
                    }
                }
            }
        }

        // 3. Receive completed `.ics` calendar sync results
        if let Some(rx) = &self.ics_rx {
            if let Ok(res) = rx.try_recv() {
                self.ics_syncing = false;
                self.ics_rx = None;
                match res {
                    Ok(events) => {
                        let count = events.len();
                        self.scheduled_events = events;
                        self.status_line = format!("Synced {} scheduled events from .ics calendar.", count);
                    }
                    Err(e) => {
                        self.last_error = Some(format!("Calendar .ics sync error: {}", e));
                    }
                }
            }
        }

        // 4. Receive completed AI Summary / Ask Q&A results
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
                                "AI Summary generated via {} in {:.1}s (+{} memories saved).",
                                ai_res.provider_label,
                                ai_res.latency_ms as f64 / 1000.0,
                                added_mem
                            );
                        } else {
                            self.ask_answer = ai_res.output_markdown;
                            self.ask_meta = format!(
                                "Answered via {} in {:.1}s",
                                ai_res.provider_label,
                                ai_res.latency_ms as f64 / 1000.0
                            );
                            self.status_line = self.ask_meta.clone();
                        }
                    }
                    Err(e) => {
                        self.last_error = Some(format!("AI error: {}", e));
                    }
                }
            }
        }

        // 5. Receive downloadable plugin progress updates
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
                    self.last_error = Some(format!("Plugin '{}' download failed: {}", plugin_id, error));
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
        let provider_label = format!(
            "{} ({})",
            cfg.ai_provider.label(),
            if cfg.active_ai_model().is_empty() {
                "default".to_string()
            } else {
                cfg.active_ai_model()
            }
        );

        let (tx, rx) = std_mpsc::channel();
        self.ai_rx = Some(rx);
        self.ai_busy = true;
        self.last_error = None;
        self.status_line = format!("Generating AI summary via {}...", cfg.ai_provider.label());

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
                        // Use stable slugified speaker_id for real UIA participant names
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
                PipelineEvent::StatusMessage(msg) => {
                    self.status_line = msg;
                }
                PipelineEvent::Error(err) => {
                    self.last_error = Some(err);
                }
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
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_background_commands(ctx);
        self.drain_pipeline_events();

        // Intercept window X button -> minimize quietly to Windows System Tray unless explicitly quitting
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
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }

        match self.window_mode {
            WindowMode::MiniPopup => self.render_mini_recorder_popup(ctx),
            WindowMode::Dashboard => self.render_full_dashboard(ctx),
        }
    }
}

impl TranscribeApp {
    /// Lightweight floating screen-recorder-style voice pop-up (always-on-top, super fast controls).
    fn render_mini_recorder_popup(&mut self, ctx: &egui::Context) {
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
            .frame(
                egui::Frame::NONE
                    .fill(BG_CANVAS)
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                // Header row: Waffle mascot + brand + timer + Dashboard / Hide-to-Tray
                ui.horizontal(|ui| {
                    paint_waffle_logo(ui, 26.0);
                    ui.label(
                        RichText::new(APP_NAME)
                            .size(16.0)
                            .strong()
                            .color(INK_PRIMARY),
                    );
                    if is_recording {
                        let badge_bg = if is_paused {
                            ACCENT_AMBER_LIGHT
                        } else {
                            ACCENT_BERRY_LIGHT
                        };
                        let badge_fg = if is_paused { ACCENT_AMBER } else { ACCENT_BERRY };
                        egui::Frame::NONE
                            .fill(badge_bg)
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(8, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{} {}",
                                        if is_paused { "PAUSED" } else { "● REC" },
                                        format_timestamp(elapsed_ms)
                                    ))
                                    .size(11.5)
                                    .strong()
                                    .color(badge_fg),
                                );
                            });
                    } else {
                        ui.label(
                            RichText::new("Voice Recorder")
                                .size(11.5)
                                .color(INK_SECONDARY),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button("Tray —")
                            .on_hover_text("Hide to Windows system tray (keeps recording)")
                            .clicked()
                        {
                            self.hide_to_tray(ctx);
                        }
                        if ui
                            .small_button("Dashboard ↗")
                            .on_hover_text("Open full Waffle Dashboard & Calendar")
                            .clicked()
                        {
                            self.switch_to_dashboard(ctx);
                        }
                    });
                });

                // Optional auto-detected meeting callout
                if let Some(det) = self.detected_meeting_banner.clone() {
                    ui.add_space(6.0);
                    egui::Frame::NONE
                        .fill(ACCENT_AMBER_LIGHT)
                        .stroke(Stroke::new(1.0_f32, ACCENT_AMBER))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("Detected {} — Record now?", det.app_name))
                                        .size(11.5)
                                        .strong()
                                        .color(INK_PRIMARY),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("×").clicked() {
                                            self.last_dismissed_window =
                                                Some(det.window_title.clone());
                                            self.detected_meeting_banner = None;
                                        }
                                    },
                                );
                            });
                        });
                }

                ui.add_space(10.0);

                // Main transport pill: Record / Play-Pause / Stop & Save + Audio Source toggle
                egui::Frame::NONE
                    .fill(BG_CARD)
                    .stroke(Stroke::new(1.0_f32, BORDER_WARM))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if !is_recording {
                                let rec = egui::Button::new(
                                    RichText::new("●  Record")
                                        .size(13.5)
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(ACCENT_BERRY)
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(104.0, 32.0));
                                if ui.add(rec).clicked() {
                                    self.start_recording();
                                }
                            } else {
                                let play_pause = egui::Button::new(
                                    RichText::new(if is_paused { "▶  Play" } else { "⏸  Pause" })
                                        .size(13.0)
                                        .strong()
                                        .color(INK_PRIMARY),
                                )
                                .fill(ACCENT_AMBER_LIGHT)
                                .stroke(Stroke::new(1.0_f32, ACCENT_AMBER))
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(92.0, 32.0));
                                if ui.add(play_pause).clicked() {
                                    if let Some(s) = &self.capture_session {
                                        s.set_paused(!is_paused);
                                    }
                                }

                                let stop = egui::Button::new(
                                    RichText::new("■  Stop & Save")
                                        .size(13.0)
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(INK_PRIMARY)
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(112.0, 32.0));
                                if ui.add(stop).clicked() {
                                    self.stop_recording();
                                }
                            }

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_enabled_ui(!is_recording, |ui| {
                                        egui::ComboBox::from_id_salt("mini_capture_mode")
                                            .selected_text(match self.config.capture_mode {
                                                CaptureMode::MicAndSystem => "Mic + Speakers",
                                                CaptureMode::MicOnly => "Mic Only",
                                                CaptureMode::SystemOnly => "Speakers Only",
                                            })
                                            .width(118.0)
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
                                },
                            );
                        });

                        ui.add_space(8.0);

                        // Dual live audio meters (Your Mic + Your Speakers)
                        ui.horizontal(|ui| {
                            render_level_meter(ui, "Mic (You)", self.mic_rms, self.mic_speaking);
                            ui.add_space(12.0);
                            render_level_meter(
                                ui,
                                "Speakers (Loopback)",
                                self.system_rms,
                                self.system_speaking,
                            );
                            if let Some(m) = self.selected_meeting_idx.and_then(|i| self.meetings.get(i)) {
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
                                                .color(ACCENT_MATCHA),
                                            );
                                        },
                                    );
                                }
                            }
                        });
                    });

                ui.add_space(6.0);

                // Compact live caption / active UIA speaker / status footer
                let live_preview = self
                    .interim_by_channel
                    .values()
                    .next()
                    .map(|(_, txt)| format!("Live: {}", txt))
                    .or_else(|| {
                        if is_recording {
                            self.speaker_timeline
                                .latest_speaker()
                                .map(|name| format!("Active speaker (UIA): {}", name))
                        } else {
                            None
                        }
                    })
                    .or_else(|| {
                        self.selected_meeting_idx
                            .and_then(|i| self.meetings.get(i))
                            .and_then(|m| m.segments.last())
                            .map(|seg| format!("{}: {}", seg.speaker_id, seg.text))
                    })
                    .unwrap_or_else(|| self.status_line.clone());

                ui.label(
                    RichText::new(live_preview)
                        .size(11.5)
                        .color(INK_SECONDARY),
                );
            });
    }

    fn render_full_dashboard(&mut self, ctx: &egui::Context) {
        // Left Sidebar
        egui::SidePanel::left("sidebar")
            .resizable(true)
            .default_width(258.0)
            .min_width(220.0)
            .frame(
                egui::Frame::NONE
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER_WARM))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                self.render_sidebar(ui, ctx);
            });

        // Bottom Status Bar
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::NONE
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER_WARM))
                    .inner_margin(Margin::symmetric(14, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&self.status_line)
                            .size(12.0)
                            .color(INK_SECONDARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let rss = current_process_rss_mb();
                        ui.label(
                            RichText::new(format!(
                                "{} · Pure Rust · {:.0} MB RAM · {}",
                                APP_NAME,
                                rss,
                                self.config.provider.short_label()
                            ))
                            .size(11.5)
                            .color(INK_MUTED),
                        );
                    });
                });
            });

        // Main Workspace
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(BG_CANVAS)
                    .inner_margin(Margin::same(22)),
            )
            .show(ctx, |ui| {
                if let Some(err) = self.last_error.clone() {
                    egui::Frame::NONE
                        .fill(ACCENT_BERRY_LIGHT)
                        .stroke(Stroke::new(1.0_f32, ACCENT_BERRY))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("Warning: {}", err))
                                        .color(ACCENT_BERRY)
                                        .size(12.5),
                                );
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
                    ui.add_space(10.0);
                }

                match self.sidebar_view {
                    SidebarView::Calendar => self.render_calendar_view(ui),
                    SidebarView::Meetings => self.render_meeting_workspace(ui, ctx),
                    SidebarView::Memory => self.render_memory_view(ui),
                    SidebarView::Plugins => self.render_plugins_view(ui),
                    SidebarView::Settings => self.render_settings_view(ui),
                    SidebarView::Benchmarks => self.render_benchmarks_view(ui),
                }
            });
    }

    fn render_sidebar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Waffle Brand Header
        ui.horizontal(|ui| {
            paint_waffle_logo(ui, 34.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(APP_NAME)
                        .font(FontId::proportional(19.0))
                        .strong()
                        .color(INK_PRIMARY),
                );
                ui.label(
                    RichText::new("open-source meeting notes")
                        .size(10.5)
                        .color(INK_SECONDARY),
                );
            });
        });

        ui.add_space(10.0);

        // Primary Actions: + New Meeting + Mini Pop-up Launcher
        ui.horizontal(|ui| {
            let new_btn = egui::Button::new(
                RichText::new("+ New Meeting")
                    .size(13.0)
                    .strong()
                    .color(Color32::WHITE),
            )
            .fill(ACCENT_AMBER)
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(ui.available_width() - 86.0, 32.0));
            if ui.add(new_btn).clicked() {
                self.create_new_meeting();
            }

            let mini_btn = egui::Button::new(
                RichText::new("Mini ↘")
                    .size(12.0)
                    .strong()
                    .color(INK_PRIMARY),
            )
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_WARM))
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(78.0, 32.0));
            if ui
                .add(mini_btn)
                .on_hover_text("Switch to lightweight floating Mini Recorder pop-up")
                .clicked()
            {
                self.switch_to_mini_popup(ctx, true);
            }
        });

        ui.add_space(10.0);

        // Primary Navigation Pills (Calendar + Meetings)
        ui.horizontal(|ui| {
            let cal_sel = self.sidebar_view == SidebarView::Calendar;
            if ui
                .selectable_label(cal_sel, RichText::new("Calendar").size(13.0).strong())
                .clicked()
            {
                self.sidebar_view = SidebarView::Calendar;
            }
            ui.add_space(6.0);
            let mtg_sel = self.sidebar_view == SidebarView::Meetings;
            if ui
                .selectable_label(mtg_sel, RichText::new("Transcripts").size(13.0).strong())
                .clicked()
            {
                self.sidebar_view = SidebarView::Meetings;
            }
        });

        ui.add_space(8.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.search_query)
                .hint_text("Search meetings & text...")
                .desired_width(ui.available_width()),
        );
        ui.add_space(8.0);

        let query = self.search_query.to_ascii_lowercase();
        let mut clicked_idx = None;
        let mut delete_idx = None;

        egui::ScrollArea::vertical()
            .id_salt("meeting_list")
            .max_height((ui.available_height() - 165.0).max(110.0))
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

                    let fill = if selected { BG_CARD } else { Color32::TRANSPARENT };
                    let stroke = if selected {
                        Stroke::new(1.0_f32, ACCENT_AMBER)
                    } else {
                        Stroke::NONE
                    };

                    let resp = egui::Frame::NONE
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(&m.title)
                                    .size(13.0)
                                    .strong()
                                    .color(INK_PRIMARY),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} · {} · {} turns",
                                    m.created_at.format("%b %d, %H:%M"),
                                    format_timestamp(m.duration_ms),
                                    m.segments.len()
                                ))
                                .size(11.0)
                                .color(INK_SECONDARY),
                            );
                        })
                        .response
                        .interact(egui::Sense::click());

                    if resp.clicked() {
                        clicked_idx = Some(idx);
                    }
                    resp.context_menu(|ui| {
                        if ui.button("Open Meeting Folder").clicked() {
                            open_in_explorer(&meeting_dir(m));
                            ui.close_menu();
                        }
                        if ui.button("Delete Meeting").clicked() {
                            delete_idx = Some(idx);
                            ui.close_menu();
                        }
                    });
                    ui.add_space(4.0);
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
                if self.meetings.is_empty() {
                    self.selected_meeting_idx = None;
                } else {
                    self.selected_meeting_idx = Some(0);
                }
            }
        }

        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(4.0);
            if ui
                .selectable_label(
                    self.sidebar_view == SidebarView::Benchmarks,
                    RichText::new("Benchmarks vs Yogurt & Apps").size(12.5),
                )
                .clicked()
            {
                self.sidebar_view = SidebarView::Benchmarks;
            }
            ui.add_space(3.0);
            if ui
                .selectable_label(
                    self.sidebar_view == SidebarView::Settings,
                    RichText::new("Providers, Plans & Settings").size(12.5),
                )
                .clicked()
            {
                self.connected_providers = probe_connected_providers(&self.config);
                self.sidebar_view = SidebarView::Settings;
            }
            ui.add_space(3.0);
            if ui
                .selectable_label(
                    self.sidebar_view == SidebarView::Plugins,
                    RichText::new("Plugins & Local Models").size(12.5),
                )
                .clicked()
            {
                self.sidebar_view = SidebarView::Plugins;
            }
            ui.add_space(3.0);
            if ui
                .selectable_label(
                    self.sidebar_view == SidebarView::Memory,
                    RichText::new(format!("Memory Vault ({})", self.memory_vault.entries.len()))
                        .size(12.5),
                )
                .clicked()
            {
                self.sidebar_view = SidebarView::Memory;
            }
            ui.separator();
        });
    }

    fn render_calendar_view(&mut self, ui: &mut egui::Ui) {
        // Quick `.ics` Calendar Feed bar right inside the Teams-style Calendar
        ui.horizontal(|ui| {
            ui.label(RichText::new(".ics Feed:").size(12.0).color(INK_SECONDARY));
            let url_changed = ui
                .add(
                    egui::TextEdit::singleline(&mut self.config.ics_calendar_url)
                        .hint_text("Paste Google Calendar / Outlook / Teams .ics URL...")
                        .desired_width(310.0),
                )
                .changed();
            if url_changed {
                let _ = save_config(&self.config);
            }
            if ui
                .add_enabled(!self.ics_syncing, egui::Button::new(if self.ics_syncing { "Syncing..." } else { "Sync .ICS" }))
                .clicked()
            {
                self.sync_ics_calendar();
            }
            if ui.small_button("Load .ICS File").clicked() {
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
                    if ui.small_button("Load Sample Week Preview").clicked() {
                        self.seed_sample_calendar_week();
                    }
                });
            }
        });
        ui.add_space(6.0);

        if let Some(action) = render_teams_calendar(
            ui,
            &mut self.calendar_state,
            &self.meetings,
            &self.scheduled_events,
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
                    self.status_line = format!(
                        "Ready to record '{}' — click Start Recording whenever the call begins.",
                        ev.title
                    );
                }
            }
        }
    }

    fn render_meeting_workspace(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(idx) = self.selected_meeting_idx else {
            ui.centered_and_justified(|ui| {
                if ui.button("+ Create Your First Meeting").clicked() {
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
                        .font(FontId::proportional(24.0))
                        .frame(false)
                        .desired_width((ui.available_width() - 290.0).max(180.0)),
                );
                if resp.changed() {
                    title_changed = true;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Open Folder").clicked() {
                        let _ = save_meeting(m);
                        open_in_explorer(&meeting_dir(m));
                    }
                    if ui.button("Import .WAV").clicked() {
                        trigger_import = true;
                    }
                    if ui.button("Pop-out Mini").clicked() {
                        trigger_mini = true;
                    }
                });
            });

            if let Some(m) = self.meetings.get(idx) {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{}  ·  {}  ·  {}",
                            m.created_at.format("%A, %b %d %Y · %H:%M"),
                            format_timestamp(m.duration_ms),
                            m.provider_used
                        ))
                        .size(12.0)
                        .color(INK_SECONDARY),
                    );

                    if m.stats.raw_capture_bytes > 0 {
                        ui.add_space(10.0);
                        egui::Frame::NONE
                            .fill(ACCENT_MATCHA_LIGHT)
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(10, 3))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{:.1}% saved · {:.0}% silence gated · ${:.4} · {}ms",
                                        m.stats.bandwidth_saved_pct(),
                                        m.stats.silence_gated_pct(),
                                        m.stats.estimated_cost_usd,
                                        m.stats.avg_latency_ms()
                                    ))
                                    .size(11.5)
                                    .color(ACCENT_MATCHA),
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

        // Recording Controls Bar
        egui::Frame::NONE
            .fill(BG_SUBTLE)
            .stroke(Stroke::new(1.0_f32, BORDER_WARM))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if !is_recording {
                        let rec_btn = egui::Button::new(
                            RichText::new("●  Start Recording")
                                .size(13.5)
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(ACCENT_BERRY)
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(145.0, 32.0));
                        if ui.add(rec_btn).clicked() {
                            self.start_recording();
                        }
                    } else {
                        let stop_btn = egui::Button::new(
                            RichText::new("■  Stop & Save")
                                .size(13.5)
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(INK_PRIMARY)
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(118.0, 32.0));
                        if ui.add(stop_btn).clicked() {
                            self.stop_recording();
                        }

                        let pause_lbl = if is_paused { "▶ Play" } else { "⏸ Pause" };
                        if ui.button(pause_lbl).clicked() {
                            if let Some(s) = &self.capture_session {
                                s.set_paused(!is_paused);
                            }
                        }
                    }

                    ui.add_space(10.0);

                    ui.add_enabled_ui(!is_recording, |ui| {
                        egui::ComboBox::from_id_salt("capture_mode_bar")
                            .selected_text(self.config.capture_mode.label())
                            .width(205.0)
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

                    ui.add_space(12.0);
                    render_level_meter(ui, "You (Mic)", self.mic_rms, self.mic_speaking);
                    ui.add_space(10.0);
                    render_level_meter(
                        ui,
                        "Others (Speakers)",
                        self.system_rms,
                        self.system_speaking,
                    );
                });
            });

        ui.add_space(10.0);

        // Speaker Pills (click any pill to rename speaker across entire meeting)
        let speaker_ids: Vec<(String, String)> = self.meetings[idx]
            .speakers
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();

        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Speakers:").size(12.0).color(INK_SECONDARY));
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
                    let (bg, fg) = speaker_badge_colors(&sid);
                    let chip =
                        egui::Button::new(RichText::new(&sname).size(11.5).strong().color(fg))
                            .fill(bg)
                            .corner_radius(CornerRadius::same(12));
                    if ui
                        .add(chip)
                        .on_hover_text("Click to rename speaker")
                        .clicked()
                    {
                        self.renaming_speaker_id = Some(sid);
                        self.rename_draft = sname;
                    }
                }
            }
        });

        ui.add_space(8.0);

        // Workspace Tabs
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.workspace_tab,
                WorkspaceTab::DocumentAndNotes,
                RichText::new("Document & Notes").size(13.5),
            );
            ui.selectable_value(
                &mut self.workspace_tab,
                WorkspaceTab::AiSummary,
                RichText::new("AI Summary & Ask").size(13.5),
            );
            ui.selectable_value(
                &mut self.workspace_tab,
                WorkspaceTab::RawTranscript,
                RichText::new("Raw Transcript").size(13.5),
            );
            ui.selectable_value(
                &mut self.workspace_tab,
                WorkspaceTab::Efficiency,
                RichText::new("Cost & Compression").size(13.5),
            );
        });
        ui.separator();
        ui.add_space(6.0);

        match self.workspace_tab {
            WorkspaceTab::DocumentAndNotes => self.render_document_tab(ui, idx),
            WorkspaceTab::AiSummary => self.render_ai_summary_tab(ui, idx),
            WorkspaceTab::RawTranscript => self.render_raw_tab(ui, idx),
            WorkspaceTab::Efficiency => self.render_efficiency_tab(ui, idx),
        }
    }

    fn render_document_tab(&mut self, ui: &mut egui::Ui, idx: usize) {
        let avail_h = ui.available_height();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Your Notes")
                    .size(13.0)
                    .strong()
                    .color(INK_SECONDARY),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Copy Markdown Doc").clicked() {
                    let md = render_meeting_markdown(&self.meetings[idx]);
                    ui.ctx().copy_text(md);
                    self.status_line =
                        "Copied formatted Markdown meeting document to clipboard.".into();
                }
                if ui.small_button("Save .md & .txt").clicked() {
                    match save_meeting(&self.meetings[idx]) {
                        Ok(dir) => {
                            self.status_line = format!("Saved to {}", dir.display());
                        }
                        Err(e) => self.last_error = Some(format!("Save failed: {}", e)),
                    }
                }
            });
        });
        ui.add_space(4.0);

        let notes_changed = egui::Frame::NONE
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_WARM))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("notes_scroll")
                    .max_height((avail_h * 0.22).clamp(68.0, 150.0))
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.meetings[idx].notes_markdown)
                                .hint_text("Jot quick notes while Waffle transcribes both mic + speakers... saved straight into meeting.md")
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

        ui.add_space(10.0);
        ui.label(
            RichText::new("Formatted Conversation")
                .size(13.0)
                .strong()
                .color(INK_SECONDARY),
        );
        ui.add_space(6.0);

        let meeting = &self.meetings[idx];
        egui::Frame::NONE
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_WARM))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("formatted_transcript")
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if meeting.segments.is_empty() && self.interim_by_channel.is_empty() {
                            ui.add_space(24.0);
                            ui.vertical_centered(|ui| {
                                paint_waffle_logo(ui, 44.0);
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(APP_TAGLINE)
                                        .size(14.5)
                                        .strong()
                                        .color(INK_PRIMARY),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new("Click 'Start Recording' to transcribe mic + speakers live, or switch to the Mini Recorder pop-up.")
                                        .size(12.5)
                                        .color(INK_SECONDARY),
                                );
                            });
                            return;
                        }

                        let mut grouped: Vec<(String, String, u64, AudioChannel, String)> = Vec::new();
                        for seg in &meeting.segments {
                            let display = meeting.speaker_display_name(&seg.speaker_id);
                            if let Some(last) = grouped.last_mut() {
                                if last.0 == seg.speaker_id
                                    && seg.start_ms.saturating_sub(last.2) <= 20_000
                                {
                                    last.4.push(' ');
                                    last.4.push_str(seg.text.trim());
                                    continue;
                                }
                            }
                            grouped.push((
                                seg.speaker_id.clone(),
                                display,
                                seg.start_ms,
                                seg.channel,
                                seg.text.trim().to_string(),
                            ));
                        }

                        for (sid, display, start_ms, _ch, text) in grouped {
                            let (bg, fg) = speaker_badge_colors(&sid);
                            ui.horizontal(|ui| {
                                egui::Frame::NONE
                                    .fill(bg)
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::symmetric(8, 2))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(&display).size(12.0).strong().color(fg),
                                        );
                                    });
                                ui.label(
                                    RichText::new(format_timestamp(start_ms))
                                        .size(11.5)
                                        .color(INK_MUTED),
                                );
                            });
                            ui.add_space(3.0);
                            ui.label(RichText::new(text).size(14.0).color(INK_PRIMARY));
                            ui.add_space(12.0);
                        }

                        for (_ch, (sid, text)) in &self.interim_by_channel {
                            let display = meeting.speaker_display_name(sid);
                            ui.label(
                                RichText::new(format!("{} (live)...", display))
                                    .size(12.0)
                                    .italics()
                                    .color(ACCENT_AMBER),
                            );
                            ui.label(
                                RichText::new(text)
                                    .size(13.5)
                                    .italics()
                                    .color(INK_SECONDARY),
                            );
                            ui.add_space(8.0);
                        }
                    });
            });
    }

    fn render_ai_summary_tab(&mut self, ui: &mut egui::Ui, idx: usize) {
        let mut trigger_sum = false;
        let mut trigger_ask = false;

        // Top controls bar: Template selector + Active AI Provider + Generate button
        egui::Frame::NONE
            .fill(BG_SUBTLE)
            .stroke(Stroke::new(1.0_f32, BORDER_WARM))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 9))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Template:").size(12.0).color(INK_SECONDARY));
                    egui::ComboBox::from_id_salt("sum_tpl_combo")
                        .selected_text(self.config.default_summary_template.label())
                        .width(220.0)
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

                    ui.add_space(6.0);
                    ui.label(RichText::new("Engine:").size(12.0).color(INK_SECONDARY));
                    let prev_ai = self.config.ai_provider;
                    egui::ComboBox::from_id_salt("sum_ai_provider_combo")
                        .selected_text(self.config.ai_provider.label())
                        .width(240.0)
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
                        .fill(ACCENT_MATCHA)
                        .corner_radius(CornerRadius::same(8));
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

        // AI Summary Card (editable + auto-saved to meeting.md)
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("AI Meeting Summary")
                    .size(13.5)
                    .strong()
                    .color(INK_PRIMARY),
            );
            if !self.meetings[idx].ai_summary_provider.is_empty() {
                ui.label(
                    RichText::new(format!("via {}", self.meetings[idx].ai_summary_provider))
                        .size(11.5)
                        .color(ACCENT_MATCHA),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.meetings[idx].ai_summary.is_empty() && ui.small_button("Copy Summary").clicked() {
                    ui.ctx().copy_text(self.meetings[idx].ai_summary.clone());
                    self.status_line = "Copied AI summary to clipboard.".into();
                }
            });
        });
        ui.add_space(4.0);

        let sum_changed = egui::Frame::NONE
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_WARM))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("ai_summary_scroll")
                    .max_height((ui.available_height() * 0.52).clamp(130.0, 320.0))
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.meetings[idx].ai_summary)
                                .hint_text("Click 'Generate Summary' to turn your notes + transcript + cross-meeting memory into a crisp brief using your Claude/Codex/Antigravity plan, BYOK API key, or local llama.cpp model.")
                                .frame(false)
                                .desired_width(ui.available_width())
                                .desired_rows(8),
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

        // Ask Waffle (Single Meeting or Across All Meetings + Memory Vault)
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Ask Waffle")
                    .size(13.5)
                    .strong()
                    .color(INK_PRIMARY),
            );
            ui.checkbox(
                &mut self.ask_all_meetings,
                "Search across ALL meetings + Memory Vault",
            );
        });
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.ask_input)
                    .hint_text("e.g. What did we decide about pricing? Who owns the Windows release?")
                    .desired_width((ui.available_width() - 95.0).max(200.0)),
            );
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                trigger_ask = true;
            }
            if ui
                .add_enabled(!self.ai_busy, egui::Button::new("Ask"))
                .clicked()
            {
                trigger_ask = true;
            }
        });

        if trigger_ask {
            self.trigger_ai_ask(Some(idx));
        }

        if !self.ask_answer.is_empty() {
            ui.add_space(8.0);
            egui::Frame::NONE
                .fill(BG_CARD)
                .stroke(Stroke::new(1.0_f32, BORDER_WARM))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    if !self.ask_meta.is_empty() {
                        ui.label(RichText::new(&self.ask_meta).size(11.0).color(ACCENT_MATCHA));
                        ui.add_space(4.0);
                    }
                    egui::ScrollArea::vertical()
                        .id_salt("ask_answer_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.label(RichText::new(&self.ask_answer).size(13.0).color(INK_PRIMARY));
                        });
                });
        }
    }

    fn render_plugins_view(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("Plugins & Downloadable Local AI Models")
                .size(21.0)
                .strong(),
        );
        ui.label(
            RichText::new("Keep Waffle lightweight (~10 MB) and download local offline engines on demand — whisper.cpp for offline transcription and llama.cpp + GGUF models for 100% private offline summaries.")
                .size(12.0)
                .color(INK_SECONDARY),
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
                    RichText::new(cat.label())
                        .size(14.5)
                        .strong()
                        .color(INK_PRIMARY),
                );
                ui.add_space(6.0);

                for spec in specs.iter().filter(|s| s.category == cat) {
                    let installed = is_plugin_installed(spec);
                    let progress = self.plugin_progress.get(spec.id).cloned();

                    egui::Frame::NONE
                        .fill(BG_CARD)
                        .stroke(Stroke::new(
                            1.0_f32,
                            if installed { ACCENT_MATCHA } else { BORDER_WARM },
                        ))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(spec.name)
                                                .size(13.5)
                                                .strong()
                                                .color(INK_PRIMARY),
                                        );
                                        ui.label(
                                            RichText::new(spec.size_label)
                                                .size(11.5)
                                                .color(INK_SECONDARY),
                                        );
                                        if installed {
                                            egui::Frame::NONE
                                                .fill(ACCENT_MATCHA_LIGHT)
                                                .corner_radius(CornerRadius::same(8))
                                                .inner_margin(Margin::symmetric(7, 1))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new("Installed")
                                                            .size(10.5)
                                                            .strong()
                                                            .color(ACCENT_MATCHA),
                                                    );
                                                });
                                        }
                                    });
                                    ui.label(
                                        RichText::new(spec.description)
                                            .size(12.0)
                                            .color(INK_SECONDARY),
                                    );
                                });

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if progress.is_some() {
                                            ui.label(
                                                RichText::new("Downloading...")
                                                    .size(12.0)
                                                    .color(ACCENT_AMBER),
                                            );
                                        } else if installed {
                                            if ui.small_button("Remove").clicked() {
                                                if let Err(e) = delete_plugin(spec) {
                                                    self.last_error =
                                                        Some(format!("Remove failed: {}", e));
                                                } else {
                                                    self.status_line =
                                                        format!("Removed plugin '{}'.", spec.name);
                                                }
                                            }
                                            // 1-click "Use Now" for downloaded models
                                            if spec.category == PluginCategory::LocalSpeechModel {
                                                if ui.button("Use for STT").clicked() {
                                                    let fname = std::path::Path::new(spec.install_rel_path)
                                                        .file_name()
                                                        .and_then(|s| s.to_str())
                                                        .unwrap_or("ggml-base.en.bin")
                                                        .to_string();
                                                    self.config.provider = ProviderKind::LocalWhisper;
                                                    self.config.model = fname;
                                                    let _ = save_config(&self.config);
                                                    self.status_line = format!(
                                                        "Switched transcription to Local Whisper ({}).",
                                                        spec.name
                                                    );
                                                }
                                            } else if spec.category == PluginCategory::LocalLlmModel {
                                                if ui.button("Use for AI").clicked() {
                                                    let fname = std::path::Path::new(spec.install_rel_path)
                                                        .file_name()
                                                        .and_then(|s| s.to_str())
                                                        .unwrap_or("Qwen2.5-1.5B-Instruct-Q4_K_M.gguf")
                                                        .to_string();
                                                    self.config.ai_provider = AiProviderKind::LocalLlamaCpp;
                                                    self.config.ai_model = fname;
                                                    let _ = save_config(&self.config);
                                                    self.status_line = format!(
                                                        "Switched AI summaries to Local llama.cpp ({}).",
                                                        spec.name
                                                    );
                                                }
                                            }
                                        } else {
                                            let dl = egui::Button::new(
                                                RichText::new("Download")
                                                    .strong()
                                                    .color(Color32::WHITE),
                                            )
                                            .fill(ACCENT_AMBER)
                                            .corner_radius(CornerRadius::same(7));
                                            if ui.add(dl).clicked() {
                                                self.plugin_progress.insert(
                                                    spec.id.to_string(),
                                                    (0, None, "Starting download...".into()),
                                                );
                                                spawn_plugin_download(
                                                    &self.rt,
                                                    spec.clone(),
                                                    self.plugin_dl_tx.clone(),
                                                );
                                            }
                                        }
                                    },
                                );
                            });

                            if let Some((done, total, stage)) = progress {
                                ui.add_space(6.0);
                                let frac = total
                                    .map(|t| (done as f32 / t.max(1) as f32).clamp(0.0, 1.0))
                                    .unwrap_or(0.2);
                                let lbl = match total {
                                    Some(t) => format!(
                                        "{} ({:.1} / {:.1} MB)",
                                        stage,
                                        done as f64 / 1_048_576.0,
                                        t as f64 / 1_048_576.0
                                    ),
                                    None => format!(
                                        "{} ({:.1} MB)",
                                        stage,
                                        done as f64 / 1_048_576.0
                                    ),
                                };
                                ui.add(
                                    egui::ProgressBar::new(frac)
                                        .text(lbl)
                                        .fill(ACCENT_MATCHA),
                                );
                            }
                        });
                    ui.add_space(6.0);
                }
                ui.add_space(8.0);
            }
        });
    }

    fn render_memory_view(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Cross-Meeting Memory Vault")
                    .size(21.0)
                    .strong(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} saved memories · stored locally in memory.json",
                        self.memory_vault.entries.len()
                    ))
                    .size(12.0)
                    .color(INK_SECONDARY),
                );
            });
        });
        ui.label(
            RichText::new("Waffle automatically retrieves relevant people, decisions, action items, and terminology in <1ms and feeds them into your Claude/Codex/Antigravity plan, BYOK API, or local model.")
                .size(12.0)
                .color(INK_SECONDARY),
        );
        ui.add_space(10.0);

        // Add manual memory form
        egui::Frame::NONE
            .fill(BG_SUBTLE)
            .stroke(Stroke::new(1.0_f32, BORDER_WARM))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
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
                            .hint_text("Subject / Owner (e.g. Alex Chen)")
                            .desired_width(170.0),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_mem_content)
                            .hint_text("Memory detail (e.g. Owns Windows release & Q3 roadmap)")
                            .desired_width((ui.available_width() - 105.0).max(180.0)),
                    );
                    if ui.button("+ Add").clicked() && !self.new_mem_content.trim().is_empty() {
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
                            Some("Manual entry".into()),
                        );
                        let _ = self.memory_vault.save();
                        self.new_mem_subject.clear();
                        self.new_mem_content.clear();
                        self.status_line = "Saved new memory to memory.json.".into();
                    }
                });
            });

        ui.add_space(8.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.memory_search)
                .hint_text("Filter memories by person, decision, or keyword...")
                .desired_width(ui.available_width()),
        );
        ui.add_space(8.0);

        let q = self.memory_search.to_ascii_lowercase();
        let mut delete_id: Option<String> = None;
        let mut vault_changed = false;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.memory_vault.entries.is_empty() {
                    ui.add_space(20.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("No memories stored yet.")
                                .size(14.0)
                                .strong()
                                .color(INK_SECONDARY),
                        );
                        ui.label(
                            RichText::new("Generate an AI Summary on any meeting (or add one above) to start building cross-meeting memory.")
                                .size(12.0)
                                .color(INK_MUTED),
                        );
                    });
                    return;
                }

                for entry in &mut self.memory_vault.entries {
                    if !q.is_empty()
                        && !entry.subject.to_ascii_lowercase().contains(&q)
                        && !entry.content.to_ascii_lowercase().contains(&q)
                        && !entry.kind.label().to_ascii_lowercase().contains(&q)
                    {
                        continue;
                    }

                    let (bg, fg) = match entry.kind {
                        MemoryKind::Person => (ACCENT_BLUEBERRY_LIGHT, ACCENT_BLUEBERRY),
                        MemoryKind::Decision => (ACCENT_AMBER_LIGHT, ACCENT_AMBER),
                        MemoryKind::ActionItem => (ACCENT_BERRY_LIGHT, ACCENT_BERRY),
                        MemoryKind::Fact => (ACCENT_MATCHA_LIGHT, ACCENT_MATCHA),
                    };

                    egui::Frame::NONE
                        .fill(BG_CARD)
                        .stroke(Stroke::new(1.0_f32, BORDER_WARM))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if entry.kind == MemoryKind::ActionItem {
                                    if ui.checkbox(&mut entry.completed, "").changed() {
                                        vault_changed = true;
                                    }
                                }
                                egui::Frame::NONE
                                    .fill(bg)
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::symmetric(7, 2))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(entry.kind.label())
                                                .size(10.5)
                                                .strong()
                                                .color(fg),
                                        );
                                    });
                                ui.strong(&entry.subject);
                                ui.label(&entry.content);

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("×").clicked() {
                                            delete_id = Some(entry.id.clone());
                                        }
                                        if let Some(src) = &entry.source_meeting_title {
                                            ui.label(
                                                RichText::new(src).size(10.5).color(INK_MUTED),
                                            );
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(4.0);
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

    fn render_raw_tab(&mut self, ui: &mut egui::Ui, idx: usize) {
        let mut raw_text = render_raw_transcript(&self.meetings[idx], self.raw_include_timestamps);

        ui.horizontal(|ui| {
            ui.checkbox(&mut self.raw_include_timestamps, "Include timestamps");
            ui.add_space(10.0);
            if ui.button("Copy Raw Transcript").clicked() {
                ui.ctx().copy_text(raw_text.clone());
                self.status_line = "Copied raw transcript to clipboard.".into();
            }
            if ui.button("Copy JSON").clicked() {
                if let Ok(json) = serde_json::to_string_pretty(&self.meetings[idx]) {
                    ui.ctx().copy_text(json);
                    self.status_line = "Copied structured transcript.json to clipboard.".into();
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
                    .color(INK_SECONDARY),
                );
            });
        });

        ui.add_space(8.0);
        egui::Frame::NONE
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_WARM))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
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

    fn render_efficiency_tab(&mut self, ui: &mut egui::Ui, idx: usize) {
        let stats = &self.meetings[idx].stats;
        let kb = |b: u64| b as f64 / 1024.0;
        let mb = |b: u64| b as f64 / (1024.0 * 1024.0);

        ui.label(
            RichText::new("Real-Time Compression, VAD & Cost Telemetry")
                .size(16.0)
                .strong(),
        );
        ui.add_space(10.0);

        egui::Grid::new("efficiency_grid")
            .num_columns(2)
            .spacing([36.0, 10.0])
            .striped(true)
            .show(ui, |ui| {
                ui.label("Wire Codec");
                ui.strong(if stats.codec_name.is_empty() {
                    "FLAC 16kHz Mono / G.711 μ-law"
                } else {
                    &stats.codec_name
                });
                ui.end_row();

                ui.label("Raw Windows WASAPI Capture");
                ui.strong(format!("{:.2} MB", mb(stats.raw_capture_bytes)));
                ui.end_row();

                ui.label("Downsampled 16kHz Mono PCM");
                ui.strong(format!("{:.2} MB", mb(stats.downsampled_pcm_bytes)));
                ui.end_row();

                ui.label("Actual Compressed Bytes Uploaded");
                ui.strong(format!(
                    "{:.1} KB ({:.2} MB)",
                    kb(stats.compressed_upload_bytes),
                    mb(stats.compressed_upload_bytes)
                ));
                ui.end_row();

                ui.label("Total Bandwidth Saved");
                ui.strong(format!(
                    "{:.2}% ({:.1}x total reduction)",
                    stats.bandwidth_saved_pct(),
                    stats.compression_ratio()
                ));
                ui.end_row();

                ui.label("Silence Gated (Not Billed)");
                ui.strong(format!(
                    "{:.1}% ({:.1}s gated / {:.1}s speech sent)",
                    stats.silence_gated_pct(),
                    stats.silence_ms_gated as f64 / 1000.0,
                    stats.speech_ms_sent as f64 / 1000.0
                ));
                ui.end_row();

                ui.label("Estimated API Cost (This Meeting)");
                ui.strong(format!(
                    "${:.5} (vs ${:.5} unoptimized)",
                    stats.estimated_cost_usd, stats.naive_unoptimized_cost_usd
                ));
                ui.end_row();

                ui.label("API Chunks / Latency (Avg / P95)");
                ui.strong(format!(
                    "{} chunks · {} ms avg / {} ms p95 ({} errors)",
                    stats.chunks_sent,
                    stats.avg_latency_ms(),
                    stats.p95_latency_ms(),
                    stats.api_errors
                ));
                ui.end_row();

                ui.label("Acoustic Echo Duplicates Dropped");
                ui.strong(format!(
                    "{} ghost mic lines removed (±1.5s text dedup)",
                    stats.echo_duplicates_dropped
                ));
                ui.end_row();
            });
    }

    fn render_settings_view(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("Settings & Bring Your Own Key (BYOK)")
                .size(22.0)
                .strong(),
        );
        ui.label(
            RichText::new("Keys are saved locally in config.json (never sent anywhere except your chosen transcription provider). Environment variables GROQ_API_KEY, DEEPGRAM_API_KEY, OPENAI_API_KEY also work.")
                .size(12.0)
                .color(INK_SECONDARY),
        );
        ui.add_space(12.0);

        let mut changed = false;

        egui::ScrollArea::vertical().show(ui, |ui| {
            // 1. Provider & API Keys
            egui::Frame::NONE
                .fill(BG_CARD)
                .stroke(Stroke::new(1.0_f32, BORDER_WARM))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("1. Transcription Provider (BYOK)")
                            .size(15.0)
                            .strong(),
                    );
                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        ui.label("Provider:");
                        let prev = self.config.provider;
                        egui::ComboBox::from_id_salt("provider_combo")
                            .selected_text(self.config.provider.label())
                            .width(290.0)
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
                    });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label("Model:   ");
                        if self.config.provider == ProviderKind::CustomOpenAI {
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.config.custom_model)
                                        .desired_width(240.0),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        } else {
                            egui::ComboBox::from_id_salt("model_combo")
                                .selected_text(&self.config.model)
                                .width(240.0)
                                .show_ui(ui, |ui| {
                                    for &m in self.config.provider.available_models() {
                                        if ui
                                            .selectable_value(
                                                &mut self.config.model,
                                                m.to_string(),
                                                m,
                                            )
                                            .clicked()
                                        {
                                            changed = true;
                                        }
                                    }
                                });
                        }
                        let rate = self
                            .config
                            .provider
                            .cost_per_minute_usd(self.config.active_model());
                        ui.label(
                            RichText::new(format!(
                                "~${:.4}/billed min (~${:.3}/hr w/ VAD)",
                                rate,
                                rate * 45.0
                            ))
                            .size(12.0)
                            .color(ACCENT_MATCHA),
                        );
                    });

                    ui.add_space(8.0);
                    ui.checkbox(&mut self.show_api_keys, "Reveal API keys");
                    ui.add_space(6.0);

                    let masked = !self.show_api_keys;
                    egui::Grid::new("keys_grid")
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                            ui.label("Groq API Key:");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.config.groq_api_key)
                                        .password(masked)
                                        .hint_text("gsk_... ($0.04/hr fastest & cheapest)")
                                        .desired_width(360.0),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            ui.end_row();

                            ui.label("Deepgram API Key:");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.config.deepgram_api_key)
                                        .password(masked)
                                        .hint_text("Live WebSocket μ-law + native diarization")
                                        .desired_width(360.0),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            ui.end_row();

                            ui.label("OpenAI API Key:");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.config.openai_api_key)
                                        .password(masked)
                                        .hint_text("sk-... (gpt-4o-mini-transcribe / whisper-1)")
                                        .desired_width(360.0),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            ui.end_row();

                            ui.label("Custom Endpoint URL:");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(
                                        &mut self.config.custom_endpoint_url,
                                    )
                                    .desired_width(360.0),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            ui.end_row();

                            ui.label("Custom API Key:");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.config.custom_api_key)
                                        .password(masked)
                                        .hint_text("Optional bearer token")
                                        .desired_width(360.0),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            ui.end_row();

                            ui.label("Language Code:");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.config.language)
                                        .hint_text("en (or 'auto')")
                                        .desired_width(100.0),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            ui.end_row();
                        });
                });

            ui.add_space(12.0);

            // 1B. Connected Plan Subscriptions & AI Intelligence Providers (T3 Code-Style)
            egui::Frame::NONE
                .fill(BG_CARD)
                .stroke(Stroke::new(1.0_f32, BORDER_WARM))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("2. AI Summaries, Connected Subscriptions & Memory (T3 Code-Style)")
                                .size(15.0)
                                .strong(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Rescan Installed Plans").clicked() {
                                self.connected_providers = probe_connected_providers(&self.config);
                            }
                        });
                    });
                    ui.label(
                        RichText::new("Use your existing Claude, OpenAI Codex, or Google Antigravity subscription directly (zero extra API cost), or plug in a BYOK API key or local llama.cpp / Ollama model.")
                            .size(11.5)
                            .color(INK_SECONDARY),
                    );
                    ui.add_space(8.0);

                    // Auto-detected Connected Plan & Local Runtime cards
                    ui.horizontal_wrapped(|ui| {
                        for status in self.connected_providers.clone() {
                            let active = self.config.ai_provider == status.kind;
                            egui::Frame::NONE
                                .fill(if active { ACCENT_MATCHA_LIGHT } else { BG_SUBTLE })
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if active { ACCENT_MATCHA } else { BORDER_WARM },
                                ))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let dot = if status.detected { ACCENT_MATCHA } else { INK_MUTED };
                                        ui.label(RichText::new("●").size(10.0).color(dot));
                                        ui.vertical(|ui| {
                                            ui.label(
                                                RichText::new(status.kind.label())
                                                    .size(11.5)
                                                    .strong()
                                                    .color(INK_PRIMARY),
                                            );
                                            ui.label(
                                                RichText::new(&status.detail)
                                                    .size(10.5)
                                                    .color(INK_SECONDARY),
                                            );
                                        });
                                        if ui
                                            .small_button(if active { "Active" } else { "Use" })
                                            .clicked()
                                        {
                                            self.config.ai_provider = status.kind;
                                            self.config.ai_model =
                                                status.kind.default_model().to_string();
                                            changed = true;
                                        }
                                    });
                                });
                        }
                    });

                    ui.add_space(10.0);
                    egui::Grid::new("ai_provider_grid")
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                            ui.label("Active AI Engine:");
                            let prev_ai = self.config.ai_provider;
                            egui::ComboBox::from_id_salt("settings_ai_provider")
                                .selected_text(format!(
                                    "[{}] {}",
                                    self.config.ai_provider.category(),
                                    self.config.ai_provider.label()
                                ))
                                .width(360.0)
                                .show_ui(ui, |ui| {
                                    for &p in AiProviderKind::all() {
                                        ui.selectable_value(
                                            &mut self.config.ai_provider,
                                            p,
                                            format!("[{}] {}", p.category(), p.label()),
                                        );
                                    }
                                });
                            if self.config.ai_provider != prev_ai {
                                self.config.ai_model =
                                    self.config.ai_provider.default_model().to_string();
                                changed = true;
                            }
                            ui.end_row();

                            ui.label("AI Model (optional for plans):");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.config.ai_model)
                                        .hint_text("e.g. sonnet, gpt-4o-mini, llama-3.3-70b-versatile, Qwen2.5-1.5B-Instruct-Q4_K_M.gguf")
                                        .desired_width(360.0),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            ui.end_row();

                            let masked = !self.show_api_keys;
                            ui.label("Anthropic API Key (BYOK):");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.config.anthropic_api_key)
                                        .password(masked)
                                        .hint_text("sk-ant-... (optional if using Claude Plan)")
                                        .desired_width(360.0),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            ui.end_row();

                            ui.label("Google Gemini API Key (BYOK):");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.config.gemini_api_key)
                                        .password(masked)
                                        .hint_text("AIza... (optional if using Antigravity Plan)")
                                        .desired_width(360.0),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            ui.end_row();

                            ui.label("Custom LLM Endpoint URL:");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.config.custom_llm_url)
                                        .desired_width(360.0),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            ui.end_row();

                            ui.label("Custom LLM API Key:");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.config.custom_llm_api_key)
                                        .password(masked)
                                        .desired_width(360.0),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            ui.end_row();

                            ui.label("Ollama / LM Studio URLs:");
                            ui.horizontal(|ui| {
                                if ui
                                    .add(
                                        egui::TextEdit::singleline(&mut self.config.ollama_url)
                                            .desired_width(175.0),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                                if ui
                                    .add(
                                        egui::TextEdit::singleline(&mut self.config.lm_studio_url)
                                            .desired_width(175.0),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            });
                            ui.end_row();
                        });

                    ui.add_space(8.0);
                    if ui
                        .checkbox(
                            &mut self.config.use_memory_in_ai,
                            "Inject relevant Cross-Meeting Memory Vault context into every AI summary & Q&A",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .checkbox(
                            &mut self.config.auto_extract_memory_on_summary,
                            "Auto-extract new People, Decisions & Action Items into Memory Vault on summary",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .checkbox(
                            &mut self.config.share_meetings_dir_with_plan_cli,
                            "Share meetings/ folder with Connected Plan CLI (--add-dir) for deeper workspace memory",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                });

            ui.add_space(12.0);

            // 3. Background Tray & Meeting Auto-Detection
            egui::Frame::NONE
                .fill(BG_CARD)
                .stroke(Stroke::new(1.0_f32, BORDER_WARM))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("2. Background Tray, Mini Pop-up & Meeting Auto-Detect")
                            .size(15.0)
                            .strong(),
                    );
                    ui.add_space(8.0);

                    if ui
                        .checkbox(
                            &mut self.config.auto_detect_meetings,
                            "Auto-detect active Zoom / Teams / Google Meet / Slack Huddle calls and pop up Mini Recorder",
                        )
                        .changed()
                    {
                        self.auto_detect_enabled
                            .store(self.config.auto_detect_meetings, Ordering::Relaxed);
                        changed = true;
                    }
                    if ui
                        .checkbox(
                            &mut self.config.auto_start_on_detect,
                            "Automatically start recording when a meeting is detected (hands-free)",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .checkbox(
                            &mut self.config.auto_stop_on_call_end,
                            "Automatically stop & save when the detected call ends (releases mic for 12s)",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .checkbox(
                            &mut self.config.read_speaker_names_uia,
                            "Read real speaker names from Zoom / Teams / Google Meet via Windows UI Automation",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .checkbox(
                            &mut self.config.minimize_to_tray_on_close,
                            "Run quietly in Windows system tray when closing window (click tray icon for Mini Pop-up)",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .checkbox(
                            &mut self.config.start_in_mini_popup,
                            "Start in compact Mini Recorder pop-up mode on launch",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                });

            ui.add_space(12.0);

            // 3. Audio Devices & Optimization
            egui::Frame::NONE
                .fill(BG_CARD)
                .stroke(Stroke::new(1.0_f32, BORDER_WARM))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("3. Audio Devices (Mic + Own Speakers), Diarization & Cost Tuning")
                                .size(15.0)
                                .strong(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Refresh Devices").clicked() {
                                self.devices = list_audio_devices();
                            }
                        });
                    });
                    ui.add_space(8.0);

                    egui::Grid::new("audio_grid")
                        .num_columns(2)
                        .spacing([14.0, 8.0])
                        .show(ui, |ui| {
                            ui.label("Your Display Name:");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.config.local_user_name)
                                        .desired_width(220.0),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            ui.end_row();

                            ui.label("Microphone (You):");
                            let mic_label = self
                                .config
                                .selected_mic_device
                                .clone()
                                .unwrap_or_else(|| {
                                    format!(
                                        "System Default ({})",
                                        self.devices.default_input.as_deref().unwrap_or("None")
                                    )
                                });
                            egui::ComboBox::from_id_salt("mic_dev_combo")
                                .selected_text(mic_label)
                                .width(340.0)
                                .show_ui(ui, |ui| {
                                    if ui
                                        .selectable_label(
                                            self.config.selected_mic_device.is_none(),
                                            "System Default",
                                        )
                                        .clicked()
                                    {
                                        self.config.selected_mic_device = None;
                                        changed = true;
                                    }
                                    for dev in &self.devices.input_devices {
                                        if ui
                                            .selectable_label(
                                                self.config.selected_mic_device.as_deref()
                                                    == Some(dev.as_str()),
                                                dev,
                                            )
                                            .clicked()
                                        {
                                            self.config.selected_mic_device = Some(dev.clone());
                                            changed = true;
                                        }
                                    }
                                });
                            ui.end_row();

                            ui.label("Speakers Loopback (Others):");
                            let sys_label = self
                                .config
                                .selected_system_device
                                .clone()
                                .unwrap_or_else(|| {
                                    format!(
                                        "System Default ({})",
                                        self.devices.default_output.as_deref().unwrap_or("None")
                                    )
                                });
                            egui::ComboBox::from_id_salt("sys_dev_combo")
                                .selected_text(sys_label)
                                .width(340.0)
                                .show_ui(ui, |ui| {
                                    if ui
                                        .selectable_label(
                                            self.config.selected_system_device.is_none(),
                                            "System Default",
                                        )
                                        .clicked()
                                    {
                                        self.config.selected_system_device = None;
                                        changed = true;
                                    }
                                    for dev in &self.devices.output_loopback_devices {
                                        if ui
                                            .selectable_label(
                                                self.config.selected_system_device.as_deref()
                                                    == Some(dev.as_str()),
                                                dev,
                                            )
                                            .clicked()
                                        {
                                            self.config.selected_system_device = Some(dev.clone());
                                            changed = true;
                                        }
                                    }
                                });
                            ui.end_row();

                            ui.label("VAD Silence Aggressiveness:");
                            if ui
                                .add(
                                    egui::Slider::new(&mut self.config.vad_aggressiveness, 0.5..=2.2)
                                        .text("strictness"),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            ui.end_row();

                            ui.label("Max Chunk Latency Window:");
                            if ui
                                .add(
                                    egui::Slider::new(&mut self.config.max_chunk_secs, 4.0..=18.0)
                                        .suffix(" sec"),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            ui.end_row();
                        });

                    ui.add_space(8.0);
                    if ui
                        .checkbox(
                            &mut self.config.diarize_system_speakers,
                            "Separate multiple remote speakers on System Audio (Speaker 1, Speaker 2...)",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .checkbox(
                            &mut self.config.diarize_mic_speakers,
                            "Separate multiple speakers on Microphone (for in-person room meetings)",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .checkbox(
                            &mut self.config.echo_suppression,
                            "Cross-channel echo/bleed suppression (prevents speakerphone bleed duplicating as You)",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .checkbox(
                            &mut self.config.save_local_audio,
                            "Archive 16kHz audio locally in meeting folder (audio/mixed.wav)",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                });
        });

        if changed {
            if let Err(e) = save_config(&self.config) {
                self.last_error = Some(format!("Failed to save config.json: {}", e));
            } else {
                self.status_line = "Settings saved to config.json.".into();
            }
        }
    }

    fn render_benchmarks_view(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Waffle Benchmarks & Cost Comparison vs. Other Apps")
                    .size(21.0)
                    .strong(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let run_btn = egui::Button::new(
                    RichText::new("Run Live 5-Min Meeting Benchmark")
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(ACCENT_AMBER)
                .corner_radius(CornerRadius::same(8));
                if ui.add(run_btn).clicked() {
                    let report = run_pipeline_benchmark();
                    let md = render_benchmark_markdown(&report);
                    let _ = std::fs::write("BENCHMARKS.md", &md);
                    self.status_line = format!(
                        "Benchmark complete: {:.0}x real-time, {:.1}% bandwidth saved (saved BENCHMARKS.md)",
                        report.realtime_speed_factor, report.flac_bandwidth_saved_pct
                    );
                    self.benchmark_report = Some(report);
                }
            });
        });

        ui.label(
            RichText::new("Runs Waffle's actual pure-Rust DSP resampler, adaptive speech-band VAD, lossless FLAC encoder, G.711 μ-law encoder, and acoustic speaker diarizer on a simulated 5-minute dual-channel meeting.")
                .size(12.0)
                .color(INK_SECONDARY),
        );
        ui.add_space(12.0);

        if self.benchmark_report.is_none() {
            self.benchmark_report = Some(run_pipeline_benchmark());
        }

        if let Some(r) = &self.benchmark_report {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    kpi_card(
                        ui,
                        "Pipeline Speed",
                        &format!("{:.0}x real-time", r.realtime_speed_factor),
                        &format!("{:.1} ms CPU for 5 min call", r.total_pipeline_wall_ms),
                    );
                    kpi_card(
                        ui,
                        "FLAC Bandwidth Saved",
                        &format!("{:.1}%", r.flac_bandwidth_saved_pct),
                        &format!("{:.1}x total reduction", r.flac_total_compression_ratio),
                    );
                    kpi_card(
                        ui,
                        "Silence Gated",
                        &format!("{:.1}%", r.silence_gated_pct),
                        "Dropped before API billing",
                    );
                    kpi_card(
                        ui,
                        "Groq Turbo Cost",
                        &format!("${:.3}/hr", r.groq_optimized_usd_hr),
                        &format!("${:.2}/mo for 30 hrs", r.groq_optimized_usd_hr * 30.0),
                    );
                    kpi_card(
                        ui,
                        "Native Rust RAM",
                        &format!("{:.0} MB", r.process_rss_mb),
                        "vs 400MB-4GB Yogurt/Electron",
                    );
                    kpi_card(
                        ui,
                        "Memory BM25 (500)",
                        &format!("{:.2} ms", r.memory_bm25_500_query_ms),
                        "Pure-Rust local recall",
                    );
                });

                ui.add_space(16.0);
                ui.label(
                    RichText::new("Head-to-Head: Waffle vs. Yogurt vs. Commercial Apps (30 hrs/month)")
                        .size(15.0)
                        .strong(),
                );
                ui.add_space(6.0);

                egui::Frame::NONE
                    .fill(BG_CARD)
                    .stroke(Stroke::new(1.0_f32, BORDER_WARM))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        egui::Grid::new("bench_compare_grid")
                            .num_columns(5)
                            .spacing([22.0, 9.0])
                            .striped(true)
                            .show(ui, |ui| {
                                ui.strong("App / Engine");
                                ui.strong("AI & STT Flexibility");
                                ui.strong("RAM Footprint");
                                ui.strong("Cost / Hour");
                                ui.strong("30 hrs / Month");
                                ui.end_row();

                                ui.strong("Waffle (Groq + Plan/Local)");
                                ui.label("BYOK + Local Plugins + Plans");
                                ui.label(format!("~{:.0} MB", r.process_rss_mb));
                                ui.strong(format!("${:.4}/hr", r.groq_optimized_usd_hr));
                                ui.strong(format!("$0 - ${:.2}/mo", r.groq_optimized_usd_hr * 30.0));
                                ui.end_row();

                                ui.strong("Waffle (Local whisper.cpp)");
                                ui.label("100% Offline Plugin + Plans");
                                ui.label(format!("~{:.0} MB + model", r.process_rss_mb));
                                ui.strong("$0.0000/hr");
                                ui.strong("$0.00/mo");
                                ui.end_row();

                                ui.strong("Waffle + OpenAI Mini");
                                ui.label("BYOK FLAC + Connected Plans");
                                ui.label(format!("~{:.0} MB", r.process_rss_mb));
                                ui.label(format!("${:.4}/hr", r.openai_mini_optimized_usd_hr));
                                ui.label(format!("${:.2}/mo", r.openai_mini_optimized_usd_hr * 30.0));
                                ui.end_row();

                                ui.strong("Waffle + Deepgram Nova-3");
                                ui.label("Live WS μ-law + Plans");
                                ui.label(format!("~{:.0} MB", r.process_rss_mb));
                                ui.label(format!("${:.4}/hr", r.deepgram_optimized_usd_hr));
                                ui.label(format!("${:.2}/mo", r.deepgram_optimized_usd_hr * 30.0));
                                ui.end_row();

                                ui.label("FrigadeHQ / Yogurt (MIT)");
                                ui.label("Local whisper/llama ONLY");
                                ui.label("~400 MB - 4+ GB");
                                ui.label("$0.00/hr (heavy CPU)");
                                ui.label("$0.00/mo");
                                ui.end_row();

                                ui.label("Granola Business");
                                ui.label("Managed Cloud Only");
                                ui.label("~150-350 MB");
                                ui.label("~$0.47/hr");
                                ui.label("$14.00/mo");
                                ui.end_row();

                                ui.label("Otter.ai Pro (20h cap)");
                                ui.label("Cloud + Call Bot");
                                ui.label("~200-400 MB");
                                ui.label("~$0.85/hr");
                                ui.label("$16.99/mo");
                                ui.end_row();

                                ui.label("Fireflies.ai Pro");
                                ui.label("Cloud + Call Bot");
                                ui.label("~150-250 MB");
                                ui.label("~$0.60/hr");
                                ui.label("$18.00/mo");
                                ui.end_row();
                            });
                    });
            });
        }
    }
}

fn render_level_meter(ui: &mut egui::Ui, label: &str, rms: f32, speaking: bool) {
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            let dot_color = if speaking {
                ACCENT_MATCHA
            } else {
                INK_MUTED
            };
            ui.label(RichText::new("●").size(10.0).color(dot_color));
            ui.label(RichText::new(label).size(11.0).color(INK_SECONDARY));
        });
        let level = (rms * 7.5).clamp(0.0, 1.0);
        let bar = egui::ProgressBar::new(level)
            .desired_width(110.0)
            .desired_height(6.0)
            .fill(if speaking { ACCENT_MATCHA } else { INK_MUTED });
        ui.add(bar);
    });
}

fn kpi_card(ui: &mut egui::Ui, title: &str, big: &str, sub: &str) {
    egui::Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_WARM))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_min_width(135.0);
            ui.label(RichText::new(title).size(11.5).color(INK_SECONDARY));
            ui.add_space(2.0);
            ui.label(RichText::new(big).size(19.0).strong().color(INK_PRIMARY));
            ui.label(RichText::new(sub).size(11.0).color(INK_SECONDARY));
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

fn speaker_badge_colors(speaker_id: &str) -> (Color32, Color32) {
    if speaker_id == "you" {
        return (ACCENT_MATCHA_LIGHT, ACCENT_MATCHA);
    }
    let palette = [
        (ACCENT_AMBER_LIGHT, ACCENT_AMBER),
        (ACCENT_BLUEBERRY_LIGHT, ACCENT_BLUEBERRY),
        (ACCENT_BERRY_LIGHT, ACCENT_BERRY),
        (Color32::from_rgb(243, 232, 255), Color32::from_rgb(126, 34, 206)),
    ];
    let hash: usize = speaker_id.bytes().map(|b| b as usize).sum();
    palette[hash % palette.len()]
}
