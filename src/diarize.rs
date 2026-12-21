//! Zero-cost, pure-Rust online acoustic speaker diarizer.
//!
//! Extracts a lightweight 16-dimensional voiceprint from each voiced speech segment:
//! - 12 log-energy bands across 120Hz..3800Hz (using fast Goertzel DFT bank — zero FFT crate needed)
//! - Estimated fundamental frequency F0 (pitch via autocorrelation in 75Hz..340Hz)
//! - Spectral centroid (brightness of voice)
//! - Spectral tilt (low-to-high energy ratio)
//! - Voiced zero-crossing rate
//!
//! Clusters speakers online via L2-normalized cosine similarity against running speaker centroids.
//! Used automatically for System audio (multiple remote participants) when using chunked providers
//! like Groq/OpenAI, or for Mic audio in multi-speaker conference rooms.

use crate::audio::dsp::TARGET_SAMPLE_RATE;
use std::f32::consts::PI;

const BAND_FREQS_HZ: [f32; 12] = [
    150.0, 230.0, 340.0, 480.0, 660.0, 880.0, 1150.0, 1480.0, 1880.0, 2350.0, 2900.0, 3500.0,
];

const EMBEDDING_DIM: usize = 16;

#[derive(Debug, Clone)]
struct SpeakerCluster {
    id: String,
    centroid: [f32; EMBEDDING_DIM],
    count: usize,
}

pub struct OnlineSpeakerDiarizer {
    prefix: String,
    clusters: Vec<SpeakerCluster>,
    max_speakers: usize,
    similarity_threshold: f32,
}

impl OnlineSpeakerDiarizer {
    pub fn new(prefix: &str, max_speakers: usize) -> Self {
        Self {
            prefix: prefix.to_string(),
            clusters: Vec::new(),
            max_speakers: max_speakers.clamp(2, 12),
            similarity_threshold: 0.905,
        }
    }

    #[allow(dead_code)]
    pub fn reset(&mut self) {
        self.clusters.clear();
    }

    /// Assign a speaker ID (e.g. "speaker_1", "speaker_2") to a 16kHz mono speech segment.
    pub fn identify(&mut self, samples: &[f32]) -> String {
        let Some(emb) = extract_voiceprint(samples) else {
            return self
                .clusters
                .first()
                .map(|c| c.id.clone())
                .unwrap_or_else(|| format!("{}_1", self.prefix));
        };

        let mut best_idx: Option<usize> = None;
        let mut best_sim = -1.0f32;

        for (i, cluster) in self.clusters.iter().enumerate() {
            let sim = cosine_similarity(&emb, &cluster.centroid);
            if sim > best_sim {
                best_sim = sim;
                best_idx = Some(i);
            }
        }

        if let Some(idx) = best_idx {
            if best_sim >= self.similarity_threshold || self.clusters.len() >= self.max_speakers {
                let cluster = &mut self.clusters[idx];
                let w = 1.0 / (cluster.count.min(20) + 1) as f32;
                for d in 0..EMBEDDING_DIM {
                    cluster.centroid[d] = cluster.centroid[d] * (1.0 - w) + emb[d] * w;
                }
                l2_normalize(&mut cluster.centroid);
                cluster.count += 1;
                return cluster.id.clone();
            }
        }

        let new_id = format!("{}_{}", self.prefix, self.clusters.len() + 1);
        self.clusters.push(SpeakerCluster {
            id: new_id.clone(),
            centroid: emb,
            count: 1,
        });
        new_id
    }
}

