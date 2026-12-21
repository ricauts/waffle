//! Unified AI Intelligence Engine for Waffle (T3 Code-style Provider Hub).
//!
//! Supports three modes seamlessly:
//! 1. **Connected Plan Subscriptions** (zero API key needed):
//!    - Claude Code (`claude -p`)
//!    - OpenAI Codex (`codex exec`)
//!    - Google Antigravity (`agy --print`)
//!    - Google Gemini CLI (`gemini`)
//! 2. **Bring Your Own Key (BYOK) Cloud LLM APIs**:
//!    - Groq (`llama-3.3-70b-versatile`), OpenAI (`gpt-4o-mini`), Anthropic (`claude-sonnet-4-6`),
//!      Google Gemini (`gemini-2.5-flash`), or Custom OpenAI-compatible URL.
//! 3. **100% Local AI Models**:
//!    - Downloaded `llama.cpp` plugin (`plugins/llama-cpp/llama-cli.exe` + GGUF model)
//!    - Ollama (`127.0.0.1:11434`) & LM Studio (`127.0.0.1:1234`)

use crate::memory::{parse_extracted_memories, MemoryVault};
use crate::models::{AiProviderKind, AppConfig, Meeting, SummaryTemplate};
use crate::plugins::{find_llama_cli_exe, local_model_path, which_in_path};
use crate::storage::{meetings_root, render_raw_transcript};
use anyhow::{anyhow, Result};
use serde::Deserialize;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct ConnectedProviderStatus {
    pub kind: AiProviderKind,
    pub detected: bool,
    pub detail: String,
    pub path_or_url: Option<String>,
}

/// Probe locally installed subscription CLIs & local AI runtimes (fast, zero network lag).
pub fn probe_connected_providers(config: &AppConfig) -> Vec<ConnectedProviderStatus> {
    let mut list = Vec::new();

    // 1. Claude Code Subscription
    let claude = which_in_path("claude");
    list.push(ConnectedProviderStatus {
        kind: AiProviderKind::ClaudeSubscription,
        detected: claude.is_some(),
        detail: if claude.is_some() {
            "Connected (uses your Claude Pro/Max plan)".into()
        } else {
            "Not found on PATH (install Claude Code CLI)".into()
        },
        path_or_url: claude.map(|p| p.display().to_string()),
    });

    // 2. OpenAI Codex Subscription
    let codex = which_in_path("codex");
    list.push(ConnectedProviderStatus {
        kind: AiProviderKind::CodexSubscription,
        detected: codex.is_some(),
        detail: if codex.is_some() {
            "Connected (uses your ChatGPT / Codex plan)".into()
        } else {
            "Not found on PATH (install OpenAI Codex CLI)".into()
        },
        path_or_url: codex.map(|p| p.display().to_string()),
    });

    // 3. Google Antigravity Subscription
    let agy = which_in_path("agy");
    list.push(ConnectedProviderStatus {
        kind: AiProviderKind::AntigravitySubscription,
        detected: agy.is_some(),
        detail: if agy.is_some() {
            "Connected (uses your Google Antigravity plan)".into()
        } else {
            "Not found on PATH (install Antigravity CLI)".into()
        },
        path_or_url: agy.map(|p| p.display().to_string()),
    });

    // 4. Gemini CLI
    let gemini = which_in_path("gemini");
    list.push(ConnectedProviderStatus {
        kind: AiProviderKind::GeminiCliSubscription,
        detected: gemini.is_some(),
        detail: if gemini.is_some() {
            "Connected (uses Gemini CLI plan)".into()
        } else {
            "Not found on PATH".into()
        },
        path_or_url: gemini.map(|p| p.display().to_string()),
    });

    // 5. Local llama.cpp plugin
    let llama = find_llama_cli_exe();
    list.push(ConnectedProviderStatus {
        kind: AiProviderKind::LocalLlamaCpp,
        detected: llama.is_some(),
        detail: if llama.is_some() {
            "Plugin installed (100% offline GGUF inference)".into()
        } else {
            "Not installed — download in Plugins tab".into()
        },
        path_or_url: llama.map(|p| p.display().to_string()),
    });

    // 6. Ollama / LM Studio local endpoints (TCP quick check, 40ms timeout)
    let ollama_ok = tcp_local_alive(&config.ollama_url, 11434);
    list.push(ConnectedProviderStatus {
        kind: AiProviderKind::OllamaLocal,
        detected: ollama_ok,
        detail: if ollama_ok {
            format!("Running at {}", config.ollama_url)
        } else {
            "Offline (start Ollama to connect)".into()
        },
        path_or_url: Some(config.ollama_url.clone()),
    });

    let lms_ok = tcp_local_alive(&config.lm_studio_url, 1234);
    list.push(ConnectedProviderStatus {
        kind: AiProviderKind::LmStudioLocal,
        detected: lms_ok,
        detail: if lms_ok {
            format!("Running at {}", config.lm_studio_url)
        } else {
            "Offline (start LM Studio local server)".into()
        },
        path_or_url: Some(config.lm_studio_url.clone()),
    });

    list
}

