//! Recognises people by voice from one meeting to the next. Off unless the person turns it on.
//!
//! A small model (CAM++ from 3D-Speaker, run in pure Rust by rten) turns a few seconds of someone
//! speaking alone into 512 numbers: a voiceprint. Two prints of one person point the same way, so
//! Waffle compares them by angle. It learns a voice only when asked to, and only ever suggests a name.
//!
//! Voiceprints identify people, so the file is encrypted for this Windows account and never leaves
//! the computer.

use crate::models::{AudioChannel, TranscriptSegment};
use anyhow::{anyhow, bail, Result};
use chrono::{DateTime, Local};
use rten::{op_registry, ModelOptions};
use rten_tensor::prelude::*;
use rten_tensor::NdTensor;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const MODEL_ID: &str = "voiceprint-model";
pub const MODEL_FILE: &str = "models/speech/campplus-en-voxceleb.onnx";

/// Prints at least this alike may be the same person. Between strangers the highest seen was 0.66
/// (528 pairs of Colombian speakers); between meetings of one person the lowest was 0.69.
const ALIKE: f32 = 0.65;
/// How much more alike the best match must be than the second best.
const CLEARLY: f32 = 0.08;
/// Phrases shorter than this say little about a voice; more than `CLIP_MS` of one adds nothing.
const MIN_PHRASE_MS: u64 = 2_000;
const CLIP_MS: u64 = 8_000;
const MAX_CLIPS: usize = 8;
/// Speech needed from someone before their print is worth comparing.
pub const MIN_SPEECH_MS: u64 = 8_000;

pub type Stretch = (AudioChannel, u64, u64);

