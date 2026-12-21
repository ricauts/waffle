//! Persistent local meeting storage & document generator.
//!
//! Each meeting is automatically written to `meetings/<YYYY-MM-DD>_<HH-MM>_<slug>_<id>/`:
//! - `meeting.md`         — Proper formatted Granola-style Markdown document (notes + speaker turns)
//! - `raw_transcript.txt` — Clean plain-text raw transcript (`[MM:SS] Speaker: text`)
//! - `transcript.json`    — Structured JSON ready for future AI summaries, Q&A, or memory layers

use crate::models::{format_timestamp, Meeting};
use anyhow::Result;
use std::fs;
use std::path::{Path, PathBuf};

pub fn meetings_root() -> PathBuf {
    crate::paths::meetings_dir()
}

pub fn meeting_dir(meeting: &Meeting) -> PathBuf {
    meetings_root().join(&meeting.folder_name)
}

pub fn save_meeting(meeting: &Meeting) -> Result<PathBuf> {
    let dir = meeting_dir(meeting);
    fs::create_dir_all(&dir)?;

    // 1. Structured JSON (source of truth + future AI integration hook)
    let json_path = dir.join("transcript.json");
    let json = serde_json::to_string_pretty(meeting)?;
    fs::write(&json_path, json)?;

    // 2. Proper formatted Markdown document (`meeting.md`)
    let md_path = dir.join("meeting.md");
    fs::write(&md_path, render_meeting_markdown(meeting))?;

    // 3. Raw plain-text transcript (`raw_transcript.txt`)
    let raw_path = dir.join("raw_transcript.txt");
    fs::write(&raw_path, render_raw_transcript(meeting, true))?;

    Ok(dir)
}

pub fn load_all_meetings() -> Vec<Meeting> {
    let root = meetings_root();
    if !root.exists() {
        return Vec::new();
    }

    let mut meetings = Vec::new();
    if let Ok(entries) = fs::read_dir(&root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let json_path = path.join("transcript.json");
                if let Ok(content) = fs::read_to_string(&json_path) {
                    if let Ok(m) = serde_json::from_str::<Meeting>(&content) {
                        meetings.push(m);
                    }
                }
            }
        }
    }

    meetings.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    meetings
}

pub fn delete_meeting(meeting: &Meeting) -> Result<()> {
    let dir = meeting_dir(meeting);
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    Ok(())
}

/// Render a clean, Granola-style Markdown document with notes + coalesced speaker turns.
pub fn render_meeting_markdown(meeting: &Meeting) -> String {
    let mut out = String::new();
    out.push_str(&format!("# {}\n\n", meeting.title));
    out.push_str(&format!(
        "- **Date:** {}\n",
        meeting.created_at.format("%A, %B %d, %Y at %H:%M")
    ));
    out.push_str(&format!(
        "- **Duration:** {}\n",
        format_timestamp(meeting.duration_ms)
    ));

    let participants: Vec<String> = collect_active_speakers(meeting);
    if !participants.is_empty() {
        out.push_str(&format!("- **Speakers:** {}\n", participants.join(", ")));
    }
    out.push_str(&format!(
        "- **Engine:** {} ({})\n\n",
        meeting.provider_used, meeting.model_used
    ));

    if !meeting.ai_summary.trim().is_empty() {
        out.push_str("## AI Summary\n\n");
        if !meeting.ai_summary_provider.is_empty() {
            out.push_str(&format!("_Generated via {}_\n\n", meeting.ai_summary_provider));
        }
        out.push_str(meeting.ai_summary.trim());
        out.push_str("\n\n");
    }

    if !meeting.notes_markdown.trim().is_empty() {
        out.push_str("## Notes\n\n");
        out.push_str(meeting.notes_markdown.trim());
        out.push_str("\n\n");
    }

    out.push_str("## Transcript\n\n");
    if meeting.segments.is_empty() {
        out.push_str("_No transcript segments recorded yet._\n");
    } else {
        // Coalesce consecutive turns from the same speaker within 15 seconds for crisp readability
        let mut last_speaker: Option<&str> = None;
        let mut last_end_ms: u64 = 0;

        for seg in &meeting.segments {
            let speaker_name = meeting.speaker_display_name(&seg.speaker_id);
            let same_turn = last_speaker == Some(seg.speaker_id.as_str())
                && seg.start_ms.saturating_sub(last_end_ms) <= 15_000;

            if same_turn {
                out.push(' ');
                out.push_str(seg.text.trim());
            } else {
                if last_speaker.is_some() {
                    out.push_str("\n\n");
                }
                out.push_str(&format!(
                    "**{}** `[{}]`\n{}",
                    speaker_name,
                    format_timestamp(seg.start_ms),
                    seg.text.trim()
                ));
            }
            last_speaker = Some(seg.speaker_id.as_str());
            last_end_ms = seg.end_ms;
        }
        out.push('\n');
    }

    if meeting.stats.raw_capture_bytes > 0 {
        out.push_str("\n---\n\n");
        out.push_str(&format!(
            "_Pipeline telemetry: {:.1}% bandwidth saved ({:.1}x compression via {}) · {:.0}% silence gated · Est. cost ${:.4} (saved ${:.4} vs unoptimized) · Avg latency {}ms_\n",
            meeting.stats.bandwidth_saved_pct(),
            meeting.stats.compression_ratio(),
            if meeting.stats.codec_name.is_empty() { "FLAC" } else { &meeting.stats.codec_name },
            meeting.stats.silence_gated_pct(),
            meeting.stats.estimated_cost_usd,
            (meeting.stats.naive_unoptimized_cost_usd - meeting.stats.estimated_cost_usd).max(0.0),
            meeting.stats.avg_latency_ms(),
        ));
    }

    out
}

/// Render pure raw transcript (exact segment-by-segment lines).
pub fn render_raw_transcript(meeting: &Meeting, include_timestamps: bool) -> String {
    let mut out = String::new();
    for seg in &meeting.segments {
        let speaker = meeting.speaker_display_name(&seg.speaker_id);
        if include_timestamps {
            out.push_str(&format!(
                "[{}] {}: {}\n",
                format_timestamp(seg.start_ms),
                speaker,
                seg.text.trim()
            ));
        } else {
            out.push_str(&format!("{}: {}\n", speaker, seg.text.trim()));
        }
    }
    out
}

pub fn collect_active_speakers(meeting: &Meeting) -> Vec<String> {
    let mut seen = Vec::new();
    for seg in &meeting.segments {
        let name = meeting.speaker_display_name(&seg.speaker_id);
        if !seen.contains(&name) {
            seen.push(name);
        }
    }
    seen
}

pub fn open_in_explorer(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}
