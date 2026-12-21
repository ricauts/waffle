//! Windows WASAPI Mic-Session Meeting Auto-Detector, Auto-Stop & Keep-Awake (Pure Rust).
//!
//! Combines two signals (inspired by FrigadeHQ/yogurt `detectSignals.ts`):
//! 1. **WASAPI Active Microphone Sessions (`IAudioSessionManager2`)**: Queries Windows directly
//!    to see which exact `.exe` (Zoom, Teams, Chrome/Meet, Edge/Teams, Slack, Webex, Discord)
//!    is currently holding the microphone open (`AudioSessionStateActive`).
//! 2. **Visible Window Titles (`EnumWindows`)**: Verifies browser tabs (Meet/Teams/Zoom/Huddle)
//!    and captures the call window HWND so our Windows UI Automation watcher can read real
//!    speaker names.
//!
//! Also provides `set_keep_awake(bool)` via Win32 `SetThreadExecutionState` so Windows never
//! sleeps mid-meeting.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedMeeting {
    pub app_name: String,
    pub process_name: String,
    pub pid: u32,
    pub window_title: String,
    pub hwnd: usize,
    pub from_active_mic: bool,
}

/// Prevent Windows from entering sleep while actively recording a meeting.
pub fn set_keep_awake(active: bool) {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows::Win32::System::Power::{
            SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED,
        };
        if active {
            SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED);
        } else {
            SetThreadExecutionState(ES_CONTINUOUS);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = active;
    }
}

/// Detect whether a supported video/voice call is currently active on this Windows machine.
/// Prioritizes real WASAPI active microphone sessions (for accurate start + auto-stop),
/// falling back to visible meeting window detection if needed.
pub fn detect_active_meeting() -> Option<DetectedMeeting> {
    #[cfg(target_os = "windows")]
    {
        let my_pid = std::process::id();
        let windows = enumerate_visible_windows();
        let active_mic_procs = enumerate_active_mic_processes(my_pid);

        // 1. High-confidence signal: a call app is actively holding the Windows microphone!
        for (pid, exe_lower) in &active_mic_procs {
            if let Some(app_name) = classify_dedicated_call_exe(exe_lower) {
                let win = find_best_window_for_pid_or_app(&windows, *pid, app_name);
                return Some(DetectedMeeting {
                    app_name: app_name.to_string(),
                    process_name: exe_lower.clone(),
                    pid: *pid,
                    window_title: win
                        .as_ref()
                        .map(|w| w.title.clone())
                        .unwrap_or_else(|| format!("{} Call", app_name)),
                    hwnd: win.as_ref().map(|w| w.hwnd).unwrap_or(0),
                    from_active_mic: true,
                });
            }

            // Browser holding the microphone -> confirm a Meet / Teams / Zoom / Slack Huddle window exists
            if is_browser_exe(exe_lower) {
                if let Some((app_name, win)) = find_browser_call_window(&windows) {
                    return Some(DetectedMeeting {
                        app_name: app_name.to_string(),
                        process_name: exe_lower.clone(),
                        pid: *pid,
                        window_title: win.title.clone(),
                        hwnd: win.hwnd,
                        from_active_mic: true,
                    });
                }
            }
        }

        // 2. Secondary signal: explicit call window open (even if muted/listening only)
        for w in &windows {
            if let Some(app_name) = classify_meeting_window_title(&w.title) {
                return Some(DetectedMeeting {
                    app_name: app_name.to_string(),
                    process_name: w.exe_lower.clone(),
                    pid: w.pid,
                    window_title: w.title.clone(),
                    hwnd: w.hwnd,
                    from_active_mic: false,
                });
            }
        }

        None
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

#[cfg(target_os = "windows")]
#[derive(Debug, Clone)]
struct WinInfo {
    hwnd: usize,
    pid: u32,
    exe_lower: String,
    title: String,
}

#[cfg(target_os = "windows")]
fn enumerate_active_mic_processes(ignore_pid: u32) -> Vec<(u32, String)> {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{
        eCapture, eCommunications, eConsole, AudioSessionStateActive, IAudioSessionControl2,
        IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    let mut found: Vec<(u32, String)> = Vec::new();
    let mut seen_pids = std::collections::HashSet::new();

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(enumerator): windows::core::Result<IMMDeviceEnumerator> =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return found;
        };

        for role in [eCommunications, eConsole] {
            let Ok(device) = enumerator.GetDefaultAudioEndpoint(eCapture, role) else {
                continue;
            };
            let Ok(mgr): windows::core::Result<IAudioSessionManager2> =
                device.Activate(CLSCTX_ALL, None)
            else {
                continue;
            };
            let Ok(sessions) = mgr.GetSessionEnumerator() else {
                continue;
            };
            let Ok(count) = sessions.GetCount() else {
                continue;
            };

            for i in 0..count {
                let Ok(ctrl) = sessions.GetSession(i) else {
                    continue;
                };
                if ctrl.GetState().ok() != Some(AudioSessionStateActive) {
                    continue;
                }
                let Ok(ctrl2): windows::core::Result<IAudioSessionControl2> = ctrl.cast() else {
                    continue;
                };
                let Ok(pid) = ctrl2.GetProcessId() else {
                    continue;
                };
                if pid == 0 || pid == ignore_pid || !seen_pids.insert(pid) {
                    continue;
                }
                if let Some(exe) = query_process_exe_lower(pid) {
                    found.push((pid, exe));
                }
            }
        }
    }

    found
}

#[cfg(target_os = "windows")]
fn query_process_exe_lower(pid: u32) -> Option<String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 512];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok || size == 0 {
            return None;
        }
        let full = OsString::from_wide(&buf[..size as usize])
            .to_string_lossy()
            .into_owned();
        std::path::Path::new(&full)
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
    }
}

