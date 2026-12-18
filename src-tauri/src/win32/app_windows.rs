use crate::state::RectDto;
use crate::win32::monitors::get_all_monitors;

#[cfg(windows)]
use std::ffi::c_void;
#[cfg(windows)]
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
#[cfg(windows)]
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowLongW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, GWL_EXSTYLE,
    WS_EX_TOOLWINDOW,
};

#[cfg(windows)]
struct EnumCtx {
    exclude_pid: u32,
    out: Vec<RectDto>,
}

#[cfg(windows)]
unsafe extern "system" fn enum_window_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = unsafe { &mut *(lparam.0 as *mut EnumCtx) };

    if !unsafe { IsWindowVisible(hwnd) }.as_bool() || unsafe { IsIconic(hwnd) }.as_bool() {
        return BOOL(1);
    }

    let mut pid: u32 = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == ctx.exclude_pid {
        return BOOL(1);
    }

    let ex_style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
    if (ex_style & WS_EX_TOOLWINDOW.0) != 0 {
        return BOOL(1);
    }

    let mut cloaked: u32 = 0;
    let cloak_ok = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&mut cloaked as *mut u32).cast::<c_void>(),
            std::mem::size_of::<u32>() as u32,
        )
    };
    if cloak_ok.is_ok() && cloaked != 0 {
        return BOOL(1);
    }

    let mut rect = RECT::default();
    let bounds_res = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut rect as *mut RECT).cast::<c_void>(),
            std::mem::size_of::<RECT>() as u32,
        )
    };
    if bounds_res.is_err() {
        return BOOL(1);
    }

    let w = rect.right - rect.left;
    let h = rect.bottom - rect.top;
    if w >= 220 && h >= 120 {
        ctx.out.push(RectDto {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        });
    }

    BOOL(1)
}

/// Returns top-level visible, un-cloaked application window rectangles in physical screen
/// coordinates so companions can sit or walk along window top edges without reading window
/// titles or capturing screenshots.
#[cfg(windows)]
pub fn get_visible_window_ledges() -> Vec<RectDto> {
    let mut ctx = EnumCtx {
        exclude_pid: std::process::id(),
        out: Vec::new(),
    };
    let ptr = LPARAM(&mut ctx as *mut _ as isize);
    unsafe {
        let _ = EnumWindows(Some(enum_window_cb), ptr);
    }

    let monitors = get_all_monitors();
    ctx.out
        .into_iter()
        .filter(|r| {
            monitors.iter().any(|m| {
                let cx = (r.left + r.right) / 2;
                let cy = (r.top + r.bottom) / 2;
                cx >= m.work_area.left
                    && cx <= m.work_area.right
                    && cy >= m.work_area.top
                    && cy <= m.work_area.bottom
                    && r.top >= m.work_area.top + 42
                    && r.top <= m.work_area.bottom - 50
            })
        })
        .take(18)
        .collect()
}

#[cfg(not(windows))]
pub fn get_visible_window_ledges() -> Vec<RectDto> {
    Vec::new()
}
