//! Real Speaker Names via Windows UI Automation (adapted from FrigadeHQ/yogurt `wincalls.rs`, MIT).
//!
//! Reads the active Zoom / Microsoft Teams / Google Meet / Slack Huddle window through Win32
//! `IUIAutomation` (zero permissions needed, single cached IPC round-trip with 1200ms timeout)
//! every 450ms while recording. Tracks who is highlighted as currently speaking in a timestamped
//! timeline with ~750ms UI lag compensation so Waffle replaces generic `Speaker 1` labels with
//! real participant names (e.g., `Alex Chen`)!

use crate::autodetect::detect_active_meeting;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Call UIs highlight the active speaker ~750ms after speech begins (observed in Zoom/Teams/Meet).
const UI_HIGHLIGHT_LAG_MS: u64 = 750;

#[derive(Debug, Default)]
pub struct SpeakerNameTimeline {
    /// Timestamped observations of `(meeting_wall_ms, real_speaker_name)`
    observations: Mutex<Vec<(u64, String)>>,
    /// Learned mapping from acoustic/provider speaker ID -> real participant name
    learned_map: Mutex<HashMap<String, String>>,
    /// Latest active speaker seen (for live UI indicator)
    latest_speaker: Mutex<Option<String>>,
}

impl SpeakerNameTimeline {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn record(&self, wall_ms: u64, name: String) {
        if name.trim().is_empty() {
            return;
        }
        if let Ok(mut latest) = self.latest_speaker.lock() {
            *latest = Some(name.clone());
        }
        if let Ok(mut obs) = self.observations.lock() {
            obs.push((wall_ms, name));
            if obs.len() > 4000 {
                obs.drain(..1000);
            }
        }
    }

    pub fn latest_speaker(&self) -> Option<String> {
        self.latest_speaker.lock().ok().and_then(|g| g.clone())
    }

    /// Resolve a real speaker name for a `System` audio segment `[start_ms..end_ms]`.
    /// Uses majority-vote UIA observations shifted by `UI_HIGHLIGHT_LAG_MS`, falling back
    /// to any previously learned mapping for `fallback_speaker_id`.
    pub fn resolve_speaker(
        &self,
        start_ms: u64,
        end_ms: u64,
        fallback_speaker_id: &str,
    ) -> Option<String> {
        let win_start = start_ms.saturating_add(300);
        let win_end = end_ms.saturating_add(UI_HIGHLIGHT_LAG_MS + 350);

        let mut counts: HashMap<String, usize> = HashMap::new();
        if let Ok(obs) = self.observations.lock() {
            for (t, name) in obs.iter() {
                if *t >= win_start && *t <= win_end {
                    *counts.entry(name.clone()).or_insert(0) += 1;
                }
            }
        }

        if let Some((best_name, _)) = counts.into_iter().max_by_key(|(_, c)| *c) {
            if let Ok(mut learned) = self.learned_map.lock() {
                learned.insert(fallback_speaker_id.to_string(), best_name.clone());
            }
            return Some(best_name);
        }

        self.learned_map
            .lock()
            .ok()
            .and_then(|m| m.get(fallback_speaker_id).cloned())
    }
}

/// Background watcher handle; stops automatically when dropped or `stop()` is called.
pub struct CallNameWatcher {
    stop_flag: Arc<AtomicBool>,
}

impl CallNameWatcher {
    pub fn start(
        start_instant: Instant,
        local_user_name: String,
        timeline: Arc<SpeakerNameTimeline>,
    ) -> Self {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let flag_clone = stop_flag.clone();

        std::thread::spawn(move || {
            #[cfg(target_os = "windows")]
            run_uia_watch_loop(flag_clone, start_instant, local_user_name, timeline);

            #[cfg(not(target_os = "windows"))]
            {
                let _ = (flag_clone, start_instant, local_user_name, timeline);
            }
        });

        Self { stop_flag }
    }