fn tcp_local_alive(url: &str, default_port: u16) -> bool {
    let port = url
        .rsplit(':')
        .next()
        .and_then(|s| s.split('/').next())
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(default_port);
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(45)).is_ok()
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct AiTaskResult {
    pub output_markdown: String,
    pub extracted_raw: String,
    pub provider_label: String,
    pub latency_ms: u64,
    pub meeting_id: Option<String>,
    pub meeting_title: Option<String>,
    pub is_summary: bool,
}

/// Build a Granola-style structured summary prompt that blends user notes, transcript & memory.
pub fn build_summary_prompt(
    meeting: &Meeting,
    template: SummaryTemplate,
    memory_context: &str,
    extract_memory: bool,
) -> (String, String) {
    let system = "You are Waffle's meeting intelligence assistant. Be concise, factual, and grounded ONLY in the transcript, user notes, and memory context provided. Never invent decisions or attendees that weren't mentioned.".to_string();

    let template_instructions = match template {
        SummaryTemplate::CleanNotesEnhance => {
            "Enhance the user's manual notes into clean Granola-style meeting notes: preserve their priorities, expand brief bullets with concrete details from the transcript, then add clear sections: **Overview**, **Key Discussion Points**, **Decisions**, and **Action Items (with owners)**."
        }
        SummaryTemplate::ExecutiveBrief => {
            "Write a crisp Executive Brief with: **TL;DR (2-3 sentences)**, **Key Outcomes & Decisions**, **Risks / Open Questions**, and **Next Steps**."
        }
        SummaryTemplate::ActionItemsAndOwners => {
            "Extract every commitment, follow-up, and next step into a Markdown checklist grouped by owner (`- [ ] **Owner**: task (deadline/context)`), followed by **Blocking Questions**."
        }
        SummaryTemplate::EngineeringDecisions => {
            "Produce a technical engineering memo: **Architecture & Decisions**, **Trade-offs Discussed**, **Benchmarks / Numbers Mentioned**, **Open Bugs / Risks**, and **Engineering Action Items**."
        }
        SummaryTemplate::CustomerDiscovery => {
            "Produce a Customer Discovery brief: **Customer Pain Points (with direct quotes)**, **Current Workflow & Competitors Mentioned**, **Feature Requests**, **Objections / Pricing Signals**, and **Follow-up Actions**."
        }
    };

    let raw_transcript = render_raw_transcript(meeting, true);
    let transcript_excerpt: String = raw_transcript.chars().take(28_000).collect();

    let mut user = format!(
        "## Task\n{}\n\n## Meeting Metadata\n- Title: {}\n- Date: {}\n",
        template_instructions,
        meeting.title,
        meeting.created_at.format("%Y-%m-%d %H:%M")
    );

    if !memory_context.trim().is_empty() {
        user.push_str("\n## Prior Memory & Related Meetings Context\n");
        user.push_str(memory_context);
    }

    if !meeting.notes_markdown.trim().is_empty() {
        user.push_str("\n## User's Manual Notes (High Priority Anchors)\n");
        user.push_str(meeting.notes_markdown.trim());
        user.push('\n');
    }

    user.push_str("\n## Raw Transcript\n");
    if transcript_excerpt.trim().is_empty() {
        user.push_str("(No speech segments recorded — synthesize from user notes.)\n");
    } else {
        user.push_str(&transcript_excerpt);
    }

    if extract_memory {
        user.push_str(
            "\n\n## Memory Extraction (Append at the very end)\n\
After the Markdown summary, emit up to 6 durable facts/people/decisions/action items worth remembering in future meetings using EXACTLY this one-line format (no code fences around them):\n\
[MEMORY|Person|Name|Role or key context]\n\
[MEMORY|Decision|Topic|What was decided]\n\
[MEMORY|Action|Owner|Concrete follow-up task]\n\
[MEMORY|Fact|Subject|Important project fact, metric, or terminology]\n",
        );
    }

    (system, user)
}

