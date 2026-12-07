use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

#[cfg(windows)]
mod win_proc {
    use super::*;
    use std::collections::HashSet;
    use std::mem;
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, TerminateProcess, PROCESS_TERMINATE,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindow, GetWindowLongW, GetWindowTextLengthW, GetWindowThreadProcessId,
        IsIconic, IsWindowVisible, PostMessageW, SetForegroundWindow, ShowWindowAsync, GWL_EXSTYLE,
        GW_OWNER, SW_RESTORE, WM_CLOSE, WS_EX_TOOLWINDOW,
    };

    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const AGY_PROCESS_NAME: &[u8] = b"Antigravity.exe";

    fn is_antigravity_name(name: &[u16]) -> bool {
        name.get(AGY_PROCESS_NAME.len()) == Some(&0)
            && name.iter().zip(AGY_PROCESS_NAME).all(|(&actual, expected)| {
                u8::try_from(actual).is_ok_and(|actual| actual.eq_ignore_ascii_case(expected))
            })
    }

    // The status probe can stop at the first match; closing still visits every matching PID.
    fn visit_antigravity_pids(mut visit: impl FnMut(u32) -> bool) {
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE {
                return;
            }
            let mut entry: PROCESSENTRY32W = mem::zeroed();
            entry.dwSize = mem::size_of::<PROCESSENTRY32W>() as u32;
            if Process32FirstW(snap, &mut entry) != 0 {
                loop {
                    if is_antigravity_name(&entry.szExeFile) && !visit(entry.th32ProcessID) {
                        break;
                    }
                    if Process32NextW(snap, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
        }
    }

    fn find_antigravity_pids() -> Vec<u32> {
        let mut pids = Vec::new();
        visit_antigravity_pids(|pid| {
            pids.push(pid);
            true
        });
        pids
    }

    pub fn is_antigravity_running() -> bool {
        let mut running = false;
        visit_antigravity_pids(|_| {
            running = true;
            false
        });
        running
    }

    unsafe extern "system" fn enum_close_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let targets = &*(lparam as *const HashSet<u32>);
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if targets.contains(&pid) {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
        1
    }

    pub fn close_antigravity_gracefully(timeout: Duration) -> Result<(), String> {
        let pids = find_antigravity_pids();
        if pids.is_empty() {
            return Ok(());
        }

        // Step 1: Send WM_CLOSE to all windows owned by Antigravity.exe
        let target_set: HashSet<u32> = pids.into_iter().collect();
        unsafe {
            EnumWindows(
                Some(enum_close_cb),
                &target_set as *const HashSet<u32> as LPARAM,
            );
        }

        // Step 2: Poll until exited or timeout
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if !is_antigravity_running() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(200));
        }

        // Step 3: Force terminate remaining Antigravity.exe processes
        let remaining = find_antigravity_pids();
        for pid in remaining {
            unsafe {
                let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
                if !handle.is_null() {
                    TerminateProcess(handle, 1);
                    CloseHandle(handle);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(450));
        Ok(())
    }

    struct MainWindowSearch {
        pids: HashSet<u32>,
        found: HWND,
    }

    // A main window is visible (minimized windows still are), unowned, titled and not a tool window.
    unsafe extern "system" fn enum_main_window_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let search = &mut *(lparam as *mut MainWindowSearch);
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if !search.pids.contains(&pid)
            || IsWindowVisible(hwnd) == 0
            || !GetWindow(hwnd, GW_OWNER).is_null()
            || (GetWindowLongW(hwnd, GWL_EXSTYLE) as u32) & WS_EX_TOOLWINDOW != 0
            || GetWindowTextLengthW(hwnd) == 0
        {
            return 1;
        }
        // EnumWindows walks top-down, so the first match is the most recently used Antigravity window.
        search.found = hwnd;
        0
    }

    /// Bring the running Antigravity window to the front, restoring it if it is minimized.
    /// One process snapshot and one window walk per click; nothing runs in the background.
    pub fn focus_antigravity() -> bool {
        let pids: HashSet<u32> = find_antigravity_pids().into_iter().collect();
        if pids.is_empty() {
            return false;
        }
        let mut search = MainWindowSearch { pids, found: std::ptr::null_mut() };
        unsafe {
            EnumWindows(
                Some(enum_main_window_cb),
                &mut search as *mut MainWindowSearch as LPARAM,
            );
            if search.found.is_null() {
                return false;
            }
            if IsIconic(search.found) != 0 {
                ShowWindowAsync(search.found, SW_RESTORE);
            }
            // Allowed because the panel, which the user just clicked, is the foreground window.
            SetForegroundWindow(search.found);
        }
        true
    }

    pub fn launch_antigravity(exe: &Path) -> Result<(), String> {
        Command::new(exe)
            .creation_flags(DETACHED_PROCESS)
            .spawn()
            .map_err(|e| format!("Failed to launch {}: {e}", exe.display()))?;
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::is_antigravity_name;

        #[test]
        fn matches_only_the_antigravity_exe_name() {
            let name = |value: &str| value.encode_utf16().chain([0, 0]).collect::<Vec<_>>();
            assert!(is_antigravity_name(&name("Antigravity.exe")));
            assert!(is_antigravity_name(&name("ANTIGRAVITY.EXE")));
            assert!(!is_antigravity_name(&name("Antigravity.exe.old")));
            assert!(!is_antigravity_name(&name("AntigravityPanel.exe")));
            assert!(!is_antigravity_name(&name("Antigravity")));
        }
    }
}

#[cfg(not(windows))]
mod win_proc {
    use super::*;
    pub fn is_antigravity_running() -> bool {
        false
    }
    pub fn close_antigravity_gracefully(_timeout: Duration) -> Result<(), String> {
        Ok(())
    }
    pub fn focus_antigravity() -> bool {
        false
    }
    pub fn launch_antigravity(exe: &Path) -> Result<(), String> {
        Command::new(exe)
            .spawn()
            .map_err(|e| format!("Failed to launch {}: {e}", exe.display()))?;
        Ok(())
    }
}

pub use win_proc::{
    close_antigravity_gracefully, focus_antigravity, is_antigravity_running, launch_antigravity,
};
