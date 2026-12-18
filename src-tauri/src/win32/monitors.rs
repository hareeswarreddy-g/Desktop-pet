use crate::state::{MonitorInfoDto, RectDto, TaskbarEdge, TaskbarInfoDto, VisualInsets};

#[cfg(windows)]
use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
#[cfg(windows)]
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
#[cfg(windows)]
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
#[cfg(windows)]
use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETTASKBARPOS, APPBARDATA};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

#[cfg(windows)]
unsafe extern "system" fn enum_monitor_cb(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let out = unsafe { &mut *(lparam.0 as *mut Vec<MonitorInfoDto>) };
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };

    if unsafe { GetMonitorInfoW(hmonitor, &mut mi) }.as_bool() {
        let mut dpi_x: u32 = 96;
        let mut dpi_y: u32 = 96;
        let _ = unsafe { GetDpiForMonitor(hmonitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
        let scale_factor = (dpi_x as f64 / 96.0).max(1.0);
        let is_primary = (mi.dwFlags & MONITORINFOF_PRIMARY) != 0;
        let idx = out.len();

        out.push(MonitorInfoDto {
            index: idx,
            bounds: RectDto {
                left: mi.rcMonitor.left,
                top: mi.rcMonitor.top,
                right: mi.rcMonitor.right,
                bottom: mi.rcMonitor.bottom,
            },
            work_area: RectDto {
                left: mi.rcWork.left,
                top: mi.rcWork.top,
                right: mi.rcWork.right,
                bottom: mi.rcWork.bottom,
            },
            dpi_x,
            dpi_y,
            scale_factor,
            is_primary,
        });
    }

    BOOL(1)
}

#[cfg(windows)]
pub fn get_all_monitors() -> Vec<MonitorInfoDto> {
    let mut monitors: Vec<MonitorInfoDto> = Vec::new();
    let ptr = LPARAM(&mut monitors as *mut _ as isize);
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(enum_monitor_cb), ptr);
    }
    monitors
}

#[cfg(not(windows))]
pub fn get_all_monitors() -> Vec<MonitorInfoDto> {
    vec![MonitorInfoDto {
        index: 0,
        bounds: RectDto {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        },
        work_area: RectDto {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1032,
        },
        dpi_x: 96,
        dpi_y: 96,
        scale_factor: 1.0,
        is_primary: true,
    }]
}

#[cfg(windows)]
pub fn get_taskbar_info() -> Option<TaskbarInfoDto> {
    let mut abd = APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        ..Default::default()
    };
    let res = unsafe { SHAppBarMessage(ABM_GETTASKBARPOS, &mut abd) };
    if res != 0 {
        let edge = match abd.uEdge {
            0 => TaskbarEdge::Left,
            1 => TaskbarEdge::Top,
            2 => TaskbarEdge::Right,
            _ => TaskbarEdge::Bottom,
        };
        Some(TaskbarInfoDto {
            edge,
            rect: RectDto {
                left: abd.rc.left,
                top: abd.rc.top,
                right: abd.rc.right,
                bottom: abd.rc.bottom,
            },
        })
    } else {
        None
    }
}

#[cfg(not(windows))]
pub fn get_taskbar_info() -> Option<TaskbarInfoDto> {
    None
}

fn distance_sq_to_rect(px: i64, py: i64, r: &RectDto) -> i64 {
    let dx = if px < r.left as i64 {
        r.left as i64 - px
    } else if px > r.right as i64 {
        px - r.right as i64
    } else {
        0
    };
    let dy = if py < r.top as i64 {
        r.top as i64 - py
    } else if py > r.bottom as i64 {
        py - r.bottom as i64
    } else {
        0
    };
    dx * dx + dy * dy
}

/// Clamps the window position so the companion's visual body stays completely
/// inside the nearest monitor's work area while permitting transparent margins
/// to hug the screen edges and taskbar.
pub fn clamp_window_to_monitors(
    x: i32,
    y: i32,
    win_w: i32,
    win_h: i32,
    insets: VisualInsets,
    scale_factor: f64,
) -> (i32, i32) {
    let monitors = get_all_monitors();
    if monitors.is_empty() {
        return (x, y);
    }

    let left_in = (insets.left * scale_factor).round() as i32;
    let right_in = (insets.right * scale_factor).round() as i32;
    let top_in = (insets.top * scale_factor).round() as i32;
    let bottom_in = (insets.bottom * scale_factor).round() as i32;

    let vis_w = (win_w - left_in - right_in).max(40);
    let vis_h = (win_h - top_in - bottom_in).max(40);

    let center_x = (x + left_in + vis_w / 2) as i64;
    let center_y = (y + top_in + vis_h / 2) as i64;

    let target = monitors
        .iter()
        .min_by_key(|m| distance_sq_to_rect(center_x, center_y, &m.work_area))
        .unwrap();

    let work = &target.work_area;
    let min_x = work.left - left_in;
    let max_x = (work.right - win_w + right_in).max(min_x);
    let min_y = work.top - top_in;
    let max_y = (work.bottom - win_h + bottom_in).max(min_y);

    (x.clamp(min_x, max_x), y.clamp(min_y, max_y))
}

pub fn default_spawn_position(
    win_w: i32,
    win_h: i32,
    insets: VisualInsets,
    scale_factor: f64,
) -> (i32, i32) {
    let monitors = get_all_monitors();
    let primary = monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first());

    if let Some(mon) = primary {
        let right_in = (insets.right * scale_factor).round() as i32;
        let bottom_in = (insets.bottom * scale_factor).round() as i32;
        let margin = (48.0 * scale_factor).round() as i32;
        let raw_x = mon.work_area.right - win_w + right_in - margin;
        let raw_y = mon.work_area.bottom - win_h + bottom_in;
        clamp_window_to_monitors(raw_x, raw_y, win_w, win_h, insets, scale_factor)
    } else {
        (300, 300)
    }
}