/// The model file, if installed.
pub fn installed_model() -> Option<PathBuf> {
    Some(crate::paths::plugins_dir().join(MODEL_FILE)).filter(|p| p.exists())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Print {
    pub vector: Vec<f32>,
    /// How much speech it was made from.
    pub speech_ms: u64,
}

impl Print {
    fn new(vector: Vec<f32>, speech_ms: u64) -> Self {
        let length = vector.iter().map(|x| x * x).sum::<f32>().sqrt().max(f32::EPSILON);
        Self { vector: vector.iter().map(|x| x / length).collect(), speech_ms }
    }

    /// 1 for the same direction, 0 for unrelated voices.
    fn likeness(&self, other: &Print) -> f32 {
        self.vector.iter().zip(&other.vector).map(|(a, b)| a * b).sum()
    }

    fn joined(&self, other: &Print) -> Print {
        let (a, b) = (self.speech_ms as f32, other.speech_ms as f32);
        let sum = self.vector.iter().zip(&other.vector).map(|(x, y)| x * a + y * b).collect();
        Print::new(sum, self.speech_ms + other.speech_ms)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub learned_at: DateTime<Local>,
    pub print: Print,
}

/// Everyone whose voice Waffle was asked to remember.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct People(pub Vec<Person>);

impl People {
    pub fn load() -> Self {
        let read = || -> Result<Self> {
            Ok(serde_json::from_slice(&protect(&std::fs::read(crate::paths::voices_file())?, false)?)?)
        };
        read().unwrap_or_default()
    }

    pub fn save(&self) -> Result<()> {
        let path = crate::paths::voices_file();
        if self.0.is_empty() {
            return if path.exists() { Ok(std::fs::remove_file(path)?) } else { Ok(()) };
        }
        Ok(std::fs::write(path, protect(&serde_json::to_vec(self)?, true)?)?)
    }

    /// Remember this voice, or improve what is known of it.
    pub fn learn(&mut self, name: &str, print: Print) -> Result<()> {
        let Some(known) = self.0.iter_mut().find(|p| p.name.to_lowercase() == name.to_lowercase()) else {
            let id = uuid::Uuid::new_v4().to_string()[..8].to_string();
            self.0.push(Person { id, name: name.into(), learned_at: Local::now(), print });
            return self.save();
        };
        if known.print.likeness(&print) < ALIKE {
            bail!("This voice does not sound like the {name} Waffle remembers. Give one of them a fuller name.");
        }
        known.print = known.print.joined(&print);
        self.save()
    }

    /// Who each voice probably is, by speaker id. Nobody is suggested twice, nor if `present` has them.
    pub fn suggest(&self, voices: &BTreeMap<String, Print>, present: &[&str]) -> BTreeMap<String, String> {
        let mut pairs = Vec::new();
        for (speaker, print) in voices {
            let mut by_likeness: Vec<(f32, &Person)> = self.0.iter().map(|p| (p.print.likeness(print), p)).collect();
            by_likeness.sort_by(|a, b| b.0.total_cmp(&a.0));
            let second = by_likeness.get(1).map_or(-1.0, |p| p.0);
            if let Some(&(best, person)) = by_likeness.first().filter(|p| p.0 >= ALIKE && p.0 - second >= CLEARLY) {
                pairs.push((best, speaker, person));
            }
        }
        pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut found: BTreeMap<String, String> = BTreeMap::new();
        for (_, speaker, person) in pairs {
            let here = present.iter().any(|n| n.to_lowercase() == person.name.to_lowercase());
            if !here && !found.values().any(|id| *id == person.id) {
                found.insert(speaker.clone(), person.id.clone());
            }
        }
        found
    }
}

/// The best stretches of each speaker to make a print from: their longest phrases.
pub fn stretches(segments: &[TranscriptSegment], speaker: &str) -> Vec<Stretch> {
    let mut found: Vec<Stretch> = segments
        .iter()
        .filter(|s| s.speaker_id == speaker && s.end_ms >= s.start_ms + MIN_PHRASE_MS)
        .map(|s| (s.channel, s.start_ms, s.end_ms.min(s.start_ms + CLIP_MS)))
        .collect();
    found.sort_by_key(|(_, start, end)| Reverse(end - start));
    found.truncate(MAX_CLIPS);
    found
}

pub fn length_ms(stretches: &[Stretch]) -> u64 {
    stretches.iter().map(|(_, start, end)| end - start).sum()
}

/// Make a print of each speaker from a saved recording.
pub fn prints(model: &Path, wav: &Path, speakers: Vec<(String, Vec<Stretch>)>) -> Result<BTreeMap<String, Print>> {
    // Only what this model uses, which keeps the rest of rten out of the app.
    let ops = op_registry!(
        Add, AveragePool, BatchNormalization, Cast, Concat, ConstantOfShape, Conv, Div, Equal, Expand, Gather, Mul,
        ReduceMean, ReduceProd, Relu, Reshape, Shape, Sigmoid, Slice, Sqrt, Squeeze, Sub, Transpose, Unsqueeze, Where
    );
    let model = ModelOptions::with_ops(ops).load_file(model)?;
    let mut found = BTreeMap::new();
    let all: Vec<Stretch> = speakers.iter().flat_map(|(_, s)| s).copied().collect();
    let mut clips = crate::transcribe::clips(wav, &all)?.into_iter();
    for (speaker, stretches) in speakers {
        let mut sum: Vec<f32> = Vec::new();
        for clip in clips.by_ref().take(stretches.len()) {
            let bands = features(&clip);
            let frames = bands.len() / BANDS;
            if frames == 0 {
                continue;
            }
            let input = NdTensor::from_data([1, frames, BANDS], bands);
            let output: NdTensor<f32, 2> = model.run_one(input.view().into(), None)?.try_into()?;
            let one = Print::new(output.iter().copied().collect(), 0);
            sum.resize(one.vector.len(), 0.0);
            sum.iter_mut().zip(&one.vector).for_each(|(s, x)| *s += x);
        }
        if !sum.is_empty() {
            found.insert(speaker, Print::new(sum, length_ms(&stretches)));
        }
    }
    Ok(found)
}

const BANDS: usize = 80;
const WINDOW: usize = 400; // 25 ms at 16 kHz
const STEP: usize = 160; // 10 ms
const FFT: usize = 512;

/// 80 mel bands every 10 ms, computed as Kaldi does, less their mean: what the model was trained on.
fn features(pcm: &[f32]) -> Vec<f32> {
    let window: Vec<f32> = (0..WINDOW)
        .map(|i| (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / (WINDOW - 1) as f32).cos()).powf(0.85))
        .collect();
    let mel = |hz: f32| 1127.0 * (1.0 + hz / 700.0).ln();
    let low = mel(20.0);
    let width = (mel(8_000.0) - low) / (BANDS + 1) as f32;
    // Where each FFT bin falls among the bands; 0 is the foot of the first one.
    let places: Vec<f32> = (0..FFT / 2).map(|k| (mel(k as f32 * 16_000.0 / FFT as f32) - low) / width).collect();
    let frames = (pcm.len() + STEP).saturating_sub(WINDOW) / STEP;
    let mut out = Vec::with_capacity(frames * BANDS);
    for frame in pcm.windows(WINDOW).step_by(STEP) {
        let mean = frame.iter().sum::<f32>() / WINDOW as f32;
        let (mut re, mut im) = ([0f32; FFT], [0f32; FFT]);
        for i in 0..WINDOW {
            let before = frame[i.saturating_sub(1)] - mean;
            re[i] = (frame[i] - mean - 0.97 * before) * window[i];
        }
        fft(&mut re, &mut im);
        let mut bands = [0f32; BANDS];
        for (k, at) in places.iter().enumerate().filter(|(_, at)| **at > 0.0) {
            let power = re[k] * re[k] + im[k] * im[k];
            let (band, up) = (at.floor() as usize, at.fract());
            if band < BANDS {
                bands[band] += up * power;
            }
            if (1..=BANDS).contains(&band) {
                bands[band - 1] += (1.0 - up) * power;
            }
        }
        out.extend(bands.iter().map(|e| e.max(f32::EPSILON).ln()));
    }
    let frames = (out.len() / BANDS).max(1) as f32;
    for b in 0..BANDS {
        let mean = out.iter().skip(b).step_by(BANDS).sum::<f32>() / frames;
        out.iter_mut().skip(b).step_by(BANDS).for_each(|v| *v -= mean);
    }
    out
}

/// In place, for a power of two.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= n {
        for k in 0..size / 2 {
            let (sin, cos) = (-std::f32::consts::TAU * k as f32 / size as f32).sin_cos();
            for a in (k..n).step_by(size) {
                let b = a + size / 2;
                let (r, i) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                (re[b], im[b]) = (re[a] - r, im[a] - i);
                re[a] += r;
                im[a] += i;
            }
        }
        size *= 2;
    }
}

