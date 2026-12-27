//! Mouse button hook: a Core Graphics event tap. Needs the Accessibility permission.

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;

use core_foundation::base::TCFType;
use core_foundation::runloop::{kCFRunLoopCommonModes, CFRunLoop};
use core_graphics::event::{
    CGEvent, CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventType, CallbackResult, EventField,
};

use crate::mouse::{ALT, CONTROL, SHIFT, SUPER};

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventTapEnable(tap: *mut c_void, enable: bool);
}

type Handler = fn(u8, u8, bool) -> bool;

pub struct MouseHook {
    run_loop: CFRunLoop,
    thread: Option<JoinHandle<()>>,
}

impl MouseHook {
    pub fn start(handler: Handler) -> Result<Self, ()> {
        let (ready, started) = mpsc::channel();
        let thread = std::thread::spawn(move || run(handler, &ready));
        match started.recv() {
            Ok(run_loop) => Ok(Self { run_loop, thread: Some(thread) }),
            Err(_) => Err(()),
        }
    }
}

impl Drop for MouseHook {
    fn drop(&mut self) {
        self.run_loop.stop();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(handler: Handler, ready: &mpsc::Sender<CFRunLoop>) {
    static PORT: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
    let tap = CGEventTap::new(
        CGEventTapLocation::Session,
        CGEventTapPlacement::HeadInsertEventTap,
        CGEventTapOptions::Default,
        vec![CGEventType::OtherMouseDown, CGEventType::OtherMouseUp],
        move |_, kind, event| {
            let down = match kind {
                CGEventType::OtherMouseDown => true,
                CGEventType::OtherMouseUp => false,
                CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
                    // SAFETY: the port is alive for as long as this callback can run.
                    unsafe { CGEventTapEnable(PORT.load(Ordering::Acquire), true) };
                    return CallbackResult::Keep;
                }
                _ => return CallbackResult::Keep,
            };
            // The system counts from zero.
            let button = event.get_integer_value_field(EventField::MOUSE_EVENT_BUTTON_NUMBER) + 1;
            let taken = u8::try_from(button).is_ok_and(|b| handler(b, modifiers(event), down));
            if taken {
                CallbackResult::Drop
            } else {
                CallbackResult::Keep
            }
        },
    );
    let Ok(tap) = tap else { return };
    let Ok(source) = tap.mach_port().create_runloop_source(0) else { return };
    PORT.store(tap.mach_port().as_concrete_TypeRef().cast(), Ordering::Release);
    let run_loop = CFRunLoop::get_current();
    // SAFETY: the constant is valid for the life of the process.
    run_loop.add_source(&source, unsafe { kCFRunLoopCommonModes });
    tap.enable();
    if ready.send(run_loop).is_ok() {
        CFRunLoop::run_current();
    }
}

fn modifiers(event: &CGEvent) -> u8 {
    let flags = event.get_flags();
    let bits = [
        (CGEventFlags::CGEventFlagControl, CONTROL),
        (CGEventFlags::CGEventFlagAlternate, ALT),
        (CGEventFlags::CGEventFlagShift, SHIFT),
        (CGEventFlags::CGEventFlagCommand, SUPER),
    ];
    bits.into_iter().filter(|(flag, _)| flags.contains(*flag)).map(|(_, bit)| bit).sum()
}
