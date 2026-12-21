//! Two-stage text-level acoustic echo deduplication (adapted from FrigadeHQ/yogurt `asr/echo.ts`, MIT).
//!
//! When recording without headphones, speaker output bleeds into the microphone and gets
//! transcribed on BOTH `System` and `Mic` tracks. Because the loopback `System` track is clean,
//! we drop the duplicate `Mic` segment whenever its words overlap a temporally adjacent `System`
//! segment within ±1500ms above a length-adaptive threshold:
//! - >= 8 words: >= 60% overlap
//! - 6..=7 words: >= 80% overlap
//! - <= 5 words: >= 95% overlap

use crate::models::{AudioChannel, TranscriptSegment};
use std::collections::HashSet;

const WINDOW_MS: u64 = 1_500;
const LONG_TOKENS: usize = 8;
const LONG_THRESHOLD: f64 = 0.60;
const MID_TOKENS: usize = 6;
const MID_THRESHOLD: f64 = 0.80;
const SHORT_THRESHOLD: f64 = 0.95;

fn tokenize(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '\'')
        .map(|w| w.trim_matches('\'').to_ascii_lowercase())
        .filter(|w| !w.is_empty())
        .collect()
}

fn overlaps_window(a: &TranscriptSegment, b: &TranscriptSegment) -> bool {
    a.start_ms <= b.end_ms.saturating_add(WINDOW_MS)
        && b.start_ms <= a.end_ms.saturating_add(WINDOW_MS)
}

fn required_threshold(mic_token_count: usize) -> f64 {
    if mic_token_count >= LONG_TOKENS {
        LONG_THRESHOLD
    } else if mic_token_count >= MID_TOKENS {
        MID_THRESHOLD
    } else {
        SHORT_THRESHOLD
    }
}

/// Returns `true` if `mic_seg` is very likely speaker bleed echoing nearby `System` segments.
pub fn is_mic_echo_of_system(mic_seg: &TranscriptSegment, all_segments: &[TranscriptSegment]) -> bool {
    if mic_seg.channel != AudioChannel::Mic {
        return false;
    }
    let mic_tokens = tokenize(&mic_seg.text);
    if mic_tokens.is_empty() {
        return false;
    }
    let thresh = required_threshold(mic_tokens.len());

    let mut combined_sys_words: HashSet<String> = HashSet::new();
    let mut found_any = false;

    for sys_seg in all_segments {
        if sys_seg.channel != AudioChannel::System || !overlaps_window(mic_seg, sys_seg) {
            continue;
        }
        found_any = true;
        let sys_tokens = tokenize(&sys_seg.text);
        let sys_set: HashSet<&str> = sys_tokens.iter().map(|s| s.as_str()).collect();
        let hits = mic_tokens.iter().filter(|t| sys_set.contains(t.as_str())).count();
        let share = hits as f64 / mic_tokens.len() as f64;
        if share >= thresh {
            return true;
        }
        for tok in sys_tokens {
            combined_sys_words.insert(tok);
        }
    }

    if !found_any {
        return false;
    }

    // Also check against combined nearby System lines (a long speaker turn split across 2 chunks)
    let combined_hits = mic_tokens
        .iter()
        .filter(|t| combined_sys_words.contains(t.as_str()))
        .count();
    let combined_share = combined_hits as f64 / mic_tokens.len() as f64;
    combined_share >= (thresh + 0.05).min(0.98)
}

/// Insert a new segment into `segments` with two-way echo deduplication:
/// - If `incoming` is `Mic` and echoes an existing `System` segment -> dropped (returns `Some(1)` dropped).
/// - If `incoming` is `System`, retroactively removes any already-inserted `Mic` segments that were echoes of it.
/// Returns `(kept_incoming, echo_duplicates_dropped)`.
pub fn insert_with_echo_dedup(
    segments: &mut Vec<TranscriptSegment>,
    incoming: TranscriptSegment,
) -> (bool, u64) {
    match incoming.channel {
        AudioChannel::Mic => {
            if is_mic_echo_of_system(&incoming, segments) {
                return (false, 1);
            }
            segments.push(incoming);
            segments.sort_by_key(|s| s.start_ms);
            (true, 0)
        }
        AudioChannel::System => {
            segments.push(incoming);
            segments.sort_by_key(|s| s.start_ms);

            // Retroactively prune any Mic segments that now match the newly arrived System track
            let snapshot = segments.clone();
            let before = segments.len();
            segments.retain(|seg| {
                if seg.channel == AudioChannel::Mic {
                    !is_mic_echo_of_system(seg, &snapshot)
                } else {
                    true
                }
            });
            let pruned = (before - segments.len()) as u64;
            (true, pruned)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(ch: AudioChannel, start: u64, end: u64, text: &str) -> TranscriptSegment {
        TranscriptSegment {
            id: "t".into(),
            start_ms: start,
            end_ms: end,
            channel: ch,
            speaker_id: if ch == AudioChannel::Mic { "you".into() } else { "speaker_1".into() },
            text: text.into(),
            latency_ms: 100,
        }
    }

    #[test]
    fn drops_long_mic_echo_of_system() {
        let mut segs = vec![seg(
            AudioChannel::System,
            10_000,
            15_000,
            "Let's ship the pure Rust Windows release by Friday afternoon after QA",
        )];
        let mic_bleed = seg(
            AudioChannel::Mic,
            10_400,
            15_200,
            "ship the pure Rust Windows release by Friday afternoon",
        );
        let (kept, dropped) = insert_with_echo_dedup(&mut segs, mic_bleed);
        assert!(!kept);
        assert_eq!(dropped, 1);
        assert_eq!(segs.len(), 1);
    }

    #[test]
    fn keeps_genuine_short_mic_response() {
        let mut segs = vec![seg(
            AudioChannel::System,
            10_000,
            14_000,
            "Yes I can send that document over to you right after this call",
        )];
        let mic_reply = seg(
            AudioChannel::Mic,
            13_500,
            14_800,
            "Sounds good, I can send it too",
        );
        let (kept, dropped) = insert_with_echo_dedup(&mut segs, mic_reply);
        assert!(kept);
        assert_eq!(dropped, 0);
        assert_eq!(segs.len(), 2);
    }

    #[test]
    fn retroactively_prunes_early_mic_echo_when_system_arrives() {
        let mut segs = vec![seg(
            AudioChannel::Mic,
            20_200,
            24_000,
            "We should definitely benchmark this against Granola and Otter tomorrow",
        )];
        let sys_clean = seg(
            AudioChannel::System,
            20_000,
            24_100,
            "We should definitely benchmark this against Granola and Otter tomorrow morning",
        );
        let (kept, dropped) = insert_with_echo_dedup(&mut segs, sys_clean);
        assert!(kept);
        assert_eq!(dropped, 1);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].channel, AudioChannel::System);
    }
}
