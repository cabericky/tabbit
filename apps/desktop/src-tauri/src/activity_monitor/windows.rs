use std::mem::size_of;
use std::path::Path;

use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use super::{
    ForegroundAppInfo, MonitoringPermissionStatus, PlatformActivityProvider, UsageTracker,
};

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: Handle was returned by OpenProcess and is closed exactly once on drop.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// Windows Win32 foreground window and user inactivity detector.
pub struct WindowsActivityProvider;

impl WindowsActivityProvider {
    fn query_idle_seconds() -> u64 {
        let mut lii = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // SAFETY: `lii.cbSize` is initialized to the struct size per Win32 docs.
        let ok = unsafe { GetLastInputInfo(&mut lii) };
        if !ok.as_bool() {
            return 0;
        }
        // SAFETY: `GetTickCount` has no preconditions and pairs with `LASTINPUTINFO.dwTime`.
        let now_ticks = unsafe { GetTickCount() };
        u64::from(now_ticks.wrapping_sub(lii.dwTime)) / 1000
    }
}

impl PlatformActivityProvider for WindowsActivityProvider {
    fn sample_foreground(&self) -> Result<Option<ForegroundAppInfo>, String> {
        // SAFETY: `GetForegroundWindow` is safe to call from any thread and returns null if none.
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.0.is_null() {
            return Ok(None);
        }

        let mut pid: u32 = 0;
        // SAFETY: `hwnd` is non-null and `pid` is a valid mutable stack u32.
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
        }
        if pid == 0 {
            return Ok(None);
        }

        // SAFETY: Opens the target process strictly with limited query rights.
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
            .map(OwnedHandle)
            .map_err(|err| format!("Failed to open foreground process {pid}: {err}"))?;

        let mut buffer = vec![0u16; 1024];
        let mut len = buffer.len() as u32;
        // SAFETY: `buffer` is valid writable UTF-16 storage of `len` elements.
        unsafe {
            QueryFullProcessImageNameW(
                handle.0,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &mut len,
            )
            .map_err(|err| format!("Failed to query process image name for {pid}: {err}"))?;
        }

        let full_path = String::from_utf16_lossy(&buffer[..len as usize]);
        let exe_name = Path::new(&full_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown.exe")
            .to_ascii_lowercase();

        let app_name = UsageTracker::display_name_from_executable(&exe_name);
        let idle_seconds = Self::query_idle_seconds();

        Ok(Some(ForegroundAppInfo {
            app_name,
            executable_identifier: exe_name,
            idle_seconds,
        }))
    }

    fn permission_status(&self) -> MonitoringPermissionStatus {
        MonitoringPermissionStatus {
            platform: "windows".to_string(),
            granted: true,
            can_request: false,
            message:
                "Windows foreground process detection is ready without extra OS privacy prompts."
                    .to_string(),
        }
    }
}
