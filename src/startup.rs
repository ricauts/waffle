//! Native Windows App Lifecycle:
//! - Single-Instance Lock (prevents duplicate tray icons & brings existing Waffle window to front)
//! - Run at Windows Startup (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Waffle`)
//! - Self-Installer (`waffle.exe --install`): installs to `%LOCALAPPDATA%\Programs\Waffle\waffle.exe`,
//!   creates Start Menu & Desktop shortcuts, and registers Windows Add/Remove Programs cleanly.

use crate::paths::{app_data_dir, install_dir};
use anyhow::{anyhow, Result};
use std::path::PathBuf;

/// Delete the `.old` executable a self-update leaves behind.
/// Returns true while it cannot be deleted, which means the replaced version is still closing.
pub fn cleanup_old_update_binary() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let old = exe.with_extension("exe.old");
    // AI apps keep the version they started for as long as they are open (see `mcp`). Under another name
    // it neither looks like a version that is about to close nor is in the way of the next update.
    let kept = format!("{}.old-", exe.file_name().unwrap_or_default().to_string_lossy());
    if let Some(folder) = exe.parent().and_then(|dir| std::fs::read_dir(dir).ok()) {
        for file in folder.flatten().filter(|f| f.file_name().to_string_lossy().starts_with(&kept)) {
            let _ = std::fs::remove_file(file.path());
        }
    }
    let closing = old.exists() && std::fs::remove_file(&old).is_err();
    if closing {
        let _ = std::fs::rename(&old, exe.with_extension(format!("exe.old-{}", std::process::id())));
    }
    closing
}

/// Acquire a Windows single-instance named mutex.
/// Returns `Ok(Some(guard))` if this is the primary instance, or `Ok(None)` if Waffle is already
/// running (in which case we restore & focus the existing Waffle window!).
pub struct SingleInstanceGuard {
    #[cfg(target_os = "windows")]
    handle: windows_sys::Win32::Foundation::HANDLE,
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.handle);
        }
    }
}

/// `just_updated`: the version this one replaced is still closing, so wait for it instead of giving way.
pub fn acquire_single_instance(just_updated: bool) -> Option<SingleInstanceGuard> {
    #[cfg(target_os = "windows")]
    unsafe {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
        use windows_sys::Win32::System::Threading::CreateMutexW;

        let name: Vec<u16> = OsStr::new("Local\\WaffleMeetingAppSingleInstance")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let give_up = std::time::Instant::now() + std::time::Duration::from_secs(15);
        loop {
            let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if handle.is_null() || GetLastError() != ERROR_ALREADY_EXISTS {
                return Some(SingleInstanceGuard { handle });
            }
            windows_sys::Win32::Foundation::CloseHandle(handle);
            if !just_updated || std::time::Instant::now() > give_up {
                wake_existing_waffle_window();
                return None;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = just_updated;
        Some(SingleInstanceGuard {})
    }
}

/// Auto-reset event a second launch signals so the running instance opens its own window.
#[cfg(target_os = "windows")]
unsafe fn show_event() -> windows_sys::Win32::Foundation::HANDLE {
    let name: Vec<u16> = "Local\\WaffleMeetingAppShow\0".encode_utf16().collect();
    windows_sys::Win32::System::Threading::CreateEventW(std::ptr::null(), 0, 0, name.as_ptr())
}

#[cfg(target_os = "windows")]
unsafe fn wake_existing_waffle_window() {
    use windows_sys::Win32::System::Threading::SetEvent;
    use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
    // Only the process the user just started may hand over the foreground.
    AllowSetForegroundWindow(ASFW_ANY);
    let event = show_event();
    SetEvent(event);
    windows_sys::Win32::Foundation::CloseHandle(event);
}

/// Call `on_show` every time the user starts Waffle again while it is running.
pub fn on_second_launch(on_show: impl Fn() + Send + 'static) {
    #[cfg(target_os = "windows")]
    std::thread::spawn(move || unsafe {
        use windows_sys::Win32::System::Threading::{WaitForSingleObject, INFINITE};
        let event = show_event();
        while WaitForSingleObject(event, INFINITE) == 0 {
            on_show();
        }
    });
    #[cfg(not(target_os = "windows"))]
    let _ = on_show;
}

/// Check if Waffle is registered to launch automatically at Windows login.
pub fn is_run_at_startup() -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                wide(r"Software\Microsoft\Windows\CurrentVersion\Run").as_ptr(),
                wide("Waffle").as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            ) == 0
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Enable or disable running Waffle silently in the tray on Windows startup (`--mini`).
pub fn set_run_at_startup(enabled: bool) -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        let exe = preferred_installed_exe_path();
        if enabled {
            let cmd_val = format!("\"{}\" --mini", exe.display()).replace('\'', "''");
            let script = format!(
                "Set-ItemProperty -Path 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run' -Name 'Waffle' -Value '{}'",
                cmd_val
            );
            hidden_powershell(&script)?;
        } else {
            let script = "Remove-ItemProperty -Path 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run' -Name 'Waffle' -ErrorAction SilentlyContinue";
            let _ = hidden_powershell(script);
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = enabled;
        Ok(())
    }
}

pub fn preferred_installed_exe_path() -> PathBuf {
    let installed = install_dir().join("waffle.exe");
    if installed.exists() {
        return installed;
    }
    std::env::current_exe().unwrap_or(installed)
}

