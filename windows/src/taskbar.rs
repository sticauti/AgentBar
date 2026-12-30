use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static ROOT: AtomicUsize = AtomicUsize::new(0);
static TAP: AtomicBool = AtomicBool::new(false);
static HOOK: AtomicUsize = AtomicUsize::new(0);
pub const TAP_MSG: u32 = WM_APP + 61;
pub const TIMER: usize = 61;

unsafe fn tray_window() -> HWND {
    FindWindowW(wide("Shell_TrayWnd").as_ptr(), null())
}
unsafe fn state(h: HWND, set: Option<isize>) -> usize {
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as _,
        hWnd: h,
        lParam: set.unwrap_or_default(),
        ..zeroed()
    };
    SHAppBarMessage(
        if set.is_some() {
            ABM_SETSTATE
        } else {
            ABM_GETSTATE
        },
        &mut data,
    )
}
fn marker(pid: u32) -> Vec<u16> {
    wide(&format!("AgentBar.Taskbar.{pid}"))
}
pub unsafe fn restore(pid: u32) {
    let h = tray_window();
    if h.is_null() {
        return;
    }
    let v = RemovePropW(h, marker(pid).as_ptr()) as usize;
    if v != 0 {
        ShowWindowAsync(h, SW_SHOWNOACTIVATE);
        state(h, Some((v - 1) as _));
    }
}
// Only track whether a Windows-key press was used alone. Never consume input.
unsafe extern "system" fn key(code: i32, w: usize, l: isize) -> isize {
    if code == HC_ACTION as i32 {
        let vk = (*(l as *const KBDLLHOOKSTRUCT)).vkCode;
        let win = vk == VK_LWIN as u32 || vk == VK_RWIN as u32;
        if matches!(w as u32, WM_KEYDOWN | WM_SYSKEYDOWN) {
            TAP.store(
                win && [VK_CONTROL, VK_MENU, VK_SHIFT]
                    .iter()
                    .all(|v| GetAsyncKeyState(*v as _) >= 0),
                Relaxed,
            );
        } else if win && TAP.swap(false, Relaxed) {
            PostMessageW(ROOT.load(Relaxed) as HWND, TAP_MSG, 0, 0);
        }
    }
    CallNextHookEx(null_mut(), code, w, l)
}
unsafe fn start_open() -> bool {
    let mut pid = 0;
    GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
    let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if p.is_null() {
        return false;
    }
    let mut path = [0u16; 512];
    let mut n = 512;
    let ok = QueryFullProcessImageNameW(p, 0, path.as_mut_ptr(), &mut n);
    CloseHandle(p);
    if ok == 0 {
        return false;
    }
    let name = String::from_utf16_lossy(&path[..n as usize]);
    ["StartMenuExperienceHost.exe", "SearchHost.exe"]
        .iter()
        .any(|v| {
            name.rsplit('\\')
                .next()
                .unwrap_or("")
                .eq_ignore_ascii_case(v)
        })
}
pub unsafe fn stop() {
    let hook = HOOK.swap(0, Relaxed);
    if hook != 0 {
        UnhookWindowsHookEx(hook as _);
    }
    TAP.store(false, Relaxed);
    restore(GetCurrentProcessId());
    ORIGINAL.store(0, Relaxed);
}
impl State {
    pub unsafe fn taskbar_mode(&mut self, on: bool) {
        let root = self.stacks[0].h();
        let old = workarea(root);
        let h = tray_window();
        self.win_taskbar = false;
        self.reveal = false;
        KillTimer(root, TIMER);
        if on && !h.is_null() {
            ROOT.store(root as usize, Relaxed);
            if HOOK.load(Relaxed) == 0 {
                HOOK.store(
                    SetWindowsHookExW(WH_KEYBOARD_LL, Some(key), GetModuleHandleW(null()), 0)
                        as usize,
                    Relaxed,
                );
            }
            let prop = marker(GetCurrentProcessId());
            if ORIGINAL.load(Relaxed) == 0 {
                ORIGINAL.store(state(h, None) + 1, Relaxed);
            }
            let saved = ORIGINAL.load(Relaxed);
            if HOOK.load(Relaxed) != 0
                && (!GetPropW(h, prop.as_ptr()).is_null()
                    || SetPropW(h, prop.as_ptr(), saved as _) != 0)
                && state(h, Some(1)) != 0
            {
                self.win_taskbar = true;
                SetTimer(root, TIMER, 350, None);
                ShowWindowAsync(h, SW_HIDE);
            }
        }
        if !self.win_taskbar {
            stop();
        }
        let new = workarea(root);
        for s in &mut self.stacks {
            let [x, y, w, b] = s.area;
            if !s.off
                && !s.mini
                && !s.maximized
                && x >= old.left - 10
                && x + w <= old.right + 10
                && (y + b - old.bottom).abs() <= 2
                && new.bottom != old.bottom
            {
                s.area[3] = new.bottom - y;
                s.layout(false);
            }
        }
    }
    pub unsafe fn taskbar_tick(&mut self) {
        let root = self.stacks[0].h();
        KillTimer(root, TIMER);
        if !self.win_taskbar {
            return;
        }
        let h = tray_window();
        if h.is_null() {
            return;
        }
        if self.reveal && (start_open() || GetForegroundWindow() == h) {
            if IsWindowVisible(h) == 0 {
                ShowWindowAsync(h, SW_SHOWNOACTIVATE);
            }
        } else {
            self.reveal = false;
            if IsWindowVisible(h) != 0 {
                ShowWindowAsync(h, SW_HIDE);
            }
        }
    }
}
