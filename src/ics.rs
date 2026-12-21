//! Pure-Rust RFC 5545 `.ics` Calendar Feed Parser & Sync (zero OAuth required).
//!
//! Lets users paste any Google Calendar, Outlook, or Microsoft Teams `.ics` URL (or load a
//! local `.ics` file) so scheduled meetings + attendee lists show up directly on Waffle's
//! Teams-style Calendar and auto-name recordings when a call starts!

use anyhow::{anyhow, Result};
use chrono::{DateTime, Duration, Local, NaiveDate, NaiveDateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledEvent {
    pub uid: String,
    pub title: String,
    pub start: DateTime<Local>,
    pub end: DateTime<Local>,
    pub attendees: Vec<String>,
    pub location: Option<String>,
}

/// Fetch and parse a remote `.ics` calendar URL (http/https) asynchronously.
pub async fn fetch_ics_url(url: &str) -> Result<Vec<ScheduledEvent>> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("ICS calendar URL is empty"));
    }
    let normalized = if let Some(rest) = trimmed.strip_prefix("webcal://") {
        format!("https://{}", rest)
    } else {
        trimmed.to_string()
    };

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent("Waffle-Calendar/0.1")
        .build()?;
    let resp = client.get(&normalized).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("ICS fetch failed: HTTP {}", resp.status().as_u16()));
    }
    let body = resp.text().await?;
    Ok(parse_ics(&body))
}

pub fn load_ics_file(path: &Path) -> Result<Vec<ScheduledEvent>> {
    let body = std::fs::read_to_string(path)?;
    Ok(parse_ics(&body))
}

/// Parse RFC 5545 iCalendar text into local `ScheduledEvent` records.
pub fn parse_ics(raw: &str) -> Vec<ScheduledEvent> {
    // 1. Unfold folded lines (CRLF/LF followed by a single space or tab)
    let mut lines: Vec<String> = Vec::new();
    for raw_line in raw.lines() {
        let line = raw_line.trim_end_matches('\r');
        if (line.starts_with(' ') || line.starts_with('\t')) && !lines.is_empty() {
            if let Some(last) = lines.last_mut() {
                last.push_str(&line[1..]);
            }
        } else {
            lines.push(line.to_string());
        }
    }

    let mut events = Vec::new();
    let mut in_event = false;
    let mut uid = String::new();
    let mut summary = String::new();
    let mut dtstart: Option<DateTime<Local>> = None;
    let mut dtend: Option<DateTime<Local>> = None;
    let mut attendees: Vec<String> = Vec::new();
    let mut location: Option<String> = None;

    for line in lines {
        if line.eq_ignore_ascii_case("BEGIN:VEVENT") {
            in_event = true;
            uid.clear();
            summary.clear();
            dtstart = None;
            dtend = None;
            attendees.clear();
            location = None;
            continue;
        }
        if line.eq_ignore_ascii_case("END:VEVENT") {
            if in_event {
                if let Some(start) = dtstart {
                    let end = dtend.unwrap_or_else(|| start + Duration::minutes(30));
                    let title = if summary.trim().is_empty() {
                        "Scheduled Meeting".to_string()
                    } else {
                        unescape_ics_text(&summary)
                    };
                    let id = if uid.is_empty() {
                        format!("{}-{}", start.timestamp(), title)
                    } else {
                        uid.clone()
                    };
                    events.push(ScheduledEvent {
                        uid: id,
                        title,
                        start,
                        end: if end > start {
                            end
                        } else {
                            start + Duration::minutes(30)
                        },
                        attendees: attendees.clone(),
                        location: location.clone(),
                    });
                }
            }
            in_event = false;
            continue;
        }

        if !in_event {
            continue;
        }

        let Some((prop_part, val_part)) = line.split_once(':') else {
            continue;
        };
        let prop_name = prop_part
            .split(';')
            .next()
            .unwrap_or("")
            .to_ascii_uppercase();

        match prop_name.as_str() {
            "UID" => uid = val_part.trim().to_string(),
            "SUMMARY" => summary = val_part.trim().to_string(),
            "LOCATION" => {
                let loc = unescape_ics_text(val_part.trim());
                if !loc.is_empty() {
                    location = Some(loc);
                }
            }
            "DTSTART" => {
                dtstart = parse_ics_datetime(prop_part, val_part.trim());
            }
            "DTEND" => {
                dtend = parse_ics_datetime(prop_part, val_part.trim());
            }
            "ATTENDEE" | "ORGANIZER" => {
                if let Some(name) = extract_attendee_name(prop_part, val_part) {
                    if !attendees.iter().any(|a| a.eq_ignore_ascii_case(&name)) {
                        attendees.push(name);
                    }
                }
            }
            _ => {}
        }
    }

    events.sort_by_key(|e| e.start);
    events
}

