//! Foreground window / process metadata capture.
//!
//! All Win32 calls are isolated here and wrapped in safe functions that *never*
//! panic — every failure path falls back to "unknown" so clipboard capture
//! cannot be broken by a metadata hiccup.

use crate::models::WindowContext;

pub fn unknown_context() -> WindowContext {
    WindowContext {
        app: "unknown".into(),
        process: "unknown".into(),
        window_title: "unknown".into(),
        process_path: String::new(),
    }
}

#[cfg(windows)]
pub fn current_window_context() -> WindowContext {
    win::capture().unwrap_or_else(unknown_context)
}

#[cfg(not(windows))]
pub fn current_window_context() -> WindowContext {
    // Non-Windows builds (e.g. CI running the test suite) get a safe stub.
    unknown_context()
}

#[cfg(windows)]
mod win {
    use super::WindowContext;
    use std::path::Path;
    use windows_sys::Win32::Foundation::{CloseHandle, MAX_PATH};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
    };

    /// Best-effort capture of the active window title and owning process name.
    pub fn capture() -> Option<WindowContext> {
        // SAFETY: GetForegroundWindow returns a window handle or null; we null-check.
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() {
            return None;
        }

        let title = window_title(hwnd);

        let mut pid: u32 = 0;
        // SAFETY: hwnd is valid (checked above); pid out-param is a stack variable.
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        let process_path = if pid != 0 {
            process_image_path(pid).unwrap_or_default()
        } else {
            String::new()
        };
        let process = Path::new(&process_path)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "unknown".into());

        // App display name = process file stem without extension.
        let app = process.strip_suffix(".exe").unwrap_or(&process).to_string();

        Some(WindowContext {
            app: if app.is_empty() {
                "unknown".into()
            } else {
                app
            },
            process: if process.is_empty() {
                "unknown".into()
            } else {
                process
            },
            window_title: if title.is_empty() {
                "unknown".into()
            } else {
                title
            },
            process_path,
        })
    }

    fn window_title(hwnd: windows_sys::Win32::Foundation::HWND) -> String {
        // SAFETY: hwnd validated by caller; length call has no side effects.
        let len = unsafe { GetWindowTextLengthW(hwnd) };
        if len <= 0 {
            return String::new();
        }
        let mut buf: Vec<u16> = vec![0; (len as usize) + 1];
        // SAFETY: buffer is sized len+1; GetWindowTextW writes at most that many.
        let copied = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if copied <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..copied as usize])
    }

    /// Full path to the executable backing a PID (e.g. C:\…\chrome.exe).
    fn process_image_path(pid: u32) -> Option<String> {
        // SAFETY: OpenProcess returns null on failure; we check and always Close.
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle.is_null() {
            return None;
        }

        let mut buf: Vec<u16> = vec![0; MAX_PATH as usize];
        let mut size: u32 = buf.len() as u32;
        // SAFETY: handle is valid; buffer and size are correctly paired out-params.
        let ok = unsafe {
            // dwFlags = 0 (PROCESS_NAME_WIN32) → Win32 path form.
            QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size)
        };
        // SAFETY: handle came from OpenProcess and is non-null.
        unsafe { CloseHandle(handle) };

        if ok == 0 || size == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..size as usize]))
    }
}
