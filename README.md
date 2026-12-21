<p align="center">
  <img src="assets/waffle-logo.svg" width="96" height="96" alt="Waffle Logo">
</p>

<h1 align="center">Waffle</h1>
<p align="center"><strong>Capture the waffle. Keep the good bits.</strong></p>
<p align="center">
  A lightweight (~10 MB), open-source, 100% pure-Rust Windows meeting recorder, real-time transcriber, plugin hub &amp; AI memory workspace.<br/>
  No meeting bots. BYOK cloud OR downloadable local Whisper/llama.cpp plugins. Connect your Claude, Codex &amp; Google Antigravity plans.
</p>

---

## Key Features

- **Downloadable Local AI Plugins (Opt-in, Zero Bloat):** Keep `waffle.exe` tiny (~10 MB) and download optional plugins on demand right inside the **Plugins & Local Models** tab:
  - **Local Speech-to-Text:** `whisper.cpp` Windows x64 runtime + Whisper Tiny / Base / Small / Large-v3-Turbo (Q5, 99 languages) for 100% offline transcription.
  - **Local AI Summaries:** `llama.cpp` Windows CPU x64 runtime + Qwen 2.5 1.5B / 3B Instruct GGUF models, plus auto-detected **Ollama** & **LM Studio** connectors.
- **T3-Code-Style Connected Subscriptions + BYOK AI Summaries & Q&A:**
  - **Connected Plan Subscriptions (Zero Extra API Cost):** Auto-detects and bridges your existing **Claude Code (`claude`)**, **OpenAI Codex (`codex`)**, **Google Antigravity (`agy`)**, and **Gemini CLI (`gemini`)** subscriptions directly!
  - **BYOK Cloud LLM APIs:** Groq (`llama-3.3-70b-versatile`), OpenAI (`gpt-4o-mini`), Anthropic (`claude-sonnet-4-6`), Google Gemini (`gemini-2.5-flash`), or any Custom OpenAI-compatible endpoint.
  - **Templates + Cross-Meeting Q&A:** Granola-style Enhanced Notes, Executive Brief, Action Items & Owners, Engineering Decisions, Customer Discovery, and Ask across one meeting or your entire library.
- **Transparent Cross-Meeting Memory Vault (`memory.json`):** Automatically extracts **People**, **Decisions**, **Action Items**, and **Facts** into a local JSON vault and retrieves relevant context via pure-Rust BM25 in **<1 ms** across all providers (plus optional `--add-dir` workspace sharing with Connected Plan CLIs).
- **Background System Tray + Floating Mini Recorder Pop-up:** Click the Waffle tray icon anytime for a lightweight, always-on-top voice recorder bar (`Record / Play / Pause / Stop & Save`) without stealing focus from your call.
- **Native Mic + Own Speakers Capture + Real Speaker Names:** Windows WASAPI loopback + mic capture, two-stage echo deduplication (RMS ducking + ±1.5s text overlap filter), WASAPI mic-session auto-detect/auto-stop, and zero-permission Windows UI Automation speaker naming for Zoom, Teams, and Google Meet.
- **Microsoft Teams-Style Calendar + `.ics` Sync:** Work Week, Full Week, Month, and Start–End Date views with Google Calendar / Outlook / Teams `.ics` feed sync.

## Quick Start

```powershell
# Run unit tests (echo dedup, ICS parser, UIA speaker extraction, BM25 memory vault)
cargo test

# Build optimized standalone native Windows executable (~10 MB)
cargo build --release

# Launch Full Waffle Dashboard (minimizes to Windows System Tray on close)
.\target\release\waffle.exe

# Launch directly into the floating Mini Recorder Pop-up
.\target\release\waffle.exe --mini

# Inspect auto-detected Connected Plans (Claude / Codex / Antigravity / Ollama / LM Studio)
.\target\release\waffle.exe --providers

# Run the reproducible 5-minute dual-channel + Memory BM25 benchmark vs Yogurt & SaaS apps
.\target\release\waffle.exe --benchmark
```

## Benchmarks vs. Yogurt & Commercial Apps

See [BENCHMARKS.md](BENCHMARKS.md) for measured throughput, compression ratios, memory footprint, BM25 retrieval speed, and 30 hr/month cost comparisons against **FrigadeHQ/yogurt**, **Granola**, **Otter.ai**, and **Fireflies.ai**.
