//! Adds Waffle to the AI apps on this computer, so that they can read the meetings (see `mcp`).
//! Each app keeps its own list of such helpers; most have a command to change it.

use super::connect::{finish, quiet};
use crate::plugins::which_in_path;
use anyhow::{anyhow, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

/// The argument that makes Waffle answer an AI app instead of opening its window.
pub const ARG: &str = "--mcp";

pub struct App {
    pub id: &'static str,
    pub name: &'static str,
    /// Its command and what comes before and after "waffle" to add and to remove it. Claude for Windows has none.
    command: &'static str,
    add: &'static [&'static str],
    remove: &'static [&'static str],
}

pub const APPS: [App; 4] = [
    App {
        id: "claude-desktop",
        name: "Claude",
        command: "",
        add: &[],
        remove: &[],
    },
    App {
        id: "claude-code",
        name: "Claude Code",
        command: "claude",
        add: &["mcp", "add", "--scope", "user"],
        remove: &["mcp", "remove", "--scope", "user"],
    },
    App {
        id: "codex",
        name: "ChatGPT / Codex", // they share one list
        command: "codex",
        add: &["mcp", "add"],
        remove: &["mcp", "remove"],
    },
    App {
        id: "antigravity",
        name: "Google Antigravity",
        command: "agy",
        add: &["mcp", "add"],
        remove: &["mcp", "remove"],
    },
];

/// An AI app found on this computer, and whether it knows this copy of Waffle.
#[derive(Debug, Clone, Serialize)]
pub struct FoundApp {
    pub id: &'static str,
    pub name: &'static str,
    pub connected: bool,
}

pub fn find_apps() -> Vec<FoundApp> {
    let exe = std::env::current_exe().unwrap_or_default();
    let here = APPS.iter().filter(|app| app.is_here());
    here.map(|app| FoundApp { id: app.id, name: app.name, connected: app.added().is_some_and(|added| added == exe) }).collect()
}

/// Adds Waffle to an app or takes it out. Starts the app's own command, so call it from a thread.
pub fn set_connected(id: &str, on: bool) -> Result<()> {
    let app = APPS.iter().find(|app| app.id == id).ok_or_else(|| anyhow!("unknown app"))?;
    let exe = std::env::current_exe()?;
    if let Some(program) = app.program() {
        // An entry left by a copy of Waffle that was elsewhere would be kept.
        if app.added().is_some() {
            run(Command::new(&program).args(app.remove).arg("waffle"))?;
        }
        if on {
            run(Command::new(&program).args(app.add).args(["waffle", "--"]).arg(&exe).arg(ARG))?;
        }
    } else {
        let list = app.list().ok_or_else(|| anyhow!("no settings folder"))?;
        if is_toml(&list) { write_toml(&list, on.then_some(&exe))? } else { write_json(&list, on.then_some(&exe))? }
    }
    if app.added().is_some() == on { Ok(()) } else { Err(anyhow!("{} did not save the change", app.name)) }
}

fn run(cmd: &mut Command) -> Result<()> {
    let child = quiet(cmd).stdin(Stdio::null()).spawn()?;
    let ok = finish(child, Duration::from_secs(30), &AtomicBool::new(false))?;
    if ok { Ok(()) } else { Err(anyhow!("the app refused the change")) }
}

impl App {
    /// Inside an editor or a desktop app these work without their command, and then only the list shows them.
    fn is_here(&self) -> bool {
        let list = || self.list().is_some_and(|list| if self.command.is_empty() { list.parent().is_some_and(Path::is_dir) } else { list.is_file() });
        self.program().is_some() || list()
    }

    fn program(&self) -> Option<PathBuf> {
        if self.command.is_empty() { None } else { which_in_path(self.command) }
    }

    /// The file where the app keeps its list.
    fn list(&self) -> Option<PathBuf> {
        let folder = |var: &str| std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from);
        let home = folder("USERPROFILE")?;
        Some(match self.id {
            "claude-code" => folder("CLAUDE_CONFIG_DIR").unwrap_or(home).join(".claude.json"),
            "codex" => folder("CODEX_HOME").unwrap_or(home.join(".codex")).join("config.toml"),
            "antigravity" => home.join(".gemini/config/mcp_config.json"),
            _ => {
                // Windows gives some installations from the Store a private copy of this folder.
                let private = folder("LOCALAPPDATA")?.join("Packages/Claude_pzs8sxrjxfjjc/LocalCache/Roaming/Claude");
                let dir = if private.is_dir() { private } else { folder("APPDATA")?.join("Claude") };
                dir.join("claude_desktop_config.json")
            }
        })
    }

    /// The copy of Waffle the app starts.
    fn added(&self) -> Option<PathBuf> {
        let list = self.list()?;
        let text = std::fs::read_to_string(&list).ok()?;
        let command = if is_toml(&list) { toml_command(&text)? } else { json_command(&text)? };
        Some(command.into())
    }
}

fn is_toml(list: &Path) -> bool {
    list.extension().is_some_and(|kind| kind == "toml")
}

fn json_command(text: &str) -> Option<String> {
    let all: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    Some(all["mcpServers"]["waffle"]["command"].as_str()?.to_string())
}

