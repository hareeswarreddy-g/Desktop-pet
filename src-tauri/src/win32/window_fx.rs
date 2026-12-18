use tauri::{PhysicalPosition, Position, WebviewWindow};

#[cfg(windows)]
use std::ffi::c_void;
#[cfg(windows)]
use windows::Win32::Foundation::{BOOL, COLORREF, HWND};
#[cfg(windows)]
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR,
    DWMWA_USE_IMMERSIVE_DARK_MODE,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
};

/// Applies a pure black (OLED) or light Windows 11 titlebar frame to Control Studio.
pub fn apply_window_theme_frame(window: &WebviewWindow, is_dark: bool) {
    #[cfg(windows)]
    {
        if let Ok(raw_hwnd) = window.hwnd() {
            let hwnd = HWND(raw_hwnd.0 as *mut std::ffi::c_void);
            let dark_flag: BOOL = BOOL(if is_dark { 1 } else { 0 });
            // Win32 COLORREF is 0x00BBGGRR
            let caption_color = COLORREF(if is_dark { 0x00070505 } else { 0x00FBF5F1 });
            let border_color = COLORREF(if is_dark { 0x001E1C1A } else { 0x00E6DFD8 });
            unsafe {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_USE_IMMERSIVE_DARK_MODE,
                    (&dark_flag as *const BOOL).cast::<c_void>(),
                    std::mem::size_of::<BOOL>() as u32,
                );
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_CAPTION_COLOR,
                    (&caption_color as *const COLORREF).cast::<c_void>(),
                    std::mem::size_of::<COLORREF>() as u32,
                );
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_BORDER_COLOR,
                    (&border_color as *const COLORREF).cast::<c_void>(),
                    std::mem::size_of::<COLORREF>() as u32,
                );
            }
        }
    }
    #[cfg(not(windows))]
    let _ = (window, is_dark);
}

/// Moves the overlay window without stealing OS focus from the active foreground app.
pub fn move_window_no_activate(window: &WebviewWindow, x: i32, y: i32) -> Result<(), String> {
    #[cfg(windows)]
    {
        if let Ok(raw_hwnd) = window.hwnd() {
            let hwnd = HWND(raw_hwnd.0 as *mut std::ffi::c_void);
            let res = unsafe {
                SetWindowPos(
                    hwnd,
                    None,
                    x,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                )
            };
            if res.is_ok() {
                return Ok(());
            }
        }
    }

    window
        .set_position(Position::Physical(PhysicalPosition::new(x, y)))
        .map_err(|e| e.to_string())
}
