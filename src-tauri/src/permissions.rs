//! What the app is allowed to read, and how to get more access.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionStatus {
    /// Running as admin (Windows) or root (Unix).
    pub elevated: bool,
    /// macOS only: whether Full Disk Access appears to be granted.
    pub full_disk_access: Option<bool>,
    /// "windows", "macos" or "linux".
    pub os: String,
}

pub fn status() -> PermissionStatus {
    PermissionStatus { elevated: is_elevated(), full_disk_access: full_disk_access(), os: std::env::consts::OS.into() }
}

#[cfg(unix)]
pub fn is_elevated() -> bool {
    // SAFETY: geteuid has no preconditions.
    unsafe { libc::geteuid() == 0 }
}

#[cfg(windows)]
pub fn is_elevated() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: GetCurrentProcess returns a pseudo handle; `token` is a valid out pointer.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return false;
    }
    let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut len = 0u32;
    // SAFETY: the buffer is a TOKEN_ELEVATION of the size passed.
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            (&mut elevation as *mut TOKEN_ELEVATION).cast(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        )
    };
    unsafe { CloseHandle(token) };
    ok != 0 && elevation.TokenIsElevated != 0
}

/// macOS: Safari's folder is protected by Full Disk Access, so being able to
/// list it is a good signal that access was granted.
pub fn full_disk_access() -> Option<bool> {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME")?;
        Some(std::fs::read_dir(std::path::Path::new(&home).join("Library/Safari")).is_ok())
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

/// Windows: starts this app again with a UAC prompt. The caller exits the
/// current process when this returns Ok.
#[cfg(windows)]
pub fn relaunch_elevated() -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let verb = wide("runas".as_ref());
    let file = wide(exe.as_os_str());
    // SAFETY: all strings are NUL-terminated and outlive the call.
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecuteW returns a value > 32 on success.
    if r as usize > 32 { Ok(()) } else { Err("The administrator prompt was cancelled or failed.".into()) }
}

#[cfg(not(windows))]
pub fn relaunch_elevated() -> Result<(), String> {
    Err("Restarting with more privileges is only automated on Windows. On Linux run the app with sudo/pkexec; \
         on macOS grant Full Disk Access instead."
        .into())
}

/// macOS: opens System Settings at Privacy & Security > Full Disk Access.
pub fn open_full_disk_access_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("/usr/bin/open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
            .status()
            .map_err(|e| e.to_string())
            .map(|_| ())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err("Full Disk Access is a macOS setting.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_reports_os() {
        let s = status();
        assert_eq!(s.os, std::env::consts::OS);
        if s.os != "macos" {
            assert_eq!(s.full_disk_access, None);
        }
    }
}
