use serde::Serialize;

#[cfg(windows)]
use windows::core::PWSTR;
#[cfg(windows)]
use windows::Win32::Foundation::CloseHandle;
#[cfg(windows)]
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
#[cfg(windows)]
use windows::Win32::System::SystemInformation::{GetTickCount, GlobalMemoryStatusEx, MEMORYSTATUSEX};
#[cfg(windows)]
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
};

#[derive(Debug, Clone, Serialize)]
pub struct DesktopContextSnapshot {
    pub awareness_enabled: bool,
    pub app_process: String,
    pub app_category: String,
    pub window_hint: String,
    pub idle_secs: u64,
    pub time_bucket: usize,
    pub time_label: String,
    pub system_ram_used_pct: u32,
    pub system_ram_total_gb: f64,
    pub battery_pct: Option<u8>,
    pub charging: Option<bool>,
}

pub fn local_time_bucket() -> (usize, &'static str) {
    // Derive approximate local hour cleanly via Windows GetLocalTime when available, fallback epoch
    #[cfg(windows)]
    {
        #[repr(C)]
        struct SystemTime {
            w_year: u16,
            w_month: u16,
            w_day_of_week: u16,
            w_day: u16,
            w_hour: u16,
            w_minute: u16,
            w_second: u16,
            w_milliseconds: u16,
        }
        extern "system" {
            fn GetLocalTime(lp_system_time: *mut SystemTime);
        }
        let mut st = SystemTime {
            w_year: 0,
            w_month: 0,
            w_day_of_week: 0,
            w_day: 0,
            w_hour: 12,
            w_minute: 0,
            w_second: 0,
            w_milliseconds: 0,
        };
        unsafe { GetLocalTime(&mut st) };
        let h = st.w_hour;
        return match h {
            5..=11 => (0, "Morning"),
            12..=16 => (1, "Afternoon"),
            17..=20 => (2, "Evening"),
            21..=23 => (3, "Night"),
            _ => (4, "Late Night"),
        };
    }
    #[cfg(not(windows))]
    {
        (1, "Afternoon")
    }
}

pub fn classify_process(proc_name: &str, title_lower: &str) -> &'static str {
    let p = proc_name.to_ascii_lowercase();
    if p.contains("code")
        || p.contains("devenv")
        || p.contains("idea")
        || p.contains("pycharm")
        || p.contains("rustrover")
        || p.contains("windowsterminal")
        || p == "wt.exe"
        || p.contains("powershell")
        || p.contains("cmd.exe")
        || p.contains("cursor")
    {
        "coding"
    } else if p.contains("chrome")
        || p.contains("msedge")
        || p.contains("firefox")
        || p.contains("brave")
        || p.contains("opera")
        || p.contains("arc")
    {
        if title_lower.contains("youtube") || title_lower.contains("netflix") || title_lower.contains("twitch") {
            "media"
        } else if title_lower.contains("github") || title_lower.contains("localhost") || title_lower.contains("docs") {
            "coding"
        } else {
            "browser"
        }
    } else if p.contains("winword")
        || p.contains("excel")
        || p.contains("powerpnt")
        || p.contains("notion")
        || p.contains("obsidian")
        || p.contains("notepad")
        || p.contains("acrobat")
    {
        "docs"
    } else if p.contains("spotify")
        || p.contains("vlc")
        || p.contains("mpv")
        || p.contains("wmplayer")
    {
        "media"
    } else if p.contains("discord")
        || p.contains("slack")
        || p.contains("teams")
        || p.contains("whatsapp")
        || p.contains("telegram")
    {
        "comms"
    } else if p.contains("steam") || p.contains("epicgames") || p.contains("valorant") {
        "gaming"
    } else if p.contains("explorer") {
        "desktop"
    } else {
        "general"
    }
}

