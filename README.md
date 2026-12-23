<p align="center">
  <img src="docs/media/banner.png" alt="Waffle. Capture the waffle, keep the good bits. Meeting notes that stay on your own PC. Free and open source, for Windows 11.">
</p>

<p align="center">
  <strong>Waffle records your meetings, writes down who said what, and turns it into notes.</strong><br/>
  It runs on your own computer. No bot joins the call, there is no account, and it is free.
</p>

<p align="center">
  <a href="https://github.com/ricauts/waffle/releases/latest"><strong>Download for Windows 11</strong></a> &nbsp;|&nbsp;
  <a href="#install">Install</a> &nbsp;|&nbsp;
  <a href="#what-it-does">What it does</a> &nbsp;|&nbsp;
  <a href="#the-numbers">The numbers</a> &nbsp;|&nbsp;
  <a href="#next-to-other-apps">Next to other apps</a>
</p>

https://github.com/user-attachments/assets/fb5bbb68-7eb2-4a1a-8518-99cdca4ba154

## Why Waffle

- **Private by default.** With a speech model on your PC, the audio never leaves it.
- **Light.** One 12 MB program that uses less than 100 MB of memory and opens in 0.21 seconds.
- **Any AI, or none.** Use a plan you already pay for, an API key, or a model that runs on your PC with no internet.

## Install

Open **PowerShell** and run:

```powershell
irm https://raw.githubusercontent.com/ricauts/waffle/main/install.ps1 | iex
```

