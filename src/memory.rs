//! What Waffle remembers between meetings (`memory.json`): people, decisions, tasks and facts.
//!
//! Entries with the same subject form one topic, the way a person or a project has one page. New
//! information updates what is there instead of piling up next to it, and only the entries a meeting
//! or a question is about are given to the AI, so memory can grow without making prompts longer.

use crate::ask::{each_word, plain};
use crate::models::Meeting;
use anyhow::Result;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

/// Entries and characters of memory put into one prompt, however much is saved.
const MAX_ENTRIES: usize = 12;
const MAX_CHARS: usize = 6_000;
/// Characters of topic names the AI sees, so that it uses the same name again.
const MAX_NAMES: usize = 1_500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemoryKind {
    Person,
    Decision,
    ActionItem,
    Fact,
}

impl MemoryKind {
    /// Words people use when they ask for this kind of entry, in the app's languages.
    fn words(self) -> &'static str {
        match self {
            MemoryKind::Person => "person persona pessoa personne",
            MemoryKind::Decision => "decision decided",
            MemoryKind::ActionItem => "task tasks action pending tarea tareas pendientes tarefa tarefas tache taches",
            MemoryKind::Fact => "",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryEntry {
    pub id: String,
    pub kind: MemoryKind,
    pub subject: String,
    pub content: String,
    pub source_meeting_id: Option<String>,
    pub source_meeting_title: Option<String>,
    pub created_at: DateTime<Local>,
    #[serde(default)]
    pub completed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<DateTime<Local>>,
    /// The text before it was last changed for the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous: Option<String>,
    /// Written or corrected by the person, so meetings may add to it but not change it.
    #[serde(default)]
    pub by_hand: bool,
}

impl MemoryEntry {
    pub fn date(&self) -> DateTime<Local> {
        self.updated_at.unwrap_or(self.created_at)
    }

    fn rewrite(&mut self, content: &str, meeting: Option<(&str, &str)>) {
        self.previous = Some(std::mem::replace(&mut self.content, content.to_string()));
        self.updated_at = Some(Local::now());
        self.source_meeting_id = meeting.map(|m| m.0.to_string());
        self.source_meeting_title = meeting.map(|m| m.1.to_string());
        self.by_hand = meeting.is_none();
    }
}

/// Everything known about one person or subject, newest first.
#[derive(Debug, Serialize)]
pub struct Topic<'a> {
    pub name: &'a str,
    pub person: bool,
    pub updated: DateTime<Local>,
    pub entries: Vec<&'a MemoryEntry>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MemoryVault {
    pub schema_version: u32,
    pub entries: Vec<MemoryEntry>,
}

/// The same name or sentence whatever its capitals, accents, spacing or final full stop.
fn key(text: &str) -> String {
    let folded: String = text.chars().flat_map(char::to_lowercase).map(plain).collect();
    folded.trim_end_matches(['.', ' ']).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether `long` says what `short` says and possibly goes on.
fn continues(long: &str, short: &str) -> bool {
    long.strip_prefix(short).is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', ',', ';', ':']))
}

impl MemoryVault {
    pub fn load() -> Self {
        Self::load_from(&crate::paths::memory_file())
    }

    fn load_from(path: &Path) -> Self {
        let empty = Self { schema_version: 1, entries: Vec::new() };
        let Ok(raw) = fs::read_to_string(path) else {
            return empty;
        };
        let Ok(mut vault) = serde_json::from_str::<MemoryVault>(&raw) else {
            // The file can be edited by hand: after a slip, keep it instead of saving over it.
            let _ = fs::copy(path, path.with_extension("unreadable.json"));
            return empty;
        };
        // How versions before 0.7.1 marked what the person wrote.
        for e in vault.entries.iter_mut().filter(|e| e.source_meeting_title.as_deref() == Some("Manual")) {
            e.by_hand = true;
            e.source_meeting_title = None;
        }
        vault
    }

    pub fn save(&self) -> Result<()> {
        self.save_to(&crate::paths::memory_file())
    }

    /// Writes a new file first, so a crash halfway leaves the old one whole.
    fn save_to(&self, path: &Path) -> Result<()> {
        let new = path.with_extension("json.new");
        fs::write(&new, serde_json::to_string_pretty(self)?)?;
        fs::rename(&new, path)?;
        Ok(())
    }

    /// Remembers something, unless it is known already. Returns whether anything changed.
    /// `meeting` is the id and title it comes from; without one, the person wrote it.
    pub fn add(&mut self, kind: MemoryKind, subject: &str, content: &str, meeting: Option<(&str, &str)>) -> bool {
        let (subject, content) = (subject.trim(), content.trim());
        if content.is_empty() {
            return false;
        }
        let (topic, text) = (key(subject), key(content));
        for e in self.entries.iter_mut().filter(|e| e.kind == kind && key(&e.subject) == topic) {
            // A finished task can come up again, but not from the meeting it was finished for.
            if e.completed && e.source_meeting_id.as_deref() != meeting.map(|m| m.0) {
                continue;
            }
            let known = key(&e.content);
            if continues(&known, &text) {
                return false;
            }
            if continues(&text, &known) && !(e.by_hand && meeting.is_some()) {
                e.rewrite(content, meeting);
                return true;
            }
        }
        self.entries.insert(
            0,
            MemoryEntry {
                id: uuid::Uuid::new_v4().to_string()[..8].to_string(),
                kind,
                subject: subject.to_string(),
                content: content.to_string(),
                source_meeting_id: meeting.map(|m| m.0.to_string()),
                source_meeting_title: meeting.map(|m| m.1.to_string()),
                created_at: Local::now(),
                completed: false,
                updated_at: None,
                previous: None,
                by_hand: meeting.is_none(),
            },
        );
        true
    }

    /// Replaces the text of an entry with what the person wrote.
    pub fn edit(&mut self, id: &str, content: &str) {
        if let Some(e) = self.entries.iter_mut().find(|e| e.id == id).filter(|_| !content.trim().is_empty()) {
            e.content = content.trim().to_string();
            e.updated_at = Some(Local::now());
            e.previous = None;
            e.by_hand = true;
        }
    }

    /// Gives a topic another name. With the name of another topic, the two become one.
    pub fn rename_topic(&mut self, from: &str, to: &str) {
        let (from, to) = (key(from), to.trim());
        if !to.is_empty() {
            self.entries.iter_mut().filter(|e| key(&e.subject) == from).for_each(|e| e.subject = to.to_string());
        }
    }

    pub fn forget_topic(&mut self, name: &str) {
        let name = key(name);
        self.entries.retain(|e| key(&e.subject) != name);
    }

    /// Entries by subject, the most recently updated subject first.
    pub fn topics(&self) -> Vec<Topic<'_>> {
        let mut at: HashMap<String, usize> = HashMap::new();
        let mut topics: Vec<Topic> = Vec::new();
        for e in &self.entries {
            let i = *at.entry(key(&e.subject)).or_insert_with(|| {
                topics.push(Topic { name: &e.subject, person: false, updated: e.date(), entries: Vec::new() });
                topics.len() - 1
            });
            topics[i].person |= e.kind == MemoryKind::Person;
            topics[i].updated = topics[i].updated.max(e.date());
            topics[i].entries.push(e);
        }
        topics.iter_mut().for_each(|t| t.entries.sort_by_key(|e| std::cmp::Reverse(e.date())));
        topics.sort_by_key(|t| std::cmp::Reverse(t.updated));
        topics
    }

    /// The entries that best match a question or a whole transcript (BM25), or the newest without a match.
    pub fn relevant(&self, query: &str, limit: usize) -> Vec<&MemoryEntry> {
        let mut asked: HashMap<String, usize> = HashMap::new();
        each_word(query, |w| {
            if !asked.contains_key(w) {
                asked.insert(w.to_string(), asked.len());
            }
        });
        let mut with = vec![0.0_f64; asked.len()];
        let read: Vec<(Vec<(usize, f64)>, f64)> = self
            .entries
            .iter()
            .map(|e| {
                let (mut found, mut length): (Vec<(usize, f64)>, f64) = (Vec::new(), 0.0);
                // Being about the subject says more than mentioning a word.
                for (text, weight) in [(e.subject.as_str(), 2.0), (e.content.as_str(), 1.0), (e.kind.words(), 1.0)] {
                    each_word(text, |w| {
                        length += 1.0;
                        let Some(&word) = asked.get(w) else { return };
                        match found.iter_mut().find(|f| f.0 == word) {
                            Some(f) => f.1 += weight,
                            None => {
                                found.push((word, weight));
                                with[word] += 1.0;
                            }
                        }
                    });
                }
                (found, length)
            })
            .collect();
        let count = read.len().max(1) as f64;
        let average = (read.iter().map(|r| r.1).sum::<f64>() / count).max(1.0);
        let mut ranked: Vec<(f64, &MemoryEntry)> = read
            .iter()
            .zip(&self.entries)
            .map(|((found, length), e)| {
                let long = 1.5 * (0.25 + 0.75 * length / average);
                let rarity = |w: usize| ((count - with[w] + 0.5) / (with[w] + 0.5) + 1.0).ln();
                let score: f64 = found.iter().map(|&(w, n)| rarity(w) * n * 2.5 / (n + long)).sum();
                (if e.completed { score / 2.0 } else { score }, e)
            })
            .collect();
        if ranked.iter().any(|r| r.0 > 0.0) {
            ranked.retain(|r| r.0 > 0.0);
        } else {
            ranked.retain(|r| !r.1.completed);
        }
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| b.1.date().cmp(&a.1.date())));
        ranked.into_iter().take(limit).map(|r| r.1).collect()
    }

    /// Entries as the AI reads them: under their subject, each with the id it needs to update them.
    fn listing(entries: &[&MemoryEntry]) -> String {
        let mut out = String::new();
        let mut listed: Vec<String> = Vec::new();
        for first in entries {
            let topic = key(&first.subject);
            if listed.contains(&topic) || out.len() > MAX_CHARS {
                continue;
            }
            out.push_str(&format!("{}\n", first.subject));
            for e in entries.iter().filter(|e| key(&e.subject) == topic) {
                let kind = match e.kind {
                    MemoryKind::ActionItem if e.completed => "finished task",
                    MemoryKind::ActionItem => "open task",
                    MemoryKind::Decision => "decision",
                    MemoryKind::Person | MemoryKind::Fact => "fact",
                };
                let text: String = e.content.chars().take(500).collect();
                out.push_str(&format!("- #{} ({kind}, {}): {text}\n", e.id, e.date().format("%Y-%m-%d")));
            }
            listed.push(topic);
        }
        out
    }

    fn names(&self) -> String {
        let mut out = String::new();
        for t in self.topics() {
            if out.len() + t.name.len() > MAX_NAMES {
                break;
            }
            out.push_str(if out.is_empty() { "" } else { "; " });
            out.push_str(t.name);
        }
        out
    }

    /// What the AI should know before it summarizes a meeting: related memory and earlier meetings.
    pub fn context_for(&self, meeting: &Meeting, meetings: &[Meeting]) -> String {
        let about = format!("{} {}", meeting.title, meeting.notes_markdown);
        let mut said = about.clone();
        for seg in &meeting.segments {
            said.push(' ');
            said.push_str(&seg.text);
        }
        let mut out = String::new();
        let entries = self.relevant(&said, MAX_ENTRIES);
        if !entries.is_empty() {
            out.push_str(&format!("### Saved memory\n{}\n", Self::listing(&entries)));
            out.push_str(&format!("Names already in memory: {}\n\n", self.names()));
        }
        let past = search_past_meetings(&about, meetings, &meeting.id, 3);
        if !past.is_empty() {
            out.push_str("### Related Past Meetings\n");
            for (m, snippet) in past {
                out.push_str(&format!("- **{}** ({}): {}\n", m.title, m.created_at.format("%Y-%m-%d"), snippet));
            }
            out.push('\n');
        }
        out
    }

    /// The prompt that turns "Maya moved to sales" into the lines `apply` understands.
    pub fn change_prompt(&self, request: &str) -> (String, String) {
        let system = "You keep the memory of a meeting notes app. The person says what to remember, correct or forget. \
            Reply only with the lines that do it, one per line, nothing else. Update or forget a saved entry instead of adding one that contradicts it. Use the names already in memory. \
            Write in the language of the request. If there is nothing to change, reply NONE.";
        let entries = self.relevant(request, 40);
        let user = format!(
            "## Lines you can write\n\
            [MEMORY|Person|Name|Role or key context]\n\
            [MEMORY|Decision|Topic|What was decided]\n\
            [MEMORY|Action|Owner|Task to do]\n\
            [MEMORY|Fact|Topic|Fact worth remembering]\n\
            [MEMORY|Update|id|New full text of a saved entry]\n\
            [MEMORY|Done|id]\n\
            [MEMORY|Forget|id]\n\n\
            Today is {}.\n\n## Saved memory\n{}\nNames already in memory: {}\n\n## Request\n{}\n",
            Local::now().format("%Y-%m-%d"),
            Self::listing(&entries),
            self.names(),
            request.trim()
        );
        (system.to_string(), user)
    }

    /// Carries out the `[MEMORY|…]` lines in an AI reply and returns how many changed something.
    /// `meeting` is the id and title they come from; without one, the person asked for the change,
    /// and only then may it touch what they wrote or forget anything.
    pub fn apply(&mut self, reply: &str, meeting: Option<(&str, &str)>) -> usize {
        reply.lines().filter(|line| self.apply_line(line, meeting).unwrap_or(false)).count()
    }

    fn apply_line(&mut self, line: &str, meeting: Option<(&str, &str)>) -> Option<bool> {
        let inner = line.trim().trim_start_matches('-').trim().strip_prefix("[MEMORY|")?.strip_suffix(']')?;
        let (verb, rest) = inner.split_once('|')?;
        let verb = verb.trim().to_lowercase();
        if matches!(verb.as_str(), "update" | "done" | "forget") {
            let (id, text) = rest.split_once('|').unwrap_or((rest, ""));
            let id = id.trim().trim_start_matches('#');
            let at = self.entries.iter().position(|e| e.id == id)?;
            if verb == "forget" {
                if meeting.is_none() {
                    self.entries.remove(at);
                }
                return Some(meeting.is_none());
            }
            let e = &mut self.entries[at];
            if verb == "done" {
                return Some(e.kind == MemoryKind::ActionItem && !std::mem::replace(&mut e.completed, true));
            }
            if text.trim().is_empty() || key(text) == key(&e.content) {
                return Some(false);
            }
            if e.by_hand && meeting.is_some() {
                let (kind, subject) = (e.kind, e.subject.clone());
                return Some(self.add(kind, &subject, text, meeting));
            }
            e.rewrite(text.trim(), meeting);
            return Some(true);
        }
        let kind = match verb.as_str() {
            "person" | "people" => MemoryKind::Person,
            "decision" => MemoryKind::Decision,
            "action" | "action_item" | "action item" | "task" | "todo" => MemoryKind::ActionItem,
            _ => MemoryKind::Fact,
        };
        let (subject, content) = rest.split_once('|')?;
        Some(self.add(kind, subject, content, meeting))
    }
}

