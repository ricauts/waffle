//! Pure-Rust, allocation-minimal DSP primitives optimized for real-time speech capture:
//! - Multi-channel downmix to mono f32
//! - Linear/fractional sample-rate conversion (e.g. 48kHz / 44.1kHz -> 16kHz)
//! - DC-blocking + 85Hz high-pass filter (removes mic rumble / HVAC hum)
//! - Speech-band (300Hz - 3400Hz) biquad filter for accurate VAD speech-to-noise ratio

use std::f32::consts::PI;

pub const TARGET_SAMPLE_RATE: u32 = 16_000;

/// Fast fractional resampler + mono downmixer with state preserved across audio callbacks.
pub struct MonoResampler {
    in_rate: f64,
    out_rate: f64,
    channels: usize,
    phase: f64,
    last_sample: f32,
    hp_prev_x: f32,
    hp_prev_y: f32,
    hp_alpha: f32,
}

impl MonoResampler {
    pub fn new(in_rate: u32, channels: usize, out_rate: u32) -> Self {
        let rc = 1.0 / (2.0 * PI * 85.0);
        let dt = 1.0 / (out_rate as f32);
        let hp_alpha = rc / (rc + dt);
        Self {
            in_rate: in_rate as f64,
            out_rate: out_rate as f64,
            channels: channels.max(1),
            phase: 0.0,
            last_sample: 0.0,
            hp_prev_x: 0.0,
            hp_prev_y: 0.0,
            hp_alpha,
        }
    }

    /// Downmix interleaved f32 audio -> 16kHz mono f32 with 85Hz high-pass rumble removal.
    pub fn process_interleaved_f32(&mut self, input: &[f32], out: &mut Vec<f32>) {
        let frames = input.len() / self.channels;
        if frames == 0 {
            return;
        }
        let step = self.in_rate / self.out_rate;
        let inv_ch = 1.0 / (self.channels as f32);

        // Fast integer decimation path (e.g., 48kHz -> 16kHz is exact 3:1 box-filter anti-aliased)
        if (self.in_rate - self.out_rate * 3.0).abs() < 1.0 && self.phase == 0.0 {
            let mut i = 0;
            while i + 2 < frames {
                let mut acc = 0.0f32;
                for k in 0..3 {
                    let base = (i + k) * self.channels;
                    let mut m = 0.0f32;
                    for c in 0..self.channels {
                        m += input[base + c];
                    }
                    acc += m * inv_ch;
                }
                let raw = acc * (1.0 / 3.0);
                out.push(self.apply_highpass(raw));
                i += 3;
            }
            // Handle any remainder frames with general fractional path
            if i < frames {
                let rem = &input[i * self.channels..];
                self.process_fractional(rem, frames - i, step, inv_ch, out);
            }
            return;
        }

        self.process_fractional(input, frames, step, inv_ch, out);
    }

    fn process_fractional(
        &mut self,
        input: &[f32],
        frames: usize,
        step: f64,
        inv_ch: f32,
        out: &mut Vec<f32>,
    ) {
        let channels = self.channels;
        let mono_at = |idx: usize| -> f32 {
            let base = idx * channels;
            let mut sum = 0.0f32;
            for c in 0..channels {
                sum += input[base + c];
            }
            sum * inv_ch
        };

        while self.phase < frames as f64 {
            let idx = self.phase.floor() as usize;
            let frac = (self.phase - idx as f64) as f32;
            let s0 = if idx == 0 {
                self.last_sample
            } else {
                mono_at(idx - 1)
            };
            let s1 = mono_at(idx);
            let sample = s0 + (s1 - s0) * frac;
            out.push(self.apply_highpass(sample));
            self.phase += step;
        }
        self.last_sample = mono_at(frames - 1);
        self.phase -= frames as f64;
    }

    #[inline]
    fn apply_highpass(&mut self, x: f32) -> f32 {
        let y = self.hp_alpha * (self.hp_prev_y + x - self.hp_prev_x);
        self.hp_prev_x = x;
        self.hp_prev_y = y;
        y.clamp(-1.0, 1.0)
    }
}

/// Second-order biquad bandpass filter tuned to human speech (300Hz - 3400Hz at 16kHz).
pub struct SpeechBandFilter {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl SpeechBandFilter {
    pub fn new(sample_rate: u32) -> Self {
        // Center around 1100Hz with broad Q covering ~300Hz..3400Hz telephony speech band
        let fs = sample_rate as f32;
        let f0 = 1100.0f32;
        let q = 0.72f32;
        let w0 = 2.0 * PI * f0 / fs;
        let alpha = w0.sin() / (2.0 * q);
        let cos_w0 = w0.cos();

        let b0 = alpha;
        let b1 = 0.0;
        let b2 = -alpha;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

#[allow(dead_code)]
#[inline]
pub fn f32_to_i16_clamped(samples: &[f32]) -> Vec<i16> {
    samples
        .iter()
        .map(|&s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)
        .collect()
}

#[inline]
pub fn compute_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f32 = samples.iter().map(|&s| s * s).sum();
    (sum_sq / samples.len() as f32).sqrt()
}
