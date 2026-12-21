<p align="center">
  <img src="assets/waffle-logo.svg" width="96" height="96" alt="Waffle Logo">
</p>

<h1 align="center">Waffle</h1>
<p align="center"><strong>Capture the waffle. Keep the good bits.</strong></p>
<p align="center">
  A lightweight, open-source, 100% pure-Rust Windows meeting recorder &amp; BYOK real-time transcriber.<br/>
  No meeting bots. Native mic + speakers capture. Real speaker names. Teams-style transcript calendar.
</p>

---

## Key Features

- **Background System Tray + Floating Mini Recorder Pop-up:** Runs silently in the Windows notification tray. Click the Waffle icon anytime to pop up the lightweight always-on-top Mini Recorder (`Record / Play / Pause / Stop & Save`) without stealing focus from your call, or expand to the full Waffle Dashboard.
- **Native Mic + Own Speakers Capture (Zero Meeting Bots):** Windows WASAPI microphone + speaker loopback capture (`cpal`) with dual-stage echo suppression (energy ducking + ±1.5s text-level overlap deduplication so laptop speakers never create ghost duplicates).
- **WASAPI Mic-Session Auto-Detect, Auto-Stop & Keep-Awake:** Detects when Zoom, Microsoft Teams, Google Meet, Slack Huddle, Webex, or Discord opens the Windows microphone (`IAudioSessionManager2`), pops up the Mini Recorder without stealing focus, keeps Windows awake during calls, and automatically stops & saves when the call ends.
- **Real Speaker Names (Windows UI Automation):** Reads active speaker indicators from Zoom, Microsoft Teams, and Google Meet via zero-permission `IUIAutomation` (with 750ms UI lag compensation) to label transcripts with real participant names, falling back seamlessly to Waffle's zero-cost pure-Rust 16-dim acoustic speaker diarizer.
- **Bring Your Own Key (BYOK) — Ultra-Optimized for Cost & Speed:**
  - **Groq** (`whisper-large-v3-turbo`, `$0.04/hr`) — Adaptive speech-band VAD + pure-Rust lossless **FLAC** (**98.59% bandwidth saved**, **~$1.09/mo** for 30 hrs/mo).
  - **Deepgram** (`nova-3` / `nova-2`) — Real-time WebSocket streaming using **16kHz G.711 μ-law** + `KeepAlive` silence suppression + native `diarize=true`.
  - **OpenAI** (`gpt-4o-mini-transcribe` / `whisper-1`) — VAD-gated lossless **FLAC** chunks.
  - **Custom OpenAI-Compatible Endpoint** or **Demo / Dry-Run Mode** (no key required).
- **Microsoft Teams-Style Calendar + `.ics` Calendar Sync:** Browse recorded transcripts by Work Week, Full Week, Month, or Start–End Date range. Paste any Google Calendar, Outlook, or Teams `.ics` link (or load a local `.ics` file) to see scheduled meetings, auto-title recordings, and click any block to take notes or inspect transcripts.
- **Clean Local Documents (Future-AI Ready):** Every meeting saves automatically under `meetings/<date>_<slug>/` as `meeting.md`, `raw_transcript.txt`, `transcript.json`, and optional `audio/mixed.wav`.

## Quick Start

```powershell
# Build optimized native Windows executable
cargo build --release

# Launch Full Waffle Dashboard (runs in Windows System Tray on close)
.\target\release\waffle.exe

# Launch directly into the floating Mini Recorder Pop-up
.\target\release\waffle.exe --mini

# Run unit tests (echo dedup, ICS parser, UIA speaker extraction)
cargo test

# Run the reproducible 5-minute dual-channel benchmark
.\target\release\waffle.exe --benchmark

# Probe detected Windows microphones & speaker loopbacks
.\target\release\waffle.exe --devices
```

## Benchmarks

See [BENCHMARKS.md](BENCHMARKS.md) for measured numbers on this machine (**549x real-time** pure-Rust DSP/VAD/FLAC throughput, **98.59% bandwidth reduction**, **54.4% silence gated**, and **$1.09/mo for 30 hrs/mo** on Groq Turbo vs **$14–$18/mo** SaaS apps).