    pub fn stop(&self) {
        self.stop_flag.store(true, Ordering::Relaxed);
    }
}

impl Drop for CallNameWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(target_os = "windows")]
fn run_uia_watch_loop(
    stop_flag: Arc<AtomicBool>,
    start_instant: Instant,
    local_user_name: String,
    timeline: Arc<SpeakerNameTimeline>,
) {
    use windows::core::Interface;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
    };
    use windows::Win32::UI::Accessibility::{
        AutomationElementMode_None, CUIAutomation, CUIAutomation8, IUIAutomation, IUIAutomation2,
        IUIAutomationCacheRequest, TreeScope_Subtree,
        UIA_AutomationIdPropertyId, UIA_ClassNamePropertyId, UIA_HelpTextPropertyId,
        UIA_NamePropertyId,
    };

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let uia: IUIAutomation = match CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
        {
            Ok(u) => u,
            Err(_) => match CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) {
                Ok(u) => u,
                Err(_) => return,
            },
        };
        if let Ok(u2) = uia.cast::<IUIAutomation2>() {
            let _ = u2.SetConnectionTimeout(1200);
            let _ = u2.SetTransactionTimeout(1200);
        }

        let Ok(req): windows::core::Result<IUIAutomationCacheRequest> = uia.CreateCacheRequest()
        else {
            return;
        };
        for prop in [
            UIA_NamePropertyId,
            UIA_HelpTextPropertyId,
            UIA_ClassNamePropertyId,
            UIA_AutomationIdPropertyId,
        ] {
            let _ = req.AddProperty(prop);
        }
        let _ = req.SetTreeScope(TreeScope_Subtree);
        if let Ok(raw_cond) = uia.RawViewCondition() {
            let _ = req.SetTreeFilter(&raw_cond);
        }
        let _ = req.SetAutomationElementMode(AutomationElementMode_None);

        let local_lower = local_user_name.to_ascii_lowercase();

        while !stop_flag.load(Ordering::Relaxed) {
            if let Some(det) = detect_active_meeting() {
                if det.hwnd != 0 {
                    let hwnd = HWND(det.hwnd as *mut core::ffi::c_void);
                    if let Ok(root) = uia.ElementFromHandleBuildCache(hwnd, &req) {
                        let mut budget = 2400i32;
                        if let Some(speaker) =
                            find_active_speaker_in_tree(&root, &det.app_name, &local_lower, 0, &mut budget)
                        {
                            let wall_ms = start_instant.elapsed().as_millis() as u64;
                            timeline.record(wall_ms, speaker);
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(450));
        }
    }
}

#[cfg(target_os = "windows")]
unsafe fn find_active_speaker_in_tree(
    el: &windows::Win32::UI::Accessibility::IUIAutomationElement,
    app_name: &str,
    local_user_lower: &str,
    depth: usize,
    budget: &mut i32,
) -> Option<String> {
    if depth > 32 || *budget <= 0 {
        return None;
    }
    *budget -= 1;

    let name = el.CachedName().map(|b| b.to_string()).unwrap_or_default();
    let help = el.CachedHelpText().map(|b| b.to_string()).unwrap_or_default();
    let class = el.CachedClassName().map(|b| b.to_string()).unwrap_or_default();
    let auto_id = el
        .CachedAutomationId()
        .map(|b| b.to_string())
        .unwrap_or_default();

    if let Some(found) = extract_speaking_name(app_name, &name, &help, &class, &auto_id, local_user_lower) {
        return Some(found);
    }

    if let Ok(children) = el.GetCachedChildren() {
        if let Ok(len) = children.Length() {
            for i in 0..len {
                if *budget <= 0 {
                    break;
                }
                if let Ok(child) = children.GetElement(i) {
                    if let Some(found) =
                        find_active_speaker_in_tree(&child, app_name, local_user_lower, depth + 1, budget)
                    {
                        return Some(found);
                    }
                }
            }
        }
    }
    None
}

/// Extract a clean participant name from Zoom / Teams / Google Meet / Slack UI Automation labels.
pub fn extract_speaking_name(
    app_name: &str,
    name: &str,
    help: &str,
    class: &str,
    auto_id: &str,
    local_user_lower: &str,
) -> Option<String> {
    let combined_lower = format!("{} {} {} {}", name, help, class, auto_id).to_ascii_lowercase();

    // Pattern 1: Explicit "Talking: <Name>" / "Speaking: <Name>" (Zoom active speaker bar)
    for prefix in ["talking:", "speaking:", "currently talking:", "active speaker:"] {
        if let Some(idx) = name.to_ascii_lowercase().find(prefix) {
            let candidate = clean_speaker_name(&name[idx + prefix.len()..]);
            if is_valid_remote_name(&candidate, local_user_lower) {
                return Some(candidate);
            }
        }
    }

    // Pattern 2: "<Name> is talking" / "<Name> is speaking" / "<Name>, speaking" (Zoom / Teams / Meet)
    let name_lower = name.to_ascii_lowercase();
    for suffix in [
        " is talking",
        " is speaking",
        ", talking",
        ", speaking",
        " (speaking)",
        " (talking)",
    ] {
        if let Some(idx) = name_lower.find(suffix) {
            let candidate = clean_speaker_name(&name[..idx]);
            if is_valid_remote_name(&candidate, local_user_lower) {
                return Some(candidate);
            }
        }
    }

    // Pattern 3: Teams / Meet DOM class or HelpText indicates speaking while `name` is the person's name
    let is_speaking_hint = combined_lower.contains("is-speaking")
        || combined_lower.contains("active-speaker")
        || combined_lower.contains("speaking-border")
        || help.to_ascii_lowercase().contains("speaking");

    if is_speaking_hint && (app_name == "Microsoft Teams" || app_name == "Google Meet" || app_name == "Zoom") {
        let candidate = clean_speaker_name(name);
        if is_valid_remote_name(&candidate, local_user_lower) {
            return Some(candidate);
        }
    }

    None
}

fn clean_speaker_name(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    // Strip common Zoom/Teams/Meet annotations like "(Host)", "(External)", "(Guest)", "(Unmuted)"
    for tag in [
        "(Host)",
        "(Co-host)",
        "(Guest)",
        "(External)",
        "(Unmuted)",
        "(You)",
        "(Organizer)",
        ", unmuted",
        ", muted",
    ] {
        if let Some(idx) = s.find(tag) {
            s.truncate(idx);
        }
    }
    s.trim_matches(|c: char| c.is_whitespace() || c == ',' || c == '-' || c == ':' || c == '|')
        .to_string()
}

fn is_valid_remote_name(name: &str, local_user_lower: &str) -> bool {
    let len = name.chars().count();
    if !(2..=48).contains(&len) {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    if lower == "you"
        || lower == "me"
        || (!local_user_lower.is_empty() && lower == local_user_lower)
        || lower.contains("mute")
        || lower.contains("camera")
        || lower.contains("share screen")
        || lower.contains("leave")
        || lower.contains("participants")
        || lower.contains("recording")
    {
        return false;
    }
    name.chars().any(|c| c.is_alphabetic())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_zoom_and_teams_speaking_labels() {
        assert_eq!(
            extract_speaking_name("Zoom", "Talking: Alex Chen (Host)", "", "", "", "you"),
            Some("Alex Chen".into())
        );
        assert_eq!(
            extract_speaking_name("Microsoft Teams", "Maya Patel is speaking", "", "", "", "you"),
            Some("Maya Patel".into())
        );
        assert_eq!(
            extract_speaking_name("Google Meet", "Jordan Lee", "", "tile is-speaking", "", "you"),
            Some("Jordan Lee".into())
        );
        assert_eq!(
            extract_speaking_name("Zoom", "Talking: You", "", "", "", "you"),
            None
        );
    }
}
