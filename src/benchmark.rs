//! Reproducible benchmark of Waffle's own audio pipeline (see BENCHMARKS.md for app comparisons).
//!
//! Simulates a realistic 5-minute dual-channel Windows meeting:
//! - Mic channel: 48kHz 4-channel float32 (typical laptop mic array) — local user speaks ~32% of meeting
//! - System loopback: 48kHz 2-channel float32 — two distinct remote speakers talk ~46% of meeting
//! - Runs our ACTUAL production DSP, Smart VAD, FLAC encoder, G.711 μ-law encoder, and acoustic diarizer.

use crate::audio::codec::{encode_flac_16k_mono, encode_mulaw};
use crate::audio::dsp::{MonoResampler, TARGET_SAMPLE_RATE};
use crate::audio::vad::SmartVadChunker;
use crate::diarize::OnlineSpeakerDiarizer;
use crate::memory::{MemoryKind, MemoryVault};
use crate::models::{AudioChannel, ProviderKind};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkReport {
    pub simulated_meeting_secs: u64,
    pub total_pipeline_wall_ms: f64,
    pub realtime_speed_factor: f64,
    pub dsp_vad_ms: f64,
    pub flac_encode_ms: f64,
    pub mulaw_encode_ms: f64,
    pub diarize_ms: f64,

    pub raw_wasapi_bytes: u64,
    pub pcm_16k_all_bytes: u64,
    pub vad_pcm_bytes: u64,
    pub flac_upload_bytes: u64,
    pub mulaw_upload_bytes: u64,

    pub flac_total_compression_ratio: f64,
    pub flac_bandwidth_saved_pct: f64,
    pub mulaw_total_compression_ratio: f64,
    pub mulaw_bandwidth_saved_pct: f64,

    pub total_channel_ms: u64,
    pub speech_ms_sent: u64,
    pub silence_ms_gated: u64,
    pub silence_gated_pct: f64,
    pub chunks_emitted: usize,
    pub speakers_detected_remote: usize,
    pub process_rss_mb: f64,
    #[serde(default)]
    pub memory_bm25_500_query_ms: f64,

    // Projected hourly costs (USD per 1-hour meeting)
    pub groq_optimized_usd_hr: f64,
    pub groq_naive_usd_hr: f64,
    pub deepgram_optimized_usd_hr: f64,
    pub deepgram_naive_usd_hr: f64,
    pub openai_mini_optimized_usd_hr: f64,
    pub openai_mini_naive_usd_hr: f64,
}

/// Measure current process working-set RSS in megabytes on Windows.
pub fn current_process_rss_mb() -> f64 {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::System::ProcessStatus::{
            K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
        };
        use windows_sys::Win32::System::Threading::GetCurrentProcess;

        let mut counters: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) != 0 {
            return counters.WorkingSetSize as f64 / (1024.0 * 1024.0);
        }
    }
    0.0
}

/// Generate a realistic speech-like harmonic vowel burst (fundamental F0 + 3 formants + amplitude modulation).
fn synthesize_voice_segment(
    sample_rate: u32,
    channels: usize,
    secs: f32,
    f0_hz: f32,
    formants: [f32; 3],
    amplitude: f32,
    seed: u32,
) -> Vec<f32> {
    let frames = (sample_rate as f32 * secs) as usize;
    let mut out = Vec::with_capacity(frames * channels);
    let mut lcg = seed.wrapping_add(1);

    for i in 0..frames {
        let t = i as f32 / sample_rate as f32;
        // Syllabic envelope (~4.5 syllables/sec with slight pitch contour)
        let syl_env = 0.55 + 0.45 * (2.0 * PI * 4.5 * t).sin().abs();
        let f0 = f0_hz * (1.0 + 0.04 * (2.0 * PI * 1.3 * t).sin());

        let mut sig = 0.50 * (2.0 * PI * f0 * t).sin()
            + 0.30 * (2.0 * PI * formants[0] * t).sin()
            + 0.14 * (2.0 * PI * formants[1] * t).sin()
            + 0.06 * (2.0 * PI * formants[2] * t).sin();

        // Faint ambient room floor
        lcg = lcg.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = ((lcg >> 16) as f32 / 32768.0 - 1.0) * 0.002;
        sig = (sig * syl_env * amplitude + noise).clamp(-0.95, 0.95);

        for _ in 0..channels {
            out.push(sig);
        }
    }
    out
}

