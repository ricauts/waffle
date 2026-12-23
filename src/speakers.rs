//! Tells apart the voices in a recording, such as several people around one microphone.
//!
//! A small model (Nemotron 3 Diarization, run by the same engine as the speech models) listens in a
//! helper process, `waffle.exe --speaker-worker <model> <steady|quick>`, and answers with turns: who
//! spoke when. It works in blocks of about half a minute, which costs a thirtieth of real time on a
//! laptop, so during a meeting names arrive a little after the words. `quick` answers within a second,
//! but costs twenty times more; it is off unless the person asks for it.
//!
//! Protocol: the app writes one JSON line `{"stream":0,"samples":N,"end":false}` followed by N 16-bit
//! samples (16 kHz mono); the helper answers with one JSON line.

use crate::models::{AudioChannel, TranscriptSegment};
use crate::transcribe::engine::{spawn_helper, VoiceModel, VoiceSession};
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use std::collections::{hash_map::Entry, BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout};
use std::sync::mpsc;

pub const MODEL_ID: &str = "speaker-model";
pub const MODEL_FILE: &str = "models/speech/Nemotron-3-Diarization-Q8_0.gguf";

/// Speaker id of a phrase whose voice is not known yet.
pub const PENDING: &str = "pending";

/// Someone who says less than this in a whole meeting is taken for a cough or a mistake.
const MIN_VOICE_MS: u64 = 3_000;
/// A phrase is divided between two people only if each part is at least this long.
const MIN_PART_MS: u64 = 1_000;
/// How much audio the helper is given at a time.
pub const FEED_SAMPLES: usize = 16_000 * 30;

/// One stretch of speech by one voice.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Turn {
    pub start_ms: u64,
    pub end_ms: u64,
    pub voice: u32,
}

/// Everything heard so far on one channel. Turns after `done_ms` are not known yet.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Voices {
    pub done_ms: u64,
    pub turns: Vec<Turn>,
    #[serde(default)]
    pub error: String,
}

#[derive(Serialize, Deserialize)]
struct Request {
    stream: usize,
    samples: usize,
    end: bool,
}

/// The model file, if it and the engine are installed.
pub fn installed_model() -> Option<PathBuf> {
    let path = crate::paths::plugins_dir().join(MODEL_FILE);
    (path.exists() && crate::plugins::find_speech_engine().is_some()).then_some(path)
}

struct Worker {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Worker {
    fn start(model: &Path, quick: bool) -> Result<Self> {
        let mode = if quick { "quick" } else { "steady" };
        let (child, stdin, stdout) = spawn_helper("--speaker-worker", model, &[mode])?;
        Ok(Self { child, stdin, stdout })
    }

