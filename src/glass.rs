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

            // DWMSBT_TRANSIENTWINDOW (3) = Acrylic frosted glass, DWMSBT_MAINWINDOW (2) = Mica
            let backdrop: i32 = match style {
                GlassStyle::PopoverAcrylic => 3,
                GlassStyle::DashboardMica => 2,
            };
            let hr = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE as u32,
                &backdrop as *const _ as *const _,
                std::mem::size_of_val(&backdrop) as u32,
            );

            if hr != 0 {
                let tint = match (style, dark_mode) {
                    (GlassStyle::PopoverAcrylic, true) => Some((18, 18, 24, 155)),
                    (GlassStyle::PopoverAcrylic, false) => Some((252, 250, 246, 165)),
                    (GlassStyle::DashboardMica, true) => Some((18, 18, 22, 225)),
                    (GlassStyle::DashboardMica, false) => Some((250, 249, 246, 230)),
                };
                let _ = window_vibrancy::apply_acrylic(window, tint);
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, style, dark_mode);
    }
}