fn synthesize_silence(sample_rate: u32, channels: usize, secs: f32, seed: u32) -> Vec<f32> {
    let frames = (sample_rate as f32 * secs) as usize;
    let mut out = Vec::with_capacity(frames * channels);
    let mut lcg = seed.wrapping_add(77);
    for _ in 0..frames {
        lcg = lcg.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = ((lcg >> 16) as f32 / 32768.0 - 1.0) * 0.0012;
        for _ in 0..channels {
            out.push(noise);
        }
    }
    out
}

/// Run the full pure-Rust pipeline benchmark on a simulated 5-minute (300s) dual-channel meeting.
pub fn run_pipeline_benchmark() -> BenchmarkReport {
    let meeting_secs: u64 = 300; // 5-minute realistic meeting
    let in_rate = 48_000u32;
    let mic_ch = 4usize; // Typical Windows laptop microphone array (4ch 48kHz f32)
    let sys_ch = 2usize; // Windows WASAPI speaker loopback (2ch 48kHz f32)

    // Pre-build reusable 5-second turn blocks to keep benchmark setup fast (<150ms)
    let you_talk_4s = synthesize_voice_segment(in_rate, mic_ch, 4.0, 130.0, [520.0, 1450.0, 2500.0], 0.22, 11);
    let mic_sil_6s = synthesize_silence(in_rate, mic_ch, 6.0, 22);
    let mic_sil_10s = synthesize_silence(in_rate, mic_ch, 10.0, 23);

    // Two distinct remote voices on system loopback (low male voice vs higher female voice)
    let remote_a_5s = synthesize_voice_segment(in_rate, sys_ch, 5.0, 112.0, [450.0, 1180.0, 2300.0], 0.24, 33);
    let remote_b_5s = synthesize_voice_segment(in_rate, sys_ch, 5.0, 225.0, [780.0, 2100.0, 3100.0], 0.24, 44);
    let sys_sil_5s = synthesize_silence(in_rate, sys_ch, 5.0, 55);

    let mut mic_rs = MonoResampler::new(in_rate, mic_ch, TARGET_SAMPLE_RATE);
    let mut sys_rs = MonoResampler::new(in_rate, sys_ch, TARGET_SAMPLE_RATE);
    let mut mic_vad = SmartVadChunker::new(AudioChannel::Mic, 1.0, 8.0);
    let mut sys_vad = SmartVadChunker::new(AudioChannel::System, 1.0, 8.0);
    let mut sys_diarizer = OnlineSpeakerDiarizer::new("speaker", 8);

    let mut raw_wasapi_bytes = 0u64;
    let mut pcm_16k_all_bytes = 0u64;
    let mut vad_pcm_bytes = 0u64;
    let mut flac_upload_bytes = 0u64;
    let mut mulaw_upload_bytes = 0u64;
    let mut speech_ms_sent = 0u64;
    let mut silence_ms_gated = 0u64;

    let mut all_chunks = Vec::new();
    let mut all_voiced_frames: Vec<Vec<i16>> = Vec::new();

    let total_t0 = Instant::now();
    let dsp_t0 = Instant::now();

    // 15 cycles x 20 seconds = 300 seconds (5-minute meeting)
    // Per 20s cycle:
    // - Mic: 4s You + 6s silence + 10s silence? Let's do realistic conversational pacing:
    //   Mic speaks 6s out of 20s (30% duty), System speaks 9s out of 20s (45% duty, alternating Remote A & B)
    let mut wall_ms = 0u64;
    let mut scratch = Vec::with_capacity(48_000);

    for cycle in 0..15u64 {
        // Segment A (0..5s): Remote A talks on System, Mic silent
        let sys_block_1 = if cycle % 2 == 0 { &remote_a_5s } else { &remote_b_5s };
        let mic_block_1 = &mic_sil_6s[..5 * in_rate as usize * mic_ch];
        wall_ms += 5_000;
        feed_bench_block(
            mic_block_1,
            &mut mic_rs,
            &mut mic_vad,
            wall_ms,
            &mut scratch,
            &mut raw_wasapi_bytes,
            &mut pcm_16k_all_bytes,
            &mut vad_pcm_bytes,
            &mut speech_ms_sent,
            &mut silence_ms_gated,
            &mut all_voiced_frames,
            &mut all_chunks,
        );
        feed_bench_block(
            sys_block_1,
            &mut sys_rs,
            &mut sys_vad,
            wall_ms,
            &mut scratch,
            &mut raw_wasapi_bytes,
            &mut pcm_16k_all_bytes,
            &mut vad_pcm_bytes,
            &mut speech_ms_sent,
            &mut silence_ms_gated,
            &mut all_voiced_frames,
            &mut all_chunks,
        );

        // Segment B (5..9s): You talk on Mic (4s), System silent (4s)
        let sys_block_2 = &sys_sil_5s[..4 * in_rate as usize * sys_ch];
        wall_ms += 4_000;
        feed_bench_block(
            &you_talk_4s,
            &mut mic_rs,
            &mut mic_vad,
            wall_ms,
            &mut scratch,
            &mut raw_wasapi_bytes,
            &mut pcm_16k_all_bytes,
            &mut vad_pcm_bytes,
            &mut speech_ms_sent,
            &mut silence_ms_gated,
            &mut all_voiced_frames,
            &mut all_chunks,
        );
        feed_bench_block(
            sys_block_2,
            &mut sys_rs,
            &mut sys_vad,
            wall_ms,
            &mut scratch,
            &mut raw_wasapi_bytes,
            &mut pcm_16k_all_bytes,
            &mut vad_pcm_bytes,
            &mut speech_ms_sent,
            &mut silence_ms_gated,
            &mut all_voiced_frames,
            &mut all_chunks,
        );

        // Segment C (9..14s): Remote B/A talks on System (5s), Mic silent (5s)
        let sys_block_3 = if cycle % 2 == 0 { &remote_b_5s } else { &remote_a_5s };
        let mic_block_3 = &mic_sil_10s[..5 * in_rate as usize * mic_ch];
        wall_ms += 5_000;
        feed_bench_block(
            mic_block_3,
            &mut mic_rs,
            &mut mic_vad,
            wall_ms,
            &mut scratch,
            &mut raw_wasapi_bytes,
            &mut pcm_16k_all_bytes,
            &mut vad_pcm_bytes,
            &mut speech_ms_sent,
            &mut silence_ms_gated,
            &mut all_voiced_frames,
            &mut all_chunks,
        );
        feed_bench_block(
            sys_block_3,
            &mut sys_rs,
            &mut sys_vad,
            wall_ms,
            &mut scratch,
            &mut raw_wasapi_bytes,
            &mut pcm_16k_all_bytes,
            &mut vad_pcm_bytes,
            &mut speech_ms_sent,
            &mut silence_ms_gated,
            &mut all_voiced_frames,
            &mut all_chunks,
        );

        // Segment D (14..20s): 2s You talk + 4s natural meeting pause/reading docs (both silent)
        let mic_part_d = &you_talk_4s[..2 * in_rate as usize * mic_ch];
        let sys_part_d = &sys_sil_5s[..2 * in_rate as usize * sys_ch];
        wall_ms += 2_000;
        feed_bench_block(
            mic_part_d,
            &mut mic_rs,
            &mut mic_vad,
            wall_ms,
            &mut scratch,
            &mut raw_wasapi_bytes,
            &mut pcm_16k_all_bytes,
            &mut vad_pcm_bytes,
            &mut speech_ms_sent,
            &mut silence_ms_gated,
            &mut all_voiced_frames,
            &mut all_chunks,
        );
        feed_bench_block(
            sys_part_d,
            &mut sys_rs,
            &mut sys_vad,
            wall_ms,
            &mut scratch,
            &mut raw_wasapi_bytes,
            &mut pcm_16k_all_bytes,
            &mut vad_pcm_bytes,
            &mut speech_ms_sent,
            &mut silence_ms_gated,
            &mut all_voiced_frames,
            &mut all_chunks,
        );

        let mic_pause = &mic_sil_6s[..4 * in_rate as usize * mic_ch];
        let sys_pause = &sys_sil_5s[..4 * in_rate as usize * sys_ch];
        wall_ms += 4_000;
        feed_bench_block(
            mic_pause,
            &mut mic_rs,
            &mut mic_vad,
            wall_ms,
            &mut scratch,
            &mut raw_wasapi_bytes,
            &mut pcm_16k_all_bytes,
            &mut vad_pcm_bytes,
            &mut speech_ms_sent,
            &mut silence_ms_gated,
            &mut all_voiced_frames,
            &mut all_chunks,
        );
        feed_bench_block(
            sys_pause,
            &mut sys_rs,
            &mut sys_vad,
            wall_ms,
            &mut scratch,
            &mut raw_wasapi_bytes,
            &mut pcm_16k_all_bytes,
            &mut vad_pcm_bytes,
            &mut speech_ms_sent,
            &mut silence_ms_gated,
            &mut all_voiced_frames,
            &mut all_chunks,
        );
    }

    if let Some(c) = mic_vad.flush() {
        all_chunks.push(c);
    }
    if let Some(c) = sys_vad.flush() {
        all_chunks.push(c);
    }
    let dsp_vad_ms = dsp_t0.elapsed().as_secs_f64() * 1000.0;

    // Benchmark pure-Rust FLAC compression on all VAD speech chunks
    let flac_t0 = Instant::now();
    for chunk in &all_chunks {
        if let Ok(flac) = encode_flac_16k_mono(&chunk.samples_i16) {
            flac_upload_bytes += flac.len() as u64;
        }
    }
    let flac_encode_ms = flac_t0.elapsed().as_secs_f64() * 1000.0;

    // Benchmark G.711 μ-law encoding on all voiced streaming frames
    let mulaw_t0 = Instant::now();
    for frame in &all_voiced_frames {
        let encoded = encode_mulaw(frame);
        mulaw_upload_bytes += encoded.len() as u64;
    }
    let mulaw_encode_ms = mulaw_t0.elapsed().as_secs_f64() * 1000.0;

    // Benchmark pure-Rust online acoustic speaker diarization on remote System chunks
    let diar_t0 = Instant::now();
    let mut remote_speakers = std::collections::BTreeSet::new();
    for chunk in &all_chunks {
        if chunk.channel == AudioChannel::System {
            let sp = sys_diarizer.identify(&chunk.samples_f32);
            remote_speakers.insert(sp);
        }
    }
    let diarize_ms = diar_t0.elapsed().as_secs_f64() * 1000.0;

    let total_pipeline_wall_ms = total_t0.elapsed().as_secs_f64() * 1000.0;
    let realtime_speed_factor = (meeting_secs as f64 * 1000.0) / total_pipeline_wall_ms.max(0.001);

    let total_channel_ms = speech_ms_sent + silence_ms_gated;
    let silence_gated_pct = if total_channel_ms > 0 {
        (silence_ms_gated as f64 / total_channel_ms as f64) * 100.0
    } else {
        0.0
    };

    let flac_total_compression_ratio =
        raw_wasapi_bytes as f64 / flac_upload_bytes.max(1) as f64;
    let flac_bandwidth_saved_pct = (raw_wasapi_bytes.saturating_sub(flac_upload_bytes) as f64
        / raw_wasapi_bytes.max(1) as f64)
        * 100.0;

    let mulaw_total_compression_ratio =
        raw_wasapi_bytes as f64 / mulaw_upload_bytes.max(1) as f64;
    let mulaw_bandwidth_saved_pct = (raw_wasapi_bytes.saturating_sub(mulaw_upload_bytes) as f64
        / raw_wasapi_bytes.max(1) as f64)
        * 100.0;

    // Scale 5-minute dual-channel meeting to 1-hour meeting (x12)
    // Naive dual-channel app bills 2 channels x 60 min = 120 channel-minutes per 1-hour meeting.
    // Our VAD-gated app bills only `speech_ms_sent * 12 / 60_000` minutes!
    let scale_to_hr = 3600.0 / meeting_secs as f64;
    let billed_mins_per_hr = (speech_ms_sent as f64 / 60_000.0) * scale_to_hr;
    let naive_mins_per_hr = (total_channel_ms as f64 / 60_000.0) * scale_to_hr;

    let groq_rate = ProviderKind::Groq.cost_per_minute_usd("whisper-large-v3-turbo");
    let dg_rate = ProviderKind::Deepgram.cost_per_minute_usd("nova-3");
    let oai_rate = ProviderKind::OpenAI.cost_per_minute_usd("gpt-4o-mini-transcribe");

    // Benchmark pure-Rust BM25 Cross-Meeting Memory Vault retrieval across 500 entries
    let mut bench_vault = MemoryVault::default();
    for i in 0..500usize {
        bench_vault.add_entry(
            match i % 4 {
                0 => MemoryKind::Person,
                1 => MemoryKind::Decision,
                2 => MemoryKind::ActionItem,
                _ => MemoryKind::Fact,
            },
            format!("Topic {}", i),
            format!(
                "Meeting note {} discussing audio compression FLAC pricing Groq launch roadmap Alex Maya",
                i
            ),
            None,
            None,
        );
    }
    let mem_t0 = Instant::now();
    let _hits = bench_vault.retrieve_relevant("FLAC compression pricing Groq launch Alex", 12);
    let memory_bm25_500_query_ms = mem_t0.elapsed().as_secs_f64() * 1000.0;

    BenchmarkReport {
        simulated_meeting_secs: meeting_secs,
        total_pipeline_wall_ms,
        realtime_speed_factor,
        dsp_vad_ms,
        flac_encode_ms,
        mulaw_encode_ms,
        diarize_ms,
        raw_wasapi_bytes,
        pcm_16k_all_bytes,
        vad_pcm_bytes,
        flac_upload_bytes,
        mulaw_upload_bytes,
        flac_total_compression_ratio,
        flac_bandwidth_saved_pct,
        mulaw_total_compression_ratio,
        mulaw_bandwidth_saved_pct,
        total_channel_ms,
        speech_ms_sent,
        silence_ms_gated,
        silence_gated_pct,
        chunks_emitted: all_chunks.len(),
        speakers_detected_remote: remote_speakers.len(),
        process_rss_mb: current_process_rss_mb(),
        memory_bm25_500_query_ms,
        groq_optimized_usd_hr: billed_mins_per_hr * groq_rate,
        groq_naive_usd_hr: naive_mins_per_hr * groq_rate,
        deepgram_optimized_usd_hr: billed_mins_per_hr * dg_rate,
        deepgram_naive_usd_hr: naive_mins_per_hr * dg_rate,
        openai_mini_optimized_usd_hr: billed_mins_per_hr * oai_rate,
        openai_mini_naive_usd_hr: naive_mins_per_hr * oai_rate,
    }
}