    fn send(&mut self, stream: usize, pcm: &[i16], end: bool) -> Result<Voices> {
        writeln!(self.stdin, "{}", serde_json::to_string(&Request { stream, samples: pcm.len(), end })?)?;
        let bytes: Vec<u8> = pcm.iter().flat_map(|s| s.to_le_bytes()).collect();
        self.stdin.write_all(&bytes)?;
        self.stdin.flush()?;
        let mut line = String::new();
        if self.stdout.read_line(&mut line)? == 0 {
            bail!("the voice model stopped");
        }
        let voices: Voices = serde_json::from_str(&line)?;
        if voices.error.is_empty() { Ok(voices) } else { Err(anyhow!("{}", voices.error)) }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Entry point of the helper process. It ends when the app closes its input.
pub fn run_worker(args: &[String]) -> Result<()> {
    let model = args.first().ok_or_else(|| anyhow!("usage: --speaker-worker <model.gguf> <steady|quick>"))?;
    let mut sessions: HashMap<usize, VoiceSession> = HashMap::new();
    let loaded = VoiceModel::load(Path::new(model), args.get(1).is_some_and(|m| m == "quick"));
    let mut input = BufReader::new(std::io::stdin());
    let mut out = std::io::stdout();
    let mut line = String::new();
    while input.read_line(&mut line)? > 0 {
        let request: Request = serde_json::from_str(&line)?;
        line.clear();
        let mut bytes = vec![0u8; request.samples * 2];
        input.read_exact(&mut bytes)?;
        let pcm: Vec<f32> =
            bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
        let mut hear = || -> Result<Voices> {
            let model = loaded.as_ref().map_err(|e| anyhow!("{e}"))?;
            let session = match sessions.entry(request.stream) {
                Entry::Occupied(e) => e.into_mut(),
                Entry::Vacant(e) => e.insert(model.begin()?),
            };
            session.feed(&pcm, request.end)
        };
        let voices = hear().unwrap_or_else(|e| Voices { error: e.to_string(), ..Default::default() });
        writeln!(out, "{}", serde_json::to_string(&voices)?)?;
        out.flush()?;
    }
    Ok(())
}

/// Follows the voices of a meeting while it is recorded.
pub struct LiveVoices {
    phrases: mpsc::Sender<(AudioChannel, u64, Vec<i16>)>,
    thread: std::thread::JoinHandle<()>,
}

impl LiveVoices {
    /// `heard` is called, on another thread, each time more of the meeting is known.
    pub fn start(model: PathBuf, quick: bool, heard: impl Fn(AudioChannel, Voices) + Send + 'static) -> Self {
        let (phrases, rx) = mpsc::channel::<(AudioChannel, u64, Vec<i16>)>();
        let thread = std::thread::spawn(move || {
            if let Err(e) = follow(&model, quick, rx, &heard) {
                eprintln!("voices: {e}");
            }
        });
        Self { phrases, thread }
    }

    pub fn push(&self, channel: AudioChannel, start_ms: u64, pcm: &[i16]) {
        let _ = self.phrases.send((channel, start_ms, pcm.to_vec()));
    }

    /// Wait for the last answers.
    pub fn finish(self) {
        drop(self.phrases);
        let _ = self.thread.join();
    }
}

fn follow(
    model: &Path,
    quick: bool,
    phrases: mpsc::Receiver<(AudioChannel, u64, Vec<i16>)>,
    heard: &impl Fn(AudioChannel, Voices),
) -> Result<()> {
    let mut worker: Option<Worker> = None;
    let mut channels: Vec<(AudioChannel, usize, u64)> = Vec::new(); // samples sent, last done_ms
    for (channel, start_ms, pcm) in phrases {
        if worker.is_none() {
            worker = Some(Worker::start(model, quick)?);
        }
        let worker = worker.as_mut().unwrap();
        let stream = channels.iter().position(|c| c.0 == channel).unwrap_or_else(|| {
            channels.push((channel, 0, 0));
            channels.len() - 1
        });
        let (_, sent, done) = &mut channels[stream];
        // Only speech is kept, so the pauses are filled with silence: the model's clock is the meeting's.
        let start = start_ms as usize * 16;
        let skip = sent.saturating_sub(start).min(pcm.len());
        let pause = start.saturating_sub(*sent);
        *sent += pause + pcm.len() - skip;
        let silence = vec![0i16; pause.min(FEED_SAMPLES)];
        let pauses = (0..pause).step_by(FEED_SAMPLES).map(|at| &silence[..(pause - at).min(FEED_SAMPLES)]);
        for block in pauses.chain(pcm[skip..].chunks(FEED_SAMPLES)) {
            let voices = worker.send(stream, block, false)?;
            if voices.done_ms > *done {
                *done = voices.done_ms;
                heard(channel, voices);
            }
        }
    }
    if let Some(worker) = worker.as_mut() {
        for (stream, (channel, ..)) in channels.iter().enumerate() {
            heard(*channel, worker.send(stream, &[], true)?);
        }
    }
    Ok(())
}

/// The voices in a saved recording. `blocks` gives the audio of every channel, a stretch at a time.
pub fn voices_in(
    model: &Path,
    channels: &[AudioChannel],
    blocks: impl Iterator<Item = Result<Vec<Vec<i16>>>>,
) -> Result<Vec<(AudioChannel, Voices)>> {
    let mut worker = Worker::start(model, false)?;
    for block in blocks {
        for (stream, pcm) in block?.iter().enumerate() {
            worker.send(stream, pcm, false)?;
        }
    }
    channels.iter().enumerate().map(|(stream, c)| Ok((*c, worker.send(stream, &[], true)?))).collect()
}

fn overlap(turn: &Turn, start: u64, end: u64) -> u64 {
    turn.end_ms.min(end).saturating_sub(turn.start_ms.max(start))
}

/// The voice heard longest between two moments, among those allowed; the nearest one if none was heard.
fn main_voice(turns: &[Turn], start: u64, end: u64, allowed: impl Fn(u32) -> bool) -> Option<u32> {
    let mut time: HashMap<u32, u64> = HashMap::new();
    for t in turns.iter().filter(|t| allowed(t.voice)) {
        *time.entry(t.voice).or_default() += overlap(t, start, end);
    }
    let longest = time.iter().filter(|(_, ms)| **ms > 0).max_by_key(|(v, ms)| (**ms, std::cmp::Reverse(**v)));
    longest.map(|(v, _)| *v).or_else(|| {
        let gap = |t: &&Turn| t.start_ms.saturating_sub(end).max(start.saturating_sub(t.end_ms));
        turns.iter().filter(|t| allowed(t.voice)).min_by_key(gap).map(|t| t.voice)
    })
}

/// Give each phrase of a channel its speaker. Returns how many voices were found.
pub fn assign(segments: &mut [TranscriptSegment], channel: AudioChannel, voices: &Voices) -> usize {
    // Names read from the call window are better than a number.
    let ours = |s: &TranscriptSegment| {
        s.channel == channel && s.start_ms < voices.done_ms && !s.speaker_id.starts_with("uia_")
    };
    let mut spoken: HashMap<u32, u64> = HashMap::new();
    for s in segments.iter().filter(|s| ours(s)) {
        if let Some(v) = main_voice(&voices.turns, s.start_ms, s.end_ms, |_| true) {
            *spoken.entry(v).or_default() += s.end_ms.saturating_sub(s.start_ms);
        }
    }
    let real: Vec<u32> = spoken.iter().filter(|(_, ms)| **ms >= MIN_VOICE_MS).map(|(v, _)| *v).collect();
    for s in segments.iter_mut().filter(|s| ours(s)) {
        s.speaker_id = match (channel, real.as_slice()) {
            // One voice at the microphone is the person using Waffle.
            (AudioChannel::Mic, [] | [_]) => "you".into(),
            (AudioChannel::System, []) => "speaker_1".into(),
            _ => {
                let voice = main_voice(&voices.turns, s.start_ms, s.end_ms, |v| real.contains(&v)).unwrap_or(1);
                format!("{}_{voice}", if channel == AudioChannel::Mic { "room" } else { "speaker" })
            }
        };
    }
    real.len()
}

/// Where to cut a phrase so that each part has one main speaker. Empty when one person said it all.
pub fn cuts(turns: &[Turn], start: u64, end: u64) -> Vec<u64> {
    const STEP: u64 = 50;
    let mut runs: Vec<(u32, u64, u64)> = Vec::new();
    let mut at = start;
    while at < end {
        let mut now = turns.iter().filter(|t| t.start_ms <= at && at < t.end_ms).map(|t| t.voice);
        if let Some(first) = now.next() {
            match runs.last_mut() {
                // While two people talk at once, the one who was talking keeps the phrase.
                Some(run) if run.0 == first || now.any(|v| v == run.0) => run.2 = at + STEP,
                _ => runs.push((first, at, at + STEP)),
            }
        }
        at += STEP;
    }
    runs.retain(|r| r.2 - r.1 >= MIN_PART_MS);
    runs.windows(2).filter(|w| w[0].0 != w[1].0).map(|w| (w[0].2 + w[1].1) / 2).collect()
}

/// Names people gave to voices, carried from an old transcript to a new one of the same recording.
/// Voices are matched by when they speak, since their numbers may differ. Returns new id → name.
pub fn carry_names(
    old: &[TranscriptSegment],
    new: &[TranscriptSegment],
    names: &BTreeMap<String, String>,
    is_custom: impl Fn(&str, &str) -> bool,
) -> HashMap<String, String> {
    let mut shared: HashMap<(&str, &str), u64> = HashMap::new();
    for o in old.iter().filter(|o| names.get(&o.speaker_id).is_some_and(|n| is_custom(&o.speaker_id, n))) {
        for n in new.iter().filter(|n| n.channel == o.channel && !n.speaker_id.starts_with("uia_")) {
            let ms = o.end_ms.min(n.end_ms).saturating_sub(o.start_ms.max(n.start_ms));
            if ms > 0 {
                *shared.entry((&o.speaker_id, &n.speaker_id)).or_default() += ms;
            }
        }
    }
    let mut spoken: HashMap<&str, u64> = HashMap::new();
    for ((from, _), ms) in &shared {
        *spoken.entry(from).or_default() += ms;
    }
    // A name that covered two people belongs to neither.
    let mut pairs: Vec<_> = shared.into_iter().filter(|((from, _), ms)| ms * 3 >= spoken[from] * 2).collect();
    pairs.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let (mut used, mut carried) = (Vec::new(), HashMap::new());
    for ((from, to), _) in pairs {
        if !used.contains(&from) && !carried.contains_key(to) {
            used.push(from);
            carried.insert(to.to_string(), names[from].clone());
        }
    }
    carried
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(voice: u32, start_ms: u64, end_ms: u64) -> Turn {
        Turn { start_ms, end_ms, voice }
    }

    fn said(speaker_id: &str, start_ms: u64, end_ms: u64) -> TranscriptSegment {
        TranscriptSegment {
            id: start_ms.to_string(),
            start_ms,
            end_ms,
            channel: AudioChannel::Mic,
            speaker_id: speaker_id.into(),
            text: String::new(),
            latency_ms: 0,
        }
    }

    fn ids(segments: &[TranscriptSegment]) -> Vec<&str> {
        segments.iter().map(|s| s.speaker_id.as_str()).collect()
    }

    #[test]
    fn two_people_at_one_microphone_get_their_own_phrases() {
        let voices = Voices {
            done_ms: 20_000,
            turns: vec![turn(1, 0, 5_000), turn(2, 5_000, 9_000), turn(1, 12_000, 16_000)],
            ..Default::default()
        };
        let mut s = vec![said("you", 0, 4_800), said("you", 5_100, 9_000), said("you", 12_000, 16_000), said("you", 21_000, 22_000)];
        assert_eq!(assign(&mut s, AudioChannel::Mic, &voices), 2);
        assert_eq!(ids(&s), ["room_1", "room_2", "room_1", "you"]); // the last one is not known yet
    }

    #[test]
    fn one_person_stays_you_and_a_cough_is_nobody() {
        let voices = Voices { done_ms: 20_000, turns: vec![turn(1, 0, 9_000), turn(2, 10_000, 10_800)], ..Default::default() };
        let mut s = vec![said("you", 0, 9_000), said(PENDING, 10_000, 10_800)];
        assert_eq!(assign(&mut s, AudioChannel::Mic, &voices), 1);
        assert_eq!(ids(&s), ["you", "you"]);
    }

    #[test]
    fn a_phrase_is_cut_where_the_speaker_changes() {
        let turns = [turn(1, 0, 3_000), turn(2, 3_200, 6_000), turn(1, 6_100, 6_400)];
        assert_eq!(cuts(&turns, 0, 7_000), [3_100]); // the short "ajá" at the end is not worth a cut
        assert!(cuts(&turns[..1], 0, 3_000).is_empty());
    }

    #[test]
    fn names_follow_the_voice_not_the_number() {
        let old = [said("room_1", 0, 5_000), said("room_2", 5_000, 9_000)];
        let new = [said("room_2", 0, 5_000), said("room_1", 5_000, 9_000)];
        let names = BTreeMap::from([("room_1".into(), "Ana".into()), ("room_2".into(), "Person 2".into())]);
        let carried = carry_names(&old, &new, &names, |_, name| !name.starts_with("Person"));
        assert_eq!(carried, HashMap::from([("room_2".to_string(), "Ana".to_string())]));

        // Everyone was "Ana" before the voices were told apart: nobody can say which one is Ana.
        let old = [said("room_1", 0, 9_000)];
        assert!(carry_names(&old, &new, &names, |_, _| true).is_empty());
    }
}