/// Find a scheduled event happening right now (or starting within the next 10 minutes).
pub fn find_current_scheduled_event(events: &[ScheduledEvent]) -> Option<&ScheduledEvent> {
    let now = Local::now();
    events.iter().find(|ev| {
        now >= ev.start - Duration::minutes(10) && now <= ev.end + Duration::minutes(5)
    })
}

fn parse_ics_datetime(prop_part: &str, val: &str) -> Option<DateTime<Local>> {
    // 1. UTC format: 20261221T153000Z
    if let Some(stripped) = val.strip_suffix('Z') {
        if let Ok(naive) = NaiveDateTime::parse_from_str(stripped, "%Y%m%dT%H%M%S") {
            return Some(Utc.from_utc_datetime(&naive).with_timezone(&Local));
        }
    }
    // 2. Local / TZID format: 20261221T153000
    if let Ok(naive) = NaiveDateTime::parse_from_str(val, "%Y%m%dT%H%M%S") {
        // Check if TZID explicitly says UTC/GMT
        let upper_prop = prop_part.to_ascii_uppercase();
        if upper_prop.contains("TZID=UTC") || upper_prop.contains("TZID=ETC/UTC") || upper_prop.contains("TZID=GMT") {
            return Some(Utc.from_utc_datetime(&naive).with_timezone(&Local));
        }
        return Local.from_local_datetime(&naive).earliest();
    }
    // 3. All-day date format: 20261221
    if let Ok(date) = NaiveDate::parse_from_str(val, "%Y%m%d") {
        let naive = date.and_hms_opt(9, 0, 0)?;
        return Local.from_local_datetime(&naive).earliest();
    }
    None
}

fn extract_attendee_name(prop_part: &str, val_part: &str) -> Option<String> {
    for param in prop_part.split(';').skip(1) {
        if let Some((k, v)) = param.split_once('=') {
            if k.eq_ignore_ascii_case("CN") {
                let cleaned = v.trim_matches('"').trim();
                if !cleaned.is_empty() && !cleaned.contains("calendar.google.com") {
                    return Some(unescape_ics_text(cleaned));
                }
            }
        }
    }
    let email = val_part
        .trim()
        .strip_prefix("mailto:")
        .or_else(|| val_part.trim().strip_prefix("MAILTO:"))
        .unwrap_or(val_part.trim());
    if let Some((local, _)) = email.split_once('@') {
        if !local.is_empty() && !email.contains("calendar.google.com") {
            let pretty = local
                .split(['.', '_', '-'])
                .filter(|p| !p.is_empty())
                .map(|p| {
                    let mut chars = p.chars();
                    match chars.next() {
                        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                        None => String::new(),
                    }
                })
                .collect::<Vec<_>>()
                .join(" ");
            if !pretty.is_empty() {
                return Some(pretty);
            }
        }
    }
    None
}

fn unescape_ics_text(s: &str) -> String {
    s.replace("\\n", "\n")
        .replace("\\,", ",")
        .replace("\\;", ";")
        .replace("\\\\", "\\")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_folded_ics_with_attendees() {
        let ics = concat!(
            "BEGIN:VCALENDAR\r\n",
            "BEGIN:VEVENT\r\n",
            "UID:abc-123\r\n",
            "DTSTART:20261221T150000Z\r\n",
            "DTEND:20261221T154500Z\r\n",
            "SUMMARY:Waffle Launch\\, Sync\r\n",
            "  & Benchmarks\r\n",
            "ATTENDEE;CN=\"Alex Chen\":mailto:alex@example.com\r\n",
            "ATTENDEE:mailto:maya.patel@example.com\r\n",
            "END:VEVENT\r\n",
            "END:VCALENDAR\r\n",
        );

        let events = parse_ics(ics);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].title, "Waffle Launch, Sync & Benchmarks");
        assert_eq!(events[0].attendees, vec!["Alex Chen", "Maya Patel"]);
        assert_eq!((events[0].end - events[0].start).num_minutes(), 45);
    }
}
