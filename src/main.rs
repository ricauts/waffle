#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![recursion_limit = "256"]

mod ai;
mod ask;
mod audio;
mod autodetect;
mod benchmark;
mod brand;
mod call_names;
mod clipboard;
mod config;
mod diarize;
mod echo_dedup;
mod glass;
mod ics;
mod language;
mod markdown;
mod mcp;
mod memory;
mod models;
mod paths;
mod plugins;
mod speakers;
mod speech_models;
mod startup;
mod storage;
mod transcribe;
mod tray;
mod ui_kit;
mod updater;
mod voiceprint;
mod webview_app;

use crate::benchmark::{render_benchmark_markdown, run_pipeline_benchmark};
use crate::config::load_config;

/// When built with `windows_subsystem = "windows"` (no black console window on double-click),
/// re-attach to the parent PowerShell/CMD console whenever the user invokes a CLI flag.
fn attach_parent_console_if_windows() {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();

    // Helper process that runs a local speech model (see transcribe::engine); not for people to call.
    if args.get(1).is_some_and(|a| a == "--speech-worker") {
        return transcribe::engine::run_worker(&args[2..]);
    }
    if args.get(1).is_some_and(|a| a == "--speaker-worker") {
        return speakers::run_worker(&args[2..]);
    }

    // Started by an AI app in whatever folder it is in, so this comes before anything that looks around.
    if args.get(1).is_some_and(|a| a == ai::apps::ARG) {
        return mcp::run();
    }
    if args.get(1).is_some_and(|a| a == "--search") {
        attach_parent_console_if_windows();
        println!("{}", mcp::search(&args[2..].join(" ")));
        return Ok(());
    }

    // Clean up any `.exe.old` left by the auto-updater & migrate legacy CWD folders to %LOCALAPPDATA%\Waffle
    let just_updated = startup::cleanup_old_update_binary();
    paths::migrate_legacy_cwd_data();

    let is_cli = args.iter().any(|a| {
        matches!(
            a.as_str(),
            "--benchmark" | "--devices" | "--providers" | "--install" | "--version" | "-V" | "--help" | "-h"
        )
    });
    if is_cli {
        attach_parent_console_if_windows();
    }

    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("waffle {}", updater::CURRENT_VERSION);
        return Ok(());
    }

    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("Waffle v{} — Pure-Rust Meeting Recorder, Transcriber & AI Workspace", updater::CURRENT_VERSION);
        println!();
        println!("Usage: waffle.exe [OPTIONS]");
        println!("  (no flags)      Launch Waffle Desktop App");
        println!("  --mini          Launch directly in floating translucent Glass Mini Popover");
        println!("  --install       Install to Start Menu, Desktop, Add/Remove Programs & Windows Startup");
        println!("  --no-desktop    (with --install) Skip Desktop shortcut");
        println!("  --no-startup    (with --install) Skip Run at Windows Startup");
        println!("  --devices       List Windows WASAPI microphone & speaker loopback devices");
        println!("  --providers     Inspect connected AI plan subscriptions & local runtimes");
        println!("  --benchmark     Time the audio pipeline on a simulated 5-minute meeting");
        println!("  --search WORDS  Find what was said about something in your meetings");
        println!("  --mcp           Answer an AI app (Settings > AI sets this up)");
        println!("  --version       Print version");
        return Ok(());
    }

    if args.iter().any(|a| a == "--install") {
        let desktop = !args.iter().any(|a| a == "--no-desktop");
        let run_startup = !args.iter().any(|a| a == "--no-startup");
        let installed = startup::install_windows_app(desktop, run_startup)?;
        println!("Waffle v{} installed cleanly!", updater::CURRENT_VERSION);
        println!("  App binary:   {}", installed.display());
        println!("  User data:    {}", paths::app_data_dir().display());
        println!("  Start Menu:   Waffle");
        if desktop {
            println!("  Desktop:      Waffle");
        }
        if run_startup {
            println!("  Auto-start:   Enabled (runs silently in Windows System Tray)");
        }
        return Ok(());
    }

    if args.iter().any(|a| a == "--benchmark") {
        let report = run_pipeline_benchmark();
        println!("{}", render_benchmark_markdown(&report));
        return Ok(());
    }

    if args.iter().any(|a| a == "--devices") {
        let devs = audio::list_audio_devices();
        println!("Default Mic:    {:?}", devs.default_input);
        println!("Default Output: {:?}", devs.default_output);
        println!("Input Devices:");
        for d in &devs.input_devices {
            println!("  - {}", d);
        }
        println!("Output Loopback Devices:");
        for d in &devs.output_loopback_devices {
            println!("  - {}", d);
        }
        return Ok(());
    }

    if args.iter().any(|a| a == "--providers") {
        let cfg = load_config();
        let providers = ai::probe_connected_providers(&cfg, true);
        println!("=== Waffle Connected AI Providers & Local Runtimes ===");
        for p in providers {
            let mark = if p.detected { "[CONNECTED]" } else { "[offline]  " };
            println!("{} {} — {}", mark, p.kind.label(), p.detail);
        }
        return Ok(());
    }

    // Prevent duplicate Waffle tray instances; wake existing window if already running
    let _single_instance = match startup::acquire_single_instance(just_updated) {
        Some(guard) => guard,
        None => return Ok(()),
    };

    let cfg = load_config();
    // Setup lives in the full window, so the bar has to wait until it is done.
    let launch_mini = cfg.onboarding_completed && (args.iter().any(|a| a == "--mini") || cfg.start_in_mini_popup);
    webview_app::run_desktop_app(launch_mini)
}
