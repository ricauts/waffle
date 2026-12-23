//! The Ask page: finds the parts of the meetings that a question is about and puts them, with the
//! conversation so far, into one prompt. The search is plain word matching (BM25), so it needs no
//! extra model and no index: a year of meetings is read again for every question.

use crate::ai::language_rule;
use crate::memory::MemoryVault;
use crate::models::{format_timestamp, AiProviderKind, Meeting};
use serde::Serialize;
use std::collections::BTreeMap;

/// One question and its answer. Until one arrives, `answer` and `error` are empty.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Exchange {
    pub question: String,
    /// Meetings the person attached; none means all of them.
    pub attached: Vec<String>,
    /// Meetings the answer was looked for in, most useful first.
    pub sources: Vec<String>,
    #[serde(skip)]
    pub answer: String,
    pub answer_html: String,
    pub meta: String,
    pub error: String,
}

impl Exchange {
    pub fn is_waiting(&self) -> bool {
        self.answer.is_empty() && self.error.is_empty()
    }
}

/// Phrases said one after the other, about a minute of talk: enough to make sense on their own.
struct Passage {
    meeting: usize,
    /// Position in the meeting: notes and summary come first, then the transcript in order.
    order: usize,
    text: String,
}

const PASSAGE_CHARS: usize = 900;
const MAX_SOURCES: usize = 5;

/// Characters of meeting text the model is given. Local models have short memories and read slowly.
fn budget(provider: AiProviderKind) -> usize {
    if provider.runs_here() { 20_000 } else { 120_000 }
}

/// The letter without its accent.
pub fn plain(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        c => c,
    }
}

/// Calls `each` with every word that carries meaning, without accents and cut short so that "sensores"
/// finds "sensor". Whole libraries go through here, so it reuses one buffer.
pub fn each_word(text: &str, mut each: impl FnMut(&str)) {
    const COMMON: &[&str] = &[
        "the", "and", "for", "that", "this", "with", "from", "have", "were", "what", "when", "who", "how", "did",
        "was", "are", "you", "about", "que", "los", "las", "una", "por", "para", "con", "como", "cual", "quien",
        "cuando", "donde", "sobre", "del", "est", "les", "des", "une", "dans", "sur", "qui", "quoi", "quand",
        "nos", "uma", "dos", "das", "quem", "onde", "qual", "reunion", "meeting", "reuniao", "dijo", "said",
    ];
    let mut word = String::new();
    for c in text.chars().flat_map(char::to_lowercase).chain([' ']) {
        if c.is_alphanumeric() {
            word.push(plain(c));
            continue;
        }
        let short = word.len() < 3 && word.bytes().all(|b| b.is_ascii_alphabetic());
        if !short && !COMMON.contains(&word.as_str()) {
            let end = word.char_indices().nth(6).map_or(word.len(), |(i, _)| i);
            each(&word[..end]);
        }
        word.clear();
    }
}

fn passages(at: usize, meeting: &Meeting) -> Vec<Passage> {
    let mut texts: Vec<String> = Vec::new();
    for (name, text) in [("Notes", &meeting.notes_markdown), ("Summary", &meeting.ai_summary)] {
        let mut rest = text.trim();
        while !rest.is_empty() {
            let end = rest.char_indices().nth(PASSAGE_CHARS).map_or(rest.len(), |(i, _)| i);
            let end = if end < rest.len() { rest[..end].rfind('\n').filter(|i| *i > 0).unwrap_or(end) } else { end };
            texts.push(format!("{name}: {}\n", rest[..end].trim()));
            rest = rest[end..].trim_start();
        }
    }
    let mut talk = String::new();
    for seg in &meeting.segments {
        let name = meeting.speaker_display_name(&seg.speaker_id);
        talk.push_str(&format!("[{}] {}: {}\n", format_timestamp(seg.start_ms), name, seg.text.trim()));
        if talk.len() >= PASSAGE_CHARS {
            texts.push(std::mem::take(&mut talk));
        }
    }
    texts.extend(Some(talk).filter(|t| !t.is_empty()));
    texts.into_iter().enumerate().map(|(order, text)| Passage { meeting: at, order, text }).collect()
}

