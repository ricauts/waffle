# Waffle benchmarks

Measured in December 2026 on one laptop: AMD Ryzen AI 9 HX 370 (12 cores), Radeon 890M graphics, 31 GB of memory, Windows 11 Pro. Other computers will give other numbers. In the app, **Settings → Speech** has a test button that times each model you have downloaded on your own computer.

## Speech models

Each model transcribed about 5 minutes of recorded speech per language, one phrase at a time, the way Waffle uses it in a meeting. The language was left on automatic.

- **Time** is for a 12-second phrase. Waffle waits for a pause, then shows the phrase after about this long.
- **Memory** is the peak of the speech process, model file included. It comes on top of the app itself. Task Manager's Memory column shows far less, because it leaves out the model file: about 140 to 230 MB for Cohere Transcribe 2 while it writes.
- **Wrong words** are per 100 spoken. Lower is better.

### On the processor (what Waffle uses by default)

| Model | Download | Time | Memory | English | Spanish | Portuguese | French |
|---|---:|---:|---:|---:|---:|---:|---:|
| **Cohere Transcribe 2 Nano** | 528 MB | 0.43 s | 785 MB | 5.1 | 3.5 | 5.3 | 5.3 |
| Parakeet Ultra | 486 MB | 0.37 s | 1,011 MB | 6.1 | 3.2 | 4.6 | 4.6 |
| Qwen3-ASR 0.6B | 850 MB | 1.23 s | 1,422 MB | 4.9 | 5.4 | 7.8 | 8.3 |
| Whisper Large v3 Turbo | 620 MB | 3.21 s | 769 MB | 6.5 | 4.4 | 6.9 | 7.1 |
| Cohere Transcribe 2 | 1.4 GB | 1.05 s | 1,649 MB | 3.1 | 2.9 | 3.2 | 4.0 |
| Qwen3-ASR 1.7B | 1.3 GB | 1.78 s | 1,880 MB | 4.2 | 2.7 | 14.2 | 6.0 |
| Whisper Large v3 | 1.2 GB | 4.85 s | 1,558 MB | 4.4 | 4.1 | 5.9 | 8.8 |

Whisper Base, the previous balanced choice, took 1.31 s in the older engine and got 9.9, 11.6, 11.9 and 23.5 words wrong.

### On the graphics chip (optional)

| Model | Time | Memory |
|---|---:|---:|
| Cohere Transcribe 2 Nano | 0.23 s | 1,208 MB |
| Qwen3-ASR 0.6B | 0.63 s | 1,992 MB |
| Cohere Transcribe 2 | 0.59 s | 2,002 MB |
| Qwen3-ASR 1.7B | 0.99 s | 2,364 MB |
| Whisper Large v3 Turbo | 1.24 s | 1,170 MB |
| Whisper Large v3 | 2.63 s | 1,835 MB |

Parakeet Ultra was measured there only in a larger version (Q8): 0.20 s and 1,325 MB.

### How Waffle recommends a model

It takes the first model on this list that knows every language you picked:

1. **Cohere Transcribe 2 Nano**: 14 languages, fast, and the least memory of the fast models.
2. **Parakeet Ultra**: 25 European languages.
3. **Qwen3-ASR 0.6B**: 30 languages, including Hindi, Thai and Indonesian.
4. **Whisper Large v3 Turbo**: about 100 languages, but slow without a graphics chip.

For the 14 languages of the first one, Waffle also recommends **Cohere Transcribe 2**. It had the lowest average error here, but takes about twice the time and memory. The fast one is chosen until you pick the other.

### Limits of this test

