//! Connects the plans people already pay for (Claude, ChatGPT, Google) without a terminal: installs
//! the provider's own app if it is missing, has it open the browser to sign in, and waits.

use crate::models::AiProviderKind;
use crate::plugins::which_in_path;
use anyhow::{anyhow, Result};
use serde::Serialize;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How a plan is reached: the provider's app, its own installer for Windows, and its commands.
pub struct Plan {
    pub kind: AiProviderKind,
    pub command: &'static str,
    /// What the installer calls the app.
    pub app: &'static str,
    installer: &'static str,
    login: &'static [&'static str],
    /// Ends well only when someone is signed in. It answers from this computer, in about 0.2 s.
    status: &'static [&'static str],
}

pub const PLANS: [Plan; 4] = [
    Plan {
        kind: AiProviderKind::ClaudeSubscription,
        command: "claude",
        app: "Claude Code",
        installer: "https://claude.ai/install.ps1",
        login: &["auth", "login", "--claudeai"],
        status: &["auth", "status"],
    },
    Plan {
        kind: AiProviderKind::CodexSubscription,
        command: "codex",
        app: "Codex",
        installer: "https://chatgpt.com/codex/install.ps1",
        login: &["login"],
        status: &["login", "status"],
    },
    Plan {
        kind: AiProviderKind::AntigravitySubscription,
        command: "agy",
        app: "Antigravity",
        installer: "https://antigravity.google/cli/install.ps1",
        login: &["login"],
        status: &["login", "--status"],
    },
    // Older than Antigravity, and it can only sign in inside its own terminal screen.
    Plan { kind: AiProviderKind::GeminiCliSubscription, command: "gemini", app: "Gemini CLI", installer: "", login: &[], status: &[] },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanState {
    Missing,
    SignedOut,
    Ready,
}

/// What is happening while a plan is being connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Installing,
    Browser,
    Terminal,
}

/// Time to find the password, the second factor and the right account.
const SIGN_IN_TIME: Duration = Duration::from_secs(10 * 60);
const INSTALL_TIME: Duration = Duration::from_secs(10 * 60);

pub fn plan(kind: AiProviderKind) -> Option<&'static Plan> {
    PLANS.iter().find(|p| p.kind == kind)
}

pub(super) fn quiet(cmd: &mut Command) -> &mut Command {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.stdout(Stdio::null()).stderr(Stdio::null())
}

impl Plan {
    /// `ask` starts the provider's app to see whether someone is signed in; otherwise being there counts.
    pub fn state(&self, ask: bool) -> PlanState {
        let Some(exe) = which_in_path(self.command) else {
            return PlanState::Missing;
        };
        if !ask || self.status.is_empty() {
            return PlanState::Ready;
        }
        let asked = quiet(Command::new(exe).args(self.status)).stdin(Stdio::null()).spawn();
        match asked.map_err(Into::into).and_then(|child| finish(child, Duration::from_secs(15), &AtomicBool::new(false))) {
            Ok(true) => PlanState::Ready,
            Ok(false) => PlanState::SignedOut,
            Err(_) => PlanState::Ready, // it did not say, so the first question will tell
        }
    }
}

/// Waits for a program and says whether it ended well. Closes it when cancelled or out of time.
pub(super) fn finish(mut child: Child, limit: Duration, cancel: &AtomicBool) -> Result<bool> {
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status.success());
        }
        let late = started.elapsed() > limit;
        if late || cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(anyhow!(if late { "It took too long." } else { "Cancelled." }));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Installs the plan's app if needed and signs in. Call it from a blocking task. `on_stage` hears what the person should expect.
/// With `terminal`, signing in happens in a window of its own, for when the browser does not open.
pub fn connect(kind: AiProviderKind, terminal: bool, cancel: &AtomicBool, on_stage: impl Fn(Stage)) -> Result<()> {
    let plan = plan(kind).ok_or_else(|| anyhow!("{} has no plan to connect.", kind.label()))?;
    let mut exe = which_in_path(plan.command);
    if exe.is_none() {
        on_stage(Stage::Installing);
        install(plan, cancel)?;
        exe = which_in_path(plan.command);
        if plan.state(true) == PlanState::Ready {
            return Ok(()); // still signed in from an earlier installation
        }
    }
    let exe = exe.ok_or_else(|| anyhow!("{} was installed but cannot be found. Restart Waffle and try again.", kind.label()))?;
    let child = if terminal || plan.login.is_empty() {
        on_stage(Stage::Terminal);
        in_terminal(&exe, plan.login)?
    } else {
        on_stage(Stage::Browser);
        // Its input stays open: it also accepts a code there, and would give up if it were closed.
        quiet(Command::new(&exe).args(plan.login)).stdin(Stdio::piped()).spawn()?
    };
    let signed_in = finish(child, SIGN_IN_TIME, cancel)?;
    // A terminal can be closed at any point, so what counts is the state it leaves.
    let ready = if plan.status.is_empty() { true } else { signed_in && plan.state(true) == PlanState::Ready };
    if ready || (terminal && plan.state(true) == PlanState::Ready) {
        return Ok(());
    }
    Err(anyhow!("The sign-in was not finished."))
}

