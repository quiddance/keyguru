#[cfg(target_os = "macos")]
pub fn bundle_id() -> Option<String> {
    use std::ffi::{CStr, c_char, c_void};
    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {}
    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
        fn objc_autoreleasePoolPush() -> *mut c_void;
        fn objc_autoreleasePoolPop(pool: *mut c_void);
    }
    // NSWorkspace supplies the frontmost app without Accessibility permission or key logging.
    unsafe {
        let pool = objc_autoreleasePoolPush();
        let send: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
            std::mem::transmute(objc_msgSend as *const ());
        let workspace = send(
            objc_getClass(c"NSWorkspace".as_ptr()),
            sel_registerName(c"sharedWorkspace".as_ptr()),
        );
        let app = send(
            workspace,
            sel_registerName(c"frontmostApplication".as_ptr()),
        );
        let id = send(app, sel_registerName(c"bundleIdentifier".as_ptr()));
        let bytes = send(id, sel_registerName(c"UTF8String".as_ptr())) as *const c_char;
        let result =
            (!bytes.is_null()).then(|| CStr::from_ptr(bytes).to_string_lossy().into_owned());
        objc_autoreleasePoolPop(pool);
        result
    }
}
#[cfg(not(target_os = "macos"))]
pub fn bundle_id() -> Option<String> {
    None
}
