#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]
use std::{mem::zeroed, ptr::*};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::{LibraryLoader::*, Threading::*},
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if parking::recovery_mode() {
            return;
        }
        let class = wide(CLASS);
        let guard = CreateMutexW(null(), 0, class.as_ptr());
        if !guard.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            let h = FindWindowW(class.as_ptr(), null());
            PostMessageW(h, TRAY, 0, WM_LBUTTONUP as _);
            return;
        }
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            hIcon: LoadIconW(instance, 1 as _),
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            return;
        }
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            wide("AgentBar").as_ptr(),
            WS_POPUP,
            0,
            0,
            300,
            80,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if h.is_null() {
            return;
        }
        let corner = 1i32;
        DwmSetWindowAttribute(
            h,
            DWMWA_BORDER_COLOR as _,
            &0xfffffffeu32 as *const _ as _,
            4,
        );
        DwmSetWindowAttribute(
            h,
            DWMWA_WINDOW_CORNER_PREFERENCE as _,
            &corner as *const _ as _,
            4,
        );
        parking::start_recovery();
        start(h);
        let mut msg = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

mod paint;
mod tray;
use paint::*;
use tray::*;

mod model;
use model::*;
mod windows;
use windows::*;
mod dialog;
use dialog::*;
use windows_sys::Win32::{System::RemoteDesktop::*, UI::Accessibility::*};
mod events;
mod ui;
use events::*;
mod art;
const CLASS: &str = if cfg!(debug_assertions) {
    "AgentBar.Debug"
} else {
    "AgentBar.Rust"
};
mod credential;
mod frame;
mod parking;
mod privacy;
mod taskbar;