/// Runs the provider's own installer, the one its website tells people to paste into PowerShell.
fn install(plan: &Plan, cancel: &AtomicBool) -> Result<()> {
    let name = plan.kind.label();
    if plan.installer.is_empty() {
        return Err(anyhow!("{name} is not installed."));
    }
    let download = async {
        let client = reqwest::Client::builder().timeout(Duration::from_secs(30)).build()?;
        client.get(plan.installer).send().await?.error_for_status()?.bytes().await
    };
    let script = tokio::runtime::Handle::current()
        .block_on(download)
        .map_err(|_| anyhow!("Could not download {name}. Check your internet connection."))?;
    let file = std::env::temp_dir().join(format!("waffle-install-{}.ps1", uuid::Uuid::new_v4()));
    // Windows PowerShell reads a script as UTF-8 only when it starts with this mark.
    std::fs::write(&file, [b"\xEF\xBB\xBF", script.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&script)].concat())?;
    let child = quiet(Command::new("powershell.exe").args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(&file))
        .env("CODEX_NON_INTERACTIVE", "1")
        .stdin(Stdio::null())
        .spawn();
    let done = child.map_err(Into::into).and_then(|child| finish(child, INSTALL_TIME, cancel));
    let _ = std::fs::remove_file(&file);
    done?;
    if which_in_path(plan.command).is_some() {
        return Ok(());
    }
    Err(anyhow!("{name} could not be installed."))
}

fn in_terminal(exe: &PathBuf, args: &[&str]) -> Result<Child> {
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-Command", &format!("& '{}' {}", exe.display().to_string().replace('\'', "''"), args.join(" "))]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        cmd.creation_flags(CREATE_NEW_CONSOLE);
    }
    Ok(cmd.spawn()?)
}

/// What went wrong, in words that say what to do, and whether signing in again would fix it.
pub fn explain(kind: AiProviderKind, error: &str) -> (String, bool) {
    let name = kind.label();
    let reason = error.rsplit_once("ERROR: ").map_or(error, |(_, reason)| reason);
    let detail: String = reason.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
    let lower = detail.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    let is_plan = plan(kind).is_some();
    if says(&["error sending request", "no answer", "enotfound", "dns error", "unable to connect"]) {
        let advice = if kind.runs_here() { "Check that it is running." } else { "Check your internet connection." };
        return (format!("Could not reach {name}. {advice}"), false);
    }
    if says(&["usage limit", "rate limit", "limit reached", "hit your limit", "quota", "429", "credit"]) {
        return (format!("{name} says you have reached a limit: {detail}"), false);
    }
    let refused = says(&[
        "log in", "logged in", "login", "sign in", "signed in", "authenticat", "unauthorized", "401", "credential", "oauth",
        "api key", "api_key",
    ]);
    if refused && is_plan {
        return (format!("{name} needs you to sign in again."), true);
    }
    if refused && !kind.runs_here() && !says(&["not set"]) {
        return (format!("{name} did not accept the API key. Check that it is complete and still active."), false);
    }
    (format!("{name} could not answer: {detail}"), false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use AiProviderKind::*;

    #[test]
    fn errors_say_what_to_do() {
        let (text, sign_in) = explain(ClaudeSubscription, "claude: Failed to authenticate: OAuth session expired and could not be refreshed");
        assert_eq!((text.as_str(), sign_in), ("Claude needs you to sign in again.", true));
        assert!(explain(CodexSubscription, "codex: ERROR: Not logged in").1);
        assert!(!explain(ClaudeSubscription, "claude: You've hit your limit, resets 3pm").1);
        assert!(!explain(ClaudeSubscription, "claude: the author of the meeting is unknown").1);
        let (text, sign_in) = explain(OpenAiApi, "HTTP 401: Incorrect API key provided");
        assert!(text.contains("did not accept the API key") && !sign_in);
        assert!(explain(OllamaLocal, "error sending request for url").0.contains("is running"));
    }

    #[test]
    fn waiting_ends_when_the_program_does_or_when_cancelled() {
        let run = |script: &str| quiet(Command::new("cmd").args(["/c", script])).stdin(Stdio::null()).spawn().unwrap();
        let go = AtomicBool::new(false);
        assert!(finish(run("exit 0"), SIGN_IN_TIME, &go).unwrap());
        assert!(!finish(run("exit 1"), SIGN_IN_TIME, &go).unwrap());
        assert!(finish(run("ping -n 20 127.0.0.1"), Duration::from_millis(200), &go).is_err());
        assert!(finish(run("ping -n 20 127.0.0.1"), SIGN_IN_TIME, &AtomicBool::new(true)).is_err());
    }
}