/// Build a Q&A prompt over either the current meeting or the entire meeting library + memory vault.
pub fn build_ask_prompt(
    question: &str,
    current_meeting: Option<&Meeting>,
    all_meetings: &[Meeting],
    vault: &MemoryVault,
    ask_all_meetings: bool,
) -> (String, String) {
    let system = "You are Waffle's meeting Q&A assistant. Answer clearly and directly using the provided meeting transcripts and memory vault. Always cite the meeting title and date when referencing facts.".to_string();

    let mut user = format!("## Question\n{}\n\n", question.trim());

    let mem_ctx = vault.build_context_block(
        question,
        all_meetings,
        if ask_all_meetings {
            None
        } else {
            current_meeting.map(|m| m.id.as_str())
        },
    );
    if !mem_ctx.trim().is_empty() {
        user.push_str("## Relevant Memory & Related Meetings\n");
        user.push_str(&mem_ctx);
        user.push('\n');
    }

    if ask_all_meetings {
        user.push_str("## Recent Meetings Library\n");
        for m in all_meetings.iter().take(10) {
            user.push_str(&format!(
                "\n### {} ({})\n",
                m.title,
                m.created_at.format("%Y-%m-%d %H:%M")
            ));
            if !m.ai_summary.trim().is_empty() {
                let s: String = m.ai_summary.chars().take(1800).collect();
                user.push_str(&s);
                user.push('\n');
            } else {
                let raw = render_raw_transcript(m, true);
                let s: String = raw.chars().take(1800).collect();
                user.push_str(&s);
                user.push('\n');
            }
        }
    } else if let Some(m) = current_meeting {
        user.push_str(&format!(
            "## Current Meeting: {} ({})\n",
            m.title,
            m.created_at.format("%Y-%m-%d %H:%M")
        ));
        if !m.notes_markdown.trim().is_empty() {
            user.push_str("### User Notes\n");
            user.push_str(&m.notes_markdown);
            user.push('\n');
        }
        user.push_str("### Transcript\n");
        let raw = render_raw_transcript(m, true);
        let excerpt: String = raw.chars().take(28_000).collect();
        user.push_str(&excerpt);
    }

    (system, user)
}

