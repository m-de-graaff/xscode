//! Visible top-level windows on the desktop. Windows only.
// EnumWindows and friends are Win32 FFI, so this module needs unsafe; each block says what it
// relies on. This is the only unsafe code in the crate.
#![allow(unsafe_code)]

use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
};
use windows_sys::core::BOOL;

/// Every visible top-level window that has a title: the process that owns it, and the title.
pub fn visible_windows() -> Vec<(u32, String)> {
    let mut found: Vec<(u32, String)> = Vec::new();
    // SAFETY: `collect` runs only during this call, while `found` is alive and not otherwise
    // borrowed.
    unsafe {
        EnumWindows(
            Some(collect),
            &mut found as *mut Vec<(u32, String)> as LPARAM,
        )
    };
    found
}

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: lparam is the `&mut Vec` passed by `visible_windows`.
    let found = unsafe { &mut *(lparam as *mut Vec<(u32, String)>) };
    // SAFETY (the three calls below): hwnd comes from EnumWindows and is valid during the
    // callback; the buffer and pid pointers point at live locals of the stated size.
    if unsafe { IsWindowVisible(hwnd) } == 0 {
        return 1;
    }
    let mut buf = [0u16; 512];
    let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return 1;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    found.push((pid, String::from_utf16_lossy(&buf[..len as usize])));
    1 // keep enumerating
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
    };

    use super::visible_windows;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    #[test]
    fn finds_a_visible_window_by_owner_and_title() {
        let title = format!("bench window test {}", std::process::id());
        let (class, text) = (wide("STATIC"), wide(&title));
        // SAFETY: both strings are NUL-terminated and outlive the call; a top-level STATIC
        // window needs no parent, menu or instance.
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                text.as_ptr(),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                0,
                0,
                200,
                100,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        assert!(!hwnd.is_null(), "CreateWindowExW failed");
        let found = visible_windows()
            .into_iter()
            .any(|(pid, t)| pid == std::process::id() && t == title);
        // SAFETY: this thread created hwnd above.
        unsafe { DestroyWindow(hwnd) };
        assert!(found);
    }
}
