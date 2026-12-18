use crate::ai::actions::launch_known_app;
use std::ffi::c_void;
use std::thread;
use std::time::Duration;

#[cfg(windows)]
use windows::core::PWSTR;
#[cfg(windows)]
use windows::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM};
#[cfg(windows)]
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
#[cfg(windows)]
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
    PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
    VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DOWN, VK_RETURN,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    SetForegroundWindow, ShowWindow, SW_RESTORE,
};

#[cfg(windows)]
fn get_hwnd_process_and_title(hwnd: HWND) -> (String, String) {
    let mut title = String::new();
    let mut proc_path = String::new();

    unsafe {
        let mut tbuf = [0u16; 128];
        let tlen = GetWindowTextW(hwnd, &mut tbuf);
        if tlen > 0 {
            title = String::from_utf16_lossy(&tbuf[..tlen as usize]);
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
                    proc_path = String::from_utf16_lossy(&pbuf[..plen as usize]);
                }
                let _ = CloseHandle(handle);
            }
        }
    }

    (proc_path, title)
}

#[cfg(windows)]
fn is_whatsapp_hwnd(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    let (proc_path, title) = get_hwnd_process_and_title(hwnd);
    let p_low = proc_path.to_ascii_lowercase();
    let t_low = title.to_ascii_lowercase();
    p_low.contains("whatsapp") || t_low.contains("whatsapp")
}

#[cfg(windows)]
struct FindWaCtx {
    exclude_pid: u32,
    found: Option<HWND>,
}

#[cfg(windows)]
unsafe extern "system" fn enum_wa_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = unsafe { &mut *(lparam.0 as *mut FindWaCtx) };
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return BOOL(1);
    }
    let mut pid: u32 = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == ctx.exclude_pid {
        return BOOL(1);
    }
    let mut cloaked: u32 = 0;
    let _ = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&mut cloaked as *mut u32).cast::<c_void>(),
            std::mem::size_of::<u32>() as u32,
        )
    };
    if cloaked != 0 {
        return BOOL(1);
    }
    if is_whatsapp_hwnd(hwnd) {
        ctx.found = Some(hwnd);
        return BOOL(0);
    }
    BOOL(1)
}

#[cfg(windows)]
fn find_whatsapp_hwnd() -> Option<HWND> {
    let mut ctx = FindWaCtx {
        exclude_pid: std::process::id(),
        found: None,
    };
    let lparam = LPARAM(&mut ctx as *mut _ as isize);
    unsafe {
        let _ = EnumWindows(Some(enum_wa_cb), lparam);
    }
    ctx.found
}

#[cfg(windows)]
fn focus_hwnd(hwnd: HWND) -> bool {
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let fg = GetForegroundWindow();
        if fg == hwnd {
            return true;
        }
        let cur_tid = GetCurrentThreadId();
        let fg_tid = if !fg.0.is_null() {
            GetWindowThreadProcessId(fg, None)
        } else {
            0
        };
        if fg_tid != 0 && fg_tid != cur_tid {
            let _ = AttachThreadInput(cur_tid, fg_tid, true);
        }
        let ok = SetForegroundWindow(hwnd).as_bool();
        if fg_tid != 0 && fg_tid != cur_tid {
            let _ = AttachThreadInput(cur_tid, fg_tid, false);
        }
        ok || is_whatsapp_hwnd(GetForegroundWindow())
    }
}

