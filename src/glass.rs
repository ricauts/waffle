//! Native Windows 11 Frosted Glass (Acrylic / Mica) & Rounded Window Corners Engine.
//!
//! Uses `window-vibrancy` + Win32 DWM (`DwmSetWindowAttribute`) to give:
//! - The floating **Mini Recorder Popover**: True translucent Windows 11 Acrylic frosted glass
//!   with smooth rounded corners (`DWMWCP_ROUND`) so whatever app/meeting is behind it blurs cleanly.
//! - The full **Waffle Dashboard**: Refined Windows 11 Mica / Acrylic material + rounded corners.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlassStyle {
    /// Translucent frosted glass for the floating Mini Recorder Popover
    PopoverAcrylic,
    /// Subtle translucent desktop backdrop for the full Waffle Dashboard
    DashboardMica,
}

#[derive(Debug, Clone, Copy)]
pub struct NativeWindowHandle {
    #[cfg(target_os = "windows")]
    hwnd: isize,
}

impl NativeWindowHandle {
    pub fn from_creation_context(cc: &eframe::CreationContext<'_>) -> Option<Self> {
        #[cfg(target_os = "windows")]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(handle) = cc.window_handle() {
                if let RawWindowHandle::Win32(win32) = handle.as_raw() {
                    return Some(Self {
                        hwnd: win32.hwnd.get(),
                    });
                }
            }
            None
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = cc;
            None
        }
    }

    /// Apply native Windows 11 Acrylic / Mica backdrop + rounded corners + dark/light DWM chrome.
    pub fn apply_glass(&self, style: GlassStyle, dark_mode: bool) {
        #[cfg(target_os = "windows")]
        unsafe {
            use windows_sys::Win32::Graphics::Dwm::{
                DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE,
                DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
            };
            use windows_sys::Win32::UI::Controls::MARGINS;

            let hwnd = self.hwnd as *mut core::ffi::c_void;

            // 1. Extend DWM glass frame across the entire client area
            let margins = MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

            // 2. Smooth Windows 11 rounded corners (DWMWCP_ROUND = 2)
            let corner_pref: u32 = 2;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &corner_pref as *const _ as *const _,
                std::mem::size_of_val(&corner_pref) as u32,
            );

            // 3. Match DWM light/dark glass tint
            let dark_val: i32 = if dark_mode { 1 } else { 0 };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                &dark_val as *const _ as *const _,
                std::mem::size_of_val(&dark_val) as u32,
            );

            // 4. System backdrop type (Win11 22H2+):
            //    DWMSBT_MAINWINDOW (2) = Mica, DWMSBT_TRANSIENTWINDOW (3) = Acrylic frosted glass
            let backdrop: i32 = match style {
                GlassStyle::PopoverAcrylic => 3, // DWMSBT_TRANSIENTWINDOW (true frosted Acrylic blur!)
                GlassStyle::DashboardMica => 2,  // DWMSBT_MAINWINDOW (clean Mica)
            };
            let hr = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE as u32,
                &backdrop as *const _ as *const _,
                std::mem::size_of_val(&backdrop) as u32,
            );

            // Fallback via `window-vibrancy` if running on Windows 10 or older Win11 build
            if hr != 0 {
                let tint = match (style, dark_mode) {
                    (GlassStyle::PopoverAcrylic, true) => Some((20, 20, 24, 165)),
                    (GlassStyle::PopoverAcrylic, false) => Some((252, 250, 246, 175)),
                    (GlassStyle::DashboardMica, true) => Some((18, 18, 22, 215)),
                    (GlassStyle::DashboardMica, false) => Some((250, 249, 246, 220)),
                };
                let _ = window_vibrancy::apply_acrylic(self, tint);
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = (style, dark_mode);
        }
    }
}

#[cfg(target_os = "windows")]
impl raw_window_handle::HasWindowHandle for NativeWindowHandle {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        let non_zero = std::num::NonZeroIsize::new(self.hwnd)
            .ok_or(raw_window_handle::HandleError::Unavailable)?;
        let handle = raw_window_handle::Win32WindowHandle::new(non_zero);
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(raw_window_handle::RawWindowHandle::Win32(handle)) })
    }
}