/// Fast keyword search across past meeting summaries, notes and the beginning of transcripts.
fn search_past_meetings<'a>(
    query: &str,
    meetings: &'a [Meeting],
    exclude_id: &str,
    limit: usize,
) -> Vec<(&'a Meeting, String)> {
    let mut asked: HashSet<String> = HashSet::new();
    each_word(query, |w| {
        asked.insert(w.to_string());
    });
    if asked.is_empty() {
        return Vec::new();
    }
    let mut ranked: Vec<(usize, &Meeting)> = Vec::new();
    for m in meetings.iter().filter(|m| m.id != exclude_id) {
        let mut hits = 0;
        let texts = [&m.title, &m.notes_markdown, &m.ai_summary];
        for text in texts.into_iter().chain(m.segments.iter().take(40).map(|s| &s.text)) {
            each_word(text, |w| hits += usize::from(asked.contains(w)));
        }
        if hits > 0 {
            ranked.push((hits, m));
        }
    }
    ranked.sort_by(|a, b| b.0.cmp(&a.0));
    let preview = |m: &Meeting| {
        let lines: Vec<&str> = if !m.ai_summary.trim().is_empty() {
            m.ai_summary.lines().take(3).collect()
        } else if !m.notes_markdown.trim().is_empty() {
            m.notes_markdown.lines().take(2).collect()
        } else {
            m.segments.iter().take(2).map(|s| s.text.as_str()).collect()
        };
        lines.join(" ").chars().take(220).collect()
    };
    ranked.into_iter().take(limit).map(|(_, m)| (m, preview(m))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYNC: Option<(&str, &str)> = Some(("m1", "Sync"));
    const LATER: Option<(&str, &str)> = Some(("m2", "Later"));

    fn vault(entries: &[(MemoryKind, &str, &str)]) -> MemoryVault {
        let mut v = MemoryVault::default();
        for (kind, subject, content) in entries {
            assert!(v.add(*kind, subject, content, SYNC));
        }
        v
    }

    #[test]
    fn finds_what_a_question_is_about_whatever_the_accent_or_ending() {
        let v = vault(&[
            (MemoryKind::Decision, "Audio", "Uploads use FLAC, which saves bandwidth"),
            (MemoryKind::Fact, "Calibración", "Los sensores se calibran cada jueves"),
            (MemoryKind::ActionItem, "Alex Chen", "Send the renewal prices"),
        ]);
        let first = |q: &str| v.relevant(q, 1)[0].subject.as_str();
        assert_eq!(v.relevant("What about FLAC?", 5).len(), 1);
        assert_eq!(first("¿cuando es la calibracion del sensor?"), "Calibración");
        assert_eq!(first("¿qué tareas hay?"), "Alex Chen");
        assert_eq!(v.relevant("zzz", 2).len(), 2, "the newest when nothing matches");
    }

    #[test]
    fn known_facts_are_not_saved_twice_and_longer_ones_replace_shorter_ones() {
        let mut v = vault(&[(MemoryKind::Decision, "Pricing", "Target $2 a month")]);
        assert!(!v.add(MemoryKind::Decision, "pricing", "target  $2 a month.", LATER));
        assert!(v.add(MemoryKind::Decision, "Pricing", "Target $2 a month, from March", LATER));
        assert_eq!(v.entries.len(), 1);
        assert_eq!(v.entries[0].previous.as_deref(), Some("Target $2 a month"));
        assert_eq!(v.entries[0].source_meeting_id.as_deref(), Some("m2"));
        assert!(!v.add(MemoryKind::Decision, "Pricing", "Target $2 a month", LATER));
        // Close, but not the same thing.
        assert!(v.add(MemoryKind::Decision, "Pricing", "Target $20 a month", LATER));
        assert!(v.add(MemoryKind::Fact, "Tools", "Written in C++", SYNC));
        assert!(v.add(MemoryKind::Fact, "Tools", "Written in C#", SYNC));
        assert_eq!(v.entries.len(), 4);
    }

    #[test]
    fn a_finished_task_returns_only_from_another_meeting() {
        let mut v = vault(&[(MemoryKind::ActionItem, "Alex", "Send the report")]);
        v.entries[0].completed = true;
        assert!(!v.add(MemoryKind::ActionItem, "Alex", "Send the report", SYNC));
        assert!(v.add(MemoryKind::ActionItem, "Alex", "Send the report", LATER));
    }

    #[test]
    fn a_meeting_updates_what_it_learned_but_not_what_the_person_wrote() {
        let mut v = vault(&[(MemoryKind::Person, "Maya", "Works in support")]);
        v.add(MemoryKind::Fact, "Budget", "Never above 10", None);
        let (budget, maya) = (v.entries[0].id.clone(), v.entries[1].id.clone());
        let reply = format!(
            "## Summary\nGood.\n[MEMORY|Update|#{maya}|Leads sales]\n- [MEMORY|Update|{budget}|Up to 20]\n\
             [MEMORY|Forget|{budget}]\n[MEMORY|Update|nope|x]\n[MEMORY|Action|Maya|Call the client]\n[MEMORY|broken]"
        );
        assert_eq!(v.apply(&reply, LATER), 3);
        let text = |v: &MemoryVault, id: &str| v.entries.iter().find(|e| e.id == id).map(|e| e.content.clone());
        assert_eq!(text(&v, &maya).as_deref(), Some("Leads sales"));
        assert_eq!(text(&v, &budget).as_deref(), Some("Never above 10"));
        assert!(v.entries.iter().any(|e| e.content == "Up to 20" && e.subject == "Budget"));

        // The person can change and forget anything.
        let call = v.entries.iter().find(|e| e.kind == MemoryKind::ActionItem).unwrap().id.clone();
        assert_eq!(v.apply(&format!("[MEMORY|Done|{call}]\n[MEMORY|Done|{maya}]\n[MEMORY|Forget|{budget}]"), None), 2);
        assert_eq!(text(&v, &budget), None);
        assert_eq!(v.apply("NONE", None), 0);
    }

    #[test]
    fn topics_gather_one_subject_however_it_was_written() {
        let mut v = vault(&[
            (MemoryKind::ActionItem, "José", "Order the sensors"),
            (MemoryKind::Person, "jose", "Leads the field team"),
            (MemoryKind::Fact, "Dashboard", "Refresh is slow"),
        ]);
        let topics = v.topics();
        assert_eq!(topics.len(), 2);
        assert_eq!(topics.iter().find(|t| t.person).unwrap().entries.len(), 2);

        v.rename_topic("dashboard", "José");
        assert_eq!(v.topics().len(), 1);
        v.forget_topic("JOSE");
        assert!(v.entries.is_empty());
    }

    #[test]
    fn what_the_ai_reads_stays_short_however_much_is_saved() {
        let mut v = MemoryVault::default();
        for i in 0..2_000 {
            let text = format!("Sensor {i} {}", "is installed in the yard ".repeat(10));
            v.add(MemoryKind::Fact, &format!("Topic {i}"), &text, SYNC);
        }
        let mut m = Meeting::new("Sensor yard".into(), "", "", "You");
        m.id = "now".into();
        let context = v.context_for(&m, &[]);
        assert!(context.len() < 9_000, "{}", context.len());
        assert!(context.contains(&format!("#{}", v.relevant("Sensor yard", 1)[0].id)));
        assert!(v.change_prompt("forget the yard").1.len() < 10_000);
    }

    #[test]
    fn a_file_from_an_earlier_version_loses_nothing_and_a_broken_one_is_kept() {
        let dir = std::env::temp_dir().join(format!("waffle-memory-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("memory.json");
        let entry = |id: &str, title: &str| {
            format!(
                r#"{{"id":"{id}","kind":"Fact","subject":"Budget","content":"Ten","source_meeting_id":null,"source_meeting_title":"{title}","created_at":"2026-12-01T10:00:00-05:00"}}"#
            )
        };
        let old = format!(r#"{{"schema_version":1,"entries":[{},{}]}}"#, entry("a1", "Manual"), entry("b2", "Sync"));
        fs::write(&file, old).unwrap();
        let v = MemoryVault::load_from(&file);
        assert_eq!(v.entries.len(), 2);
        assert!(v.entries[0].by_hand && !v.entries[1].by_hand);
        v.save_to(&file).unwrap();
        let again = MemoryVault::load_from(&file);
        assert_eq!(serde_json::to_string(&again).unwrap(), serde_json::to_string(&v).unwrap());
        assert_eq!(again.entries[1].source_meeting_title.as_deref(), Some("Sync"));

        fs::write(&file, "{ oops").unwrap();
        assert!(MemoryVault::load_from(&file).entries.is_empty());
        assert_eq!(fs::read_to_string(dir.join("memory.unreadable.json")).unwrap(), "{ oops");
        fs::remove_dir_all(&dir).unwrap();
    }

    /// `cargo test --release -- --ignored --nocapture years_of_memory`
    #[test]
    #[ignore = "timing"]
    fn years_of_memory() {
        let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1_000.0;
        for n in [500, 5_000] {
            let mut v = MemoryVault::default();
            let t = std::time::Instant::now();
            for i in 0..n {
                let kind = [MemoryKind::Person, MemoryKind::Decision, MemoryKind::ActionItem, MemoryKind::Fact][i % 4];
                let text = format!("Meeting note {i} discussing audio compression FLAC pricing Groq launch roadmap Alex Maya");
                v.add(kind, &format!("Topic {}", i / 5), &text, Some(("20261222-101010", "Weekly product sync")));
            }
            let add = ms(t) / n as f64;
            let t = std::time::Instant::now();
            for _ in 0..20 {
                std::hint::black_box(v.relevant("FLAC compression pricing Groq launch Alex", 12));
            }
            let search = ms(t) / 20.0;
            let mut m = Meeting::new("Weekly".into(), "", "", "You");
            m.notes_markdown = (0..9_000).map(|i| format!("word{} ", i % 1_500)).collect();
            let t = std::time::Instant::now();
            let context = v.context_for(&m, &[]).len();
            let hour = ms(t);
            let t = std::time::Instant::now();
            let page = serde_json::to_string(&v.topics()).unwrap().len() / 1024;
            let page_ms = ms(t);
            println!("{n}: add {add:.2} ms, search {search:.2} ms, an hour of talk {hour:.2} ms and {context} characters, page {page} KB in {page_ms:.2} ms");
        }
    }
}
