//! Low-memory helpers.
//!
//! WallShift runs in the tray most of the day. WebView2 keeps a few helper
//! processes alive, and Windows keeps their unused pages in the working set.
//! Trimming the working set releases those pages back to the OS, so the app
//! stays small while it is idle. Pages are loaded again automatically when
//! they are needed; nothing is freed that the app still uses.

#[cfg(windows)]
pub fn trim_working_set() {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
    use windows::Win32::System::Threading::{
        GetCurrentProcess, OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SET_QUOTA,
    };

    unsafe {
        let _ = EmptyWorkingSet(GetCurrentProcess());

        let snapshot = match CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            Ok(handle) => handle,
            Err(_) => return,
        };
        let mut entries: Vec<(u32, u32)> = Vec::new();
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                entries.push((entry.th32ProcessID, entry.th32ParentProcessID));
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);

        // Collect this process and every descendant (the WebView2 processes).
        let me = std::process::id();
        let mut pids = vec![me];
        let mut changed = true;
        while changed {
            changed = false;
            for (pid, parent) in &entries {
                if pids.contains(parent) && !pids.contains(pid) {
                    pids.push(*pid);
                    changed = true;
                }
            }
        }

        for pid in pids.into_iter().skip(1) {
            if let Ok(handle) =
                OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA, false, pid)
            {
                let _ = EmptyWorkingSet(handle);
                let _ = CloseHandle(handle);
            }
        }
    }
}

#[cfg(not(windows))]
pub fn trim_working_set() {}
