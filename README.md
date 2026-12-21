<p align="center">
  <img src="assets/waffle-logo.svg" width="96" height="96" alt="Waffle Logo">
</p>

<h1 align="center">Waffle</h1>
<p align="center"><strong>Capture the waffle. Keep the good bits.</strong></p>
<p align="center">
  A tiny (~7 MB), open-source, 100% pure-Rust Windows 11 meeting recorder, real-time transcriber, plugin hub &amp; AI memory workspace.<br/>
  No Electron. No Node.js. No meeting bots. Built-in 1-click auto-updates.
</p>

---

## Install on Windows (10 Seconds, No Admin Required)

### Option 1 — One-Line PowerShell Install (Recommended)

Open **PowerShell** and run:

```powershell
irm https://raw.githubusercontent.com/ricauts/waffle/main/install.ps1 | iex
```

This automatically:
- Installs `waffle.exe` into `%LOCALAPPDATA%\Programs\Waffle\`
- Adds **Waffle** to your **Start Menu**, **Desktop**, and **Windows Add/Remove Programs**
- Enables optional **Launch silently in System Tray at Windows Startup** (toggle anytime in Settings)
- Stores all transcripts, audio recordings, settings, and downloaded models cleanly in `%LOCALAPPDATA%\Waffle\`

### Option 2 — Direct Download

1. Download **`waffle-windows-x64.exe`** from [GitHub Releases](https://github.com/ricauts/waffle/releases/latest).
2. Double-click to run immediately (zero console window!), or click **Settings → App, Audio & Updates → Install to Start Menu & Desktop**.

### Automatic Updates

Waffle checks GitHub Releases automatically on launch. When a new version is published, click the green **`Update vX.Y.Z`** button in the top titlebar (or in **Settings → App, Audio & Updates**) to download, replace in-place, and relaunch with one click.

---

## Key Features

- **Modern Translucent Glass UI (Native Rust `tao` + Windows Edge WebView2 + Win11 Acrylic/Mica):**
  - Clean Warm Paper Light & Smoked Slate Dark themes with a floating **Translucent Glass Mini Recorder** popover (`Record / Pause / Stop & Save` + live 20 Hz dual-channel waveform).
  - Single-instance lock: launching Waffle while it's running in the tray wakes your existing window cleanly.
- **1-Click Offline Whisper OR Ultra-Cheap BYOK Cloud STT:**
  - **Free 100% Offline:** Download `whisper.cpp` + Whisper Tiny/Base/Small/Large-v3-Turbo right inside Waffle (1-click **Quick Setup** on first launch).
  - **BYOK Cloud:** Groq (`whisper-large-v3-turbo`, ~$0.01/hr after VAD silence gating), Deepgram Nova-3 live WebSocket streaming, OpenAI, or Custom OpenAI-compatible endpoints.
- **OpenRouter (300+ Models) + Connected Plan Subscriptions + Local LLMs:**
  - **OpenRouter:** Built-in API key + live searchable model catalog with per-1M token pricing.
  - **Connected Plan Subscriptions (Zero Extra API Cost):** Auto-detects **Claude Code (`claude`)**, **OpenAI Codex (`codex`)**, **Google Antigravity (`agy`)**, and **Gemini CLI (`gemini`)**.
  - **Local AI Summaries:** Downloadable `llama.cpp` + Qwen 2.5 GGUF models, plus auto-detected **Ollama** & **LM Studio**.
- **Transparent Cross-Meeting Memory Vault (`memory.json`):** Extracts **People**, **Decisions**, **Action Items**, and **Facts** and retrieves relevant context via pure-Rust BM25 in **<1 ms**.
- **Native Mic + Own Speakers Capture + Real Speaker Names:** Windows WASAPI loopback + mic capture, two-stage echo deduplication, WASAPI mic-session auto-detect/auto-stop, and zero-permission Windows UI Automation speaker naming for Zoom, Teams, and Google Meet.
- **Microsoft Teams-Style Calendar + `.ics` Sync:** Work Week, Full Week, Month, and Start–End Date views with Google Calendar / Outlook / Teams `.ics` feed sync.

## Uninstall

Uninstall anytime from **Windows Settings → Apps → Installed Apps → Waffle**, or run:

```powershell
irm https://raw.githubusercontent.com/ricauts/waffle/main/uninstall.ps1 | iex
```

*(Your saved transcripts & recordings in `%LOCALAPPDATA%\Waffle` are preserved unless you pass `-PurgeData`.)*

## Build From Source (Rust Developers)

```powershell
# Run unit tests
cargo test

# Build optimized standalone native Windows executable (~7 MB, embedded icon, no console window)
cargo build --release

# Install locally to Start Menu, Desktop & Windows Startup
.\target\release\waffle.exe --install

# Inspect connected AI plans / audio devices / run benchmarks
.\target\release\waffle.exe --providers
.\target\release\waffle.exe --devices
.\target\release\waffle.exe --benchmark
```

## Benchmarks vs. Yogurt & Commercial Apps

See [BENCHMARKS.md](BENCHMARKS.md) for measured throughput, compression ratios, memory footprint, BM25 retrieval speed, and 30 hr/month cost comparisons against **FrigadeHQ/yogurt**, **Granola**, **Otter.ai**, and **Fireflies.ai**.
