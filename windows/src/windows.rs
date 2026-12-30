use super::*;
pub unsafe fn workarea(h: HWND) -> RECT {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as _,
        ..zeroed()
    };
    GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info);
    info.rcWork
}
pub unsafe fn fit(area: &mut [i32; 4]) {
    let [x, y, w, h] = *area;
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as _,
        ..zeroed()
    };
    GetMonitorInfoW(
        MonitorFromRect(
            &RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            MONITOR_DEFAULTTONEAREST,
        ),
        &mut info,
    );
    let r = info.rcWork;
    let w = w.max(360).min(r.right - r.left);
    let h = h.max(240).min(r.bottom - r.top);
    *area = [
        x.clamp(r.left, r.right - w),
        y.clamp(r.top, r.bottom - h),
        w,
        h,
    ]
}
pub unsafe fn placement(h: HWND) -> Option<WINDOWPLACEMENT> {
    let mut p = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as _,
        ..zeroed()
    };
    (GetWindowPlacement(h, &mut p) != 0).then_some(p)
}
pub unsafe fn inspect(h: HWND) -> Option<Item> {
    if IsWindowVisible(h) == 0
        || GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0
        || !GetWindow(h, GW_OWNER).is_null()
        || h == GetShellWindow()
    {
        return None;
    }
    let mut cloak = 0u32;
    DwmGetWindowAttribute(h, DWMWA_CLOAKED as _, &mut cloak as *mut _ as _, 4);
    if cloak != 0 {
        return None;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    if pid == GetCurrentProcessId() {
        return None;
    }
    let mut buf = [0; 1024];
    let n = GetWindowTextW(h, buf.as_mut_ptr(), 1024);
    if n == 0 {
        return None;
    }
    let title = String::from_utf16_lossy(&buf[..n as usize]);
    let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if p.is_null() {
        return None;
    }
    let mut n = 1024;
    let ok = QueryFullProcessImageNameW(p, 0, buf.as_mut_ptr(), &mut n);
    CloseHandle(p);
    if ok == 0 {
        return None;
    }
    let path = String::from_utf16_lossy(&buf[..n as usize]);
    let mut icon = GetClassLongPtrW(h, GCLP_HICON);
    if icon == 0 {
        SendMessageTimeoutW(
            h,
            WM_GETICON,
            ICON_BIG as _,
            0,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            15,
            &mut icon,
        );
    }
    let mut r = zeroed();
    GetWindowRect(h, &mut r);
    let f = bounds(h);
    let initial = (IsIconic(h) == 0 && IsZoomed(h) == 0).then_some(r);
    let borders = if initial.is_some() {
        [
            f.left - r.left,
            f.top - r.top,
            r.right - f.right,
            r.bottom - f.bottom,
        ]
    } else {
        [0; 4]
    };
    Some(Item {
        initial,
        borders,
        path,
        title,
        win: h as _,
        pid,
        original: placement(h),
        icon,
        ..Default::default()
    })
}
unsafe extern "system" fn collect(h: HWND, l: isize) -> i32 {
    if let Some(t) = inspect(h) {
        (*(l as *mut Vec<Item>)).push(t)
    }
    1
}
pub unsafe fn list() -> Vec<Item> {
    let mut v = Vec::new();
    EnumWindows(Some(collect), &mut v as *mut _ as _);
    v
}
pub unsafe fn height(h: HWND) -> i32 {
    (GetDpiForWindow(h) as i32 * 48 / 96).max(48)
}
pub unsafe fn bounds(h: HWND) -> RECT {
    let mut r: RECT = zeroed();
    if DwmGetWindowAttribute(
        h,
        DWMWA_EXTENDED_FRAME_BOUNDS as _,
        &mut r as *mut _ as _,
        16,
    ) != 0
    {
        GetWindowRect(h, &mut r);
    }
    r
}
// Observe external placement without issuing a competing move or restore.
impl Stack {
    pub unsafe fn follow(&mut self, w: HWND) {
        if self.off
            || self.mini
            || self.covered()
            || parking::outside(w)
            || IsIconic(w) != 0
            || IsWindowVisible(w) == 0
        {
            return;
        }
        let work = workarea(w);
        let zoom = IsZoomed(w) != 0;
        let r = if zoom { work } else { bounds(w) };
        let b = height(self.h());
        if r.right - r.left < 150 || r.bottom - r.top < 90 || r.left < -30000 {
            return;
        }
        let edge = r.top - b < work.top;
        let top = if edge { r.top.max(work.top) } else { r.top - b };
        let area = [r.left, top, r.right - r.left, r.bottom - top];
        if self.area != area || self.edge != edge || self.maximized != zoom {
            self.area = area;
            self.edge = edge;
            self.maximized = zoom;
            // Let the shell finish snapping before reserving the strip.
            if edge && !zoom {
                SetTimer(self.h(), 7, 180, None);
            }
            self.place_strip(w);

            SetTimer(self.h(), 1, 450, None);
        }
    }
    pub unsafe fn place_strip(&self, w: HWND) {
        let [mut x, y, mut width, _] = self.area;
        let mut b = height(self.h());
        let overlay = self.edge
            && !self.covered()
            && self.items.get(self.selected).is_some_and(|t| t.valid());
        if overlay && self.maximized && !self.expanded {
            let small = (b * 3).min(width);
            x += (width - small) / 2;
            width = small;
            b = (b / 6).clamp(7, 15)
        }
        let z = if overlay || w.is_null() { HWND_TOP } else { w };
        let mut old = zeroed();
        GetWindowRect(self.h(), &mut old);
        SetWindowPos(self.h(), z, x, y, width, b, SWP_SHOWWINDOW | SWP_NOACTIVATE);
        if old.right - old.left != width
            || old.bottom - old.top != b
            || GetWindowRgnBox(self.h(), &mut old) == 0
        {
            let radius = (b / 3).max(2);
            let shape = CreateRoundRectRgn(
                0,
                0,
                width + 1,
                b + 1 + if self.edge { 0 } else { radius },
                radius,
                radius,
            );
            if SetWindowRgn(self.h(), shape, 1) == 0 {
                DeleteObject(shape);
            }
        }
        InvalidateRect(self.h(), null(), 0);
        self.frame_pos();
    }

    pub unsafe fn layout(&self, focus: bool) {
        self.privacy_state();
        let bar = self.h();
        if self.off {
            ShowWindow(bar, SW_HIDE);
            self.frame_pos();
            return;
        }
        let [x, y, width, total] = self.area;
        let bh = if self.edge { 0 } else { height(bar) };
        if self.mini {
            ShowWindow(bar, SW_HIDE);
            self.frame_pos();
        } else {
            self.place_strip(null_mut());
        }
        for (j, t) in self.items.iter().enumerate() {
            if !t.valid() {
                continue;
            }
            let w = t.win as HWND;
            if self.locked || t.locked {
                if !privacy::conceal(w) {
                    self.warning.set(true);
                    ShowWindowAsync(w, SW_SHOWMINNOACTIVE);
                }
                continue;
            }
            privacy::reveal(w);
            if self.covered()
                || self.mini
                || !self.items.get(self.selected).is_some_and(|v| v.valid())
            {
                if IsIconic(w) == 0 {
                    ShowWindowAsync(w, SW_SHOWMINNOACTIVE);
                }
                continue;
            }
            if j != self.selected {
                // Do not drag the inactive apps around the desktop. A slow
                // application must not be able to trail the current window.
                if !parking::marked(w) {
                    parking::park(w);
                }
                continue;
            }
            parking::clear(w);
            t.park_retry.set(None);
            if self.maximized {
                if IsZoomed(w) == 0 || IsIconic(w) != 0 {
                    let work = workarea(w);
                    if work.left != x || work.top != y {
                        ShowWindowAsync(w, SW_RESTORE);
                        SetWindowPos(
                            w,
                            HWND_TOP,
                            x,
                            y,
                            width,
                            total,
                            SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                        );
                    }
                    ShowWindowAsync(w, SW_MAXIMIZE);
                }
                if focus {
                    SetForegroundWindow(w);
                }
                self.place_strip(w);
                continue;
            }
            if IsZoomed(w) == 0 && IsIconic(w) == 0 {
                let f = bounds(w);
                if [f.left, f.top, f.right - f.left, f.bottom - f.top]
                    == [x, y + bh, width, total - bh]
                {
                    if GetForegroundWindow() != w {
                        SetWindowPos(
                            w,
                            HWND_TOP,
                            0,
                            0,
                            0,
                            0,
                            SWP_NOSIZE
                                | SWP_NOMOVE
                                | SWP_NOACTIVATE
                                | SWP_ASYNCWINDOWPOS
                                | SWP_NOOWNERZORDER,
                        );
                    }
                    if focus {
                        SetForegroundWindow(w);
                    }
                    if self.edge {
                        self.place_strip(w)
                    }
                    continue;
                }
            }
            let restore = IsIconic(w) != 0 || IsZoomed(w) != 0;
            if restore {
                ShowWindowAsync(w, SW_RESTORE);
            }
            let mut r = zeroed();
            GetWindowRect(w, &mut r);
            let f = if restore { r } else { bounds(w) };
            let [dx, dy, dr, db] = if restore {
                t.borders
            } else {
                [
                    f.left - r.left,
                    f.top - r.top,
                    r.right - f.right,
                    r.bottom - f.bottom,
                ]
            };
            SetWindowPos(
                w,
                HWND_TOP,
                x - dx,
                y + bh - dy,
                width + dx + dr,
                total - bh + dy + db,
                SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS | SWP_NOOWNERZORDER,
            );
            if focus {
                SetForegroundWindow(w);
            }
            if self.edge {
                self.place_strip(w)
            }
        }

        self.frame_pos();
        if self.resizing.is_none() && !self.mini {
            SetTimer(self.h(), 8, 70, None);
        }
    }
    pub unsafe fn release(&mut self) {
        KillTimer(self.h(), 12);
        for mut t in self.extra.borrow_mut().drain(..) {
            t.restore();
        }
        for t in &mut self.items {
            t.restore()
        }
    }
}
impl State {
    pub unsafe fn bind(&mut self) {
        if !self
            .stacks
            .iter()
            .any(|s| !s.off && s.items.iter().any(|t| !t.valid()))
        {
            return;
        }
        let mut all = list();
        all.retain(|t| self.owner(t.win).is_none());
        for exact in [true, false] {
            for s in &mut self.stacks {
                if s.off {
                    continue;
                }
                for t in &mut s.items {
                    if t.valid() {
                        continue;
                    }
                    if let Some(i) = all.iter().position(|w| {
                        same_app(&w.path, &t.path)
                            && (w.title == t.title
                                || (!exact
                                    && all.iter().filter(|p| same_app(&p.path, &t.path)).count()
                                        == 1))
                    }) {
                        let lock = t.locked;
                        *t = all.remove(i);
                        t.locked = lock
                    }
                }
            }
        }
    }
    pub unsafe fn select(&mut self, i: usize, j: usize) {
        self.active = i;
        let s = &mut self.stacks[i];
        s.mini = false;
        s.switching = true;
        SetTimer(s.h(), 4, 180, None);
        s.off = false;
        if j < s.items.len() {
            s.selected = j
        }
        if s.items.iter().any(|t| !t.valid()) {
            self.bind();
        }
        let s = &mut self.stacks[i];
        s.layout(true);
        if !s.covered() {
            if let Some(t) = s.items.get(j).filter(|t| !t.valid()) {
                if std::path::Path::new(&t.path).is_file()
                    && std::process::Command::new(&t.path).spawn().is_ok()
                {
                    self.pending = Some((i, j, 30));
                    SetTimer(self.stacks[0].h(), 3, 300, None);
                } else {
                    note(s.h(), "Open the app, then select its icon again.");
                }
            }
        }
        // The switch timer persists only the last selection in a burst.
    }
}

pub unsafe fn display_key() -> String {
    unsafe extern "system" fn monitor(_: HMONITOR, _: HDC, r: *mut RECT, data: isize) -> i32 {
        let rect = *r;
        (*(data as *mut Vec<[i32; 4]>)).push([rect.left, rect.top, rect.right, rect.bottom]);
        1
    }
    let mut displays: Vec<[i32; 4]> = Vec::new();
    EnumDisplayMonitors(
        null_mut(),
        null(),
        Some(monitor),
        &mut displays as *mut _ as _,
    );
    displays.sort_unstable();
    format!("{displays:?}")
}
impl State {
    pub unsafe fn displays(&mut self) {
        let key = display_key();
        for s in &mut self.stacks {
            if let Some(a) = s.places.get(&key) {
                s.area = *a
            }
            fit(&mut s.area);
        }
        self.display = key;
    }
}

// Store apps change their install directory on updates. Keep publisher,
// package, architecture and executable path, ignoring just the version.
fn identity(path: &str) -> String {
    let lower = path.to_ascii_lowercase();
    let mut parts: Vec<_> = lower.split('\\').collect();
    for n in 1..parts.len() {
        if parts[n - 1] == "windowsapps" {
            let mut package: Vec<_> = parts[n].split('_').collect();
            if package.len() == 5 && !package[4].is_empty() && version(package[1]) {
                package[1] = "*";
                let normalized = package.join("_");
                parts[n] = &normalized;
                return parts.join("\\");
            }
        }
        if parts[n - 1] == "discord" && parts[n].strip_prefix("app-").is_some_and(version) {
            parts[n] = "app-*";
        }
    }
    parts.join("\\")
}
fn version(s: &str) -> bool {
    let mut nums = s.split('.');
    nums.clone().count() >= 3 && nums.all(|x| x.parse::<u32>().is_ok())
}
pub fn same_app(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || identity(a) == identity(b)
}
impl State {
    pub unsafe fn vacancy(&self, t: &Item, only: Option<usize>) -> Option<(usize, usize)> {
        let mut found = None;
        let mut count = 0;
        for (i, s) in self.stacks.iter().enumerate() {
            if s.off || only.is_some_and(|k| k != i) {
                continue;
            }
            for (j, old) in s.items.iter().enumerate() {
                if !old.valid() && same_app(&old.path, &t.path) {
                    if t.title == old.title {
                        return Some((i, j));
                    }
                    found = Some((i, j));
                    count += 1;
                }
            }
        }
        if count == 1 { found } else { None }
    }
    pub fn attach(&mut self, i: usize, j: usize, mut t: Item) {
        let old = &mut self.stacks[i].items[j];
        t.locked = old.locked;
        *old = t;
    }
}
#[cfg(test)]
mod reconnect_tests {
    use super::*;
    #[test]
    fn package_updates() {
        let a = r"C:\Program Files\WindowsApps\OpenAI.Codex_26.1218.6710.0_x64__publisher\app\ChatGPT.exe";
        let b = a.replace("6710", "14179");
        assert!(same_app(a, &b));
        assert!(!same_app(a, &b.replace("publisher", "other")));
        assert!(!same_app(a, &b.replace("ChatGPT", "Helper")));
        assert!(!same_app(r"C:\Work\test.exe", r"C:\Other\test.exe"));
    }
    #[test]
    fn existing_slot_keeps_lock() {
        let mut state = State::default();
        let mut s = Stack::default();
        for title in ["One", "Two"] {
            s.items.push(Item {
                title: title.into(),
                path: "Example.exe".into(),
                locked: true,
                ..Default::default()
            })
        }
        state.stacks.push(s);
        let mut t = Item {
            path: "example.exe".into(),
            title: "Three".into(),
            ..Default::default()
        };
        unsafe {
            assert!(state.vacancy(&t, None).is_none());
            t.title = "Two".into();
            assert_eq!(state.vacancy(&t, None), Some((0, 1)));
        }
        state.attach(0, 1, t);
        assert!(state.stacks[0].items[1].locked);
        assert_eq!(state.stacks[0].items.len(), 2);
    }
}