pub fn extract_voiceprint(samples: &[f32]) -> Option<[f32; EMBEDDING_DIM]> {
    let frame_len = 512usize; // 32ms at 16kHz
    let hop = 256usize;
    if samples.len() < frame_len {
        return None;
    }

    let mut band_acc = [0.0f32; 12];
    let mut f0_sum = 0.0f32;
    let mut f0_count = 0.0f32;
    let mut centroid_sum = 0.0f32;
    let mut tilt_sum = 0.0f32;
    let mut zcr_sum = 0.0f32;
    let mut voiced_frames = 0.0f32;

    // Precompute Hann window
    let hann: Vec<f32> = (0..frame_len)
        .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / (frame_len as f32 - 1.0)).cos()))
        .collect();

    let mut pos = 0usize;
    let max_samples = samples.len().min(TARGET_SAMPLE_RATE as usize * 6); // cap analysis to 6s for speed
    let mut windowed = vec![0.0f32; frame_len];

    while pos + frame_len <= max_samples {
        let slice = &samples[pos..pos + frame_len];
        let mut energy = 0.0f32;
        let mut zc = 0u32;
        for i in 0..frame_len {
            let s = slice[i];
            energy += s * s;
            windowed[i] = s * hann[i];
            if i > 0 && (s >= 0.0) != (slice[i - 1] >= 0.0) {
                zc += 1;
            }
        }
        let rms = (energy / frame_len as f32).sqrt();
        if rms > 0.012 {
            voiced_frames += 1.0;
            zcr_sum += zc as f32 / frame_len as f32;

            // Compute 12 log-mel band powers via Goertzel algorithm
            let mut total_mag = 1e-6f32;
            let mut weighted_freq = 0.0f32;
            let mut low_e = 1e-6f32;
            let mut high_e = 1e-6f32;

            for (b, &freq) in BAND_FREQS_HZ.iter().enumerate() {
                let p = goertzel_power(&windowed, freq, TARGET_SAMPLE_RATE as f32);
                let log_p = (p + 1e-7).ln();
                band_acc[b] += log_p;
                let mag = p.sqrt();
                total_mag += mag;
                weighted_freq += mag * freq;
                if b < 5 {
                    low_e += p;
                } else {
                    high_e += p;
                }
            }

            centroid_sum += (weighted_freq / total_mag) / 3500.0;
            tilt_sum += (low_e / high_e).ln().clamp(-5.0, 5.0) / 5.0;

            if let Some(f0) = estimate_pitch_f0(slice, TARGET_SAMPLE_RATE as f32) {
                f0_sum += (f0 - 75.0) / 265.0;
                f0_count += 1.0;
            }
        }
        pos += hop;
    }

    if voiced_frames < 2.0 {
        return None;
    }

    let mut emb = [0.0f32; EMBEDDING_DIM];
    // Cepstral-like mean-normalized band profile (makes voiceprint volume-invariant!)
    let mut band_mean = 0.0f32;
    for b in 0..12 {
        band_acc[b] /= voiced_frames;
        band_mean += band_acc[b];
    }
    band_mean /= 12.0;
    for b in 0..12 {
        emb[b] = (band_acc[b] - band_mean) * 0.45;
    }

    // Weight pitch and spectral timbre strongly since they cleanly separate voices
    let pitch_norm = if f0_count > 0.0 {
        (f0_sum / f0_count).clamp(0.0, 1.0)
    } else {
        0.5
    };
    emb[12] = (pitch_norm - 0.5) * 2.2;
    emb[13] = ((centroid_sum / voiced_frames) - 0.4) * 1.6;
    emb[14] = (tilt_sum / voiced_frames) * 1.2;
    emb[15] = ((zcr_sum / voiced_frames) - 0.12) * 1.5;

    l2_normalize(&mut emb);
    Some(emb)
}

#[inline]
fn goertzel_power(samples: &[f32], target_freq: f32, sample_rate: f32) -> f32 {
    let omega = 2.0 * PI * target_freq / sample_rate;
    let coeff = 2.0 * omega.cos();
    let mut s_prev = 0.0f32;
    let mut s_prev2 = 0.0f32;
    for &x in samples {
        let s = x + coeff * s_prev - s_prev2;
        s_prev2 = s_prev;
        s_prev = s;
    }
    let power = s_prev2 * s_prev2 + s_prev * s_prev - coeff * s_prev * s_prev2;
    (power / (samples.len() as f32)).max(0.0)
}

fn estimate_pitch_f0(frame: &[f32], sample_rate: f32) -> Option<f32> {
    // 75Hz .. 340Hz -> lag 47 .. 213 samples at 16kHz
    let min_lag = (sample_rate / 340.0) as usize;
    let max_lag = ((sample_rate / 75.0) as usize).min(frame.len() / 2);
    if max_lag <= min_lag {
        return None;
    }

    let mut zero_lag = 0.0f32;
    for &s in &frame[..frame.len() - max_lag] {
        zero_lag += s * s;
    }
    if zero_lag < 1e-5 {
        return None;
    }

    let mut best_lag = 0usize;
    let mut best_corr = 0.0f32;
    for lag in min_lag..=max_lag {
        let mut corr = 0.0f32;
        let len = frame.len() - max_lag;
        for i in 0..len {
            corr += frame[i] * frame[i + lag];
        }
        let norm_corr = corr / zero_lag;
        if norm_corr > best_corr {
            best_corr = norm_corr;
            best_lag = lag;
        }
    }

    if best_corr > 0.35 && best_lag > 0 {
        Some(sample_rate / best_lag as f32)
    } else {
        None
    }
}

#[inline]
fn l2_normalize(v: &mut [f32; EMBEDDING_DIM]) {
    let norm = v.iter().map(|&x| x * x).sum::<f32>().sqrt();
    if norm > 1e-6 {
        for x in v.iter_mut() {
            *x /= norm;
        }
    }
}

#[inline]
fn cosine_similarity(a: &[f32; EMBEDDING_DIM], b: &[f32; EMBEDDING_DIM]) -> f32 {
    let mut dot = 0.0f32;
    for i in 0..EMBEDDING_DIM {
        dot += a[i] * b[i];
    }
    dot
}
