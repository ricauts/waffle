//! Pure-Rust ultra-efficient audio encoders for minimizing upload bandwidth and latency:
//! 1. FLAC (lossless via `flacenc`) — ~2.2x-3.2x smaller than 16kHz PCM WAV; accepted natively by
//!    Groq, OpenAI, and Deepgram with zero quality loss for speech recognition.
//! 2. ITU-T G.711 μ-law (`encode_mulaw`) — zero-latency 2:1 sample compression (16KB/s at 16kHz)
//!    accepted natively by Deepgram Live WebSocket (`encoding=mulaw&sample_rate=16000`).
//! 3. WAV (via `hound`) — fast lossless archival / compatibility fallback.

use crate::audio::dsp::TARGET_SAMPLE_RATE;
use anyhow::{anyhow, Result};
use flacenc::bitsink::ByteSink;
use flacenc::component::BitRepr;
use flacenc::config::Encoder as FlacConfig;
use flacenc::error::Verify;
use flacenc::source::MemSource;
use std::io::Cursor;

/// Compress 16kHz mono PCM i16 samples into an in-memory FLAC file (100% pure Rust).
pub fn encode_flac_16k_mono(samples: &[i16]) -> Result<Vec<u8>> {
    if samples.is_empty() {
        return Err(anyhow!("cannot encode empty audio slice"));
    }
    let samples_i32: Vec<i32> = samples.iter().map(|&s| s as i32).collect();
    let config = FlacConfig::default()
        .into_verified()
        .map_err(|(_, e)| anyhow!("flac config error: {:?}", e))?;
    let source = MemSource::from_samples(&samples_i32, 1, 16, TARGET_SAMPLE_RATE as usize);
    let flac_stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
        .map_err(|e| anyhow!("flac encode error: {:?}", e))?;

    let mut sink = ByteSink::new();
    flac_stream
        .write(&mut sink)
        .map_err(|e| anyhow!("flac write error: {:?}", e))?;
    Ok(sink.as_slice().to_vec())
}

/// Encode 16kHz mono PCM i16 samples into a standard WAV container in memory.
pub fn encode_wav_16k_mono(samples: &[i16]) -> Result<Vec<u8>> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: TARGET_SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut cursor = Cursor::new(Vec::with_capacity(samples.len() * 2 + 44));
    {
        let mut writer = hound::WavWriter::new(&mut cursor, spec)?;
        for &s in samples {
            writer.write_sample(s)?;
        }
        writer.finalize()?;
    }
    Ok(cursor.into_inner())
}

/// ITU-T G.711 μ-law companding encoder (zero-latency 2:1 compression for realtime WebSockets).
/// Preserves speech dynamic range while halving wire bandwidth (16KB/s at 16kHz).
#[inline]
pub fn pcm16_to_mulaw_sample(mut sample: i16) -> u8 {
    const BIAS: i32 = 0x84;
    const CLIP: i32 = 32635;

    let sign = if sample < 0 {
        sample = sample.saturating_neg();
        0x80u8
    } else {
        0x00u8
    };

    let mag = (sample as i32).min(CLIP) + BIAS;
    let mut exponent = 7u8;
    let mut mask = 0x4000i32;
    while exponent > 0 && (mag & mask) == 0 {
        exponent -= 1;
        mask >>= 1;
    }
    let mantissa = ((mag >> (exponent + 3)) & 0x0F) as u8;
    !(sign | (exponent << 4) | mantissa)
}

