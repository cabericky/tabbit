use std::ffi::CStr;
use std::os::raw::{c_char, c_int, c_void};

use super::{ForegroundAppInfo, MonitoringPermissionStatus, PlatformActivityProvider};

// CoreGraphics / ApplicationServices FFI declarations for macOS foreground & idle inspection.
// Note: These APIs require compilation and runtime verification on macOS.
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventSourceSecondsSinceLastEventType(state_id: i32, event_type: u32) -> f64;
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

// Objective-C runtime FFI to query `NSWorkspace.sharedWorkspace.frontmostApplication`.
#[link(name = "objc", kind = "dylib")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> *mut c_void;
    fn sel_registerName(name: *const c_char) -> *mut c_void;
    fn objc_msgSend();
}

const K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION_STATE: i32 = 0;
const K_CG_ANY_INPUT_EVENT_TYPE: u32 = u32::MAX;

/// macOS NSWorkspace + CoreGraphics activity monitor implementation.
pub struct MacosActivityProvider;

impl MacosActivityProvider {
    fn query_idle_seconds() -> u64 {
        // SAFETY: CoreGraphics thread-safe query for combined session idle time.
        let secs = unsafe {
            CGEventSourceSecondsSinceLastEventType(
                K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION_STATE,
                K_CG_ANY_INPUT_EVENT_TYPE,
            )
        };
        if secs.is_finite() && secs >= 0.0 {
            secs as u64
        } else {
            0
        }
    }

    unsafe fn nsstring_to_rust(ns_str: *mut c_void) -> Option<String> {
        if ns_str.is_null() {
            return None;
        }
        let sel_utf8 = sel_registerName(c"UTF8String".as_ptr());
        let send: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *const c_char =
            std::mem::transmute(objc_msgSend as *const ());
        let ptr = send(ns_str, sel_utf8);
        if ptr.is_null() {
            return None;
        }
        Some(CStr::from_ptr(ptr).to_string_lossy().into_owned())
    }
}

impl PlatformActivityProvider for MacosActivityProvider {
    fn sample_foreground(&self) -> Result<Option<ForegroundAppInfo>, String> {
        // SAFETY: Standard Objective-C message dispatch to NSWorkspace.sharedWorkspace.frontmostApplication.
        unsafe {
            let cls = objc_getClass(c"NSWorkspace".as_ptr());
            if cls.is_null() {
                return Ok(None);
            }
            let send_id: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
                std::mem::transmute(objc_msgSend as *const ());
            let shared = send_id(cls, sel_registerName(c"sharedWorkspace".as_ptr()));
            if shared.is_null() {
                return Ok(None);
            }
            let app = send_id(shared, sel_registerName(c"frontmostApplication".as_ptr()));
            if app.is_null() {
                return Ok(None);
            }

            let bundle_ns = send_id(app, sel_registerName(c"bundleIdentifier".as_ptr()));
            let name_ns = send_id(app, sel_registerName(c"localizedName".as_ptr()));
            let bundle_id = Self::nsstring_to_rust(bundle_ns)
                .unwrap_or_else(|| "unknown.macos.app".to_string());
            let app_name =
                Self::nsstring_to_rust(name_ns).unwrap_or_else(|| bundle_id.clone());

            Ok(Some(ForegroundAppInfo {
                app_name,
                executable_identifier: bundle_id,
                idle_seconds: Self::query_idle_seconds(),
            }))
        }
    }

    fn permission_status(&self) -> MonitoringPermissionStatus {
        // SAFETY: `AXIsProcessTrusted` checks macOS Accessibility trust state without mutating state.
        let ax_trusted: bool = unsafe { AXIsProcessTrusted() };
        let _keep_c_int: c_int = 0;
        MonitoringPermissionStatus {
            platform: "macos".to_string(),
            granted: ax_trusted,
            can_request: !ax_trusted,
            message: if ax_trusted {
                "macOS Accessibility permission is granted for monitoring."
            } else {
                "Grant Accessibility access in System Settings > Privacy & Security > Accessibility to ensure full monitoring compatibility."
            }
            .to_string(),
        }
    }
}
