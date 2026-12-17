//! The window's icon on the taskbar and in Alt+Tab: the white one on a dark taskbar, the dark one
//! on a light taskbar. The icon of the .exe file itself cannot change with the theme.
// Window messages and the registry are Win32 FFI; each block says what it relies on.
#![allow(unsafe_code)]

use std::ptr::{null, null_mut};

use gpui::{App, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, HWND};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_SHARED, LoadImageW, SM_CXICON,
    SM_CXSMICON, SendMessageW, WM_SETICON,
};
use windows_sys::w;

/// Resource ids, from `crates/app/build.rs`.
const LIGHT_ICON: u16 = 1;
const DARK_ICON: u16 = 2;

/// Sets the icon, now and whenever Windows switches between light and dark. GPUI reports that for
/// the app theme: a change of only the taskbar's theme shows after a restart.
pub fn follow_theme(window: &mut Window, _cx: &mut App) {
    set(window);
    window
        .observe_window_appearance(|window, _| set(window))
        .detach();
}

fn set(window: &Window) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let hwnd = handle.hwnd.get() as HWND;
    let id = icon_for(taskbar_is_light());
    for (kind, metric) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
        // SAFETY: the module is this program, and a number below 65536 is a valid resource name.
        // Windows owns a shared icon, so there is nothing to free.
        let icon = unsafe {
            let size = GetSystemMetrics(metric);
            let module = GetModuleHandleW(null());
            LoadImageW(
                module,
                id as usize as *const u16,
                IMAGE_ICON,
                size,
                size,
                LR_SHARED,
            )
        };
        // Programs other than app.exe, such as the examples, have no icons.
        if !icon.is_null() {
            // SAFETY: hwnd is this window, which is open, and the icon stays loaded.
            unsafe { SendMessageW(hwnd, WM_SETICON, kind as usize, icon as isize) };
        }
    }
}

fn icon_for(light_taskbar: bool) -> u16 {
    if light_taskbar { DARK_ICON } else { LIGHT_ICON }
}

/// Windows has no API for the taskbar's theme, only this registry value. Dark when it is missing.
fn taskbar_is_light() -> bool {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: the names are static strings, and value and size are live locals of the size stated.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    status == ERROR_SUCCESS && value != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_contrasts_with_the_taskbar() {
        assert_eq!(icon_for(false), LIGHT_ICON);
        assert_eq!(icon_for(true), DARK_ICON);
    }
}
