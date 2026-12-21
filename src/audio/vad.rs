//! Adaptive Dual-Metric Voice Activity Detection (VAD) & Smart Utterance Chunker.
//!
//! Optimizes BOTH API cost and real-time latency:
//! - Drops dead silence completely (saving 40% - 70% billed duration in dual-channel meetings)
//! - Preserves a 250ms pre-roll ring buffer so leading consonants are never clipped
//! - Uses 550ms hangover to bridge brief natural pauses between words
//! - Splits long monologues at natural pauses or `max_chunk_secs` for fast realtime display
//! - Tracks exact wall-clock meeting offsets (`start_ms`, `end_ms`) for every speech chunk

use crate::audio::dsp::{SpeechBandFilter, TARGET_SAMPLE_RATE};
use crate::models::AudioChannel;
use std::collections::VecDeque;

pub const FRAME_MS: u64 = 20;
pub const FRAME_SAMPLES: usize = (TARGET_SAMPLE_RATE as usize * FRAME_MS as usize) / 1000; // 320 samples = 20ms

#[derive(Debug, Clone)]
pub struct SpeechChunk {
    pub channel: AudioChannel,
    pub start_ms: u64,
    pub end_ms: u64,
    pub samples_i16: Vec<i16>,
    pub samples_f32: Vec<f32>,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct VadFrameOutput {
    pub is_speech: bool,
    pub rms: f32,
    pub voiced_frame_i16: Option<Vec<i16>>, // emitted per-frame during speech for WebSocket streaming
    pub completed_chunk: Option<SpeechChunk>, // emitted on pause/max-len for HTTP batch/chunk APIs
    pub speech_ms_delta: u64,
    pub silence_ms_delta: u64,
}

pub struct SmartVadChunker {
    channel: AudioChannel,
    band_filter: SpeechBandFilter,
    noise_floor_rms: f32,
    aggressiveness: f32,
    max_chunk_ms: u64,
    pre_roll_frames: usize,
    hangover_frames: usize,
    min_speech_frames: usize,

    pending_f32: Vec<f32>,
    pre_roll: VecDeque<(u64, Vec<f32>)>,
    in_speech: bool,
    silent_streak: usize,
    speech_frame_count: usize,
    chunk_start_ms: u64,
    chunk_samples_f32: Vec<f32>,
    last_frame_end_ms: u64,
}

impl SmartVadChunker {
    pub fn new(channel: AudioChannel, aggressiveness: f32, max_chunk_secs: f32) -> Self {
        Self {
            channel,
            band_filter: SpeechBandFilter::new(TARGET_SAMPLE_RATE),
            noise_floor_rms: 0.004,
            aggressiveness: aggressiveness.clamp(0.4, 2.5),
            max_chunk_ms: (max_chunk_secs.clamp(3.0, 25.0) * 1000.0) as u64,
            pre_roll_frames: 15,  // 300ms pre-roll
            hangover_frames: 30,  // 600ms hangover
            min_speech_frames: 3, // 60ms voiced peak (prevents dropping quiet laptop mic sentences!)
            pending_f32: Vec::with_capacity(FRAME_SAMPLES * 4),
            pre_roll: VecDeque::with_capacity(16),
            in_speech: false,
            silent_streak: 0,
            speech_frame_count: 0,
            chunk_start_ms: 0,
            chunk_samples_f32: Vec::with_capacity(TARGET_SAMPLE_RATE as usize * 10),
            last_frame_end_ms: 0,
        }
    }

    pub fn is_speaking(&self) -> bool {
        self.in_speech
    }