/// Strip trailing `[MEMORY|...]` lines from display markdown while returning both clean text & raw output.
pub fn strip_memory_tags_for_display(raw: &str) -> String {
    raw.lines()
        .filter(|l| !l.trim().trim_start_matches('-').trim().starts_with("[MEMORY|"))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

/// Apply extracted `[MEMORY|...]` entries from an AI response directly into the local `MemoryVault`.
pub fn apply_memories_from_ai_output(
    raw: &str,
    vault: &mut MemoryVault,
    meeting_id: Option<String>,
    meeting_title: Option<String>,
) -> usize {
    parse_extracted_memories(raw, vault, meeting_id, meeting_title)
}

/// Execute an AI prompt using whichever provider the user chose (Subscription CLI, BYOK API, or Local LLM).
pub async fn run_ai_completion(
    config: &AppConfig,
    system_prompt: &str,
    user_prompt: &str,
) -> Result<(String, u64)> {
    let t0 = Instant::now();
    let model = config.active_ai_model();

    let text = match config.ai_provider {
        AiProviderKind::ClaudeSubscription => {
            let sys = system_prompt.to_string();
            let usr = user_prompt.to_string();
            let share_dir = config.share_meetings_dir_with_plan_cli;
            tokio::task::spawn_blocking(move || {
                run_claude_cli(&model, &sys, &usr, share_dir)
            })
            .await??
        }
        AiProviderKind::CodexSubscription => {
            let full = format!("{}\n\n{}", system_prompt, user_prompt);
            tokio::task::spawn_blocking(move || run_codex_cli(&model, &full)).await??
        }
        AiProviderKind::AntigravitySubscription => {
            let full = format!("{}\n\n{}", system_prompt, user_prompt);
            let share_dir = config.share_meetings_dir_with_plan_cli;
            tokio::task::spawn_blocking(move || run_agy_cli(&model, &full, share_dir)).await??
        }
        AiProviderKind::GeminiCliSubscription => {
            let full = format!("{}\n\n{}", system_prompt, user_prompt);
            tokio::task::spawn_blocking(move || run_gemini_cli(&model, &full)).await??
        }
        AiProviderKind::OpenRouterApi => {
            let key = config.active_ai_api_key();
            if key.is_empty() {
                return Err(anyhow!(
                    "OpenRouter API key is not set — add your sk-or-... key in Settings"
                ));
            }
            call_openrouter_chat(&key, &model, system_prompt, user_prompt).await?
        }
        AiProviderKind::OpenAiApi => {
            let key = config.active_ai_api_key();
            if key.is_empty() {
                return Err(anyhow!("OpenAI API key is not set (add it in AI Providers / Settings)"));
            }
            call_openai_chat(
                "https://api.openai.com/v1/chat/completions",
                &key,
                &model,
                system_prompt,
                user_prompt,
            )
            .await?
        }
        AiProviderKind::GroqLlmApi => {
            let key = config.active_ai_api_key();
            if key.is_empty() {
                return Err(anyhow!("Groq API key is not set (add it in Settings)"));
            }
            call_openai_chat(
                "https://api.groq.com/openai/v1/chat/completions",
                &key,
                &model,
                system_prompt,
                user_prompt,
            )
            .await?
        }
        AiProviderKind::CustomOpenAiLlm => {
            let key = config.active_ai_api_key();
            call_openai_chat(
                config.custom_llm_url.trim(),
                &key,
                &model,
                system_prompt,
                user_prompt,
            )
            .await?
        }
        AiProviderKind::AnthropicApi => {
            let key = config.active_ai_api_key();
            if key.is_empty() {
                return Err(anyhow!("Anthropic API key is not set (add it in AI Providers / Settings)"));
            }
            call_anthropic_messages(&key, &model, system_prompt, user_prompt).await?
        }
        AiProviderKind::GeminiApi => {
            let key = config.active_ai_api_key();
            if key.is_empty() {
                return Err(anyhow!("Gemini API key is not set (add it in AI Providers / Settings)"));
            }
            call_gemini_api(&key, &model, system_prompt, user_prompt).await?
        }
        AiProviderKind::LocalLlamaCpp => {
            let full = format!(
                "<|im_start|>system\n{}<|im_end|>\n<|im_start|>user\n{}<|im_end|>\n<|im_start|>assistant\n",
                system_prompt, user_prompt
            );
            tokio::task::spawn_blocking(move || run_local_llama_cpp(&model, &full)).await??
        }
        AiProviderKind::OllamaLocal => {
            call_ollama_chat(&config.ollama_url, &model, system_prompt, user_prompt).await?
        }
        AiProviderKind::LmStudioLocal => {
            let url = format!(
                "{}/v1/chat/completions",
                config.lm_studio_url.trim_end_matches('/')
            );
            call_openai_chat(&url, "lm-studio", &model, system_prompt, user_prompt).await?
        }
    };

    Ok((text.trim().to_string(), t0.elapsed().as_millis() as u64))
}

// ============================================================================
// Connected Subscription CLI Bridges (Claude, Codex, Antigravity, Gemini CLI)
// ============================================================================

fn run_cli_with_stdin(exe: &PathBuf, args: &[String], stdin_text: &str) -> Result<String> {
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().map_err(|e| anyhow!("Failed to launch {}: {}", exe.display(), e))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(stdin_text.as_bytes())?;
    }
    let output = child.wait_with_output()?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if !output.status.success() {
        return Err(anyhow!(
            "{} exited with {}: {}",
            exe.file_name().and_then(|s| s.to_str()).unwrap_or("cli"),
            output.status,
            if stderr.is_empty() { &stdout } else { &stderr }
        ));
    }
    if stdout.is_empty() {
        return Err(anyhow!("CLI returned empty output (stderr: {})", stderr));
    }
    Ok(stdout)
}