No administrator rights are needed. Or download `waffle-windows-x64.exe` from [Releases](https://github.com/ricauts/waffle/releases/latest) and open it.

The first time it opens, Waffle asks for four things:

1. **Your language.** The app is available in English, Spanish, Portuguese and French.
2. **The languages you speak in meetings.** Pick as many as you like.
3. **A speech model.** Waffle recommends one that knows your languages and downloads it. For 14 languages you choose between a fast one and a more accurate one.
4. **An AI for summaries, if you want one.** You can skip this.

Then press **Record**. Waffle checks for new versions when it opens, and updates when you click the update button.

## What it does

<table>
<tr>
<td width="50%"><img src="docs/media/feature-live.webp" alt="Live transcript with cards for each speaker"><br/><strong>Writes it down as you talk.</strong> It records your microphone and your computer's sound, from any meeting app or a conversation in the room. The language is detected phrase by phrase, so one meeting can mix two.</td>
<td width="50%"><img src="docs/media/feature-names.webp" alt="Waffle asks: Is this Maya? Yes or No"><br/><strong>Knows who spoke.</strong> It tells voices apart even when several people share one microphone, and picks up names that Zoom, Teams and Google Meet show on screen. If you turn on voice memory, it also suggests who is speaking in later meetings.</td>
</tr>
<tr>
<td><img src="docs/media/feature-notes.webp" alt="A summary with decisions and next steps"><br/><strong>Writes the notes.</strong> Stop the recording to get a title, the decisions and the next steps. Edit them, copy them, or have them written again with another template, model or language.</td>
<td><img src="docs/media/feature-ask.webp" alt="A question about past meetings, answered with links to them"><br/><strong>Answers questions.</strong> Ask about every meeting, or attach the ones you want. Each answer links to the meetings it came from.</td>
</tr>
<tr>
<td><img src="docs/media/feature-calendar.webp" alt="A week in the calendar"><br/><strong>Shows your week.</strong> Bring in your Google, Outlook or Teams calendar with an <code>.ics</code> link.</td>
<td><img src="docs/media/feature-memory.webp" alt="People, decisions and tasks that Waffle remembers"><br/><strong>Remembers what matters.</strong> People, decisions and tasks from past meetings go into a file you can read and edit.</td>
</tr>
<tr>
<td><img src="docs/media/feature-ai.webp" alt="A list of AI models marked as newest"><br/><strong>Works with the AI you like.</strong> Claude, GPT, Gemini and hundreds more. The list comes from each service, so the newest models are always there.</td>
<td><img src="docs/media/feature-offline.webp" alt="Speech models that run on the PC"><br/><strong>Works offline.</strong> Speech, summaries and answers can all run on your PC. Compare models in Settings, or search Hugging Face for more.</td>
</tr>
</table>

There is more:

- **A small glass bar** floats above your other windows with record, pause and stop. Hide it and it keeps recording.
- **Transcribe again.** Run an old meeting through a better model, or in another language, in the background.
- **Light and dark**, in four languages.

## The numbers

Everything here was measured on one laptop in December 2026. [BENCHMARKS.md](BENCHMARKS.md) has every result, the method and its limits.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/chart-apps-dark.png">
  <img src="docs/media/chart-apps-light.png" alt="Memory: Waffle 93 to 98 MB, Granola 390 to 420 MB, Yogurt 501 to 514 MB. Time to open: Waffle 0.21 s, Granola 1.35 to 2.1 s, Yogurt 1.15 s. Size on disk: Waffle 12 MB, Granola 478 MB, Yogurt 1,147 MB.">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/chart-accuracy-dark.png">
  <img src="docs/media/chart-accuracy-light.png" alt="Wrong words per 100 in Spanish conversation. Cloud: MAI-Transcribe 6.3, ElevenLabs 6.7, Google Chirp 7.1, Gemini 7.3, Cohere 7.6, Voxtral 7.8, GPT Transcribe 8.8, AssemblyAI 9.0. On your PC: Cohere Transcribe 2 7.7, Parakeet Ultra 8.0, Cohere Transcribe 2 Nano 8.4, Qwen3-ASR 9.5, Whisper Large v3 Turbo 9.9.">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/chart-speed-dark.png">
  <img src="docs/media/chart-speed-light.png" alt="Seconds to write down a 12-second phrase: Parakeet Ultra 0.37, Cohere Transcribe 2 Nano 0.43, Cohere Transcribe 2 1.05, Qwen3-ASR 0.6B 1.23, Qwen3-ASR 1.7B 1.78, Whisper Large v3 Turbo 3.21, Whisper Large v3 4.85.">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/chart-speakers-dark.png">
  <img src="docs/media/chart-speakers-light.png" alt="Speaking time given to the right person: Waffle 0.7 94.5%, with names while people speak 91.1%, Waffle 0.6 47.1%.">
</picture>

## Next to other apps

| | Waffle | Granola | Otter | Fathom | Fireflies |
|---|---|---|---|---|---|
| **Free plan** | Everything | 30 days of history | 300 minutes a month | Unlimited recordings | Yes, with limits |
| **Cheapest paid plan**, per person, billed monthly | None | $14 | $16.99 | $19 | See its page |
| **Records on Windows without a bot** | Yes | Yes | Yes, with its desktop app | Not yet | Yes, with its app or extension |
| **Where speech becomes text** | Your PC, or a cloud service if you choose one | Online | Online | Online | Online |
| **Meetings without internet** | Yes | Not mentioned | Not mentioned | Not mentioned | Not mentioned |
| **Languages** | About 100, depending on the model | 31 | 17 | 7 | More than 100 |
| **Open source** | Yes, MIT | No | No | No | No |

From each maker's own pages in December 2026: Granola [pricing](https://www.granola.ai/pricing) and [security](https://www.granola.ai/security), Otter [pricing](https://otter.ai/pricing) and [desktop app](https://otter.ai/integrations/desktop), Fathom [pricing](https://fathom.ai/pricing), [recording without a bot](https://fathom.ai/features/bot-free-capture) and [languages](https://fathom.ai/features/language-support), Fireflies [pricing](https://fireflies.ai/pricing). Prices change, so check before you decide.

Those services do things Waffle does not, such as Mac and phone apps and shared team workspaces. Waffle is for one person on a Windows PC who wants to keep their meetings to themselves.

## Speech models

| Model | Best for | Download | 12 s of speech | Memory |
|---|---|---:|---:|---:|
| **Cohere Transcribe 2** | Recommended for accuracy: 14 languages | 1.4 GB | 1.1 s | 1.6 GB |
| **Cohere Transcribe 2 Nano** | Recommended for speed: 14 languages, a few more mistakes | 528 MB | 0.4 s | 785 MB |
| Parakeet Ultra | 25 European languages | 486 MB | 0.4 s | 1.0 GB |
| Qwen3-ASR 0.6B | 30 languages, many Asian | 850 MB | 1.2 s | 1.4 GB |
| Whisper Large v3 Turbo | About 100 languages | 620 MB | 3.2 s | 0.8 GB |

Qwen3-ASR 1.7B, Whisper Large v3 and the smaller Whisper models are there too. Times are for a laptop processor.

If you prefer the cloud, add your own key for Groq, Deepgram, OpenAI or any compatible service.

## AI for summaries

- **A plan you already have**: Claude, ChatGPT or Google. Click it, and Waffle installs the provider's own app if it is missing and opens your browser to sign in. No terminal needed.
- **An API key** for OpenRouter, Anthropic, OpenAI, Gemini or Groq.
- **On your computer**, with a model Waffle downloads (Gemma 4 E2B or Qwen 3.5 2B), Ollama or LM Studio.

Waffle asks each service for its models, so the list shows the newest ones with their version. Names marked **newest** move to the next version by themselves when it comes out.

## Your meetings in Claude, ChatGPT and other AI apps

Ask the AI app you already use, "What did we decide in my last meeting?", and it looks in Waffle for the answer.

Waffle offers this during setup, or once after you update. It lists Claude, Claude Code, ChatGPT / Codex and Google Antigravity if they are on your PC. Click **Connect** next to one, and Waffle tells you if that app must be opened again. You can do the same later in **Settings → AI**.

For Cursor, LM Studio and most other AI apps, open **Another app** there and copy the text into the app's MCP settings.

The app can search and read your meetings and Waffle's memory. It cannot change anything, and Waffle does not have to be open. It works with apps on your computer, not with websites such as chatgpt.com.

It is off until you connect an app. What an app reads is sent to the company behind that app, so connect only the ones you trust with your meetings. Turning the switch off stops all of them at once.

You can also search from a terminal, with or without this setting: `waffle.exe --search budget`.

## Your data

Recordings, transcripts, settings and models stay in `%LOCALAPPDATA%\Waffle`. With a speech model on your computer, audio never leaves it. Text goes to an AI only if you connect one that runs online or let an AI app read your meetings, and audio is uploaded only if you choose a cloud speech service. Waffle has no server of its own and collects no usage data. It goes online to check for updates, to download the models you pick, to read the public list of models from OpenRouter, and to read your calendar if you add its link.

Audio recordings are deleted after 7 days, and transcripts are kept. You can change the 7 days in Settings.

### Voice memory is your choice

Voice memory is off until you turn it on in **Settings → Speech**. A voiceprint is a set of numbers that describes a voice. Waffle keeps it encrypted on your PC, for your Windows user only, and never sends it anywhere. It only suggests a name, and you confirm it. In **Memory** you can forget one voice or all of them.

A voiceprint identifies a person, and many countries treat it as sensitive data. Only remember the voice of people who have agreed, and tell people when you record a meeting.

## Uninstall

Use **Windows Settings → Apps → Installed apps → Waffle**, or run:

```powershell
irm https://raw.githubusercontent.com/ricauts/waffle/main/uninstall.ps1 | iex
```

Your meetings are kept unless you pass `-PurgeData`. If you connected AI apps, disconnect them in **Settings → AI** first.

## Build from source

You need Rust on Windows.

```powershell
cargo test
cargo build --release
.\target\release\waffle.exe --install     # also starts Waffle with Windows; add --no-startup to skip that
.\target\release\waffle.exe --benchmark
.\target\release\waffle.exe --help
```

Waffle is written in Rust. Its window uses WebView2, which comes with Windows 11, so there is no Electron or Node.js. Speech runs in [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp) or [whisper.cpp](https://github.com/ggml-org/whisper.cpp), downloaded when needed.

## License

[MIT](LICENSE). Each speech model has its own license, shown in the app. The music in the film and the waffle pictures were made with AI tools.
