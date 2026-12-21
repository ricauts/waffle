//! Native Windows 11 Frosted Glass (Acrylic / Mica) & Rounded Window Corners Engine for `tao::window::Window`.

use tao::window::Window;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlassStyle {
    /// True translucent frosted Acrylic blur for the floating Mini Recorder Popover
    PopoverAcrylic,
    /// Subtle translucent Mica material for the full Waffle Dashboard
    DashboardMica,
}

/// Apply Windows 11 DWM Acrylic / Mica backdrop, rounded corners, and dark/light tint directly to a `tao` window.
pub fn apply_window_glass(window: &Window, style: GlassStyle, dark_mode: bool) {
    #[cfg(target_os = "windows")]
    {
        use tao::platform::windows::WindowExtWindows;
        use windows_sys::Win32::Graphics::Dwm::{
            DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE,
            DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
        };
        use windows_sys::Win32::UI::Controls::MARGINS;

        let hwnd = window.hwnd() as *mut core::ffi::c_void;
        unsafe {
            let margins = MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

            // DWMWCP_ROUND = 2
            let corner_pref: u32 = 2;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &corner_pref as *const _ as *const _,
                std::mem::size_of_val(&corner_pref) as u32,
            );

            let dark_val: i32 = if dark_mode { 1 } else { 0 };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                &dark_val as *const _ as *const _,
                std::mem::size_of_val(&dark_val) as u32,
            );

            match style {
                GlassStyle::PopoverAcrylic => {
                    // Use SetWindowCompositionAttribute Acrylic directly for true, crystal-clear
                    // translucent frosted glass on frameless Windows 11 popover windows!
                    let none_backdrop: i32 = 1; // DWMSBT_NONE so Win11 doesn't stack an opaque sheet
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_SYSTEMBACKDROP_TYPE as u32,
                        &none_backdrop as *const _ as *const _,
                        std::mem::size_of_val(&none_backdrop) as u32,
                    );
                    let tint = if dark_mode {
                        Some((22, 17, 15, 135))
                    } else {
                        Some((252, 244, 238, 125))
                    };
                    let _ = window_vibrancy::apply_acrylic(window, tint);
                }
                GlassStyle::DashboardMica => {
                    // DWMSBT_MAINWINDOW (2) = Native Windows 11 Mica material
                    let backdrop: i32 = 2;
                    let hr = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_SYSTEMBACKDROP_TYPE as u32,
                        &backdrop as *const _ as *const _,
                        std::mem::size_of_val(&backdrop) as u32,
                    );
                    if hr != 0 {
                        let tint = if dark_mode {
                            Some((20, 16, 15, 232))
                        } else {
                            Some((253, 247, 243, 238))
                        };
                        let _ = window_vibrancy::apply_acrylic(window, tint);
                    }
                }
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, style, dark_mode);
    }
}

/// Deterministically resize & position a frameless `tao` window on Windows (bypasses Win32
/// `ShowWindow(SW_RESTORE)` races that can leave a popped-out mini pill stuck at full dashboard size).
pub fn set_window_rect_win32(
    window: &Window,
    x: i32,
    y: i32,
    phys_w: i32,
    phys_h: i32,
    topmost: bool,
    activate: bool,
) {
    #[cfg(target_os = "windows")]
    {
        use tao::platform::windows::WindowExtWindows;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SetWindowPos, ShowWindow, HWND_NOTOPMOST, HWND_TOPMOST, SWP_FRAMECHANGED,
            SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_SHOWNORMAL,
        };

        let hwnd = window.hwnd() as *mut core::ffi::c_void;
        unsafe {
            ShowWindow(hwnd, SW_SHOWNORMAL);
            let z_order = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
            let mut flags = SWP_FRAMECHANGED | SWP_SHOWWINDOW;
            if !activate {
                flags |= SWP_NOACTIVATE;
            }
            SetWindowPos(hwnd, z_order, x, y, phys_w, phys_h, flags);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, x, y, phys_w, phys_h, topmost, activate);
    }
}