fn run_claude_cli(model: &str, system: &str, user: &str, share_dir: bool) -> Result<String> {
    let exe = which_in_path("claude")
        .ok_or_else(|| anyhow!("Claude Code CLI (`claude`) not found on PATH"))?;
    let mut args = vec![
        "-p".to_string(),
        "--output-format".to_string(),
        "text".to_string(),
        "--system-prompt".to_string(),
        system.to_string(),
    ];
    if !model.trim().is_empty() {
        args.push("--model".to_string());
        args.push(model.trim().to_string());
    }
    if share_dir {
        let dir = meetings_root();
        if dir.exists() {
            args.push("--add-dir".to_string());
            args.push(dir.display().to_string());
        }
    }
    run_cli_with_stdin(&exe, &args, user)
}

fn run_codex_cli(model: &str, full_prompt: &str) -> Result<String> {
    let exe = which_in_path("codex")
        .ok_or_else(|| anyhow!("OpenAI Codex CLI (`codex`) not found on PATH"))?;
    let out_file = std::env::temp_dir().join(format!(
        "waffle_codex_{}.txt",
        uuid::Uuid::new_v4()
    ));
    let mut args = vec![
        "exec".to_string(),
        "--skip-git-repo-check".to_string(),
        "--sandbox".to_string(),
        "read-only".to_string(),
        "-o".to_string(),
        out_file.display().to_string(),
    ];
    if !model.trim().is_empty() {
        args.push("-m".to_string());
        args.push(model.trim().to_string());
    }
    args.push("-".to_string());

    let stdout_res = run_cli_with_stdin(&exe, &args, full_prompt);
    let file_text = std::fs::read_to_string(&out_file).ok();
    let _ = std::fs::remove_file(&out_file);

    if let Some(txt) = file_text {
        if !txt.trim().is_empty() {
            return Ok(txt.trim().to_string());
        }
    }
    stdout_res
}

fn run_agy_cli(model: &str, full_prompt: &str, share_dir: bool) -> Result<String> {
    let exe = which_in_path("agy")
        .ok_or_else(|| anyhow!("Google Antigravity CLI (`agy`) not found on PATH"))?;
    let mut args = vec![
        "--print".to_string(),
        "--output-format".to_string(),
        "text".to_string(),
        "--sandbox".to_string(),
    ];
    if !model.trim().is_empty() {
        args.push("--model".to_string());
        args.push(model.trim().to_string());
    }
    if share_dir {
        let dir = meetings_root();
        if dir.exists() {
            args.push("--add-dir".to_string());
            args.push(dir.display().to_string());
        }
    }
    run_cli_with_stdin(&exe, &args, full_prompt)
}

fn run_gemini_cli(model: &str, full_prompt: &str) -> Result<String> {
    let exe = which_in_path("gemini")
        .ok_or_else(|| anyhow!("Gemini CLI (`gemini`) not found on PATH"))?;
    let mut args = Vec::new();
    if !model.trim().is_empty() {
        args.push("-m".to_string());
        args.push(model.trim().to_string());
    }
    run_cli_with_stdin(&exe, &args, full_prompt)
}

fn run_local_llama_cpp(model_filename: &str, prompt: &str) -> Result<String> {
    let exe = find_llama_cli_exe().ok_or_else(|| {
        anyhow!("llama.cpp plugin not installed — click Download in the Plugins tab first")
    })?;
    let model_path = local_model_path(model_filename);
    if !model_path.exists() {
        return Err(anyhow!(
            "Local GGUF model '{}' not found — download it in the Plugins tab first",
            model_filename
        ));
    }

    let prompt_file = std::env::temp_dir().join(format!(
        "waffle_llama_prompt_{}.txt",
        uuid::Uuid::new_v4()
    ));
    std::fs::write(&prompt_file, prompt)?;

    let threads = (std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        / 2)
    .clamp(2, 12);

    let args = vec![
        "-m".to_string(),
        model_path.display().to_string(),
        "-f".to_string(),
        prompt_file.display().to_string(),
        "-t".to_string(),
        threads.to_string(),
        "-c".to_string(),
        "4096".to_string(),
        "-n".to_string(),
        "900".to_string(),
        "--temp".to_string(),
        "0.2".to_string(),
        "--no-display-prompt".to_string(),
        "-no-cnv".to_string(),
    ];

    let res = run_cli_with_stdin(&exe, &args, "");
    let _ = std::fs::remove_file(&prompt_file);
    res
}

