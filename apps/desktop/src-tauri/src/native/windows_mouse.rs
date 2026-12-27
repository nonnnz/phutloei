//! Mouse button hook: `WH_MOUSE_LL` on a thread of its own, as Windows calls it for every movement.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;

use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, PeekMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
    HC_ACTION, MSG, MSLLHOOKSTRUCT, PM_NOREMOVE, WH_MOUSE_LL, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_QUIT,
    WM_XBUTTONDOWN, WM_XBUTTONUP,
};

use crate::mouse::{ALT, CONTROL, SHIFT, SUPER};

type Handler = fn(u8, u8, bool) -> bool;
/// The hook procedure cannot carry state, so the handler is kept here as an address.
static HANDLER: AtomicUsize = AtomicUsize::new(0);

pub struct MouseHook {
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl MouseHook {
    pub fn start(handler: Handler) -> Result<Self, ()> {
        HANDLER.store(handler as usize, Ordering::Release);
        let (ready, started) = mpsc::channel();
        let thread = std::thread::spawn(move || run(&ready));
        match started.recv() {
            Ok(thread_id) => Ok(Self { thread_id, thread: Some(thread) }),
            Err(_) => Err(()),
        }
    }
}

impl Drop for MouseHook {
    fn drop(&mut self) {
        // SAFETY: the thread created its message queue before it reported its id.
        let _ = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(ready: &mpsc::Sender<u32>) {
    let mut message = MSG::default();
    // SAFETY: the pointers are valid, and the hook is removed on the thread that installed it.
    unsafe {
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        let Ok(module) = GetModuleHandleW(None) else { return };
        let Ok(hook) = SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), Some(module.into()), 0) else { return };
        if ready.send(GetCurrentThreadId()).is_ok() {
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {}
        }
        let _ = UnhookWindowsHookEx(hook);
    }
}

unsafe extern "system" fn on_mouse(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    let down = match message.0 as u32 {
        WM_XBUTTONDOWN | WM_MBUTTONDOWN => Some(true),
        WM_XBUTTONUP | WM_MBUTTONUP => Some(false),
        _ => None,
    };
    if let (true, Some(down)) = (code == HC_ACTION as i32, down) {
        let button = match message.0 as u32 {
            WM_MBUTTONDOWN | WM_MBUTTONUP => 3,
            // SAFETY: for HC_ACTION Windows passes a valid MSLLHOOKSTRUCT. The high word is 1 or 2.
            _ => 3 + (unsafe { &*(data.0 as *const MSLLHOOKSTRUCT) }.mouseData >> 16) as u8,
        };
        let address = HANDLER.load(Ordering::Acquire);
        // SAFETY: the address was stored from a `Handler` before the hook was installed.
        let handler = unsafe { std::mem::transmute::<usize, Handler>(address) };
        if handler(button, modifiers(), down) {
            return LRESULT(1);
        }
    }
    // SAFETY: passes the arguments on unchanged.
    unsafe { CallNextHookEx(None, code, message, data) }
}

fn modifiers() -> u8 {
    // SAFETY: a plain state query.
    let pressed = |key: u16| unsafe { GetAsyncKeyState(i32::from(key)) } < 0;
    let bits = [(VK_CONTROL, CONTROL), (VK_MENU, ALT), (VK_SHIFT, SHIFT), (VK_LWIN, SUPER), (VK_RWIN, SUPER)];
    bits.into_iter().filter(|(key, _)| pressed(key.0)).fold(0, |all, (_, bit)| all | bit)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT,
    };

    use super::*;

    static SEEN: Mutex<Vec<(u8, bool)>> = Mutex::new(Vec::new());

    /// Presses the real side buttons through Windows and expects the hook to report them.
    #[test]
    fn side_buttons_reach_the_handler() {
        fn handler(button: u8, _: u8, down: bool) -> bool {
            SEEN.lock().unwrap().push((button, down));
            true
        }
        let hook = MouseHook::start(handler).unwrap();
        for (button, flags) in
            [(1, MOUSEEVENTF_XDOWN), (1, MOUSEEVENTF_XUP), (2, MOUSEEVENTF_XDOWN), (2, MOUSEEVENTF_XUP)]
        {
            let mi = MOUSEINPUT { mouseData: button, dwFlags: flags, ..Default::default() };
            let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } };
            // SAFETY: one fully initialised structure of the stated size.
            assert_eq!(unsafe { SendInput(&[input], std::mem::size_of::<INPUT>() as i32) }, 1);
        }
        let until = Instant::now() + Duration::from_secs(5);
        while SEEN.lock().unwrap().len() < 4 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        drop(hook);
        assert_eq!(*SEEN.lock().unwrap(), [(4, true), (4, false), (5, true), (5, false)]);
    }
}