/// Encrypt, or decrypt, with the key Windows keeps for this account.
#[cfg(windows)]
fn protect(bytes: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    use std::ptr::{null, null_mut};
    let input = CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr() as *mut u8 };
    let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    unsafe {
        let ok = if encrypt {
            CryptProtectData(&input, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        } else {
            CryptUnprotectData(&input, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        };
        if ok == 0 {
            return Err(anyhow!("Windows could not protect the voices: {}", std::io::Error::last_os_error()));
        }
        let done = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData as _);
        Ok(done)
    }
}

#[cfg(not(windows))]
fn protect(_: &[u8], _: bool) -> Result<Vec<u8>> {
    bail!("Voices are only remembered on Windows")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn print(vector: &[f32]) -> Print {
        Print::new(vector.to_vec(), 10_000)
    }

    fn people(list: &[(&str, &[f32])]) -> People {
        let person = |(name, v): &(&str, &[f32])| Person {
            id: format!("id-{name}"),
            name: name.to_string(),
            learned_at: Local::now(),
            print: print(v),
        };
        People(list.iter().map(person).collect())
    }

    fn suggest(known: &People, voices: &[(&str, &[f32])], present: &[&str]) -> Vec<(String, String)> {
        let voices = voices.iter().map(|(id, v)| (id.to_string(), print(v))).collect();
        known.suggest(&voices, present).into_iter().collect()
    }

    #[test]
    fn suggests_only_a_clear_match() {
        let known = people(&[("Ana", &[1.0, 0.0, 0.0]), ("Luis", &[0.0, 1.0, 0.0])]);
        assert_eq!(suggest(&known, &[("room_1", &[0.9, 0.1, 0.1])], &[]), [("room_1".into(), "id-Ana".into())]);
        assert!(suggest(&known, &[("room_1", &[0.1, 0.1, 1.0])], &[]).is_empty(), "a stranger");
        assert!(suggest(&known, &[("room_1", &[1.0, 0.97, 0.0])], &[]).is_empty(), "could be either");
        assert!(suggest(&known, &[("room_1", &[0.9, 0.1, 0.1])], &["ana"]).is_empty(), "already named");
    }

    #[test]
    fn one_person_is_suggested_for_one_voice() {
        let known = people(&[("Ana", &[1.0, 0.0])]);
        let found = suggest(&known, &[("room_1", &[0.8, 0.3]), ("room_2", &[1.0, 0.05])], &[]);
        assert_eq!(found, [("room_2".into(), "id-Ana".into())]);
    }

    #[test]
    fn a_print_is_made_from_the_longest_phrases() {
        let phrase = |speaker: &str, start_ms: u64, end_ms: u64| TranscriptSegment {
            speaker_id: speaker.into(),
            start_ms,
            end_ms,
            id: String::new(),
            channel: AudioChannel::Mic,
            text: "x".into(),
            latency_ms: 0,
        };
        let said = [phrase("a", 0, 1_000), phrase("b", 1_000, 9_000), phrase("a", 9_000, 12_000), phrase("a", 12_000, 40_000)];
        let found = stretches(&said, "a");
        assert_eq!(found, [(AudioChannel::Mic, 12_000, 20_000), (AudioChannel::Mic, 9_000, 12_000)]);
        assert_eq!(length_ms(&found), 11_000);
    }

    #[test]
    fn a_tone_peaks_in_its_band() {
        // Two tones, so that taking the mean away leaves a difference: 500 Hz, then 3 kHz.
        let tone = |hz: f32, n: usize| (0..n).map(move |i| (std::f32::consts::TAU * hz * i as f32 / 16_000.0).sin() * 0.5);
        let pcm: Vec<f32> = tone(500.0, 16_000).chain(tone(3_000.0, 16_000)).collect();
        let bands = features(&pcm);
        let frame = |f: usize| &bands[f * BANDS..(f + 1) * BANDS];
        let top = |f: usize| (0..BANDS).max_by(|a, b| frame(f)[*a].total_cmp(&frame(f)[*b])).unwrap();
        assert_eq!(bands.len() / BANDS, 198);
        assert!((16..=18).contains(&top(20)), "500 Hz fell in band {}", top(20));
        assert!((52..=56).contains(&top(150)), "3 kHz fell in band {}", top(150));
    }

    #[cfg(windows)]
    #[test]
    fn voices_are_stored_encrypted() {
        let secret = b"Ana's voice";
        let stored = protect(secret, true).unwrap();
        assert!(!stored.windows(3).any(|w| w == b"Ana"));
        assert_eq!(protect(&stored, false).unwrap(), secret);
    }
}