#[cfg(target_os = "windows")]
fn enumerate_visible_windows() -> Vec<WinInfo> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
        IsWindowVisible,
    };

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 || len > 512 {
            return 1;
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if copied > 0 {
            let title = OsString::from_wide(&buf[..copied as usize])
                .to_string_lossy()
                .into_owned();
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            let out = &mut *(lparam as *mut Vec<(usize, u32, String)>);
            out.push((hwnd as usize, pid, title));
        }
        1
    }

    let mut raw: Vec<(usize, u32, String)> = Vec::new();
    unsafe {
        EnumWindows(
            Some(enum_cb),
            (&mut raw as *mut Vec<(usize, u32, String)>) as LPARAM,
        );
    }

    raw.into_iter()
        .map(|(hwnd, pid, title)| WinInfo {
            hwnd,
            pid,
            exe_lower: query_process_exe_lower(pid).unwrap_or_default(),
            title,
        })
        .collect()
}

#[cfg(target_os = "windows")]
fn find_best_window_for_pid_or_app<'a>(
    windows: &'a [WinInfo],
    pid: u32,
    app_name: &str,
) -> Option<&'a WinInfo> {
    // Prefer a window owned by the exact PID
    if let Some(w) = windows
        .iter()
        .find(|w| w.pid == pid && !w.title.trim().is_empty())
    {
        return Some(w);
    }
    // Otherwise match by app executable/title (e.g. Teams WebView2 child process)
    let app_lower = app_name.to_ascii_lowercase();
    windows.iter().find(|w| {
        w.title.to_ascii_lowercase().contains(&app_lower)
            || classify_dedicated_call_exe(&w.exe_lower) == Some(app_name)
    })
}

#[cfg(target_os = "windows")]
fn find_browser_call_window<'a>(windows: &'a [WinInfo]) -> Option<(&'static str, &'a WinInfo)> {
    for w in windows {
        if !is_browser_exe(&w.exe_lower) {
            continue;
        }
        let lower = w.title.to_ascii_lowercase();
        if lower.contains("meet - ") || lower.contains("google meet") {
            return Some(("Google Meet", w));
        }
        if lower.contains("microsoft teams") || lower.contains("| teams") {
            return Some(("Microsoft Teams", w));
        }
        if lower.contains("zoom") && (lower.contains("meeting") || lower.contains("web")) {
            return Some(("Zoom", w));
        }
        if lower.contains("huddle") && lower.contains("slack") {
            return Some(("Slack Huddle", w));
        }
    }
    None
}

fn classify_dedicated_call_exe(exe_lower: &str) -> Option<&'static str> {
    match exe_lower {
        "zoom.exe" | "cpthost.exe" => Some("Zoom"),
        "ms-teams.exe" | "teams.exe" => Some("Microsoft Teams"),
        "ciscocollabhost.exe" | "webexhost.exe" | "atmgr.exe" => Some("Webex"),
        "slack.exe" => Some("Slack Huddle"),
        "discord.exe" => Some("Discord"),
        _ => None,
    }
}

fn is_browser_exe(exe_lower: &str) -> bool {
    matches!(
        exe_lower,
        "chrome.exe" | "msedge.exe" | "brave.exe" | "arc.exe" | "firefox.exe" | "opera.exe" | "vivaldi.exe"
    )
}

fn classify_meeting_window_title(title: &str) -> Option<&'static str> {
    let lower = title.to_ascii_lowercase();
    if lower.starts_with("waffle") {
        return None;
    }
    if lower.contains("zoom meeting") {
        return Some("Zoom");
    }
    if lower.contains("meet - ")
        && (lower.contains("chrome")
            || lower.contains("edge")
            || lower.contains("firefox")
            || lower.contains("brave")
            || lower.contains("arc"))
    {
        return Some("Google Meet");
    }
    if lower.contains("google meet") && !lower.contains("google meet - search") {
        return Some("Google Meet");
    }
    if (lower.contains("microsoft teams") || lower.contains("| ms teams"))
        && (lower.contains("meeting")
            || lower.contains("call")
            || lower.contains("standup")
            || lower.contains("sync"))
    {
        return Some("Microsoft Teams");
    }
    if lower.contains("huddle") && lower.contains("slack") {
        return Some("Slack Huddle");
    }
    if lower.contains("cisco webex") && lower.contains("meeting") {
        return Some("Webex");
    }
    None
}
