//! Window materials: Mica for the full window, frosted glass for the recorder bar.

use tao::window::Window;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlassStyle {
    /// Recorder bar: a blurred capsule (see `BarBackdrop`); the page adds the tint and rim.
    FrostedGlass,
    /// Subtle translucent Mica material for the full Waffle Dashboard
    DashboardMica,
}

/// The blurred backdrop of the recorder bar: a visual behind the page that shows what is under the
/// window, cut to a capsule. The other Windows blurs always fill the window's square corners.
#[cfg(target_os = "windows")]
struct BarBackdrop {
    _queue: windows::System::DispatcherQueueController, // Composition stops working without it
    _target: windows::UI::Composition::Desktop::DesktopWindowTarget,
    visual: windows::UI::Composition::SpriteVisual,
    shape: windows::UI::Composition::CompositionRoundedRectangleGeometry,
}

#[cfg(target_os = "windows")]
impl BarBackdrop {
    fn new(hwnd: *mut core::ffi::c_void) -> windows::core::Result<Self> {
        use windows::core::Interface;
        use windows::Win32::Foundation::HWND;
        use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
        use windows::Win32::System::WinRT::{
            CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT,
        };
        use windows::UI::Composition::{CompositionBorderMode, Compositor};

        let queue = unsafe {
            CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_NONE,
            })?
        };
        let compositor = Compositor::new()?;
        // false = below the child windows, so the page stays on top.
        let target =
            unsafe { compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(HWND(hwnd), false)? };
        let shape = compositor.CreateRoundedRectangleGeometry()?;
        let visual = compositor.CreateSpriteVisual()?;
        visual.SetBrush(&compositor.CreateHostBackdropBrush()?)?;
        visual.SetClip(&compositor.CreateGeometricClipWithGeometry(&shape)?)?;
        visual.SetBorderMode(CompositionBorderMode::Soft)?; // without this the curve is cut in steps
        target.SetRoot(&visual)?;
        Ok(Self { _queue: queue, _target: target, visual, shape })
    }

    fn show(&self, width: f32, height: f32) -> windows::core::Result<()> {
        use windows::Foundation::Numerics::Vector2;
        self.visual.SetSize(Vector2 { X: width, Y: height })?;
        // Half a pixel inside the page's own edge, so no blur shows past the rim.
        self.shape.SetOffset(Vector2 { X: 0.5, Y: 0.5 })?;
        self.shape.SetSize(Vector2 { X: width - 1.0, Y: height - 1.0 })?;
        self.shape.SetCornerRadius(Vector2 { X: (height - 1.0) / 2.0, Y: (height - 1.0) / 2.0 })?;
        self.visual.SetIsVisible(true)
    }
}

/// Show the bar's backdrop at the window's current size, or hide it. If Windows cannot create it
/// (before Windows 11), the bar keeps the page's plain see-through tint.
#[cfg(target_os = "windows")]
fn set_bar_backdrop(window: &Window, hwnd: *mut core::ffi::c_void, on: bool) {
    thread_local! {
        static BACKDROP: std::cell::RefCell<Option<BarBackdrop>> = const { std::cell::RefCell::new(None) };
    }
    BACKDROP.with_borrow_mut(|slot| {
        if on && slot.is_none() {
            *slot = BarBackdrop::new(hwnd).ok();
        }
        if let Some(backdrop) = slot {
            let size = window.inner_size();
            let _ = if on {
                backdrop.show(size.width as f32, size.height as f32)
            } else {
                backdrop.visual.SetIsVisible(false)
            };
        }
    });
}