#[allow(clippy::too_many_arguments)]
fn feed_bench_block(
    interleaved: &[f32],
    resampler: &mut MonoResampler,
    vad: &mut SmartVadChunker,
    wall_ms: u64,
    scratch: &mut Vec<f32>,
    raw_wasapi_bytes: &mut u64,
    pcm_16k_all_bytes: &mut u64,
    vad_pcm_bytes: &mut u64,
    speech_ms_sent: &mut u64,
    silence_ms_gated: &mut u64,
    all_voiced_frames: &mut Vec<Vec<i16>>,
    all_chunks: &mut Vec<crate::audio::vad::SpeechChunk>,
) {
    *raw_wasapi_bytes += (interleaved.len() * 4) as u64;
    scratch.clear();
    resampler.process_interleaved_f32(interleaved, scratch);
    *pcm_16k_all_bytes += (scratch.len() * 2) as u64;

    for out in vad.push_samples(scratch, wall_ms, false) {
        *speech_ms_sent += out.speech_ms_delta;
        *silence_ms_gated += out.silence_ms_delta;
        if let Some(frame_i16) = out.voiced_frame_i16 {
            *vad_pcm_bytes += (frame_i16.len() * 2) as u64;
            all_voiced_frames.push(frame_i16);
        }
        if let Some(chunk) = out.completed_chunk {
            all_chunks.push(chunk);
        }
    }
}

