use std::ffi::c_void;
use std::process::Command;
use std::ptr;

use accessibility_sys::{
    kAXErrorSuccess, kAXFocusedUIElementAttribute, kAXFocusedWindowAttribute, kAXPositionAttribute,
    kAXRoleAttribute, kAXSecureTextFieldSubrole, kAXSizeAttribute, kAXSubroleAttribute,
    kAXTrustedCheckOptionPrompt, kAXValueTypeCGPoint, kAXValueTypeCGSize, AXIsProcessTrusted,
    AXIsProcessTrustedWithOptions, AXUIElementCopyAttributeValue, AXUIElementCreateApplication,
    AXUIElementRef, AXUIElementSetMessagingTimeout, AXValueGetValue, AXValueRef,
};
use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::CFString;
use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use core_graphics::geometry::{CGPoint, CGSize};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSScreen, NSWorkspace};

use crate::geometry::{Point, Rect};

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn IsSecureEventInputEnabled() -> bool;
}
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventSourceButtonState(state: i32, button: u32) -> bool;
}

/// The application and field that had focus at one moment.
#[derive(Clone)]
pub struct Target {
    pub app: String,
    pub secure: bool,
    pub elevated: bool,
    pid: i32,
    window: Option<CFType>,
    element: Option<CFType>,
    role: Option<String>,
    frame: Option<Rect>,
}

// SAFETY: Accessibility references are immutable, reference-counted CF objects, and the
// Accessibility client API may be called from any thread.
unsafe impl Send for Target {}
unsafe impl Sync for Target {}

impl Target {
    pub fn same_field(&self, now: &Target) -> bool {
        if self.pid != now.pid {
            return false;
        }
        if let (Some(a), Some(b)) = (&self.window, &now.window) {
            if a != b {
                return false;
            }
        }
        match (&self.element, &now.element) {
            (Some(a), Some(b)) if a != b => {
                // Browsers may rebuild the element while typing; the same kind of element in
                // the same place still counts as the same field.
                self.role == now.role
                    && matches!((self.frame, now.frame), (Some(a), Some(b))
                        if (a.x - b.x).abs() < 40.0 && ((a.y - b.y).abs() < 40.0
                            || (a.y + a.h - b.y - b.h).abs() < 40.0))
            }
            _ => true,
        }
    }

    pub fn is_frontmost(&self) -> bool {
        frontmost().is_some_and(|app| app.processIdentifier() == self.pid)
    }

    pub fn activate(&self) {
        if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(self.pid) {
            app.activateWithOptions(NSApplicationActivationOptions::empty());
        }
    }
}

fn frontmost() -> Option<objc2::rc::Retained<NSRunningApplication>> {
    NSWorkspace::sharedWorkspace().frontmostApplication()
}

pub fn focused() -> Option<Target> {
    let app = frontmost()?;
    let pid = app.processIdentifier();
    let name = app.localizedName().map(|n| n.to_string()).unwrap_or_default();
    // SAFETY: the created reference is owned here and released by CFType.
    let root = unsafe {
        let element = AXUIElementCreateApplication(pid);
        AXUIElementSetMessagingTimeout(element, 0.25);
        CFType::wrap_under_create_rule(element as CFTypeRef)
    };
    let window = attribute(&root, kAXFocusedWindowAttribute);
    let element = attribute(&root, kAXFocusedUIElementAttribute);
    let text = |name| element.as_ref().and_then(|e| attribute(e, name))?.downcast::<CFString>();
    let role = text(kAXRoleAttribute).map(|s| s.to_string());
    let secure = text(kAXSubroleAttribute).is_some_and(|s| s == kAXSecureTextFieldSubrole)
        // SAFETY: no arguments, no preconditions.
        || unsafe { IsSecureEventInputEnabled() };
    let frame = element.as_ref().and_then(frame);
    Some(Target { app: name, secure, elevated: false, pid, window, element, role, frame })
}

fn attribute(element: &CFType, name: &str) -> Option<CFType> {
    let mut value: CFTypeRef = ptr::null();
    let name = CFString::new(name);
    // SAFETY: `element` is an AXUIElement; on success `value` is owned by the caller.
    unsafe {
        let error = AXUIElementCopyAttributeValue(
            element.as_CFTypeRef() as AXUIElementRef,
            name.as_concrete_TypeRef(),
            &mut value,
        );
        (error == kAXErrorSuccess && !value.is_null()).then(|| CFType::wrap_under_create_rule(value))
    }
}