// ============================================================================
// BYOK Cloud LLM & Local HTTP Connectors (OpenAI, Groq, Anthropic, Gemini, Ollama)
// ============================================================================

#[derive(Deserialize)]
struct OpenAiChatResp {
    choices: Vec<OpenAiChoice>,
}

#[derive(Deserialize)]
struct OpenAiChoice {
    message: OpenAiMsg,
}

#[derive(Deserialize)]
struct OpenAiMsg {
    content: String,
}

async fn call_openrouter_chat(
    api_key: &str,
    model: &str,
    system: &str,
    user: &str,
) -> Result<String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(90))
        .build()?;

    let body = serde_json::json!({
        "model": model,
        "temperature": 0.2,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": user}
        ]
    });

    let resp = client
        .post("https://openrouter.ai/api/v1/chat/completions")
        .bearer_auth(api_key)
        .header("HTTP-Referer", "https://github.com/ricauts/waffle")
        .header("X-Title", "Waffle Meeting Notes")
        .json(&body)
        .send()
        .await?;

    let status = resp.status();
    if !status.is_success() {
        let txt = resp.text().await.unwrap_or_default();
        return Err(anyhow!("OpenRouter HTTP {}: {}", status.as_u16(), txt));
    }
    let parsed: OpenAiChatResp = resp.json().await?;
    parsed
        .choices
        .into_iter()
        .next()
        .map(|c| c.message.content)
        .ok_or_else(|| anyhow!("Empty OpenRouter response"))
}

#[derive(Debug, Clone, serde::Serialize, Deserialize)]
pub struct ModelOption {
    pub id: String,
    pub name: String,
    pub pricing: String,
}

#[derive(Deserialize)]
struct OpenRouterModelsResp {
    data: Vec<OpenRouterModelItem>,
}

#[derive(Deserialize)]
struct OpenRouterModelItem {
    id: String,
    name: Option<String>,
    pricing: Option<OpenRouterPricing>,
}

#[derive(Deserialize)]
struct OpenRouterPricing {
    prompt: Option<String>,
}

/// Fetch live OpenRouter model catalog (with curated popular models sorted to top).
pub async fn fetch_openrouter_models(api_key: &str) -> Result<Vec<ModelOption>> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()?;
    let mut req = client.get("https://openrouter.ai/api/v1/models");
    if !api_key.trim().is_empty() {
        req = req.bearer_auth(api_key.trim());
    }
    let resp = req.send().await?.error_for_status()?;
    let parsed: OpenRouterModelsResp = resp.json().await?;

    let mut out: Vec<ModelOption> = parsed
        .data
        .into_iter()
        .map(|m| {
            let price_str = m
                .pricing
                .and_then(|p| p.prompt)
                .and_then(|s| s.parse::<f64>().ok())
                .map(|per_tok| format!("${:.2}/1M", per_tok * 1_000_000.0))
                .unwrap_or_default();
            ModelOption {
                name: m.name.unwrap_or_else(|| m.id.clone()),
                id: m.id,
                pricing: price_str,
            }
        })
        .collect();

    // Put top meeting-summary favorites first for instant selection
    let favorites = [
        "anthropic/claude-sonnet-4",
        "anthropic/claude-haiku-4",
        "openai/gpt-4o-mini",
        "openai/gpt-4.1-mini",
        "google/gemini-2.5-flash",
        "google/gemini-2.5-pro",
        "deepseek/deepseek-chat",
        "meta-llama/llama-3.3-70b-instruct",
    ];
    out.sort_by_key(|m| {
        favorites
            .iter()
            .position(|f| m.id.starts_with(f))
            .unwrap_or(999)
    });
    Ok(out)
}