/// Install Waffle cleanly as a real Windows application (no admin rights needed!):
/// - Copies binary to `%LOCALAPPDATA%\Programs\Waffle\waffle.exe`
/// - Creates Start Menu shortcut (`Waffle`) + Desktop shortcut (`Waffle`)
/// - Registers in Windows Settings -> Apps -> Installed Apps (Add/Remove Programs)
pub fn install_windows_app(create_desktop_shortcut: bool, enable_startup: bool) -> Result<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let current = std::env::current_exe()?;
        let target_dir = install_dir();
        std::fs::create_dir_all(&target_dir)?;
        let target_exe = target_dir.join("waffle.exe");

        // Copy ourselves to `%LOCALAPPDATA%\Programs\Waffle\waffle.exe` if not already running from there
        if !current
            .to_string_lossy()
            .eq_ignore_ascii_case(&target_exe.to_string_lossy())
        {
            if target_exe.exists() {
                let backup = target_dir.join("waffle.exe.old");
                let _ = std::fs::remove_file(&backup);
                let _ = std::fs::rename(&target_exe, &backup);
            }
            std::fs::copy(&current, &target_exe)?;
        }

        // Write clean uninstall helper script inside install dir
        let uninstall_ps1 = target_dir.join("uninstall.ps1");
        let uninstall_body = format!(
            r#"$ErrorActionPreference = 'SilentlyContinue'
Stop-Process -Name 'waffle' -Force
Start-Sleep -Milliseconds 400
Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'Waffle'
Remove-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\WaffleApp' -Recurse -Force
Remove-Item "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Waffle.lnk" -Force
$deskDir = [Environment]::GetFolderPath('Desktop')
Remove-Item (Join-Path $deskDir 'Waffle.lnk') -Force
Start-Process powershell -WindowStyle Hidden -ArgumentList "-NoProfile -Command `"Start-Sleep 1; Remove-Item -Recurse -Force '{}' `""
"#,
            target_dir.display()
        );
        std::fs::write(&uninstall_ps1, uninstall_body)?;

        let exe_esc = target_exe.display().to_string().replace('\'', "''");
        let dir_esc = target_dir.display().to_string().replace('\'', "''");
        let data_esc = app_data_dir().display().to_string().replace('\'', "''");
        let uninst_esc = uninstall_ps1.display().to_string().replace('\'', "''");
        let version = env!("CARGO_PKG_VERSION");

        let desktop_block = if create_desktop_shortcut {
            format!(
                r#"$deskDir = [Environment]::GetFolderPath('Desktop')
$desk = $ws.CreateShortcut((Join-Path $deskDir 'Waffle.lnk'))
$desk.TargetPath = '{exe}'
$desk.WorkingDirectory = '{data}'
$desk.Description = 'Waffle — Meeting Notes & Live Transcriber'
$desk.IconLocation = '{exe},0'
$desk.Save()"#,
                exe = exe_esc,
                data = data_esc
            )
        } else {
            String::new()
        };

        let script = format!(
            r#"$ws = New-Object -ComObject WScript.Shell
$sm = $ws.CreateShortcut("$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Waffle.lnk")
$sm.TargetPath = '{exe}'
$sm.WorkingDirectory = '{data}'
$sm.Description = 'Waffle — Meeting Notes & Live Transcriber'
$sm.IconLocation = '{exe},0'
$sm.Save()
{desktop}
$reg = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\WaffleApp'
New-Item -Path $reg -Force | Out-Null
Set-ItemProperty -Path $reg -Name 'DisplayName' -Value 'Waffle'
Set-ItemProperty -Path $reg -Name 'DisplayVersion' -Value '{ver}'
Set-ItemProperty -Path $reg -Name 'Publisher' -Value 'Waffle Open Source'
Set-ItemProperty -Path $reg -Name 'DisplayIcon' -Value '{exe},0'
Set-ItemProperty -Path $reg -Name 'InstallLocation' -Value '{dir}'
Set-ItemProperty -Path $reg -Name 'URLInfoAbout' -Value 'https://github.com/ricauts/waffle'
Set-ItemProperty -Path $reg -Name 'NoModify' -Value 1 -Type DWord
Set-ItemProperty -Path $reg -Name 'NoRepair' -Value 1 -Type DWord
Set-ItemProperty -Path $reg -Name 'UninstallString' -Value "powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"{uninst}`""
Add-Type -Namespace Win32 -Name Shell -MemberDefinition '[DllImport("shell32.dll")] public static extern void SHChangeNotify(int wEventId, int uFlags, IntPtr dwItem1, IntPtr dwItem2);'
[Win32.Shell]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)
"#,
            exe = exe_esc,
            data = data_esc,
            dir = dir_esc,
            ver = version,
            uninst = uninst_esc,
            desktop = desktop_block
        );

        hidden_powershell(&script)?;
        if enable_startup {
            let _ = set_run_at_startup(true);
        }
        Ok(target_exe)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (create_desktop_shortcut, enable_startup);
        Err(anyhow!("Windows installer is only supported on Windows"))
    }
}

#[cfg(target_os = "windows")]
fn hidden_powershell(script: &str) -> Result<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let out = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(anyhow!("PowerShell failed: {}", err.trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}
