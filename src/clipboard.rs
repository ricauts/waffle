//! Copies text through Windows. The app page has no secure origin, so `navigator.clipboard` does not exist there.

use anyhow::{bail, Result};

#[cfg(target_os = "windows")]
/// `owner` is the window that owns the copied text; without one Windows may refuse it.
pub fn copy_text(owner: isize, text: &str) -> Result<()> {
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    const CF_UNICODETEXT: u32 = 13;

    // Windows convention is CRLF, which older editors need.
    let wide: Vec<u16> = text.replace("\r\n", "\n").replace('\n', "\r\n").encode_utf16().chain([0]).collect();
    unsafe {
        // Another program may hold the clipboard for a moment.
        let mut tries = 0;
        while OpenClipboard(owner as _) == 0 {
            tries += 1;
            if tries == 10 {
                bail!("another program is using the clipboard");
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let mem = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
        let dst = if mem.is_null() { std::ptr::null_mut() } else { GlobalLock(mem) as *mut u16 };
        if dst.is_null() {
            CloseClipboard();
            bail!("not enough memory");
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
        GlobalUnlock(mem);
        EmptyClipboard();
        // On success Windows owns the memory.
        let stored = !SetClipboardData(CF_UNICODETEXT, mem).is_null();
        if !stored {
            GlobalFree(mem);
        }
        CloseClipboard();
        if !stored {
            bail!("Windows refused the text");
        }
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn copy_text(_owner: isize, _text: &str) -> Result<()> {
    bail!("copying is only supported on Windows")
}