- Five minutes per language is a small sample. Differences under about one word per 100 may be chance.
- The recordings are people reading sentences aloud ([FLEURS](https://huggingface.co/datasets/google/fleurs)). Real meetings have more errors: see the next section.
- Only four languages were measured. For the others, Waffle relies on the languages each model's maker lists.

## Real conversation, next to cloud models

Speech that people transcribed by hand, sent one phrase at a time with the language set. The cloud models ran through OpenRouter on 22 December 2026. The number is wrong words per 100.

- **Spanish** is 14 minutes: radio interviews ([CIEMPIESS test](https://huggingface.co/datasets/ciempiess/ciempiess_test)) and sentences read by Colombian speakers ([Google](https://huggingface.co/datasets/ylacombe/google-colombian-spanish)).
- **Far microphone** is 7 minutes of English meetings recorded with one microphone in the room ([AMI](https://huggingface.co/datasets/edinburghcstr/ami)).

| Model | Runs | Spanish | Far microphone |
|---|---|---:|---:|
| MAI-Transcribe 2.5 | Cloud | 6.3 | 26.6 |
| ElevenLabs Scribe v3 | Cloud | 6.7 | 29.4 |
| Google Chirp 3 | Cloud | 7.1 | 26.1 |
| Gemini 3.5 Transcribe | Cloud | 7.3 | 25.3 |
| Cohere Transcribe 2 | Cloud | 7.6 | 23.1 |
| Cohere Transcribe 2 | **This computer** | 7.7 | 32.7 |
| Voxtral Small Transcribe 3.1 | Cloud | 7.8 | 25.2 |
| Parakeet Ultra | **This computer** | 8.0 | 23.6 |
| **Cohere Transcribe 2 Nano** | **This computer** | 8.4 | 25.4 |
| GPT Transcribe | Cloud | 8.8 | 28.1 |
| AssemblyAI Universal 3.6 Pro | Cloud | 9.0 | 27.2 |
| Qwen3-ASR 0.6B | **This computer** | 9.5 | 26.5 |
| Whisper Large v3 Turbo | **This computer** | 9.9 | 29.7 |
| Whisper Base | **This computer** | 19.6 | 40.7 |

Cohere Transcribe 2 lost about 10 points on the far microphone in a single phrase, where it wrote "to" about 130 times. Waffle now removes such loops. The table shows the models without that repair.

StepAudio 3 ASR Max was left out: it did not work properly in Spanish through OpenRouter.

## Telling voices apart

Six AMI meetings of 14 to 39 minutes, with four people around one microphone. "Right" is the share of speaking time given to the right person, and the error rate (DER) also counts missed speech and people talking at once.

| Mode | Right | DER | Names appear | Cost |
|---|---:|---:|---|---|
| **Steady** (default) | 94.5% | 26.4% | about 30 s after the words | 209 MB; 32 times faster than real time on the processor |
| Names while people speak | 91.1% | 29.7% | 1 to 4 s after the words | needs a graphics chip, or about 3 processor cores |
| Waffle 0.6 | 47.1% | 71.9% | at once | none |

### Remembering voices between meetings (optional, off by default)

Waffle learned six voices from two AMI meetings (four from one, two from the other), then looked at three later meetings.

| Later meeting | People it had learned | Right name suggested | Wrong names |
|---|---:|---:|---:|
| ES2004c | 4 | 4 | 0 |
| TS3003b | 2 | 1 | 0 |
| EN2002b, all strangers | 0 | none to find | 0 |

It says nothing when it is unsure, and a person always confirms the name. Three meetings is a small test. The comparison runs after the meeting, inside the app: its main process went from 31 MB to 52 MB, with a short peak of 507 MB while it read the audio.

## Offline AI

Gemma 4 E2B on the processor, with invented meetings:

| Task | Time | Memory |
|---|---:|---:|
| Answer a question in Ask | 7–13 s | 3.7 GB |
| Summarise about 10 minutes of talk | 8 s | 3.7 GB |
| Summarise 84 minutes of talk | about 4 min | 3.1 GB |

The memory is used only while it writes.

## The app

| | Memory | Opens in | Processor when idle |
|---|---:|---:|---:|
| Main window | 93–98 MB | 0.21 s (0.40 s the first time) | 0.2–0.7% of one core |
| Recorder bar | 63–68 MB | 0.22 s | 0.3–1.8% of one core |

The program is one 12.3 MB file. Memory is private working set, the figure Task Manager shows, added up over all of Waffle's processes. It covers 14 starts of the window and two of the bar, read 8 to 25 seconds after opening. 0.7.1 uses the same memory: 97 to 100 MB in three starts, next to 96 to 97 MB for 0.7.0 on the same day. 0.8.0 used 85 to 87 MB in four starts, next to 84 to 86 MB for 0.7.2 on the same day. Opening times are with the laptop plugged in. On battery the window took 0.23 to 0.33 s, and 0.8 s the first time. Recording one minute added about 11 MB, before the speech model.

### Answering other AI apps (optional, off by default)

An AI app starts its own small copy of Waffle and closes it when it is done. Measured with 500 invented one-hour meetings (67 MB of files):

| | |
|---|---:|
| Start and first reply | 0.3–0.4 s |
| Memory while waiting, before the first question | 1.1 MB |
| Memory while waiting, after questions | 4–39 MB |
| Memory for a moment while answering | up to 126 MB |
| List meetings | 0.2–0.6 s |
| Search every meeting | 0.7 s |
| Read one meeting, or the memory | 0.2–0.3 s |

Claude Code, Codex and Antigravity each found a decision and a next step in invented meetings this way.

### Next to other apps

Measured on the same laptop, idle and before any meeting:

| App | Version | Memory | Opens in | Size on disk |
|---|---|---:|---:|---:|
| **Waffle** | 0.7.0 | 93–98 MB | 0.21 s | 12 MB |
| Granola | 7.372 | 390–420 MB | 1.35–2.1 s | 478 MB |
| Yogurt | 0.3.123 | 501–514 MB | about 1.15 s | 1,147 MB |

Two starts each for Granola and Yogurt. This compares the apps at rest, not their transcription: Granola transcribes in the cloud, and Yogurt's size includes tools that Waffle downloads only when you choose them. Waffle's size leaves out the speech model and the WebView2 component that comes with Windows 11.

Prices, languages and other facts about Granola, Otter, Fathom and Fireflies are in the [README](README.md#next-to-other-apps), with a link to the page each came from.

## Audio processing

`waffle.exe --benchmark` runs a simulated 5-minute meeting (microphone and speakers, three synthetic voices) through the audio steps before transcription. Median of five runs:

| Measure | Result |
|---|---:|
| Processing time | 1.1 s, about 270 times faster than real time |
| Raw audio captured | 329.6 MB |
| Uploaded to Groq or OpenAI, if you use them | 4.7 MB |
| Uploaded to Deepgram, if you use it | 4.5 MB |
| Silence skipped | 54% |
| Searching 500 memories | under 3 ms |

The silence figure describes this simulated meeting. Yours will differ.

Memory search changed in 0.7.1. On battery, one after the other, 500 memories took 2.7 ms with it and 4.7 ms with 0.7.0. With 5,000 memories a search takes about 12 ms, and an hour of talk still sends the AI only the few that matter: about 3,000 characters.
