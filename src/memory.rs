//! Local Cross-Meeting Memory Vault & Ultra-Fast Pure-Rust BM25 Context Retriever.
//!
//! Stores structured memories extracted from meetings (`memory.json`):
//! - People & roles (e.g., "Alex Chen — Tech Lead owning Windows audio")
//! - Decisions & architecture choices
//! - Action items (with owner, status open/done, and source meeting)
//! - Project terminology, acronyms & context
//!
//! Automatically retrieves the most relevant memories + past meeting excerpts in <1ms
//! to inject into any AI summary or Q&A prompt (Claude/Codex/Antigravity plan, BYOK API, or local LLM).

use crate::models::Meeting;
use anyhow::Result;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemoryKind {
    Person,
    Decision,
    ActionItem,
    Fact,
}

impl MemoryKind {
    pub fn label(&self) -> &'static str {
        match self {
            MemoryKind::Person => "Person",
            MemoryKind::Decision => "Decision",
            MemoryKind::ActionItem => "Action Item",
            MemoryKind::Fact => "Fact / Context",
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
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MemoryVault {
    pub schema_version: u32,
    pub entries: Vec<MemoryEntry>,
}

pub fn memory_path() -> PathBuf {
    PathBuf::from("memory.json")
}

impl MemoryVault {
    pub fn load() -> Self {
        if let Ok(raw) = fs::read_to_string(memory_path()) {
            if let Ok(v) = serde_json::from_str::<MemoryVault>(&raw) {
                return v;
            }
        }
        Self {
            schema_version: 1,
            entries: Vec::new(),
        }
    }

    pub fn save(&self) -> Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        fs::write(memory_path(), json)?;
        Ok(())
    }

    pub fn add_entry(
        &mut self,
        kind: MemoryKind,
        subject: String,
        content: String,
        meeting_id: Option<String>,
        meeting_title: Option<String>,
    ) {
        let norm_sub = subject.trim().to_ascii_lowercase();
        let norm_cnt = content.trim().to_ascii_lowercase();
        if norm_cnt.is_empty() {
            return;
        }
        // Deduplicate identical facts/action items cleanly
        if self.entries.iter().any(|e| {
            e.kind == kind
                && e.subject.trim().to_ascii_lowercase() == norm_sub
                && e.content.trim().to_ascii_lowercase() == norm_cnt
        }) {
            return;
        }
        self.entries.insert(
            0,
            MemoryEntry {
                id: uuid::Uuid::new_v4().to_string()[..8].to_string(),
                kind,
                subject: subject.trim().to_string(),
                content: content.trim().to_string(),
                source_meeting_id: meeting_id,
                source_meeting_title: meeting_title,
                created_at: Local::now(),
                completed: false,
            },
        );
    }

    /// Retrieve top-K relevant memories using lightweight pure-Rust BM25-style scoring.
    pub fn retrieve_relevant(&self, query: &str, limit: usize) -> Vec<&MemoryEntry> {
        if self.entries.is_empty() || limit == 0 {
            return Vec::new();
        }
        let q_tokens = tokenize(query);
        if q_tokens.is_empty() {
            return self.entries.iter().take(limit).collect();
        }

        let docs: Vec<Vec<String>> = self
            .entries
            .iter()
            .map(|e| tokenize(&format!("{} {} {}", e.kind.label(), e.subject, e.content)))
            .collect();

        let n_docs = docs.len() as f64;
        let avg_dl = (docs.iter().map(|d| d.len()).sum::<usize>() as f64 / n_docs).max(1.0);

        let mut df: HashMap<&str, usize> = HashMap::new();
        for doc in &docs {
            let uniq: HashSet<&str> = doc.iter().map(|s| s.as_str()).collect();
            for term in uniq {
                *df.entry(term).or_insert(0) += 1;
            }
        }

        let k1 = 1.5_f64;
        let b = 0.75_f64;
        let mut scored: Vec<(f64, usize)> = Vec::with_capacity(self.entries.len());

        for (idx, doc) in docs.iter().enumerate() {
            let dl = doc.len() as f64;
            let mut tf: HashMap<&str, usize> = HashMap::new();
            for term in doc {
                *tf.entry(term.as_str()).or_insert(0) += 1;
            }

            let mut score = 0.0_f64;
            for qt in &q_tokens {
                if let Some(&freq) = tf.get(qt.as_str()) {
                    let doc_freq = *df.get(qt.as_str()).unwrap_or(&1) as f64;
                    let idf = ((n_docs - doc_freq + 0.5) / (doc_freq + 0.5) + 1.0).ln();
                    let f = freq as f64;
                    score += idf * (f * (k1 + 1.0)) / (f + k1 * (1.0 - b + b * (dl / avg_dl)));
                }
            }

            // Slight boost for open action items & people profiles
            if self.entries[idx].kind == MemoryKind::ActionItem && !self.entries[idx].completed {
                score += 0.15;
            }
            if score > 0.0 {
                scored.push((score, idx));
            }
        }

        scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        if scored.is_empty() {
            return self.entries.iter().take(limit).collect();
        }
        scored
            .into_iter()
            .take(limit)
            .map(|(_, i)| &self.entries[i])
            .collect()
    }

    /// Build a compact `<memory_context>` block combining top memories + matching past meetings.
    pub fn build_context_block(
        &self,
        query: &str,
        meetings: &[Meeting],
        exclude_meeting_id: Option<&str>,
    ) -> String {
        let mut out = String::new();
        let top_mem = self.retrieve_relevant(query, 12);
        if !top_mem.is_empty() {
            out.push_str("### Saved Cross-Meeting Memory\n");
            for m in top_mem {
                let status = if m.kind == MemoryKind::ActionItem {
                    if m.completed { " [done]" } else { " [open]" }
                } else {
                    ""
                };
                out.push_str(&format!(
                    "- [{}]{} **{}**: {}\n",
                    m.kind.label(),
                    status,
                    m.subject,
                    m.content
                ));
            }
            out.push('\n');
        }

        // Retrieve top 3 relevant past meetings for cross-meeting continuity
        let past_hits = search_past_meetings(query, meetings, exclude_meeting_id, 3);
        if !past_hits.is_empty() {
            out.push_str("### Related Past Meetings\n");
            for (m, snippet) in past_hits {
                out.push_str(&format!(
                    "- **{}** ({}): {}\n",
                    m.title,
                    m.created_at.format("%Y-%m-%d"),
                    snippet
                ));
            }
            out.push('\n');
        }

        out
    }
}

/// Fast pure-Rust keyword search across past meeting summaries, notes, and transcripts.
pub fn search_past_meetings<'a>(
    query: &str,
    meetings: &'a [Meeting],
    exclude_id: Option<&str>,
    limit: usize,
) -> Vec<(&'a Meeting, String)> {
    let q_tokens: HashSet<String> = tokenize(query).into_iter().collect();
    if q_tokens.is_empty() {
        return Vec::new();
    }

    let mut ranked: Vec<(usize, &'a Meeting, String)> = Vec::new();
    for m in meetings {
        if exclude_id == Some(m.id.as_str()) {
            continue;
        }
        let mut corpus = format!("{} {} {}", m.title, m.notes_markdown, m.ai_summary);
        for seg in m.segments.iter().take(40) {
            corpus.push(' ');
            corpus.push_str(&seg.text);
        }
        let tokens = tokenize(&corpus);
        let hits = tokens.iter().filter(|t| q_tokens.contains(t.as_str())).count();
        if hits > 0 {
            let preview = if !m.ai_summary.trim().is_empty() {
                m.ai_summary.lines().take(3).collect::<Vec<_>>().join(" ")
            } else if !m.notes_markdown.trim().is_empty() {
                m.notes_markdown.lines().take(2).collect::<Vec<_>>().join(" ")
            } else {
                m.segments
                    .iter()
                    .take(2)
                    .map(|s| s.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            let trimmed: String = preview.chars().take(220).collect();
            ranked.push((hits, m, trimmed));
        }
    }

    ranked.sort_by(|a, b| b.0.cmp(&a.0));
    ranked
        .into_iter()
        .take(limit)
        .map(|(_, m, snip)| (m, snip))
        .collect()
}

/// Parse structured memory lines returned by the AI (`[MEMORY|TYPE|Subject|Content]`).
pub fn parse_extracted_memories(
    raw_output: &str,
    vault: &mut MemoryVault,
    meeting_id: Option<String>,
    meeting_title: Option<String>,
) -> usize {
    let mut added = 0usize;
    for line in raw_output.lines() {
        let trimmed = line.trim().trim_start_matches('-').trim();
        if let Some(inner) = trimmed
            .strip_prefix("[MEMORY|")
            .and_then(|s| s.strip_suffix(']'))
        {
            let parts: Vec<&str> = inner.splitn(3, '|').collect();
            if parts.len() == 3 {
                let kind = match parts[0].trim().to_ascii_lowercase().as_str() {
                    "person" | "people" => MemoryKind::Person,
                    "decision" => MemoryKind::Decision,
                    "action" | "action_item" | "action item" | "todo" => MemoryKind::ActionItem,
                    _ => MemoryKind::Fact,
                };
                let before = vault.entries.len();
                vault.add_entry(
                    kind,
                    parts[1].to_string(),
                    parts[2].to_string(),
                    meeting_id.clone(),
                    meeting_title.clone(),
                );
                if vault.entries.len() > before {
                    added += 1;
                }
            }
        }
    }
    added
}

fn tokenize(text: &str) -> Vec<String> {
    const STOP: &[&str] = &[
        "the", "and", "for", "that", "this", "with", "from", "have", "were", "what", "when",
        "your", "about", "just", "into", "they", "them", "been", "will", "would", "there",
    ];
    text.split(|c: char| !c.is_alphanumeric())
        .map(|w| w.to_ascii_lowercase())
        .filter(|w| w.len() >= 3 && !STOP.contains(&w.as_str()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bm25_retrieves_matching_memory_first() {
        let mut vault = MemoryVault::default();
        vault.add_entry(
            MemoryKind::Decision,
            "Audio Compression".into(),
            "Switched Waffle uploads to lossless FLAC saving 98.6% bandwidth".into(),
            None,
            None,
        );
        vault.add_entry(
            MemoryKind::Person,
            "Alex Chen".into(),
            "Leads enterprise pricing and Q3 customer renewals".into(),
            None,
            None,
        );

        let hits = vault.retrieve_relevant("What did we decide about FLAC bandwidth?", 2);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].subject, "Audio Compression");
    }

    #[test]
    fn parses_structured_memory_tags() {
        let mut vault = MemoryVault::default();
        let out = "## Summary\nGreat call.\n[MEMORY|Decision|Pricing|Target under $2/mo on Groq]\n[MEMORY|Action|Alex|Ship Windows installer Friday]";
        let n = parse_extracted_memories(out, &mut vault, Some("m1".into()), Some("Sync".into()));
        assert_eq!(n, 2);
        assert_eq!(vault.entries.len(), 2);
    }
}