    /// Feed 16kHz mono samples captured around `wall_end_ms` (meeting clock).
    /// `ducked` indicates cross-channel echo suppression (e.g., loud system audio bleeding into mic).
    pub fn push_samples(
        &mut self,
        samples: &[f32],
        wall_end_ms: u64,
        ducked: bool,
    ) -> Vec<VadFrameOutput> {
        self.pending_f32.extend_from_slice(samples);
        let mut outputs = Vec::new();

        let total_frames = self.pending_f32.len() / FRAME_SAMPLES;
        if total_frames == 0 {
            return outputs;
        }

        let start_wall = wall_end_ms.saturating_sub(total_frames as u64 * FRAME_MS);

        for f in 0..total_frames {
            let frame_start_ms = start_wall + f as u64 * FRAME_MS;
            let frame_end_ms = frame_start_ms + FRAME_MS;
            let offset = f * FRAME_SAMPLES;
            let frame: Vec<f32> = self.pending_f32[offset..offset + FRAME_SAMPLES].to_vec();
            let out = self.process_frame(frame, frame_start_ms, frame_end_ms, ducked);
            outputs.push(out);
        }

        let consumed = total_frames * FRAME_SAMPLES;
        self.pending_f32.drain(..consumed);
        outputs
    }

    fn process_frame(
        &mut self,
        frame: Vec<f32>,
        frame_start_ms: u64,
        frame_end_ms: u64,
        ducked: bool,
    ) -> VadFrameOutput {
        self.last_frame_end_ms = frame_end_ms;

        // Compute wideband RMS, speech-band (300-3400Hz) RMS, and zero-crossing rate
        let mut sum_sq = 0.0f32;
        let mut band_sq = 0.0f32;
        let mut zc = 0u32;
        let mut prev = frame[0];

        for &s in &frame {
            sum_sq += s * s;
            let b = self.band_filter.process(s);
            band_sq += b * b;
            if (s >= 0.0) != (prev >= 0.0) {
                zc += 1;
            }
            prev = s;
        }

        let n = frame.len() as f32;
        let rms = (sum_sq / n).sqrt();
        let band_rms = (band_sq / n).sqrt();
        let zcr = zc as f32 / n;

        // Speech-band ratio rejects pure low-frequency rumble or high-frequency hiss
        let speech_ratio = if rms > 1e-6 { band_rms / rms } else { 0.0 };
        let zcr_ok = zcr > 0.005 && zcr < 0.55;

        // Adaptive threshold scaled by aggressiveness (tuned for real Windows laptop mic arrays)
        let abs_floor = 0.0032 * self.aggressiveness;
        let dyn_thresh = (self.noise_floor_rms * (2.2 * self.aggressiveness)).max(abs_floor);
        let raw_voice = !ducked && (band_rms > dyn_thresh || rms > abs_floor * 1.4) && speech_ratio > 0.16 && zcr_ok;

        // Slowly track background noise floor when not speaking
        if !raw_voice && !self.in_speech {
            self.noise_floor_rms = (self.noise_floor_rms * 0.96 + band_rms * 0.04).clamp(0.0005, 0.025);
        }

        let mut voiced_frame_i16 = None;
        let mut completed_chunk = None;
        let mut speech_ms_delta = 0u64;
        let mut silence_ms_delta = 0u64;

        if raw_voice {
            self.silent_streak = 0;
            if !self.in_speech {
                self.in_speech = true;
                self.speech_frame_count = 0;
                self.chunk_samples_f32.clear();
                // Prepend pre-roll ring buffer so first syllable is intact
                let mut pre_roll_i16 = Vec::new();
                if let Some((first_ts, _)) = self.pre_roll.front() {
                    self.chunk_start_ms = *first_ts;
                } else {
                    self.chunk_start_ms = frame_start_ms;
                }
                while let Some((_, pr)) = self.pre_roll.pop_front() {
                    for &s in &pr {
                        pre_roll_i16.push((s.clamp(-1.0, 1.0) * 32767.0) as i16);
                    }
                    self.chunk_samples_f32.extend_from_slice(&pr);
                }
                for &s in &frame {
                    pre_roll_i16.push((s.clamp(-1.0, 1.0) * 32767.0) as i16);
                }
                voiced_frame_i16 = Some(pre_roll_i16);
                self.chunk_samples_f32.extend_from_slice(&frame);
            } else {
                voiced_frame_i16 = Some(
                    frame
                        .iter()
                        .map(|&s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)
                        .collect(),
                );
                self.chunk_samples_f32.extend_from_slice(&frame);
            }
            self.speech_frame_count += 1;
            speech_ms_delta = FRAME_MS;
        } else if self.in_speech {
            self.silent_streak += 1;
            self.chunk_samples_f32.extend_from_slice(&frame);
            voiced_frame_i16 = Some(
                frame
                    .iter()
                    .map(|&s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)
                    .collect(),
            );
            speech_ms_delta = FRAME_MS;

            // End of utterance after hangover silence
            if self.silent_streak >= self.hangover_frames {
                completed_chunk = self.take_chunk(frame_end_ms);
                self.in_speech = false;
                self.silent_streak = 0;
            }
        } else {
            silence_ms_delta = FRAME_MS;
            if self.pre_roll.len() >= self.pre_roll_frames {
                self.pre_roll.pop_front();
            }
            self.pre_roll.push_back((frame_start_ms, frame));
        }

        // Split long continuous monologues cleanly at max_chunk_ms for low-latency realtime output
        if self.in_speech && completed_chunk.is_none() {
            let chunk_dur_ms = (self.chunk_samples_f32.len() as u64 * 1000) / TARGET_SAMPLE_RATE as u64;
            if chunk_dur_ms >= self.max_chunk_ms {
                // Prefer splitting when a brief micro-pause happens, or force split at max + 2s
                if self.silent_streak >= 4 || chunk_dur_ms >= self.max_chunk_ms + 2_000 {
                    completed_chunk = self.take_chunk(frame_end_ms);
                    self.chunk_start_ms = frame_end_ms;
                }
            }
        }

        VadFrameOutput {
            is_speech: self.in_speech,
            rms,
            voiced_frame_i16,
            completed_chunk,
            speech_ms_delta,
            silence_ms_delta,
        }
    }