/// Apply the backdrop, corners and dark/light frame to a `tao` window.
pub fn apply_window_glass(window: &Window, style: GlassStyle, dark_mode: bool) {
    #[cfg(target_os = "windows")]
    {
        use tao::platform::windows::WindowExtWindows;
        use windows_sys::Win32::Graphics::Dwm::{
            DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_NCRENDERING_POLICY,
            DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_HOSTBACKDROPBRUSH, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
        };
        use windows_sys::Win32::UI::Controls::MARGINS;

        let hwnd = window.hwnd() as *mut core::ffi::c_void;
        unsafe {
            // An extended frame makes DWM paint its own caption buttons behind the pill.
            let edge = if style == GlassStyle::FrostedGlass { 0 } else { -1 };
            let margins = MARGINS {
                cxLeftWidth: edge,
                cxRightWidth: edge,
                cyTopHeight: edge,
                cyBottomHeight: edge,
            };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

            // The page draws the bar's shape, so Windows must not add corners (1 = none, 2 = round)
            // or a border line (DWMWA_COLOR_NONE / DWMWA_COLOR_DEFAULT) around it.
            let (corner_pref, border): (u32, u32) =
                if style == GlassStyle::FrostedGlass { (1, 0xFFFF_FFFE) } else { (2, 0xFFFF_FFFF) };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR as u32,
                &border as *const _ as *const _,
                std::mem::size_of_val(&border) as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &corner_pref as *const _ as *const _,
                std::mem::size_of_val(&corner_pref) as u32,
            );

            // Without this Windows draws a square shadow and a line around the bar, and hides the blur (1 = off, 0 = default).
            let frame: i32 = if style == GlassStyle::FrostedGlass { 1 } else { 0 };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_NCRENDERING_POLICY as u32,
                &frame as *const _ as *const _,
                std::mem::size_of_val(&frame) as u32,
            );

            let dark_val: i32 = if dark_mode { 1 } else { 0 };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                &dark_val as *const _ as *const _,
                std::mem::size_of_val(&dark_val) as u32,
            );

            // DWMSBT_NONE = 1, DWMSBT_MAINWINDOW (Mica) = 2
            let backdrop: i32 = if style == GlassStyle::FrostedGlass { 1 } else { 2 };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE as u32,
                &backdrop as *const _ as *const _,
                std::mem::size_of_val(&backdrop) as u32,
            );
            let host_backdrop: i32 = (style == GlassStyle::FrostedGlass) as i32;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_HOSTBACKDROPBRUSH as u32,
                &host_backdrop as *const _ as *const _,
                std::mem::size_of_val(&host_backdrop) as u32,
            );
            set_bar_backdrop(window, hwnd, style == GlassStyle::FrostedGlass);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, style, dark_mode);
    }
}

/// Refit the bar's backdrop after its window changed size (it was moved to a screen with another scale).
pub fn refit_bar(window: &Window) {
    #[cfg(target_os = "windows")]
    {
        use tao::platform::windows::WindowExtWindows;
        set_bar_backdrop(window, window.hwnd() as *mut core::ffi::c_void, true);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = window;
}

/// Average brightness (0-255) of the screen just above and below the window, so the bar can
/// switch between light and dark content. Only this one number is kept.
#[cfg(target_os = "windows")]
pub fn brightness_behind(window: &Window) -> Option<u8> {
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC, ReleaseDC, SelectObject,
        BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, SRCCOPY,
    };
    const ROWS: i32 = 3;
    let pos = window.outer_position().ok()?;
    let size = window.outer_size();
    let width = size.width as i32;
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let mem = CreateCompatibleDC(screen);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: ROWS * 2,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(mem, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        let mut average = None;
        if !bitmap.is_null() {
            let previous = SelectObject(mem, bitmap);
            let above = BitBlt(mem, 0, 0, width, ROWS, screen, pos.x, pos.y - ROWS - 1, SRCCOPY);
            let below = BitBlt(mem, 0, ROWS, width, ROWS, screen, pos.x, pos.y + size.height as i32 + 1, SRCCOPY);
            GdiFlush();
            if above != 0 && below != 0 {
                let pixels = std::slice::from_raw_parts(bits as *const [u8; 4], (width * ROWS * 2) as usize);
                let total: u64 = pixels
                    .iter()
                    .map(|[b, g, r, _]| (*r as u64 * 54 + *g as u64 * 183 + *b as u64 * 19) >> 8)
                    .sum();
                average = Some((total / pixels.len().max(1) as u64) as u8);
            }
            SelectObject(mem, previous);
            DeleteObject(bitmap);
        }
        DeleteDC(mem);
        ReleaseDC(std::ptr::null_mut(), screen);
        average
    }
}

#[cfg(not(target_os = "windows"))]
pub fn brightness_behind(_window: &Window) -> Option<u8> {
    None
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
        // tao tracks visibility itself. Without this it believes the window is still hidden, so
        // hiding does nothing and maximising hides the window.
        window.set_visible(true);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, x, y, phys_w, phys_h, topmost, activate);
    }
}
