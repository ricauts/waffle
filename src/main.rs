mod ai;
mod audio;
mod autodetect;
mod benchmark;
mod brand;
mod call_names;
mod config;
mod diarize;
mod echo_dedup;
mod glass;
mod ics;
mod memory;
mod models;
mod plugins;
mod storage;
mod transcribe;
mod tray;
mod webview_app;

use crate::benchmark::{render_benchmark_markdown, run_pipeline_benchmark};
use crate::config::load_config;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "--benchmark") {
        let report = run_pipeline_benchmark();
        let md = render_benchmark_markdown(&report);
        if let Err(e) = std::fs::write("BENCHMARKS.md", &md) {
            eprintln!("Warning: could not write BENCHMARKS.md: {}", e);
        }
        println!("{}", md);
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
        let providers = ai::probe_connected_providers(&cfg);
        println!("=== Waffle Connected AI Providers & Local Runtimes ===");
        for p in providers {
            let mark = if p.detected { "[CONNECTED]" } else { "[offline]  " };
            println!("{} {} — {}", mark, p.kind.label(), p.detail);
        }
        return Ok(());
    }

    let cfg = load_config();
    let launch_mini = args.iter().any(|a| a == "--mini") || cfg.start_in_mini_popup;
    webview_app::run_desktop_app(launch_mini)
}