/// The `command` under `[mcp_servers.waffle]`, the way Codex writes it.
fn toml_command(text: &str) -> Option<String> {
    let mut lines = text.lines().map(str::trim).skip_while(|l| *l != "[mcp_servers.waffle]").skip(1);
    let line = lines.by_ref().take_while(|l| !l.starts_with('[')).find(|l| l.starts_with("command"))?;
    let value = line.split_once('=')?.1.trim();
    match value.strip_prefix('\'') {
        Some(plain) => Some(plain.strip_suffix('\'')?.to_string()),
        None => serde_json::from_str(value).ok(), // both escape a backslash the same way
    }
}

/// Changes only Waffle's entry in an app's settings. A file that cannot be understood is left alone.
fn write_json(list: &Path, exe: Option<&PathBuf>) -> Result<()> {
    let text = std::fs::read_to_string(list).unwrap_or_default();
    let text = text.trim_start_matches('\u{feff}').trim();
    let mut all: Value = if text.is_empty() { json!({}) } else { serde_json::from_str(text)? };
    let servers = all.as_object_mut().ok_or_else(|| anyhow!("unexpected settings"))?.entry("mcpServers").or_insert(json!({}));
    let servers = servers.as_object_mut().ok_or_else(|| anyhow!("unexpected settings"))?;
    match exe {
        Some(exe) => drop(servers.insert("waffle".into(), json!({ "command": exe, "args": [ARG] }))),
        None => drop(servers.remove("waffle")),
    }
    replace(list, &serde_json::to_string_pretty(&all)?)
}

/// The same for Codex: takes out Waffle's table and puts the new one at the end.
fn write_toml(list: &Path, exe: Option<&PathBuf>) -> Result<()> {
    let text = std::fs::read_to_string(list)?;
    let mut ours = false;
    let mut kept: Vec<&str> = Vec::new();
    for line in text.lines() {
        let line_start = line.trim_start();
        if line_start.starts_with('[') {
            ours = line_start.starts_with("[mcp_servers.waffle]") || line_start.starts_with("[mcp_servers.waffle.");
        }
        if !ours {
            kept.push(line);
        }
    }
    let mut new = kept.join("\n").trim_end().to_string() + "\n";
    if let Some(exe) = exe {
        new += &format!("\n[mcp_servers.waffle]\ncommand = {}\nargs = [\"{ARG}\"]\n", json!(exe)); // both escape a backslash the same way
    }
    replace(list, &new)
}

/// Writes a new file first, so a crash halfway leaves the old one whole.
fn replace(list: &Path, text: &str) -> Result<()> {
    let new = list.with_extension("waffle");
    std::fs::write(&new, text)?;
    Ok(std::fs::rename(&new, list)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_entry_codex_writes() {
        let list = "[mcp_servers.other]\ncommand = \"x\"\n\n[mcp_servers.waffle]\nargs = [\"--mcp\"]\ncommand = VALUE\n\n[tui]\ncommand = \"y\"\n";
        for value in [r#""C:\\Apps\\waffle.exe""#, r"'C:\Apps\waffle.exe'"] {
            assert_eq!(toml_command(&list.replace("VALUE", value)).as_deref(), Some(r"C:\Apps\waffle.exe"));
        }
        assert_eq!(toml_command("[mcp_servers.waffle]\nargs = []\n[tui]\ncommand = \"y\"\n"), None);
    }

    #[test]
    fn changes_only_its_own_table() {
        let list = std::env::temp_dir().join(format!("waffle-apps-{}.toml", uuid::Uuid::new_v4()));
        let before = "model = \"x\"\n\n[mcp_servers.other]\ncommand = \"b\"\n";
        std::fs::write(&list, before).unwrap();
        let exe = PathBuf::from(r"C:\Users\Ana María\waffle.exe");
        for _ in 0..2 {
            write_toml(&list, Some(&exe)).unwrap();
            let text = std::fs::read_to_string(&list).unwrap();
            assert_eq!(toml_command(&text).as_deref(), exe.to_str());
            assert_eq!(text.matches("waffle]").count(), 1);
        }
        std::fs::write(&list, std::fs::read_to_string(&list).unwrap() + "\n[mcp_servers.waffle.env]\nA = \"1\"\n\n[tui]\nb = 1\n").unwrap();
        write_toml(&list, None).unwrap();
        assert_eq!(std::fs::read_to_string(&list).unwrap(), format!("{before}\n[tui]\nb = 1\n"));
        std::fs::remove_file(&list).unwrap();
    }

    #[test]
    fn changes_only_its_own_entry() {
        let dir = std::env::temp_dir().join(format!("waffle-apps-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let list = dir.join("claude_desktop_config.json");
        let exe = PathBuf::from(r"C:\Users\Ana María\waffle.exe");
        write_json(&list, Some(&exe)).unwrap(); // the file is not there at first
        assert_eq!(json_command(&std::fs::read_to_string(&list).unwrap()).unwrap(), exe.to_str().unwrap());
        std::fs::write(&list, "\u{feff}{\"zoom\": 1, \"mcpServers\": {\"b\": {\"command\": \"b\"}, \"a\": {}}}").unwrap();
        write_json(&list, Some(&exe)).unwrap();
        write_json(&list, None).unwrap();
        let left: Value = serde_json::from_str(&std::fs::read_to_string(&list).unwrap()).unwrap();
        assert_eq!(left, json!({ "zoom": 1, "mcpServers": { "b": { "command": "b" }, "a": {} } }));
        std::fs::write(&list, "{ broken").unwrap();
        assert!(write_json(&list, Some(&exe)).is_err());
        assert_eq!(std::fs::read_to_string(&list).unwrap(), "{ broken");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
