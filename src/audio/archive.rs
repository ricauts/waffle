//! Time-aligned stereo WAV archive of a recording: left = microphone, right = system audio.
//!
//! Silence is kept so timestamps match the meeting clock, and the two sources stay on separate
//! channels so a later re-transcription can still tell "You" from everyone else.

use crate::audio::dsp::TARGET_SAMPLE_RATE;
use crate::models::AudioChannel;
use anyhow::Result;
use std::collections::VecDeque;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

const RATE: u64 = TARGET_SAMPLE_RATE as u64;
/// How far one source may lag before it is treated as silent. WASAPI loopback delivers nothing
/// at all while the PC is quiet, so waiting for it would stall the file.
const MAX_LAG: u64 = RATE;
/// Callback jitter tolerated before re-aligning a source to the clock.
const JITTER: u64 = RATE / 5;
/// Header + data flush interval; limits what a crash can lose.
const FLUSH_EVERY: u64 = RATE * 5;

pub struct StereoArchive {
    writer: Option<hound::WavWriter<BufWriter<File>>>,
    pending: [VecDeque<i16>; 2],
    written: u64, // stereo frames already in the file
    last_flush: u64,
}

impl StereoArchive {
    pub fn create(path: &Path) -> Result<Self> {
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: TARGET_SAMPLE_RATE,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        Ok(Self {
            writer: Some(hound::WavWriter::create(path, spec)?),
            pending: [VecDeque::new(), VecDeque::new()],
            written: 0,
            last_flush: 0,
        })
    }

    /// Add 16 kHz mono samples whose last sample was captured at `end_ms` on the recording clock.
    pub fn push(&mut self, channel: AudioChannel, end_ms: u64, samples: &[f32]) {
        let ch = if channel == AudioChannel::Mic { 0 } else { 1 };
        let end = end_ms * RATE / 1000;
        let start = end.saturating_sub(samples.len() as u64);

        if start > self.position(ch) + JITTER {
            // Gap (silence or pause): write out the old part first so the padding stays small.
            self.write_until(start.saturating_sub(MAX_LAG));
            let pad = start.saturating_sub(self.position(ch)) as usize;
            self.pending[ch].extend(std::iter::repeat_n(0i16, pad));
        } else if self.position(ch) > end + JITTER {
            return; // Device clock runs fast; drop one block to stay aligned.
        }
        self.pending[ch].extend(samples.iter().map(|&s| (s.clamp(-1.0, 1.0) * 32767.0) as i16));

        let (a, b) = (self.position(0), self.position(1));
        self.write_until(a.min(b).max(a.max(b).saturating_sub(MAX_LAG)));

        if self.written - self.last_flush >= FLUSH_EVERY {
            self.last_flush = self.written;
            if let Some(w) = self.writer.as_mut() {
                let _ = w.flush();
            }
        }
    }

    pub fn finish(&mut self) {
        self.write_until(self.position(0).max(self.position(1)));
        if let Some(w) = self.writer.take() {
            let _ = w.finalize();
        }
    }

    fn position(&self, ch: usize) -> u64 {
        self.written + self.pending[ch].len() as u64
    }

    fn write_until(&mut self, frame: u64) {
        let Some(w) = self.writer.as_mut() else {
            return;
        };
        while self.written < frame {
            for queue in &mut self.pending {
                let _ = w.write_sample(queue.pop_front().unwrap_or(0));
            }
            self.written += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(f: impl FnOnce(&mut StereoArchive)) -> (Vec<i16>, Vec<i16>) {
        let path = std::env::temp_dir().join(format!("waffle_archive_{}.wav", uuid::Uuid::new_v4()));
        let mut archive = StereoArchive::create(&path).unwrap();
        f(&mut archive);
        archive.finish();
        let all: Vec<i16> = hound::WavReader::open(&path).unwrap().samples().map(|s| s.unwrap()).collect();
        let _ = std::fs::remove_file(&path);
        (all.iter().step_by(2).copied().collect(), all.iter().skip(1).step_by(2).copied().collect())
    }

    #[test]
    fn simultaneous_speech_is_parallel_not_appended() {
        let (mic, sys) = record(|a| {
            for i in 1..=100u64 {
                a.push(AudioChannel::Mic, i * 20, &[0.5; 320]);
                a.push(AudioChannel::System, i * 20, &[-0.25; 320]);
            }
        });
        assert_eq!(mic.len(), 32_000); // 2 s of meeting = 2 s of file
        assert!(mic.iter().all(|&s| s > 16_000));
        assert!(sys.iter().all(|&s| s < -8_000));
    }

    #[test]
    fn silent_loopback_keeps_the_timeline() {
        // System audio is silent (no callbacks) for 10 s, then speaks for 1 s.
        let (mic, sys) = record(|a| {
            for i in 1..=550u64 {
                a.push(AudioChannel::Mic, i * 20, &[0.1; 320]);
                if i > 500 {
                    a.push(AudioChannel::System, i * 20, &[0.5; 320]);
                }
            }
        });
        assert_eq!(mic.len(), 11 * 16_000);
        let first = sys.iter().position(|&s| s != 0).unwrap() as i64;
        assert!((first - 160_000).abs() <= JITTER as i64, "system audio starts at sample {first}");
    }

    #[test]
    fn a_pause_stays_on_the_clock_without_buffering_it() {
        let (mic, _) = record(|a| {
            a.push(AudioChannel::Mic, 20, &[0.5; 320]);
            a.push(AudioChannel::Mic, 60_020, &[0.5; 320]);
            assert!(a.pending[0].len() as u64 <= MAX_LAG + 320);
        });
        assert_eq!(mic.len(), 60_020 * 16);
        assert!(mic[mic.len() - 1] > 16_000);
    }
}