/// How well each passage matches the question. A meeting's title counts as part of all it says.
fn scores(question: &str, meetings: &[&Meeting], passages: &[Passage]) -> Vec<f64> {
    let mut asked: Vec<String> = Vec::new();
    each_word(question, |w| {
        if !asked.iter().any(|a| a == w) {
            asked.push(w.to_string());
        }
    });
    let count_in = |text: &str, found: &mut [f64]| {
        let mut total = 0.0;
        each_word(text, |w| {
            total += 1.0;
            if let Some(i) = asked.iter().position(|a| a == w) {
                found[i] += 1.0;
            }
        });
        total
    };
    let titles: Vec<Vec<f64>> = meetings
        .iter()
        .map(|m| {
            let mut found = vec![0.0; asked.len()];
            count_in(&m.title, &mut found);
            found
        })
        .collect();
    let read: Vec<(Vec<f64>, f64)> = passages
        .iter()
        .map(|p| {
            let mut found = titles[p.meeting].clone();
            let length = count_in(&p.text, &mut found);
            (found, length)
        })
        .collect();
    let count = read.len().max(1) as f64;
    let average = (read.iter().map(|r| r.1).sum::<f64>() / count).max(1.0);
    let rarity: Vec<f64> = (0..asked.len())
        .map(|i| {
            let with = read.iter().filter(|r| r.0[i] > 0.0).count() as f64;
            ((count - with + 0.5) / (with + 0.5) + 1.0).ln()
        })
        .collect();
    let score = |(found, length): &(Vec<f64>, f64)| {
        let long = 1.5 * (0.25 + 0.75 * length / average);
        found.iter().zip(&rarity).map(|(n, rare)| rare * n * 2.5 / (n + long)).sum()
    };
    read.iter().map(score).collect()
}

/// Writes the picked passages of one meeting in the order they were said.
fn quote(out: &mut String, all: &[Passage], mut picked: Vec<usize>) {
    picked.sort_unstable();
    let mut last = None;
    for i in picked {
        if last.is_some_and(|l| l + 1 != i) {
            out.push_str("[…]\n");
        }
        out.push_str(&all[i].text);
        last = Some(i);
    }
}

/// The parts of the meetings that match some words, best meeting first, up to `limit` characters.
pub fn excerpts(query: &str, meetings: &[&Meeting], limit: usize) -> String {
    let all: Vec<Passage> = meetings.iter().enumerate().flat_map(|(i, m)| passages(i, m)).collect();
    let score = scores(query, meetings, &all);
    let mut ranked: Vec<usize> = (0..all.len()).filter(|&i| score[i] > 0.0).collect();
    ranked.sort_by(|&a, &b| score[b].total_cmp(&score[a]));
    let mut left = limit;
    let mut found: Vec<(usize, Vec<usize>)> = Vec::new();
    for i in ranked {
        if all[i].text.len() > left {
            break;
        }
        left -= all[i].text.len();
        match found.iter_mut().find(|f| f.0 == all[i].meeting) {
            Some(f) => f.1.push(i),
            None => found.push((all[i].meeting, vec![i])),
        }
    }
    let mut out = String::new();
    for (at, picked) in found {
        let m = meetings[at];
        out.push_str(&format!("### {} ({}, id {})\n", m.title, m.created_at.format("%a %Y-%m-%d %H:%M"), m.id));
        quote(&mut out, &all, picked);
        out.push('\n');
    }
    out
}

