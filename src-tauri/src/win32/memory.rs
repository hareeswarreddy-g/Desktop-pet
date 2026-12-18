use crate::state::MemoryStatsDto;

#[cfg(windows)]
use std::collections::{HashMap, HashSet};
#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
#[cfg(windows)]
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
#[cfg(windows)]
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX,
};
#[cfg(windows)]
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
};

#[cfg(windows)]
fn utf16_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

#[cfg(windows)]
fn query_pid_memory(pid: u32) -> Option<(u64, u64)> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, false, pid).ok()?;
        let mut pmc = PROCESS_MEMORY_COUNTERS_EX {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            ..Default::default()
        };
        let res = GetProcessMemoryInfo(
            handle,
            (&mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            pmc.cb,
        );
        let _ = CloseHandle(handle);
        res.ok()?;
        Some((pmc.WorkingSetSize as u64, pmc.PrivateUsage as u64))
    }
}

#[cfg(windows)]
pub fn get_process_tree_memory() -> MemoryStatsDto {
    let root_pid = std::process::id();
    let mut children_by_parent: HashMap<u32, Vec<(u32, String)>> = HashMap::new();

    unsafe {
        if let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            if snap != INVALID_HANDLE_VALUE {
                let mut entry = PROCESSENTRY32W {
                    dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                    ..Default::default()
                };
                if Process32FirstW(snap, &mut entry).is_ok() {
                    loop {
                        let name = utf16_to_string(&entry.szExeFile);
                        children_by_parent
                            .entry(entry.th32ParentProcessID)
                            .or_default()
                            .push((entry.th32ProcessID, name));
                        if Process32NextW(snap, &mut entry).is_err() {
                            break;
                        }
                    }
                }
                let _ = CloseHandle(snap);
            }
        }
    }

    // BFS from root_pid across descendant msedgewebview2.exe processes
    let mut visited = HashSet::new();
    let mut queue = vec![root_pid];
    visited.insert(root_pid);

    let mut rust_ws: u64 = 0;
    let mut webview_ws: u64 = 0;
    let mut total_private: u64 = 0;
    let mut process_count: usize = 0;

    while let Some(pid) = queue.pop() {
        if let Some((ws, priv_bytes)) = query_pid_memory(pid) {
            process_count += 1;
            total_private += priv_bytes;
            if pid == root_pid {
                rust_ws += ws;
            } else {
                webview_ws += ws;
            }
        }

        if let Some(children) = children_by_parent.get(&pid) {
            for (child_pid, child_name) in children {
                let lower = child_name.to_ascii_lowercase();
                if lower.contains("msedgewebview2") && visited.insert(*child_pid) {
                    queue.push(*child_pid);
                }
            }
        }
    }

    let to_mb = |bytes: u64| ((bytes as f64 / (1024.0 * 1024.0)) * 10.0).round() / 10.0;
    let rust_mb = to_mb(rust_ws);
    let webview_mb = to_mb(webview_ws);

    MemoryStatsDto {
        rust_working_set_mb: rust_mb,
        webview_working_set_mb: webview_mb,
        total_working_set_mb: to_mb(rust_ws + webview_ws),
        total_private_commit_mb: to_mb(total_private),
        process_count,
        budget_mb: 2048.0,
    }
}

#[cfg(not(windows))]
pub fn get_process_tree_memory() -> MemoryStatsDto {
    MemoryStatsDto {
        rust_working_set_mb: 0.0,
        webview_working_set_mb: 0.0,
        total_working_set_mb: 0.0,
        total_private_commit_mb: 0.0,
        process_count: 1,
        budget_mb: 2048.0,
    }
}
