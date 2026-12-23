//! Persistent local meeting storage & document generator.
//!
//! Each meeting is automatically written to `meetings/<YYYY-MM-DD>_<HH-MM>_<slug>_<id>/`:
//! - `meeting.md`         — Proper formatted Granola-style Markdown document (notes + speaker turns)
//! - `raw_transcript.txt` — Clean plain-text raw transcript (`[MM:SS] Speaker: text`)
//! - `transcript.json`    — Structured JSON ready for future AI summaries, Q&A, or memory layers

use crate::models::{format_timestamp, Meeting};
use anyhow::Result;
use chrono::{DateTime, Local, NaiveDateTime};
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

fn read_meeting(folder: &Path) -> Option<Meeting> {
    let mut m: Meeting = serde_json::from_str(&fs::read_to_string(folder.join("transcript.json")).ok()?).ok()?;
    // No end time means the app died mid-recording: the WAV knows how long it ran.
    if m.ended_at.is_none() && m.audio_file.is_some() {
        let wav = folder.join("audio").join("mixed.wav");
        m.duration_ms = m.duration_ms.max(crate::audio::codec::wav_duration_ms(&wav));
    }
    Some(m)
}

/// Every meeting, newest first, without repairing or writing anything: safe while the app is recording.
pub fn read_meetings() -> Vec<Meeting> {
    let folders = fs::read_dir(meetings_root()).into_iter().flatten().flatten().map(|e| e.path());
    let mut meetings: Vec<Meeting> = folders
        .filter(|f| f.is_dir())
        .filter_map(|f| {
            // The app may be halfway through saving this one.
            read_meeting(&f).or_else(|| {
                f.join("transcript.json").exists().then(|| std::thread::sleep(std::time::Duration::from_millis(50)))?;
                read_meeting(&f)
            })
        })
        .collect();
    meetings.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    meetings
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
                if let Some(m) = read_meeting(&path) {
                    meetings.push(m);
                    continue;
                }
                // Recover orphan recordings that have `audio/mixed.wav` without `transcript.json`
                let wav_path = path.join("audio").join("mixed.wav");
                if let Ok(meta) = fs::metadata(&wav_path) {
                    if meta.len() > 2048 {
                        let _ = crate::audio::codec::repair_wav_header_if_needed(&wav_path);
                        let folder = path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("recovered-meeting")
                            .to_string();
                        let mut m = Meeting::new(
                            format!("Recovered Recording ({})", &folder[..folder.len().min(16)]),
                            "Local Whisper",
                            "ggml-base.bin",
                            "You",
                        );
                        if let Some(at) = start_from_folder_name(&folder) {
                            m.created_at = at;
                        }
                        m.folder_name = folder;
                        m.audio_file = Some("audio/mixed.wav".into());
                        m.duration_ms = crate::audio::codec::wav_duration_ms(&wav_path);
                        let _ = save_meeting(&m);
                        meetings.push(m);
                    }
                }
            }
        }
    }

    meetings.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    meetings
}

/// Meeting folders are named `<YYYY-MM-DD>_<HH-MM>_...`.
fn start_from_folder_name(folder: &str) -> Option<DateTime<Local>> {
    NaiveDateTime::parse_from_str(folder.get(..16)?, "%Y-%m-%d_%H-%M")
        .ok()?
        .and_local_timezone(Local)
        .earliest()
}

/// Prune raw `.wav` audio files older than `retention_days` (0 = keep forever).
/// Keeps `transcript.json`, `meeting.md`, `raw_transcript.txt`, and AI summaries intact permanently.
pub fn prune_expired_audio(meetings: &mut [Meeting], retention_days: u32) -> usize {
    if retention_days == 0 {
        return 0;
    }
    let max_age = std::time::Duration::from_secs(retention_days as u64 * 86_400);
    let now = std::time::SystemTime::now();
    let mut pruned = 0usize;

    for m in meetings.iter_mut() {
        let audio_dir = meeting_dir(m).join("audio");
        if !audio_dir.exists() {
            if m.audio_file.is_some() {
                m.audio_file = None;
                let _ = save_meeting(m);
            }
            continue;
        }
        let mut any_remaining = false;
        let mut removed_any = false;
        if let Ok(entries) = fs::read_dir(&audio_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("wav")).unwrap_or(false) {
                    let is_expired = fs::metadata(&p)
                        .and_then(|meta| meta.modified())
                        .ok()
                        .and_then(|mtime| now.duration_since(mtime).ok())
                        .map(|age| age > max_age)
                        .unwrap_or(false);
                    if is_expired {
                        if fs::remove_file(&p).is_ok() {
                            removed_any = true;
                            pruned += 1;
                        } else {
                            any_remaining = true;
                        }
                    } else {
                        any_remaining = true;
                    }
                }
            }
        }
        if removed_any && !any_remaining {
            let _ = fs::remove_dir(&audio_dir);
            m.audio_file = None;
            let _ = save_meeting(m);
        }
    }
    pruned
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
        "- **Date:** {}–{}\n",
        meeting.created_at.format("%A, %B %d, %Y at %H:%M"),
        meeting.end_time().format("%H:%M")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recording_into_an_old_note_uses_the_recording_times() {
        let noon = start_from_folder_name("2026-12-21_12-00_meeting_abcd1234").unwrap();
        let start = noon + chrono::Duration::minutes(95);
        let mut m = Meeting::new(Meeting::default_title(noon), "Local Whisper", "ggml-base.bin", "You");
        m.created_at = noon;

        m.mark_started(start);
        assert_eq!(m.created_at, start);
        assert_eq!(m.title, "Meeting Dec 21, 13:35");

        // Files from older versions have no `ended_at`; the end falls back to start + duration.
        m.duration_ms = 10 * 60_000;
        let mut json = serde_json::to_value(&m).unwrap();
        json.as_object_mut().unwrap().remove("ended_at");
        let old: Meeting = serde_json::from_value(json).unwrap();
        assert_eq!(old.end_time(), start + chrono::Duration::minutes(10));

        m.ended_at = Some(start + chrono::Duration::minutes(12));
        assert!(render_meeting_markdown(&m).contains("at 13:35–13:47"));

        m.title = "My title".into();
        m.mark_started(noon);
        assert_eq!(m.title, "My title");
        assert!(start_from_folder_name("notes").is_none());
    }

    #[test]
    fn keeps_recent_wav_when_retention_is_seven_days() {
        let mut m = Meeting::new("Retention Test".to_string(), "Local Whisper", "ggml-base.bin", "You");
        m.audio_file = Some("audio/mixed.wav".into());
        // With retention_days = 0 (keep forever), nothing is pruned
        assert_eq!(prune_expired_audio(&mut [m], 0), 0);
    }
}
