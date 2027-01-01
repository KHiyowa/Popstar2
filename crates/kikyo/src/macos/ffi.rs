use std::ffi::{CStr, c_char, c_void};
use std::ptr::{self, NonNull};

pub(super) type Ref = *mut c_void;
const UTF8: u32 = 0x0800_0100;

pub(super) struct Owned(NonNull<c_void>);

impl Owned {
    /// Takes a Core Foundation object returned under the Create or Copy rule.
    pub(super) unsafe fn new(raw: Ref) -> Option<Self> {
        NonNull::new(raw).map(Self)
    }

    pub(super) fn as_ptr(&self) -> Ref {
        self.0.as_ptr()
    }

    pub(super) fn same(&self, other: &Self) -> bool {
        unsafe { CFEqual(self.as_ptr(), other.as_ptr()) != 0 }
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { CFRelease(self.as_ptr()) }
    }
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    pub(super) static kCFRunLoopDefaultMode: Ref;
    pub(super) fn CFRunLoopGetCurrent() -> Ref;
    pub(super) fn CFMachPortCreateRunLoopSource(allocator: Ref, port: Ref, order: isize) -> Ref;
    pub(super) fn CFMachPortInvalidate(port: Ref);
    pub(super) fn CFRunLoopAddSource(run_loop: Ref, source: Ref, mode: Ref);
    pub(super) fn CFRunLoopRemoveSource(run_loop: Ref, source: Ref, mode: Ref);
    pub(super) fn CFRunLoopRunInMode(mode: Ref, seconds: f64, return_after_source: u8) -> i32;
    static kCFBooleanTrue: Ref;
    fn CFDictionaryCreate(
        allocator: Ref,
        keys: *const Ref,
        values: *const Ref,
        count: isize,
        key_callbacks: Ref,
        value_callbacks: Ref,
    ) -> Ref;
    fn CFRelease(value: Ref);
    fn CFEqual(left: Ref, right: Ref) -> u8;
    fn CFStringGetCString(value: Ref, buffer: *mut c_char, len: isize, encoding: u32) -> u8;
    fn CFStringCreateWithCString(allocator: Ref, value: *const c_char, encoding: u32) -> Ref;
    fn CFStringGetLength(value: Ref) -> isize;
    fn CFStringGetMaximumSizeForEncoding(length: isize, encoding: u32) -> isize;
    fn CFStringGetTypeID() -> usize;
    pub(super) fn CFGetTypeID(value: Ref) -> usize;
    fn CFArrayGetCount(array: Ref) -> isize;
    fn CFArrayGetValueAtIndex(array: Ref, index: isize) -> Ref;
    fn CFDictionaryGetValue(dict: Ref, key: Ref) -> Ref;
    fn CFNumberGetValue(number: Ref, number_type: isize, value_ptr: *mut c_void) -> bool;
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CgPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CgSize {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CgRect {
    origin: CgPoint,
    size: CgSize,
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    pub(super) fn CGPreflightListenEventAccess() -> bool;
    pub(super) fn CGPreflightPostEventAccess() -> bool;
    pub(super) fn CGRequestListenEventAccess() -> bool;
    pub(super) fn CGRequestPostEventAccess() -> bool;
    fn CGWindowListCopyWindowInfo(option: u32, relative_to_window: u32) -> Ref;
    fn CGRectMakeWithDictionaryRepresentation(dict: Ref, rect: *mut CgRect) -> bool;
    pub(super) fn CGEventTapCreate(
        location: u32,
        placement: u32,
        options: u32,
        mask: u64,
        callback: unsafe extern "C" fn(Ref, u32, Ref, Ref) -> Ref,
        user_info: Ref,
    ) -> Ref;
    pub(super) fn CGEventTapEnable(tap: Ref, enabled: bool);
    pub(super) fn CGEventGetFlags(event: Ref) -> u64;
    pub(super) fn CGEventGetIntegerValueField(event: Ref, field: u32) -> i64;
    pub(super) fn CGEventCreateKeyboardEvent(source: Ref, code: u16, down: bool) -> Ref;
    pub(super) fn CGEventSetFlags(event: Ref, flags: u64);
    pub(super) fn CGEventSetIntegerValueField(event: Ref, field: u32, value: i64);
    pub(super) fn CGEventKeyboardSetUnicodeString(event: Ref, len: usize, text: *const u16);
    pub(super) fn CGEventPostToPid(pid: i32, event: Ref);
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    pub(super) fn AXIsProcessTrusted() -> bool;
    static kAXTrustedCheckOptionPrompt: Ref;
    fn AXIsProcessTrustedWithOptions(options: Ref) -> bool;
    pub(super) fn AXUIElementCreateSystemWide() -> Ref;
    pub(super) fn AXUIElementCreateApplication(pid: i32) -> Ref;
    pub(super) fn AXUIElementSetMessagingTimeout(element: Ref, seconds: f32) -> i32;
    pub(super) fn AXUIElementGetPid(element: Ref, pid: *mut i32) -> i32;
    pub(super) fn AXUIElementCopyAttributeValue(element: Ref, name: Ref, value: *mut Ref) -> i32;
    pub(super) fn AXUIElementCopyParameterizedAttributeValue(
        element: Ref,
        name: Ref,
        parameter: Ref,
        value: *mut Ref,
    ) -> i32;
    pub(super) fn AXValueGetTypeID() -> usize;
    pub(super) fn AXValueGetType(value: Ref) -> u32;
    pub(super) fn AXValueCreate(kind: u32, value: *const c_void) -> Ref;
    pub(super) fn AXValueGetValue(value: Ref, kind: u32, output: *mut c_void) -> bool;

}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    static kTISPropertyInputSourceID: Ref;
    static kTISPropertyInputSourceIsSelectCapable: Ref;
    static kTISPropertyInputSourceIsASCIICapable: Ref;
    fn TISCreateInputSourceList(properties: Ref, include_all_installed: bool) -> Ref;
    fn TISCopyCurrentKeyboardInputSource() -> Ref;
    fn TISCopyCurrentASCIICapableKeyboardInputSource() -> Ref;
    fn TISCopyInputSourceForLanguage(language: Ref) -> Ref;
    fn TISSelectInputSource(input_source: Ref) -> i32;
    fn TISGetInputSourceProperty(input_source: Ref, property: Ref) -> Ref;
}

fn string(value: Ref) -> Option<String> {
    unsafe {
        if value.is_null() || CFGetTypeID(value) != CFStringGetTypeID() {
            return None;
        }
        let size = CFStringGetMaximumSizeForEncoding(CFStringGetLength(value), UTF8);
        let capacity = usize::try_from(size).ok()?.checked_add(1)?;
        let mut buffer = vec![0; capacity];
        if CFStringGetCString(value, buffer.as_mut_ptr(), capacity as isize, UTF8) == 0 {
            return None;
        }
        Some(
            CStr::from_ptr(buffer.as_ptr())
                .to_string_lossy()
                .into_owned(),
        )
    }
}

pub(super) fn input_source() -> Option<String> {
    unsafe {
        let source = Owned::new(TISCopyCurrentKeyboardInputSource())?;
        string(TISGetInputSourceProperty(
            source.as_ptr(),
            kTISPropertyInputSourceID,
        ))
    }
}

unsafe fn is_japanese_input_source(source: Ref) -> bool {
    unsafe {
        string(TISGetInputSourceProperty(source, kTISPropertyInputSourceID))
            .is_some_and(|id| super::japanese_source(&id))
    }
}

pub(super) fn select_ime_source(open: bool) -> bool {
    // Text Input Source Services is called on the main run loop.
    unsafe {
        let preferred = if open {
            cf_string(c"ja")
                .and_then(|language| Owned::new(TISCopyInputSourceForLanguage(language.as_ptr())))
        } else {
            Owned::new(TISCopyCurrentASCIICapableKeyboardInputSource())
        };
        if let Some(source) = preferred {
            let matches = is_japanese_input_source(source.as_ptr()) == open;
            if matches && TISSelectInputSource(source.as_ptr()) == 0 {
                return true;
            }
        }
        // TISCopyInputSourceForLanguage("ja") can return a Japanese IME's
        // Roman/ASCII mode if that was used most recently. Fall back to
        // scanning enabled selectable input sources.
        let Some(list) = Owned::new(TISCreateInputSourceList(ptr::null_mut(), false)) else {
            return false;
        };
        let count = CFArrayGetCount(list.as_ptr());
        for index in 0..count {
            let entry = CFArrayGetValueAtIndex(list.as_ptr(), index);
            if entry.is_null()
                || TISGetInputSourceProperty(entry, kTISPropertyInputSourceIsSelectCapable)
                    != kCFBooleanTrue
            {
                continue;
            }
            let is_ja = is_japanese_input_source(entry);
            let matches = if open {
                is_ja
            } else {
                !is_ja
                    && TISGetInputSourceProperty(entry, kTISPropertyInputSourceIsASCIICapable)
                        == kCFBooleanTrue
            };
            if matches && TISSelectInputSource(entry) == 0 {
                return true;
            }
        }
        false
    }
}

pub(super) fn cf_string(value: &CStr) -> Option<Owned> {
    unsafe {
        Owned::new(CFStringCreateWithCString(
            ptr::null_mut(),
            value.as_ptr(),
            UTF8,
        ))
    }
}

pub(super) fn attribute(element: &Owned, name: &Owned) -> Option<Owned> {
    let mut value = ptr::null_mut();
    let result =
        unsafe { AXUIElementCopyAttributeValue(element.as_ptr(), name.as_ptr(), &mut value) };
    if result != 0 {
        return None;
    }
    unsafe { Owned::new(value) }
}

pub(super) fn title(element: &Owned, name: &Owned) -> Option<String> {
    let value = attribute(element, name)?;
    string(value.as_ptr())
}

pub(super) fn request_accessibility_access() {
    unsafe {
        // Both entries are system constants and outlive the options dictionary.
        let options = Owned::new(CFDictionaryCreate(
            ptr::null_mut(),
            &raw const kAXTrustedCheckOptionPrompt,
            &raw const kCFBooleanTrue,
            1,
            ptr::null_mut(),
            ptr::null_mut(),
        ));
        if let Some(options) = options {
            AXIsProcessTrustedWithOptions(options.as_ptr());
        }
    }
}

pub(super) fn window_bounds_for_pids(pids: &[i32]) -> Option<(f64, f64, f64, f64)> {
    const ON_SCREEN_ONLY: u32 = 1 << 0;
    const EXCLUDE_DESKTOP_ELEMENTS: u32 = 1 << 4;
    const CF_NUMBER_SINT32_TYPE: isize = 3;

    if pids.is_empty() {
        return None;
    }
    let owner_pid_key = cf_string(c"kCGWindowOwnerPID")?;
    let layer_key = cf_string(c"kCGWindowLayer")?;
    let bounds_key = cf_string(c"kCGWindowBounds")?;
    let list = unsafe {
        Owned::new(CGWindowListCopyWindowInfo(
            ON_SCREEN_ONLY | EXCLUDE_DESKTOP_ELEMENTS,
            0,
        ))
    }?;
    let count = unsafe { CFArrayGetCount(list.as_ptr()) };
    for index in 0..count {
        let entry = unsafe { CFArrayGetValueAtIndex(list.as_ptr(), index) };
        if entry.is_null() {
            continue;
        }
        let pid_ref = unsafe { CFDictionaryGetValue(entry, owner_pid_key.as_ptr()) };
        let layer_ref = unsafe { CFDictionaryGetValue(entry, layer_key.as_ptr()) };
        let bounds_ref = unsafe { CFDictionaryGetValue(entry, bounds_key.as_ptr()) };
        if pid_ref.is_null() || layer_ref.is_null() || bounds_ref.is_null() {
            continue;
        }
        let mut pid = 0i32;
        let mut layer = -1i32;
        if !unsafe {
            CFNumberGetValue(
                pid_ref,
                CF_NUMBER_SINT32_TYPE,
                (&mut pid as *mut i32).cast(),
            )
        } || !unsafe {
            CFNumberGetValue(
                layer_ref,
                CF_NUMBER_SINT32_TYPE,
                (&mut layer as *mut i32).cast(),
            )
        } {
            continue;
        }
        if layer != 0 || !pids.contains(&pid) {
            continue;
        }
        let mut rect = CgRect::default();
        if unsafe { CGRectMakeWithDictionaryRepresentation(bounds_ref, &mut rect) }
            && rect.size.width >= 200.0
            && rect.size.height >= 150.0
        {
            return Some((
                rect.origin.x,
                rect.origin.y,
                rect.size.width,
                rect.size.height,
            ));
        }
    }
    None
}
