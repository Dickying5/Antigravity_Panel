use std::path::PathBuf;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const RUN_REG_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE_NAME: &str = "AntigravityPanel";

pub fn current_exe_path() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| format!("Cannot resolve current executable path: {e}"))
}

#[cfg(windows)]
pub fn open_https(url: &str) -> Result<(), String> {
    use std::ptr::null;
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let target: Vec<u16> = url.encode_utf16().chain([0]).collect();
    let result = unsafe { ShellExecuteW(std::ptr::null_mut(), null(), target.as_ptr(), null(), null(), SW_SHOWNORMAL) };
    if result as isize > 32 { Ok(()) } else { Err("Could not open the download in the default browser".into()) }
}

#[cfg(not(windows))]
pub fn open_https(_url: &str) -> Result<(), String> {
    Err("The download shortcut is available on Windows".into())
}

#[cfg(windows)]
pub fn default_language() -> crate::storage::AppLanguage {
    use crate::storage::AppLanguage::{En, ZhCn};
    use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let subkey: Vec<u16> = r"Software\Antigravity_Panel".encode_utf16().chain([0]).collect();
    let name: Vec<u16> = "InstallerLanguage".encode_utf16().chain([0]).collect();
    let mut language = 0u32;
    let mut size = 4u32;
    let found = unsafe { RegGetValueW(HKEY_CURRENT_USER, subkey.as_ptr(), name.as_ptr(),
        RRF_RT_REG_DWORD, std::ptr::null_mut(), (&mut language as *mut u32).cast(), &mut size) };
    if found != 0 {
        language = u32::from(unsafe { GetUserDefaultUILanguage() });
    }
    if language & 0x3ff == 0x04 { ZhCn } else { En }
}

#[cfg(not(windows))]
pub fn default_language() -> crate::storage::AppLanguage {
    crate::storage::AppLanguage::En
}

#[cfg(windows)]
static PANEL_LAUNCH_FOCUS: std::sync::Mutex<bool> = std::sync::Mutex::new(false);

#[cfg(windows)]
pub fn keep_panel_focus_on_launch(window: &tauri::WebviewWindow) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, LockSetForegroundWindow, LSFW_LOCK,
    };

    let Ok(hwnd) = window.hwnd() else { return false };
    let Ok(mut locked) = PANEL_LAUNCH_FOCUS.lock() else {
        return false;
    };
    // Only protect an already-focused panel. Windows still lets the user change
    // foreground windows with a click or Alt+Tab; never reclaim focus afterwards.
    let acquired = unsafe {
        GetForegroundWindow() == hwnd.0 && LockSetForegroundWindow(LSFW_LOCK) != 0
    };
    if acquired {
        *locked = true;
    }
    acquired
}

#[cfg(not(windows))]
pub fn keep_panel_focus_on_launch(_window: &tauri::WebviewWindow) -> bool {
    false
}

/// Clear our focus protection; Windows may already have lifted the lock on user input.
#[cfg(windows)]
pub fn release_panel_launch_focus() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{LockSetForegroundWindow, LSFW_UNLOCK};

    let Ok(mut locked) = PANEL_LAUNCH_FOCUS.lock() else {
        return false;
    };
    if !std::mem::take(&mut *locked) {
        return false;
    }
    unsafe { LockSetForegroundWindow(LSFW_UNLOCK) };
    true
}

#[cfg(not(windows))]
pub fn release_panel_launch_focus() -> bool {
    false
}

#[cfg(windows)]
pub fn is_autostart_enabled() -> bool {
    use std::ptr;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_ANY};

    let subkey: Vec<u16> = RUN_REG_SUBKEY.encode_utf16().chain([0]).collect();
    let value: Vec<u16> = RUN_VALUE_NAME.encode_utf16().chain([0]).collect();
    let mut size = 0;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_ANY,
            ptr::null_mut(),
            ptr::null_mut(),
            &mut size,
        ) == ERROR_SUCCESS
    }
}

#[cfg(not(windows))]
pub fn is_autostart_enabled() -> bool {
    false
}

#[cfg(windows)]
pub fn set_autostart_enabled(enabled: bool) -> Result<(), String> {
    let run_key = format!(r"HKCU\{RUN_REG_SUBKEY}");
    if enabled {
        let exe = current_exe_path()?;
        let val = format!("\"{}\" --autostart", exe.display());
        let status = Command::new("reg.exe")
            .args([
                "add",
                &run_key,
                "/v",
                RUN_VALUE_NAME,
                "/t",
                "REG_SZ",
                "/d",
                &val,
                "/f",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("Failed to update startup registry: {e}"))?;
        if !status.success() {
            return Err("Registry write for startup failed".to_string());
        }
    } else {
        let status = Command::new("reg.exe")
            .args(["delete", &run_key, "/v", RUN_VALUE_NAME, "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("Failed to update startup registry: {e}"))?;
        if !status.success() && is_autostart_enabled() {
            return Err("Could not disable startup in the registry.".to_string());
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn set_autostart_enabled(_enabled: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
pub fn create_desktop_shortcut() -> Result<String, String> {
    let exe = current_exe_path()?;
    let exe_str = exe.display().to_string().replace('\'', "''");
    let work_dir = exe
        .parent()
        .map(|p| p.display().to_string())
        .unwrap_or_default()
        .replace('\'', "''");

    let ps_script = format!(
        "$desk = [Environment]::GetFolderPath('Desktop'); \
         $lnkPath = Join-Path $desk 'Antigravity_Panel.lnk'; \
         $ws = New-Object -ComObject WScript.Shell; \
         $s = $ws.CreateShortcut($lnkPath); \
         $s.TargetPath = '{exe_str}'; \
         $s.WorkingDirectory = '{work_dir}'; \
         $s.IconLocation = '{exe_str},0'; \
         $s.Description = 'Antigravity_Panel'; \
         $s.Save(); \
         Write-Output $lnkPath"
    );

    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps_script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed to create shortcut: {e}"))?;

    if !out.status.success() {
        return Err("Failed to write Desktop shortcut".to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[cfg(not(windows))]
pub fn create_desktop_shortcut() -> Result<String, String> {
    Err("Desktop .lnk shortcuts are only supported on Windows".to_string())
}