/// Captures privacy-safe desktop awareness: active app category, user idle seconds (no keystroke logging),
/// system memory utilization, and battery status. Respects `awareness_enabled`.
pub fn read_desktop_context(awareness_enabled: bool) -> DesktopContextSnapshot {
    let (time_bucket, time_label) = local_time_bucket();

    #[cfg(windows)]
    {
        let mut ram_used_pct = 0u32;
        let mut ram_total_gb = 0.0f64;
        unsafe {
            let mut mem = MEMORYSTATUSEX {
                dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
                ..Default::default()
            };
            if GlobalMemoryStatusEx(&mut mem).is_ok() {
                ram_used_pct = mem.dwMemoryLoad;
                ram_total_gb = ((mem.ullTotalPhys as f64 / (1024.0 * 1024.0 * 1024.0)) * 10.0).round() / 10.0;
            }
        }

        let mut battery_pct = None;
        let mut charging = None;
        unsafe {
            let mut ps = SYSTEM_POWER_STATUS::default();
            if GetSystemPowerStatus(&mut ps).is_ok() && ps.BatteryLifePercent <= 100 {
                battery_pct = Some(ps.BatteryLifePercent);
                charging = Some(ps.ACLineStatus == 1);
            }
        }

        let idle_secs = unsafe {
            let mut lii = LASTINPUTINFO {
                cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
                dwTime: 0,
            };
            if GetLastInputInfo(&mut lii).as_bool() {
                let now = GetTickCount();
                (now.wrapping_sub(lii.dwTime) / 1000) as u64
            } else {
                0
            }
        };

        if !awareness_enabled {
            return DesktopContextSnapshot {
                awareness_enabled: false,
                app_process: "private".to_string(),
                app_category: "private".to_string(),
                window_hint: "Context awareness paused".to_string(),
                idle_secs,
                time_bucket,
                time_label: time_label.to_string(),
                system_ram_used_pct: ram_used_pct,
                system_ram_total_gb: ram_total_gb,
                battery_pct,
                charging,
            };
        }

        let mut proc_name = "desktop".to_string();
        let mut title_hint = String::new();
        unsafe {
            let hwnd = GetForegroundWindow();
            if !hwnd.0.is_null() {
                let mut buf = [0u16; 128];
                let len = GetWindowTextW(hwnd, &mut buf);
                if len > 0 {
                    let raw = String::from_utf16_lossy(&buf[..len as usize]);
                    // Keep only concise high-level window hint (avoid leaking sensitive titles)
                    title_hint = raw.chars().take(48).collect();
                }

                let mut pid: u32 = 0;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if pid != 0 {
                    if let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                        let mut pbuf = [0u16; 260];
                        let mut plen = pbuf.len() as u32;
                        if QueryFullProcessImageNameW(
                            handle,
                            PROCESS_NAME_FORMAT(0),
                            PWSTR(pbuf.as_mut_ptr()),
                            &mut plen,
                        )
                        .is_ok()
                        {
                            let full = String::from_utf16_lossy(&pbuf[..plen as usize]);
                            if let Some(name) = full.rsplit('\\').next() {
                                proc_name = name.to_string();
                            }
                        }
                        let _ = CloseHandle(handle);
                    }
                }
            }
        }

        let category = classify_process(&proc_name, &title_hint.to_ascii_lowercase()).to_string();

        DesktopContextSnapshot {
            awareness_enabled: true,
            app_process: proc_name,
            app_category: category,
            window_hint: title_hint,
            idle_secs,
            time_bucket,
            time_label: time_label.to_string(),
            system_ram_used_pct: ram_used_pct,
            system_ram_total_gb: ram_total_gb,
            battery_pct,
            charging,
        }
    }

    #[cfg(not(windows))]
    {
        DesktopContextSnapshot {
            awareness_enabled,
            app_process: "desktop".to_string(),
            app_category: "desktop".to_string(),
            window_hint: String::new(),
            idle_secs: 0,
            time_bucket,
            time_label: time_label.to_string(),
            system_ram_used_pct: 0,
            system_ram_total_gb: 0.0,
            battery_pct: None,
            charging: None,
        }
    }
}