async fn call_openai_chat(
    url: &str,
    api_key: &str,
    model: &str,
    system: &str,
    user: &str,
) -> Result<String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(90))
        .build()?;

    let body = serde_json::json!({
        "model": model,
        "temperature": 0.2,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": user}
        ]
    });

    let mut req = client.post(url).json(&body);
    if !api_key.is_empty() {
        req = req.bearer_auth(api_key);
    }

    let resp = req.send().await?;
    let status = resp.status();
    if !status.is_success() {
        let txt = resp.text().await.unwrap_or_default();
        return Err(anyhow!("LLM HTTP {}: {}", status.as_u16(), txt));
    }
    let parsed: OpenAiChatResp = resp.json().await?;
    parsed
        .choices
        .into_iter()
        .next()
        .map(|c| c.message.content)
        .ok_or_else(|| anyhow!("Empty LLM response"))
}

#[derive(Deserialize)]
struct AnthropicResp {
    content: Vec<AnthropicBlock>,
}

#[derive(Deserialize)]
struct AnthropicBlock {
    text: Option<String>,
}

async fn call_anthropic_messages(
    api_key: &str,
    model: &str,
    system: &str,
    user: &str,
) -> Result<String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(90))
        .build()?;

    let body = serde_json::json!({
        "model": model,
        "max_tokens": 2048,
        "system": system,
        "messages": [
            {"role": "user", "content": user}
        ]
    });

    let resp = client
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", api_key)
        .header("anthropic-version", "2023-06-01")
        .json(&body)
        .send()
        .await?;

    let status = resp.status();
    if !status.is_success() {
        let txt = resp.text().await.unwrap_or_default();
        return Err(anyhow!("Anthropic HTTP {}: {}", status.as_u16(), txt));
    }
    let parsed: AnthropicResp = resp.json().await?;
    let combined: String = parsed
        .content
        .into_iter()
        .filter_map(|b| b.text)
        .collect::<Vec<_>>()
        .join("\n");
    Ok(combined)
}

#[derive(Deserialize)]
struct GeminiResp {
    candidates: Option<Vec<GeminiCandidate>>,
}

#[derive(Deserialize)]
struct GeminiCandidate {
    content: Option<GeminiContent>,
}

#[derive(Deserialize)]
struct GeminiContent {
    parts: Option<Vec<GeminiPart>>,
}

#[derive(Deserialize)]
struct GeminiPart {
    text: Option<String>,
}

async fn call_gemini_api(
    api_key: &str,
    model: &str,
    system: &str,
    user: &str,
) -> Result<String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(90))
        .build()?;

    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
        urlencoding::encode(model),
        urlencoding::encode(api_key)
    );
    let body = serde_json::json!({
        "system_instruction": { "parts": [{ "text": system }] },
        "contents": [{ "role": "user", "parts": [{ "text": user }] }]
    });

    let resp = client.post(&url).json(&body).send().await?;
    let status = resp.status();
    if !status.is_success() {
        let txt = resp.text().await.unwrap_or_default();
        return Err(anyhow!("Gemini HTTP {}: {}", status.as_u16(), txt));
    }
    let parsed: GeminiResp = resp.json().await?;
    let out = parsed
        .candidates
        .unwrap_or_default()
        .into_iter()
        .filter_map(|c| c.content)
        .flat_map(|c| c.parts.unwrap_or_default())
        .filter_map(|p| p.text)
        .collect::<Vec<_>>()
        .join("\n");
    if out.is_empty() {
        return Err(anyhow!("Empty Gemini API response"));
    }
    Ok(out)
}

#[derive(Deserialize)]
struct OllamaResp {
    message: Option<OpenAiMsg>,
}

async fn call_ollama_chat(
    base_url: &str,
    model: &str,
    system: &str,
    user: &str,
) -> Result<String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(120))
        .build()?;
    let url = format!("{}/api/chat", base_url.trim_end_matches('/'));
    let body = serde_json::json!({
        "model": model,
        "stream": false,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": user}
        ]
    });
    let resp = client.post(&url).json(&body).send().await?;
    let status = resp.status();
    if !status.is_success() {
        let txt = resp.text().await.unwrap_or_default();
        return Err(anyhow!("Ollama HTTP {}: {}", status.as_u16(), txt));
    }
    let parsed: OllamaResp = resp.json().await?;
    parsed
        .message
        .map(|m| m.content)
        .ok_or_else(|| anyhow!("Empty Ollama response"))
}
