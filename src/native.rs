#[cfg(target_os = "macos")]
pub fn harden(frame: &eframe::Frame, visible_in_capture: bool) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ffi::{CString, c_char, c_void};

    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
    }
    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {}

    type Id = *mut c_void;

    const ACTIVATION_POLICY_ACCESSORY: isize = 1;
    const SHARING_NONE: isize = 0;
    const SHARING_READ_ONLY: isize = 1;
    const SCREEN_SAVER_WINDOW_LEVEL: isize = 1000;
    const CAN_JOIN_ALL_SPACES: isize = 1 << 0;
    const STATIONARY: isize = 1 << 4;
    const IGNORES_CYCLE: isize = 1 << 6;
    const FULL_SCREEN_AUXILIARY: isize = 1 << 8;

    unsafe fn sel(name: &str) -> Id {
        let name = CString::new(name).unwrap();
        unsafe { sel_registerName(name.as_ptr()) }
    }
    unsafe fn send_id(obj: Id, selector: &str) -> Id {
        let f: unsafe extern "C" fn(Id, Id) -> Id =
            unsafe { std::mem::transmute(objc_msgSend as *const ()) };
        unsafe { f(obj, sel(selector)) }
    }
    unsafe fn send_int(obj: Id, selector: &str, value: isize) {
        let f: unsafe extern "C" fn(Id, Id, isize) =
            unsafe { std::mem::transmute(objc_msgSend as *const ()) };
        unsafe { f(obj, sel(selector), value) }
    }

    let Ok(handle) = frame.window_handle() else { return };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else { return };
    unsafe {
        let app = send_id(objc_getClass(c"NSApplication".as_ptr()), "sharedApplication");
        send_int(app, "setActivationPolicy:", ACTIVATION_POLICY_ACCESSORY);

        let window = send_id(handle.ns_view.as_ptr(), "window");
        if window.is_null() {
            return;
        }
        let sharing = if visible_in_capture { SHARING_READ_ONLY } else { SHARING_NONE };
        send_int(window, "setSharingType:", sharing);
        send_int(window, "setLevel:", SCREEN_SAVER_WINDOW_LEVEL);
        send_int(
            window,
            "setCollectionBehavior:",
            CAN_JOIN_ALL_SPACES | STATIONARY | IGNORES_CYCLE | FULL_SCREEN_AUXILIARY,
        );
        send_int(window, "setIgnoresMouseEvents:", 1);
    }
}

#[cfg(windows)]
pub fn harden(frame: &eframe::Frame, visible_in_capture: bool) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetWindowDisplayAffinity(hwnd: isize, affinity: u32) -> i32;
    }
    const WDA_NONE: u32 = 0x0;
    const WDA_EXCLUDEFROMCAPTURE: u32 = 0x11;

    let Ok(handle) = frame.window_handle() else { return };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else { return };
    let affinity = if visible_in_capture { WDA_NONE } else { WDA_EXCLUDEFROMCAPTURE };
    unsafe {
        SetWindowDisplayAffinity(handle.hwnd.get(), affinity);
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn harden(_frame: &eframe::Frame, visible_in_capture: bool) {
    if !visible_in_capture {
        eprintln!(
            "Warning: Linux has no system-level way to hide a window from screen capture.\n\
             The overlay will be visible in your stream. Share a single window instead of the\n\
             whole screen, or keep the overlay on another monitor."
        );
    }
}

#[cfg(target_os = "macos")]
pub fn ensure_capture_permission() {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGPreflightScreenCaptureAccess() -> bool;
        fn CGRequestScreenCaptureAccess() -> bool;
    }
    unsafe {
        if !CGPreflightScreenCaptureAccess() {
            CGRequestScreenCaptureAccess();
            eprintln!(
                "Adapting to the background needs permission: System Settings → Privacy & \
                 Security → Screen Recording → enable it for your terminal (or overlayer), then \
                 restart. Without it the dark theme is used; T switches it manually."
            );
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn ensure_capture_permission() {}