pub fn render_benchmark_markdown(r: &BenchmarkReport) -> String {
    let mb = |b: u64| b as f64 / (1024.0 * 1024.0);
    format!(
        r#"# Waffle audio pipeline benchmark

A simulated {mins}-minute meeting: 4-channel 48 kHz microphone, 2-channel 48 kHz speakers, three synthetic voices.

| Measure | Result |
|---|---:|
| Total processing time | {wall:.0} ms ({rt:.0}x real time) |
| Resampling and silence detection | {dsp:.0} ms |
| FLAC encoding | {flac_ms:.0} ms |
| u-law encoding | {mulaw_ms:.0} ms |
| Telling speakers apart | {diar:.0} ms |
| Raw audio captured | {raw:.1} MB |
| Audio uploaded as FLAC (Groq, OpenAI) | {flac:.1} MB |
| Audio uploaded as u-law (Deepgram) | {mulaw:.1} MB |
| Silence skipped | {sil:.0}% |
| Searching 500 memories | {mem:.1} ms |
"#,
        mins = r.simulated_meeting_secs / 60,
        wall = r.total_pipeline_wall_ms,
        rt = r.realtime_speed_factor,
        dsp = r.dsp_vad_ms,
        flac_ms = r.flac_encode_ms,
        mulaw_ms = r.mulaw_encode_ms,
        diar = r.diarize_ms,
        raw = mb(r.raw_wasapi_bytes),
        flac = mb(r.flac_upload_bytes),
        mulaw = mb(r.mulaw_upload_bytes),
        sil = r.silence_gated_pct,
        mem = r.memory_bm25_500_query_ms,
    )
}
