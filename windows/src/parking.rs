use super::*;
use std::sync::OnceLock;

// Windows retains taskbar and Alt+Tab entries for parked windows. Mark only
// windows we actually managed, so recovery never moves unrelated windows.
fn key() -> *const u16 {
    static KEY: OnceLock<Vec<u16>> = OnceLock::new();
    KEY.get_or_init(|| wide("AgentBar.Parked.By")).as_ptr()
}
pub unsafe fn marked(w: HWND) -> bool {
    GetPropW(w, key()) as usize == GetCurrentProcessId() as usize
}
pub unsafe fn clear(w: HWND) {
    if marked(w) {
        RemovePropW(w, key());
    }
}
pub unsafe fn outside(w: HWND) -> bool {
    let mut r = zeroed();
    GetWindowRect(w, &mut r) != 0 && MonitorFromRect(&r, MONITOR_DEFAULTTONULL).is_null()
}
pub unsafe fn park(w: HWND) {
    if IsIconic(w) != 0 || IsWindowVisible(w) == 0 {
        return;
    }
    if marked(w) && outside(w) {
        return;
    }
    if IsZoomed(w) != 0 {
        ShowWindowAsync(w, SW_SHOWMINNOACTIVE);
        return;
    }
    let mut r = zeroed();
    if GetWindowRect(w, &mut r) == 0 {
        return;
    }
    let bottom = GetSystemMetrics(SM_YVIRTUALSCREEN) + GetSystemMetrics(SM_CYVIRTUALSCREEN);
    if SetPropW(w, key(), GetCurrentProcessId() as usize as _) == 0 {
        return;
    }
    if SetWindowPos(
        w,
        null_mut(),
        r.left,
        bottom + 64,
        0,
        0,
        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS,
    ) == 0
    {
        clear(w);
    }
}
// This process sleeps on a kernel handle. No polling, hooks, or saved app data.
pub unsafe fn recovery_mode() -> bool {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new("--recover")) {
        return false;
    }
    let Some(pid) = args.next().and_then(|p| p.to_str()?.parse::<u32>().ok()) else {
        return true;
    };
    let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
    if !process.is_null() {
        if WaitForSingleObject(process, INFINITE) == WAIT_OBJECT_0 {
            taskbar::restore(pid);
            EnumWindows(Some(recover), pid as isize);
        }
        CloseHandle(process);
    }
    true
}
unsafe extern "system" fn recover(w: HWND, pid: isize) -> i32 {
    privacy::recover(w, pid);
    if GetPropW(w, key()) as isize == pid {
        RemovePropW(w, key());
        if IsIconic(w) == 0 && outside(w) {
            let area = workarea(w);
            SetWindowPos(
                w,
                null_mut(),
                area.left + 24,
                area.top + 24,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
            );
        }
    }
    1
}
pub fn start_recovery() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe)
            .arg("--recover")
            .arg(std::process::id().to_string())
            .spawn();
    }
}