pub fn encode_mulaw(samples: &[i16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(samples.len());
    for &s in samples {
        out.push(pcm16_to_mulaw_sample(s));
    }
    out
}

/// Inverse of `encode_mulaw` (ITU-T G.711).
pub fn decode_mulaw(bytes: &[u8]) -> Vec<i16> {
    bytes
        .iter()
        .map(|b| {
            let u = !b;
            let magnitude = ((((u & 0x0F) as i32) << 3) + 0x84) << ((u >> 4) & 7);
            let value = (magnitude - 0x84) as i16;
            if u & 0x80 != 0 { -value } else { value }
        })
        .collect()
}

/// Repair unfinalized RIFF/data sizes on a `.wav` file (e.g. if the app was closed mid-recording).
pub fn repair_wav_header_if_needed(path: &std::path::Path) -> Result<()> {
    use std::io::{Read, Seek, SeekFrom, Write};
    let mut f = std::fs::OpenOptions::new().read(true).write(true).open(path)?;
    let total_len = f.metadata()?.len();
    if total_len < 44 {
        return Ok(());
    }
    let mut hdr = [0u8; 44];
    f.read_exact(&mut hdr)?;
    if &hdr[0..4] != b"RIFF" || &hdr[8..12] != b"WAVE" || &hdr[36..40] != b"data" {
        return Ok(());
    }
    let riff_sz = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]);
    let data_sz = u32::from_le_bytes([hdr[40], hdr[41], hdr[42], hdr[43]]);
    if riff_sz == 0 || data_sz == 0 {
        let fixed_riff = (total_len - 8).min(u32::MAX as u64) as u32;
        let fixed_data = (total_len - 44).min(u32::MAX as u64) as u32;
        f.seek(SeekFrom::Start(4))?;
        f.write_all(&fixed_riff.to_le_bytes())?;
        f.seek(SeekFrom::Start(40))?;
        f.write_all(&fixed_data.to_le_bytes())?;
        f.flush()?;
    }
    Ok(())
}

/// Duration from the header's byte rate and the file size (also right for unfinalized recordings).
pub fn wav_duration_ms(path: &std::path::Path) -> u64 {
    use std::io::Read;
    let mut hdr = [0u8; 44];
    let Ok(mut f) = std::fs::File::open(path) else { return 0 };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    if f.read_exact(&mut hdr).is_err() {
        return 0;
    }
    let byte_rate = u32::from_le_bytes([hdr[28], hdr[29], hdr[30], hdr[31]]) as u64;
    (len.saturating_sub(44) * 1000).checked_div(byte_rate).unwrap_or(0)
}

/// Read an arbitrary `.wav` file and return 16kHz mono f32 samples for offline import/transcription.
pub fn read_wav_as_16k_mono(path: &std::path::Path) -> Result<Vec<f32>> {
    let _ = repair_wav_header_if_needed(path);
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    let channels = spec.channels as usize;

    let raw_f32: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader.samples::<f32>().collect::<std::result::Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let max_val = (1i64 << (spec.bits_per_sample - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|r| r.map(|s| s as f32 / max_val))
                .collect::<std::result::Result<_, _>>()?
        }
    };

    let mut resampler = crate::audio::dsp::MonoResampler::new(
        spec.sample_rate,
        channels,
        TARGET_SAMPLE_RATE,
    );
    let mut out = Vec::with_capacity(
        (raw_f32.len() / channels.max(1)) * TARGET_SAMPLE_RATE as usize / spec.sample_rate.max(1) as usize + 16,
    );
    resampler.process_interleaved_f32(&raw_f32, &mut out);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repairs_unfinalized_wav_headers_and_reads_audio() {
        let mut wav = encode_wav_16k_mono(&[1000, -1000, 2000, -2000]).unwrap();
        // Simulate unfinalized header (riffSize = 0, dataSize = 0)
        wav[4..8].copy_from_slice(&0u32.to_le_bytes());
        wav[40..44].copy_from_slice(&0u32.to_le_bytes());

        let tmp = std::env::temp_dir().join(format!("waffle_wav_repair_{}.wav", uuid::Uuid::new_v4()));
        std::fs::write(&tmp, &wav).unwrap();

        let samples = read_wav_as_16k_mono(&tmp).unwrap();
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(samples.len(), 4);
    }
}