/// The prompt for a question, and the ids of the meetings it quotes that match it.
/// `meetings` go newest first; `attached` limits the search to those ids.
#[allow(clippy::too_many_arguments)]
pub fn build_prompt(
    question: &str,
    attached: &[String],
    history: &[Exchange],
    meetings: &[Meeting],
    memory: Option<&MemoryVault>,
    ai_language: &str,
    provider: AiProviderKind,
) -> (String, String, Vec<String>) {
    let language = language_rule(ai_language, question, "the language of the question");
    let system = format!(
        "You are Waffle's assistant for questions about the person's own meetings. Answer clearly and directly, \
         using only the meeting text given. Name the meeting and its date when you state a fact from it. If the \
         text does not answer the question, say so instead of guessing. {language}"
    );

    let chosen: Vec<&Meeting> =
        meetings.iter().filter(|m| attached.is_empty() || attached.contains(&m.id)).collect();
    let all: Vec<Passage> = chosen.iter().enumerate().flat_map(|(i, m)| passages(i, m)).collect();
    // "And when?" only makes sense together with the question before it.
    let search = format!("{question} {}", history.last().map_or("", |e| &e.question));
    let score = scores(&search, &chosen, &all);
    let mut ranked: Vec<usize> = (0..all.len()).collect();
    // Without a match, the beginning of the newest meetings is the best guess.
    ranked.sort_by(|&a, &b| {
        let place = |i: usize| (all[i].order, all[i].meeting);
        score[b].total_cmp(&score[a]).then_with(|| place(a).cmp(&place(b)))
    });

    let mut left = budget(provider);
    let mut quoted: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut sources: Vec<String> = Vec::new();
    for i in ranked {
        if all[i].text.len() > left {
            break;
        }
        left -= all[i].text.len();
        quoted.entry(all[i].meeting).or_default().push(i);
        let id = &chosen[all[i].meeting].id;
        if (score[i] > 0.0 || !attached.is_empty()) && sources.len() < MAX_SOURCES && !sources.contains(id) {
            sources.push(id.clone());
        }
    }

    let mut user = format!("Today is {}.\n\n", chrono::Local::now().format("%A %Y-%m-%d"));
    if attached.is_empty() {
        user.push_str("## Meetings, newest first\n");
        for m in chosen.iter().take(60) {
            user.push_str(&format!("- {} ({})\n", m.title, m.created_at.format("%a %Y-%m-%d %H:%M")));
        }
        user.push('\n');
    }
    if let Some(vault) = memory {
        let entries = vault.relevant(&search, 12);
        if !entries.is_empty() {
            user.push_str("## Saved facts\n");
            for e in entries {
                let done = if e.completed { " (done)" } else { "" };
                user.push_str(&format!("- {}: {}{done}\n", e.subject, e.content));
            }
            user.push('\n');
        }
    }
    user.push_str("## Meeting text\n");
    for (at, picked) in quoted {
        let m = chosen[at];
        user.push_str(&format!("\n### {} ({})\n", m.title, m.created_at.format("%a %Y-%m-%d %H:%M")));
        quote(&mut user, &all, picked);
    }
    let answered: Vec<&Exchange> = history.iter().filter(|e| !e.answer.is_empty()).collect();
    if !answered.is_empty() {
        user.push_str("\n## Conversation so far\n");
        for e in &answered[answered.len().saturating_sub(4)..] {
            let answer: String = e.answer.chars().take(2_000).collect();
            user.push_str(&format!("Question: {}\nAnswer: {answer}\n\n", e.question));
        }
    }
    user.push_str(&format!("\n## Question\n{}\n", question.trim()));
    (system, user, sources)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AudioChannel, TranscriptSegment};

    fn meeting(id: &str, title: &str, lines: &[&str]) -> Meeting {
        let mut m = Meeting::new(title.into(), "", "", "You");
        m.id = id.into();
        m.segments = lines
            .iter()
            .enumerate()
            .map(|(i, text)| TranscriptSegment {
                id: i.to_string(),
                start_ms: i as u64 * 10_000,
                end_ms: i as u64 * 10_000 + 9_000,
                channel: AudioChannel::Mic,
                speaker_id: "you".into(),
                text: text.to_string(),
                latency_ms: 0,
            })
            .collect();
        m
    }

    fn ask(question: &str, attached: &[&str], history: &[Exchange], meetings: &[Meeting]) -> (String, Vec<String>) {
        let attached: Vec<String> = attached.iter().map(|a| a.to_string()).collect();
        let provider = AiProviderKind::LocalLlamaCpp;
        let (_, user, sources) = build_prompt(question, &attached, history, meetings, None, "auto", provider);
        (user, sources)
    }

    #[test]
    fn finds_the_meeting_the_question_is_about_whatever_the_ending_or_accent() {
        let filler = vec!["Hablamos de otras cosas sin importancia durante un buen rato."; 600];
        let mut long = filler.clone();
        long[400] = "La calibración del sensor queda para el jueves.";
        let meetings = [meeting("a", "Contratación", &filler), meeting("b", "Campo", &long)];
        let (user, sources) = ask("¿Cuándo es la calibracion de los sensores?", &[], &[], &meetings);
        assert!(user.contains("queda para el jueves"));
        assert_eq!(sources, ["b"]);
        assert!(user.len() < 24_000, "{}", user.len());
    }

    #[test]
    fn attached_meetings_are_the_only_ones_read() {
        let meetings = [meeting("a", "Uno", &["El presupuesto es alto."]), meeting("b", "Dos", &["El presupuesto es bajo."])];
        let (user, sources) = ask("¿Y el presupuesto?", &["b"], &[], &meetings);
        assert!(user.contains("bajo") && !user.contains("alto") && !user.contains("Uno"));
        assert_eq!(sources, ["b"]);
    }

    #[test]
    fn a_follow_up_question_keeps_the_subject() {
        let mut lines = vec!["Something else entirely, for a long while, about nothing in particular."; 600];
        lines[500] = "The budget was approved on Friday.";
        let before = Exchange { question: "What about the budget?".into(), answer: "It was discussed.".into(), ..Default::default() };
        let (user, _) = ask("And since then?", &[], &[before], &[meeting("a", "Sync", &lines)]);
        assert!(user.contains("approved on Friday") && user.contains("It was discussed."));
    }

    /// `cargo test --release -- --ignored --nocapture a_year`
    #[test]
    #[ignore = "timing"]
    fn a_year_of_meetings() {
        let line = "We talked for a while about the sensors, the schedule and who should take care of the next visit.";
        let meetings: Vec<Meeting> = (0..500).map(|i| meeting(&i.to_string(), "Weekly", &vec![line; 500])).collect();
        let t = std::time::Instant::now();
        ask("who takes care of the visit?", &[], &[], &meetings);
        println!("{} ms", t.elapsed().as_millis());
    }
}