fn frame(element: &CFType) -> Option<Rect> {
    let (mut origin, mut size) = (CGPoint::new(0.0, 0.0), CGSize::new(0.0, 0.0));
    let position = attribute(element, kAXPositionAttribute)?;
    let extent = attribute(element, kAXSizeAttribute)?;
    // SAFETY: the out pointers match the requested value types.
    let ok = unsafe {
        AXValueGetValue(
            position.as_CFTypeRef() as AXValueRef,
            kAXValueTypeCGPoint,
            ptr::from_mut(&mut origin).cast::<c_void>(),
        ) && AXValueGetValue(
            extent.as_CFTypeRef() as AXValueRef,
            kAXValueTypeCGSize,
            ptr::from_mut(&mut size).cast::<c_void>(),
        )
    };
    ok.then_some(Rect { x: origin.x, y: origin.y, w: size.width, h: size.height })
}

fn key_event(code: u16, down: bool) -> Result<CGEvent, ()> {
    // A private source ignores modifier keys the user may still be holding.
    let source = CGEventSource::new(CGEventSourceStateID::Private)?;
    CGEvent::new_keyboard_event(source, code, down)
}

pub fn send_unicode(text: &str) -> Result<(), ()> {
    for down in [true, false] {
        let event = key_event(0, down)?;
        event.set_flags(CGEventFlags::empty());
        event.set_string(text);
        event.post(CGEventTapLocation::HID);
    }
    Ok(())
}

pub fn send_paste() -> Result<(), ()> {
    const V: u16 = 9;
    for down in [true, false] {
        let event = key_event(V, down)?;
        event.set_flags(CGEventFlags::CGEventFlagCommand);
        event.post(CGEventTapLocation::HID);
    }
    Ok(())
}

pub fn accessibility_granted() -> bool {
    // SAFETY: no arguments, no preconditions.
    unsafe { AXIsProcessTrusted() }
}

pub fn request_accessibility() -> bool {
    // SAFETY: the constant is a valid CFString and the dictionary outlives the call.
    unsafe {
        let key = CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt);
        let options = CFDictionary::from_CFType_pairs(&[(key, CFBoolean::true_value())]);
        AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef())
    }
}

fn open_privacy_pane(pane: &str) {
    let url = format!("x-apple.systempreferences:com.apple.preference.security?{pane}");
    let _ = Command::new("/usr/bin/open").arg(url).spawn();
}

pub fn open_accessibility_settings() {
    open_privacy_pane("Privacy_Accessibility");
}

pub fn open_microphone_settings() {
    open_privacy_pane("Privacy_Microphone");
}

pub fn cursor() -> Point {
    let location = CGEventSource::new(CGEventSourceStateID::CombinedSessionState)
        .and_then(CGEvent::new)
        .map(|event| event.location());
    location.map_or(Point { x: 0.0, y: 0.0 }, |p| Point { x: p.x, y: p.y })
}

pub fn mouse_down() -> bool {
    const COMBINED_SESSION: i32 = 0;
    // SAFETY: plain state query with valid constants.
    unsafe { CGEventSourceButtonState(COMBINED_SESSION, 0) || CGEventSourceButtonState(COMBINED_SESSION, 1) }
}

/// Usable area of the monitor under `p`. Must run on the main thread.
pub fn work_area(p: Point) -> Rect {
    let fallback = Rect { x: 0.0, y: 0.0, w: 1280.0, h: 800.0 };
    let Some(main) = MainThreadMarker::new() else { return fallback };
    let screens = NSScreen::screens(main);
    // AppKit measures from the bottom of the primary screen, Core Graphics from its top.
    let Some(height) = screens.iter().next().map(|s| s.frame().size.height) else {
        return fallback;
    };
    let flip = |r: objc2_foundation::NSRect| Rect {
        x: r.origin.x,
        y: height - r.origin.y - r.size.height,
        w: r.size.width,
        h: r.size.height,
    };
    let chosen = screens.iter().find(|s| flip(s.frame()).contains(p)).or_else(|| screens.iter().next());
    chosen.map_or(fallback, |s| flip(s.visibleFrame()))
}
