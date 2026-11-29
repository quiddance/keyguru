use anyhow::Result;
use serde::Serialize;
use std::{
    collections::BTreeSet,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Clone, Debug, Default, Serialize)]
pub struct State {
    pub tracking: bool,
    pub interfaces: usize,
    pub x: i64,
    pub y: i64,
    pub scroll_x: i64,
    pub scroll_y: i64,
    pub contacts: i64,
    pub buttons: BTreeSet<u32>,
    pub reports: u64,
    pub trail: Vec<(i64, i64)>,
    pub error: Option<String>,
}
impl State {
    fn sample(&mut self, page: u32, usage: u32, value: i64, delta: i64) {
        match (page, usage) {
            (1, 0x30) => self.x = self.x.saturating_add(delta),
            (1, 0x31) => self.y = self.y.saturating_add(delta),
            (1, 0x38) => self.scroll_y = self.scroll_y.saturating_add(delta),
            (0x0c, 0x238) => self.scroll_x = self.scroll_x.saturating_add(delta),
            (0x0d, 0x54) => self.contacts = value,
            (9, button) => {
                if value != 0 {
                    self.buttons.insert(button);
                } else {
                    self.buttons.remove(&button);
                }
            }
            _ => return,
        }
        self.reports = self.reports.saturating_add(1);
        if page == 1 && matches!(usage, 0x30 | 0x31) && delta != 0 {
            if self.trail.len() == 120 {
                self.trail.remove(0);
            }
            self.trail.push((self.x, self.y));
        }
    }
}
pub struct Tracker {
    pub state: Arc<Mutex<State>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Tracker {
    pub fn start(pid: u16, serial: String) -> Result<Self> {
        let state = Arc::new(Mutex::new(State {
            tracking: true,
            ..Default::default()
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let shared = state.clone();
        let stopping = stop.clone();
        let thread = std::thread::Builder::new()
            .name("navigator".into())
            .spawn(move || {
                if let Err(error) = platform::run(pid, &serial, shared.clone(), stopping) {
                    let mut s = shared.lock().unwrap();
                    s.tracking = false;
                    s.error = Some(error.to_string());
                }
            })?;
        Ok(Self {
            state,
            stop,
            thread: Some(thread),
        })
    }
}
impl Drop for Tracker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use anyhow::ensure;
    use std::{
        collections::HashMap,
        ffi::{c_char, c_void},
        ptr::null,
    };
    type Ref = *const c_void;
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFTypeDictionaryKeyCallBacks: u8;
        static kCFTypeDictionaryValueCallBacks: u8;
        static kCFTypeArrayCallBacks: u8;
        static kCFRunLoopDefaultMode: Ref;
        fn CFStringCreateWithCString(allocator: Ref, string: *const c_char, encoding: u32) -> Ref;
        fn CFNumberCreate(allocator: Ref, kind: isize, value: *const i32) -> Ref;
        fn CFDictionaryCreateMutable(
            allocator: Ref,
            capacity: isize,
            keys: Ref,
            values: Ref,
        ) -> Ref;
        fn CFDictionarySetValue(dict: Ref, key: Ref, value: Ref);
        fn CFArrayCreateMutable(allocator: Ref, capacity: isize, callbacks: Ref) -> Ref;
        fn CFArrayAppendValue(array: Ref, value: Ref);
        fn CFSetGetCount(set: Ref) -> isize;
        fn CFRelease(value: Ref);
        fn CFRunLoopGetCurrent() -> Ref;
        fn CFRunLoopRunInMode(mode: Ref, seconds: f64, return_after_source: bool) -> i32;
    }
    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IOHIDManagerCreate(allocator: Ref, options: u32) -> Ref;
        fn IOHIDManagerSetDeviceMatchingMultiple(manager: Ref, matching: Ref);
        fn IOHIDManagerRegisterInputValueCallback(
            manager: Ref,
            callback: Option<unsafe extern "C" fn(*mut c_void, i32, *mut c_void, Ref)>,
            context: *mut c_void,
        );
        fn IOHIDManagerScheduleWithRunLoop(manager: Ref, run_loop: Ref, mode: Ref);
        fn IOHIDManagerUnscheduleFromRunLoop(manager: Ref, run_loop: Ref, mode: Ref);
        fn IOHIDManagerOpen(manager: Ref, options: u32) -> i32;
        fn IOHIDManagerClose(manager: Ref, options: u32) -> i32;
        fn IOHIDManagerCopyDevices(manager: Ref) -> Ref;
        fn IOHIDValueGetElement(value: Ref) -> Ref;
        fn IOHIDValueGetIntegerValue(value: Ref) -> isize;
        fn IOHIDElementGetUsagePage(element: Ref) -> u32;
        fn IOHIDElementGetUsage(element: Ref) -> u32;
        fn IOHIDElementGetCookie(element: Ref) -> u32;
        fn IOHIDElementGetDevice(element: Ref) -> Ref;
        fn IOHIDElementIsRelative(element: Ref) -> bool;
        fn IOHIDCheckAccess(request_type: i32) -> i32;
        fn IOHIDRequestAccess(request_type: i32) -> bool;
    }
    struct Owned(Ref);
    impl Drop for Owned {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CFRelease(self.0) }
            }
        }
    }
    fn string(value: &str) -> Owned {
        let value = std::ffi::CString::new(value).unwrap();
        Owned(unsafe { CFStringCreateWithCString(null(), value.as_ptr(), 0x08000100) })
    }
    struct Context {
        state: Arc<Mutex<State>>,
        previous: HashMap<(usize, u32), i64>,
    }
    unsafe extern "C" fn input(
        context: *mut c_void,
        result: i32,
        _sender: *mut c_void,
        value: Ref,
    ) {
        if result != 0 || value.is_null() || context.is_null() {
            return;
        }
        unsafe {
            let context = &mut *(context as *mut Context);
            let element = IOHIDValueGetElement(value);
            if element.is_null() {
                return;
            }
            let page = IOHIDElementGetUsagePage(element);
            let usage = IOHIDElementGetUsage(element);
            let v = IOHIDValueGetIntegerValue(value) as i64;
            let delta = if IOHIDElementIsRelative(element) {
                v
            } else {
                let key = (
                    IOHIDElementGetDevice(element) as usize,
                    IOHIDElementGetCookie(element),
                );
                context
                    .previous
                    .insert(key, v)
                    .map(|old| v.saturating_sub(old))
                    .unwrap_or(0)
            };
            if page == 0x0d && usage == 0x54 && v == 0 {
                context.previous.clear();
            }
            context.state.lock().unwrap().sample(page, usage, v, delta);
        }
    }
    pub fn run(
        pid: u16,
        serial: &str,
        state: Arc<Mutex<State>>,
        stop: Arc<AtomicBool>,
    ) -> Result<()> {
        unsafe {
            if IOHIDCheckAccess(1) != 0 {
                let _ = IOHIDRequestAccess(1);
                ensure!(
                    IOHIDCheckAccess(1) == 0,
                    "Allow keygurud in macOS Privacy & Security → Input Monitoring, then start tracking again"
                );
            }
            let manager = Owned(IOHIDManagerCreate(null(), 0));
            ensure!(!manager.0.is_null(), "Could not open the HID manager");
            let matches = Owned(CFArrayCreateMutable(
                null(),
                2,
                &raw const kCFTypeArrayCallBacks as Ref,
            ));
            ensure!(
                !matches.0.is_null(),
                "Could not create pointing-device filters"
            );
            for (page, usage) in [(1, 2), (0x0d, 5)] {
                let filter = Owned(CFDictionaryCreateMutable(
                    null(),
                    5,
                    &raw const kCFTypeDictionaryKeyCallBacks as Ref,
                    &raw const kCFTypeDictionaryValueCallBacks as Ref,
                ));
                ensure!(
                    !filter.0.is_null(),
                    "Could not create a pointing-device filter"
                );
                for (key, value) in [
                    ("VendorID", 0x3297),
                    ("ProductID", i32::from(pid)),
                    ("DeviceUsagePage", page),
                    ("DeviceUsage", usage),
                ] {
                    let key = string(key);
                    let value = Owned(CFNumberCreate(null(), 3, &value));
                    ensure!(
                        !key.0.is_null() && !value.0.is_null(),
                        "Could not create a pointing-device filter value"
                    );
                    CFDictionarySetValue(filter.0, key.0, value.0);
                }
                if !serial.is_empty() {
                    let key = string("SerialNumber");
                    let value = string(serial);
                    CFDictionarySetValue(filter.0, key.0, value.0);
                }
                CFArrayAppendValue(matches.0, filter.0);
            }
            IOHIDManagerSetDeviceMatchingMultiple(manager.0, matches.0);
            let mut context = Box::new(Context {
                state: state.clone(),
                previous: HashMap::new(),
            });
            IOHIDManagerRegisterInputValueCallback(
                manager.0,
                Some(input),
                (&mut *context as *mut Context).cast(),
            );
            let run_loop = CFRunLoopGetCurrent();
            let mode = kCFRunLoopDefaultMode;
            IOHIDManagerScheduleWithRunLoop(manager.0, run_loop, mode);
            let opened = IOHIDManagerOpen(manager.0, 0);
            if opened != 0 {
                IOHIDManagerUnscheduleFromRunLoop(manager.0, run_loop, mode);
                IOHIDManagerRegisterInputValueCallback(manager.0, None, std::ptr::null_mut());
                anyhow::bail!("Could not read this keyboard’s pointing interfaces ({opened:#x})");
            }
            while !stop.load(Ordering::Relaxed) {
                CFRunLoopRunInMode(mode, 0.02, true);
                let devices = Owned(IOHIDManagerCopyDevices(manager.0));
                state.lock().unwrap().interfaces = if devices.0.is_null() {
                    0
                } else {
                    CFSetGetCount(devices.0).max(0) as usize
                };
            }
            IOHIDManagerRegisterInputValueCallback(manager.0, None, std::ptr::null_mut());
            IOHIDManagerUnscheduleFromRunLoop(manager.0, run_loop, mode);
            IOHIDManagerClose(manager.0, 0);
        }
        Ok(())
    }
}
#[cfg(not(target_os = "macos"))]
mod platform {
    use super::*;
    pub fn run(
        _pid: u16,
        _serial: &str,
        _state: Arc<Mutex<State>>,
        _stop: Arc<AtomicBool>,
    ) -> Result<()> {
        anyhow::bail!("Navigator report tracking currently requires macOS")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn pointing_samples_are_bounded_and_do_not_include_typing() {
        let mut state = super::State::default();
        state.sample(7, 4, 1, 1);
        assert_eq!(state.reports, 0);
        for _ in 0..200 {
            state.sample(1, 0x30, 2, 2);
        }
        assert_eq!(state.x, 400);
        assert_eq!(state.trail.len(), 120);
        state.sample(9, 1, 1, 0);
        assert!(state.buttons.contains(&1));
        state.sample(9, 1, 0, 0);
        assert!(state.buttons.is_empty());
        state.sample(0x0d, 0x54, 2, 0);
        assert_eq!(state.contacts, 2);
        state.sample(1, 0x38, -2, -2);
        assert_eq!(state.scroll_y, -2);
    }
}
