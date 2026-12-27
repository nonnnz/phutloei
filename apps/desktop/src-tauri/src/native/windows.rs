use std::mem::size_of;
use std::process::Command;

use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VIRTUAL_KEY, VK_CONTROL, VK_LBUTTON, VK_LWIN, VK_MENU, VK_RBUTTON,
    VK_RWIN, VK_SHIFT, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId, SetForegroundWindow,
    ShowWindow, GUITHREADINFO, SW_SHOWNOACTIVATE,
};

use crate::geometry::{Point, Rect};

#[derive(Clone)]
pub struct Target {
    pub app: String,
    pub secure: bool,
    pub elevated: bool,
    window: isize,
    control: isize,
    /// UI Automation runtime id: tells web page fields apart inside one browser window.
    element: Vec<i32>,
}

impl Target {
    pub fn same_field(&self, now: &Target) -> bool {
        self.window == now.window
            && self.control == now.control
            && (self.element.is_empty() || now.element.is_empty() || self.element == now.element)
    }

    pub fn is_frontmost(&self) -> bool {
        // SAFETY: no preconditions.
        unsafe { GetForegroundWindow().0 as isize == self.window }
    }

    pub fn activate(&self) {
        // SAFETY: a stale handle makes the call fail without side effects.
        unsafe {
            let _ = SetForegroundWindow(HWND(self.window as *mut _));
        }
    }
}

pub fn focused() -> Option<Target> {
    // SAFETY: all out pointers are valid for the duration of each call.
    unsafe {
        let window = GetForegroundWindow();
        if window.is_invalid() {
            return None;
        }
        let mut pid = 0;
        let thread = GetWindowThreadProcessId(window, Some(&mut pid));
        let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let control = GetGUIThreadInfo(thread, &mut info).map_or(0, |()| info.hwndFocus.0 as isize);
        let (secure, element) = focused_element().unwrap_or_default();
        Some(Target {
            app: process_name(pid).unwrap_or_default(),
            secure,
            elevated: is_elevated(pid) && !token_elevated(GetCurrentProcess()).unwrap_or(false),
            window: window.0 as isize,
            control,
            element,
        })
    }
}

thread_local! {
    static AUTOMATION: Option<IUIAutomation> = {
        // SAFETY: COM is initialised for this thread before the object is created.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()
        }
    };
}

fn focused_element() -> Option<(bool, Vec<i32>)> {
    use windows::Win32::System::Ole::{
        SafeArrayDestroy, SafeArrayGetElement, SafeArrayGetLBound, SafeArrayGetUBound,
    };
    AUTOMATION.with(|automation| {
        // SAFETY: the array returned by GetRuntimeId is owned here and destroyed once.
        unsafe {
            let element = automation.as_ref()?.GetFocusedElement().ok()?;
            let secure = element.CurrentIsPassword().is_ok_and(|v| v.as_bool());
            let mut id = vec![];
            if let Ok(array) = element.GetRuntimeId() {
                if let (Ok(low), Ok(high)) = (SafeArrayGetLBound(array, 1), SafeArrayGetUBound(array, 1)) {
                    for i in low..=high {
                        let mut part = 0i32;
                        if SafeArrayGetElement(array, &i, (&raw mut part).cast()).is_ok() {
                            id.push(part);
                        }
                    }
                }
                let _ = SafeArrayDestroy(array);
            }
            Some((secure, id))
        }
    })
}

unsafe fn process_name(pid: u32) -> Option<String> {
    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut buffer = [0u16; 1024];
    let mut length = buffer.len() as u32;
    let result =
        QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut length);
    let _ = CloseHandle(process);
    result.ok()?;
    let path = String::from_utf16_lossy(&buffer[..length as usize]);
    std::path::Path::new(&path).file_stem().map(|s| s.to_string_lossy().into_owned())
}

/// Windows silently drops simulated input sent to elevated apps, so detect them first.
unsafe fn is_elevated(pid: u32) -> bool {
    let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
        return true;
    };
    let elevated = token_elevated(process).unwrap_or(true);
    let _ = CloseHandle(process);
    elevated
}

unsafe fn token_elevated(process: HANDLE) -> Option<bool> {
    let mut token = HANDLE::default();
    OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
    let mut elevation = TOKEN_ELEVATION::default();
    let mut size = 0;
    let result = GetTokenInformation(
        token,
        TokenElevation,
        Some((&raw mut elevation).cast()),
        size_of::<TOKEN_ELEVATION>() as u32,
        &mut size,
    );
    let _ = CloseHandle(token);
    result.ok()?;
    Some(elevation.TokenIsElevated != 0)
}

fn key(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    }
}

fn send(inputs: &[INPUT]) -> Result<(), ()> {
    // SAFETY: the slice is valid and the element size is correct.
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    (sent as usize == inputs.len()).then_some(()).ok_or(())
}

/// Lifts modifiers the user may still hold from the shortcut, so text is not read as commands.
fn release_modifiers(inputs: &mut Vec<INPUT>) {
    for vk in [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN] {
        // SAFETY: plain state query.
        if unsafe { GetAsyncKeyState(i32::from(vk.0)) } < 0 {
            inputs.push(key(vk, 0, KEYEVENTF_KEYUP));
        }
    }
}

pub fn send_unicode(text: &str) -> Result<(), ()> {
    let mut inputs = vec![];
    release_modifiers(&mut inputs);
    for unit in text.encode_utf16() {
        inputs.push(key(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE));
        inputs.push(key(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
    }
    send(&inputs)
}

pub fn send_paste() -> Result<(), ()> {
    let mut inputs = vec![];
    release_modifiers(&mut inputs);
    inputs.extend([
        key(VK_CONTROL, 0, KEYBD_EVENT_FLAGS(0)),
        key(VK_V, 0, KEYBD_EVENT_FLAGS(0)),
        key(VK_V, 0, KEYEVENTF_KEYUP),
        key(VK_CONTROL, 0, KEYEVENTF_KEYUP),
    ]);
    send(&inputs)
}

/// Windows has no such permission; elevated targets are detected per app instead.
pub fn accessibility_granted() -> bool {
    true
}

pub fn request_accessibility() -> bool {
    true
}

pub fn open_accessibility_settings() {}

pub fn open_microphone_settings() {
    let _ = Command::new("explorer.exe").arg("ms-settings:privacy-microphone").spawn();
}

pub fn cursor() -> Point {
    let mut p = POINT::default();
    // SAFETY: valid out pointer.
    let _ = unsafe { GetCursorPos(&mut p) };
    Point { x: f64::from(p.x), y: f64::from(p.y) }
}

pub fn mouse_down() -> bool {
    // SAFETY: plain state query.
    unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) < 0 || GetAsyncKeyState(i32::from(VK_RBUTTON.0)) < 0 }
}

pub fn work_area(p: Point) -> Rect {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: the structure size is set as required.
    unsafe {
        let point = POINT { x: p.x as i32, y: p.y as i32 };
        let _ = GetMonitorInfoW(MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST), &mut info);
    }
    let RECT { left, top, right, bottom } = info.rcWork;
    Rect { x: f64::from(left), y: f64::from(top), w: f64::from(right - left), h: f64::from(bottom - top) }
}

pub fn show_without_activating(window: HWND) {
    // SAFETY: the handle belongs to a live window of this process.
    unsafe {
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
    }
}