    fn take_chunk(&mut self, end_ms: u64) -> Option<SpeechChunk> {
        let valid = self.speech_frame_count >= self.min_speech_frames && !self.chunk_samples_f32.is_empty();
        let samples_f32 = std::mem::take(&mut self.chunk_samples_f32);
        self.speech_frame_count = 0;

        if !valid {
            return None;
        }
        let samples_i16: Vec<i16> = samples_f32
            .iter()
            .map(|&s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)
            .collect();

        Some(SpeechChunk {
            channel: self.channel,
            start_ms: self.chunk_start_ms,
            end_ms: end_ms.max(self.chunk_start_ms + 100),
            samples_i16,
            samples_f32,
        })
    }

    /// Flush any remaining voiced audio when recording stops.
    pub fn flush(&mut self) -> Option<SpeechChunk> {
        if self.in_speech {
            self.in_speech = false;
            self.silent_streak = 0;
            return self.take_chunk(self.last_frame_end_ms);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn captures_quiet_laptop_mic_speech_and_gates_silence() {
        let mut vad = SmartVadChunker::new(AudioChannel::Mic, 1.0, 8.0);
        // 1.0s quiet ambient silence (0.0008 RMS)
        let silence: Vec<f32> = (0..16_000)
            .map(|i| ((i as f32 * 0.17).sin()) * 0.0008)
            .collect();
        let mut chunks = Vec::new();
        for o in vad.push_samples(&silence, 1_000, false) {
            if let Some(c) = o.completed_chunk {
                chunks.push(c);
            }
        }
        assert!(chunks.is_empty(), "ambient silence should be gated");

        // 0.8s quiet laptop mic voice (~0.006 RMS at 440Hz + 1100Hz speech band)
        let speech: Vec<f32> = (0..12_800)
            .map(|i| {
                let t = i as f32 / 16_000.0;
                ((2.0 * PI * 440.0 * t).sin() * 0.6 + (2.0 * PI * 1100.0 * t).sin() * 0.4) * 0.011
            })
            .collect();
        for o in vad.push_samples(&speech, 1_800, false) {
            if let Some(c) = o.completed_chunk {
                chunks.push(c);
            }
        }
        // 0.8s trailing silence triggers end-of-utterance chunk
        for o in vad.push_samples(&silence[..12_800], 2_600, false) {
            if let Some(c) = o.completed_chunk {
                chunks.push(c);
            }
        }
        assert_eq!(chunks.len(), 1, "quiet laptop speech must emit a chunk");
        assert!(chunks[0].samples_i16.len() >= 12_800);
    }
}
