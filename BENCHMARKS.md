# Waffle (Pure Rust) — Performance & Cost Benchmarks

> Measured directly on this machine (`cargo run --release -- --benchmark`) using a simulated **5-minute dual-channel Windows meeting** (48kHz 4-ch Mic + 48kHz 2-ch WASAPI System Loopback, 3 speakers, realistic conversational turn-taking & pauses).

## 1. Local Pipeline Throughput & Compression (Measured)

| Pipeline Stage | Size / Metric | Notes |
|---|---:|---|
| Raw Windows WASAPI Capture (4ch Mic + 2ch Loopback, 48kHz f32) | **329.59 MB** | Unoptimized raw audio streams |
| Downmixed & Resampled (16kHz 16-bit Mono PCM) | **18.31 MB** | 36x reduction before VAD/codec |
| After Adaptive Speech-Band VAD Gating | **8.78 MB** | **54.4% silence dropped** (273.6s speech vs 600.0s channel-time) |
| **Pure-Rust Lossless FLAC Upload (Groq / OpenAI)** | **4.64 MB** | **71.1x total reduction (98.59% bandwidth saved)** |
| **G.711 μ-law Live WebSocket Upload (Deepgram)** | **4.39 MB** | **75.1x total reduction (98.67% bandwidth saved)** |
| Total Local CPU Processing Time (for 5 min meeting) | **833.6 ms** | **360x faster than real-time** (DSP+VAD: 116.6ms, FLAC: 136.0ms, μ-law: 31.4ms, Diarizer: 549.6ms) |
| Remote Speakers Separated Locally (Zero API Cost) | **2 distinct voices** | Pure-Rust 16-dim acoustic voiceprint clustering |
| Measured Process Working-Set RAM (RSS) | **86.6 MB** | Native Rust binary (no Electron / Chromium / Python) |

---

## 2. Real-World Cost & Footprint Comparison vs. Other Meeting Apps

*Scenario: Active knowledge worker recording **30 hours of meetings per month** (1.5 hrs/workday). Published 2026 subscription & API rates.*

| App / Setup | Architecture | Bot-Free Capture | Local RAM Footprint | Effective Cost / Hour | Cost for 30 hrs/mo | Silence Gating & Compression |
|---|---|---|---:|---:|---:|---|
| **Waffle + Groq Turbo (BYOK)** | Native Pure Rust (`egui`) | Yes (WASAPI) | **~87 MB** (measured) | **$0.0365/hr** | **$1.09/mo** | VAD (54% gated) + Lossless FLAC (71x) |
| **Waffle + OpenAI Mini (BYOK)** | Native Pure Rust (`egui`) | Yes (WASAPI) | **~87 MB** (measured) | **$0.1642/hr** | **$4.92/mo** | VAD (54% gated) + Lossless FLAC (71x) |
| **Waffle + Deepgram Nova-3 (BYOK)** | Native Pure Rust (`egui`) | Yes (WASAPI) | **~87 MB** (measured) | **$0.2627/hr** | **$7.88/mo** | VAD KeepAlive + 16kHz μ-law (75x) + Native Diarization |
| *Unoptimized Dual-Channel Groq (No VAD)* | Raw dual-stream | Yes | Varies | $0.0800/hr | $2.40/mo | None (pays for 120 channel-min/hr) |
| *Unoptimized Dual-Channel Deepgram (No VAD)* | Raw dual-stream | Yes | Varies | $0.5760/hr | $17.28/mo | None (pays for 120 channel-min/hr) |
| **Granola Business** | Desktop app | Yes | ~150–350 MB | ~$0.47/hr (at 30h) | **$14.00/mo** | Managed cloud (30-day cap on Free) |
| **Otter.ai Pro** | Web / Electron + Bot | Bot joins calls | ~200–400 MB | ~$0.85/hr (20h cap) | **$16.99/mo** | Capped at 1,200 min/mo (20 hrs) |
| **Fireflies.ai Pro** | Cloud Bot + Desktop | Bot joins calls | ~150–250 MB | ~$0.60/hr (at 30h) | **$18.00/mo** | Storage-capped tiers; bot joins calls |

---

## 3. Why This Pipeline Is Faster & Cheaper

1. **Dual-Channel VAD Silence Gating (54.4% reduction):** In a 2-channel call, when you talk the system loopback is quiet, and when others talk your mic is quiet. Gating silence per-channel with a 240ms pre-roll ring buffer preserves every syllable while cutting billed API audio minutes by more than half.
2. **Lossless Speech FLAC & G.711 μ-law Compression:** Compressing 16kHz mono speech chunks with pure-Rust `flacenc` shrinks uploads to **4.64 MB per 5-minute meeting** (vs 329.59 MB raw capture), speeding up HTTP round-trips dramatically on normal Wi-Fi without degrading Whisper word error rate. For Deepgram Live WebSockets, 16kHz μ-law halves wire bandwidth with **0ms encoding latency**.
3. **Zero-Cost Local Speaker Attribution:** Hardware channel separation (`Mic = You`, `System = Others`) + cross-channel echo ducking + pure-Rust acoustic voiceprint clustering attributes speakers locally without paying extra diarization fees on Groq/OpenAI.
4. **Native Pure Rust Binary:** Running at **360x real-time** DSP throughput means audio capture, resampling, VAD, and FLAC encoding consume **<0.2% CPU** alongside Zoom, Teams, or Google Meet.