#[cfg(windows)]
fn make_vk_input(vk: u16, key_up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: 0,
                dwFlags: if key_up { KEYEVENTF_KEYUP } else { Default::default() },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

#[cfg(windows)]
fn send_vk(vk: u16) {
    let inputs = [make_vk_input(vk, false), make_vk_input(vk, true)];
    unsafe {
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

#[cfg(windows)]
fn send_ctrl_vk(vk: u16) {
    let inputs = [
        make_vk_input(VK_CONTROL.0, false),
        make_vk_input(vk, false),
        make_vk_input(vk, true),
        make_vk_input(VK_CONTROL.0, true),
    ];
    unsafe {
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

#[cfg(windows)]
fn send_unicode_text(text: &str) {
    // Strip newlines cleanly so Enter/Return is NEVER pressed accidentally inside WhatsApp!
    let sanitized: String = text
        .chars()
        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
        .collect();

    let mut inputs = Vec::new();
    for code_unit in sanitized.encode_utf16() {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: code_unit,
                    dwFlags: KEYEVENTF_UNICODE,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: code_unit,
                    dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }

    if !inputs.is_empty() {
        // Send in modest chunks to preserve reliable ordering inside WinUI3 text controls
        for chunk in inputs.chunks(40) {
            unsafe {
                let _ = SendInput(chunk, std::mem::size_of::<INPUT>() as i32);
            }
            thread::sleep(Duration::from_millis(12));
        }
    }
}

pub fn sanitize_whatsapp_message(raw: &str) -> String {
    raw.trim()
        .chars()
        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
        .collect::<String>()
}

/// Opens WhatsApp Desktop, searches `contact_name`, selects the top matching chat,
/// types `message` into the compose box, and STOPS without pressing Send.
pub fn prepare_whatsapp_draft(contact_name: &str, message: &str) -> Result<String, String> {
    let contact = contact_name.trim();
    let msg = sanitize_whatsapp_message(message);
    if contact.is_empty() {
        return Err("Please provide a WhatsApp contact name.".to_string());
    }
    if msg.is_empty() {
        return Err("Please provide a message to type.".to_string());
    }

    #[cfg(windows)]
    {
        let mut wa_hwnd = find_whatsapp_hwnd();
        if wa_hwnd.is_none() {
            launch_known_app("whatsapp")?;
            for _ in 0..36 {
                thread::sleep(Duration::from_millis(250));
                wa_hwnd = find_whatsapp_hwnd();
                if wa_hwnd.is_some() {
                    break;
                }
            }
        }

        let hwnd = wa_hwnd.ok_or_else(|| {
            "Could not detect an open WhatsApp Desktop window. Please make sure WhatsApp Desktop is installed and unlocked.".to_string()
        })?;

        if !focus_hwnd(hwnd) {
            thread::sleep(Duration::from_millis(250));
            let _ = focus_hwnd(hwnd);
        }
        thread::sleep(Duration::from_millis(750));

        if !is_whatsapp_hwnd(unsafe { GetForegroundWindow() }) {
            return Err("WhatsApp Desktop did not receive focus; stopped safely before typing.".to_string());
        }

        // 1. Focus WhatsApp Search bar (Ctrl+F), clear any previous query, type contact name
        send_ctrl_vk(b'F' as u16);
        thread::sleep(Duration::from_millis(300));
        send_ctrl_vk(b'A' as u16);
        thread::sleep(Duration::from_millis(80));
        send_vk(VK_BACK.0);
        thread::sleep(Duration::from_millis(140));

        if !is_whatsapp_hwnd(unsafe { GetForegroundWindow() }) {
            return Err("Focus left WhatsApp Desktop; aborted search cleanly.".to_string());
        }
        send_unicode_text(contact);

        // 2. Wait for search results to load, then select first chat (Down -> Enter)
        thread::sleep(Duration::from_millis(1150));
        if !is_whatsapp_hwnd(unsafe { GetForegroundWindow() }) {
            return Err("Focus left WhatsApp Desktop; stopped after typing contact search.".to_string());
        }
        send_vk(VK_DOWN.0);
        thread::sleep(Duration::from_millis(240));
        if !is_whatsapp_hwnd(unsafe { GetForegroundWindow() }) {
            return Err("Focus left WhatsApp Desktop; stopped before opening chat.".to_string());
        }
        send_vk(VK_RETURN.0);

        // 3. Wait for chat message input box focus, then type message and STOP (NEVER press Enter!)
        thread::sleep(Duration::from_millis(700));
        if !is_whatsapp_hwnd(unsafe { GetForegroundWindow() }) {
            return Err("Focus left WhatsApp Desktop; stopped before typing message.".to_string());
        }
        send_unicode_text(&msg);

        Ok(format!(
            "Opened WhatsApp, searched \"{contact}\", typed \"{msg}\", and stopped before sending. Review the chat in WhatsApp and press Send yourself!"
        ))
    }

    #[cfg(not(windows))]
    {
        let _ = (contact, msg);
        Err("WhatsApp Desktop automation is only supported on Windows 11.".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::sanitize_whatsapp_message;

    #[test]
    fn sanitizes_newlines_so_enter_is_never_triggered() {
        assert_eq!(sanitize_whatsapp_message("  Hello\nWorld\r\nTest  "), "Hello World  Test");
    }
}
