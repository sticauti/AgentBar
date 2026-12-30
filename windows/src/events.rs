use super::*;
use std::{
    cell::RefCell,
    sync::atomic::{AtomicUsize, Ordering},
};
thread_local! {static APP:RefCell<Option<State>>=const{RefCell::new(None)};}
static ROOT: AtomicUsize = AtomicUsize::new(0);
const EVENT: u32 = WM_APP + 5;
unsafe extern "system" fn hook(
    _: HWINEVENTHOOK,
    event: u32,
    w: HWND,
    obj: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if obj == 0 && child == 0 && !w.is_null() {
        let root = ROOT.load(Ordering::Relaxed) as HWND;
        if event == EVENT_OBJECT_SHOW || event == EVENT_SYSTEM_FOREGROUND {
            if GetAncestor(w, GA_ROOT) != w {
                return;
            }
            if event == EVENT_OBJECT_SHOW
                && !privacy::marked(w)
                && APP.with(|a| a.try_borrow().is_err())
            {
                privacy::modal_show(w);
            }
            if privacy::marked(w) {
                privacy::conceal(w);
                return;
            }
        }

        if event == EVENT_OBJECT_DESTROY || event == EVENT_OBJECT_LOCATIONCHANGE {
            let relevant = APP.with(|c| {
                c.try_borrow().map_or(true, |a| {
                    a.as_ref().is_some_and(|a| a.owner(w as _).is_some())
                })
            });
            if !relevant {
                return;
            }
        }
        PostMessageW(root, EVENT, event as _, w as _);
    }
}
unsafe fn bar() -> HWND {
    let h = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        wide(CLASS).as_ptr(),
        wide("AgentBar").as_ptr(),
        WS_POPUP,
        0,
        0,
        300,
        80,
        null_mut(),
        null_mut(),
        GetModuleHandleW(null()),
        null(),
    );
    DwmSetWindowAttribute(
        h,
        DWMWA_BORDER_COLOR as _,
        &0xfffffffeu32 as *const _ as _,
        4,
    );
    DwmSetWindowAttribute(
        h,
        DWMWA_WINDOW_CORNER_PREFERENCE as _,
        &1i32 as *const _ as _,
        4,
    );
    h
}
pub unsafe fn start(h: HWND) {
    ROOT.store(h as _, Ordering::Relaxed);
    let mut a: State = match std::fs::read(file()) {
        Ok(data) => match serde_json::from_slice(&data) {
            Ok(a) => a,
            Err(_) => {
                note(
                    h,
                    "Cannot read stacks.json. Your saved stacks have been preserved.",
                );
                std::process::exit(1)
            }
        },
        Err(_) => State::default(),
    };
    if a.stacks.is_empty() {
        a.stacks.push(Stack {
            name: "Stack 1".into(),
            area: [100, 80, 840, 660],
            ..Default::default()
        })
    }
    for (i, s) in a.stacks.iter_mut().enumerate() {
        s.frame = frame::new_frame();
        s.backing = frame::new_backing();
        s.bar = if i == 0 { h } else { bar() } as _;
        fit(&mut s.area)
    }
    a.displays();
    for s in &mut a.stacks {
        s.edge = s.maximized;
    }
    a.bind();
    for s in &a.stacks {
        s.layout(false)
    }
    a.keys();
    if a.win_taskbar || std::env::args_os().any(|v| v == "--win-taskbar") {
        a.taskbar_mode(true);
        a.save();
    }
    tray(h, NIM_ADD);
    WTSRegisterSessionNotification(h, NOTIFY_FOR_THIS_SESSION);
    APP.with(|c| *c.borrow_mut() = Some(a));
    for e in [
        EVENT_SYSTEM_FOREGROUND,
        EVENT_OBJECT_SHOW,
        EVENT_SYSTEM_MOVESIZESTART,
        EVENT_SYSTEM_MOVESIZEEND,
        EVENT_OBJECT_LOCATIONCHANGE,
        EVENT_OBJECT_DESTROY,
        EVENT_SYSTEM_MINIMIZESTART,
        EVENT_SYSTEM_MINIMIZEEND,
    ] {
        SetWinEventHook(
            e,
            e,
            null_mut(),
            Some(hook),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
    }
}
impl State {
    unsafe fn user_select(&mut self, k: usize, j: usize) {
        if self.stacks[k].locked {
            self.lock(k, None);
            if self.stacks[k].locked {
                return;
            }
        }
        if self.stacks[k].items.get(j).is_some_and(|t| t.locked) {
            self.lock(k, Some(j));
            if self.stacks[k].items[j].locked {
                return;
            }
        }
        self.select(k, j);
    }
    pub unsafe fn keys(&self) {
        let h = self.stacks[0].h();
        for j in 1..10 {
            UnregisterHotKey(h, j);
            if !self.no_keys {
                RegisterHotKey(
                    h,
                    j,
                    MOD_CONTROL | MOD_ALT | MOD_WIN | MOD_NOREPEAT,
                    48 + j as u32,
                );
            }
        }
    }
    pub unsafe fn create(&mut self, name: String) {
        if self.stacks.len() >= 199 {
            return;
        }
        let mut area = self.stacks[self.active].area;
        area[0] += 42;
        area[1] += 62;
        fit(&mut area);
        self.active = self.stacks.len();
        self.stacks.push(Stack {
            name,
            area,
            bar: bar() as _,
            frame: frame::new_frame(),
            backing: frame::new_backing(),
            ..Default::default()
        });
        self.stacks[self.active].layout(false)
    }
    pub unsafe fn delete(&mut self, i: usize) {
        self.pending = None;
        let last = self.stacks.len() - 1;
        if last == 0 {
            let s = &mut self.stacks[0];
            *s = Stack {
                name: "Stack 1".into(),
                bar: s.bar,
                frame: s.frame,
                backing: s.backing,
                area: s.area,
                ..Default::default()
            };
            s.layout(false)
        } else {
            let h = self.stacks[last].h();
            let handles: Vec<_> = self.stacks.iter().map(|s| s.bar).collect();
            let removed = self.stacks.remove(i);
            DestroyWindow(removed.frame as _);
            DestroyWindow(removed.backing as _);
            for (k, s) in self.stacks.iter_mut().enumerate() {
                s.bar = handles[k];
                s.layout(false)
            }
            DestroyWindow(h);
        }
        self.active = 0
    }
    pub unsafe fn swap(&mut self, i: usize, k: usize) {
        let (a, b) = if i < k {
            let (l, r) = self.stacks.split_at_mut(k);
            (&mut l[i], &mut r[0])
        } else if k < i {
            let (l, r) = self.stacks.split_at_mut(i);
            (&mut r[0], &mut l[k])
        } else {
            return;
        };
        std::mem::swap(&mut a.edge, &mut b.edge);
        std::mem::swap(&mut a.maximized, &mut b.maximized);
        let a = self.stacks[i].area;
        self.stacks[i].area = self.stacks[k].area;
        self.stacks[k].area = a;
        self.stacks[k].layout(false)
    }
    pub unsafe fn add(&mut self, i: usize, t: Item) {
        if let Some((k, j)) = self.vacancy(&t, Some(i)) {
            self.attach(k, j, t);
            self.select(k, j);
            return;
        }
        let j = self.stacks[i].items.len();
        self.stacks[i].items.push(t);
        self.select(i, j)
    }
    pub fn guarded(&self) -> bool {
        self.stacks
            .iter()
            .any(|s| s.locked || s.items.iter().any(|t| t.locked))
    }
    pub unsafe fn quit(&mut self) {
        taskbar::stop();
        self.save();
        for s in &mut self.stacks {
            s.release()
        }
        tray(self.stacks[0].h(), NIM_DELETE);
        PostQuitMessage(0)
    }
    pub unsafe fn over(&self, p: POINT) -> Option<usize> {
        self.stacks.iter().position(|s| {
            let mut r = zeroed();
            IsWindowVisible(s.h()) != 0 && GetWindowRect(s.h(), &mut r) != 0 && PtInRect(&r, p) != 0
        })
    }
    pub unsafe fn event(&mut self, e: u32, w: HWND) {
        if (e == EVENT_OBJECT_SHOW || e == EVENT_SYSTEM_FOREGROUND) && self.protect_appearance(w, e)
        {
            return;
        }
        if e == EVENT_OBJECT_SHOW {
            return;
        }
        if self.win_taskbar {
            if e == EVENT_SYSTEM_FOREGROUND && self.reveal {
                SetTimer(self.stacks[0].h(), taskbar::TIMER, 120, None);
            }
            if e == EVENT_OBJECT_SHOW
                && !self.reveal
                && w == FindWindowW(wide("Shell_TrayWnd").as_ptr(), null())
            {
                ShowWindowAsync(w, SW_HIDE);
            }
        }
        let own = self.owner(w as _);
        if e == EVENT_SYSTEM_FOREGROUND {
            for s in &self.stacks {
                let frame = s.frame as HWND;
                if !frame.is_null()
                    && GetWindowLongW(frame, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0
                    && !s.items.get(s.selected).is_some_and(|t| t.win == w as usize)
                {
                    SetWindowPos(
                        frame,
                        HWND_NOTOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                    );
                }
            }
        }
        if e == EVENT_SYSTEM_FOREGROUND
            && own.is_none()
            && self
                .stacks
                .iter()
                .any(|s| !s.off && s.items.iter().any(|t| !t.valid()))
        {
            SetTimer(self.stacks[0].h(), 5, 220, None);
        }
        if e == EVENT_SYSTEM_MOVESIZESTART {
            if let Some((i, _)) = own {
                self.stacks[i].shift_drag = GetAsyncKeyState(VK_SHIFT as _) < 0;
                KillTimer(self.stacks[i].h(), 7);
            }
            self.moving = placement(w).map(|p| (w as _, p));
            return;
        }
        if e == EVENT_SYSTEM_MOVESIZEEND {
            let mut p = zeroed();
            GetCursorPos(&mut p);
            let old = self.moving.take();
            if own.is_none() {
                if let Some(i) = self.over(p).filter(|i| !self.stacks[*i].locked) {
                    if let Some(mut t) = inspect(w) {
                        if let Some((_, o)) = old.filter(|(v, _)| *v == w as usize) {
                            t.original = Some(o);
                            t.initial = None
                        }
                        self.add(i, t)
                    }
                }
                return;
            }
        }
        let Some((i, j)) = own else { return };
        let s = &mut self.stacks[i];
        if s.off || ((s.resizing.is_some() || s.native_move) && e != EVENT_OBJECT_DESTROY) {
            return;
        }
        match e {
            EVENT_OBJECT_DESTROY => {
                let t = &mut s.items[j];
                t.win = 0;
                t.icon = 0;
                t.original = None;
                if j == s.selected {
                    s.frame_pos();
                }
                InvalidateRect(s.h(), null(), 0);
            }
            EVENT_SYSTEM_FOREGROUND => {
                if s.switching && s.selected != j {
                    return;
                }
                if !s.items[j].valid() || GetForegroundWindow() != w {
                    return;
                }
                self.active = i;
                if s.selected != j || s.mini || s.covered() {
                    s.selected = j;
                    s.mini = false;
                    s.layout(false);
                    self.save()
                } else {
                    s.follow(w);
                    s.place_strip(w);
                }
            }
            EVENT_SYSTEM_MINIMIZEEND
                if s.mini
                    && s.selected == j
                    && !s.covered()
                    && IsIconic(w) == 0
                    && IsWindowVisible(w) != 0 =>
            {
                s.mini = false;
                s.follow(w);
                s.place_strip(w);
            }
            EVENT_SYSTEM_MINIMIZESTART => {
                if s.switching {
                    return;
                }
                if s.selected == j && !s.covered() && !s.mini && IsIconic(w) != 0 {
                    s.mini = true;
                    s.frame_pos();
                    ShowWindow(s.h(), SW_HIDE);
                }
            }
            EVENT_OBJECT_LOCATIONCHANGE
                if j != s.selected
                    && !s.mini
                    && !s.covered()
                    && parking::marked(w)
                    && GetForegroundWindow() != w
                    && IsIconic(w) == 0
                    && !parking::outside(w) =>
            {
                SetTimer(s.h(), 9, 120, None);
            }
            EVENT_OBJECT_LOCATIONCHANGE | EVENT_SYSTEM_MOVESIZEEND
                if j == s.selected && !s.mini && IsIconic(w) == 0 =>
            {
                if s.covered() {
                    privacy::conceal(w);
                    return;
                }
                if self.drag.is_some() {
                    return;
                }
                s.follow(w);
                s.shift_drag |= self.moving.is_some_and(|(id, _)| id == w as usize)
                    && GetAsyncKeyState(VK_SHIFT as _) < 0;
                if e == EVENT_SYSTEM_MOVESIZEEND && std::mem::take(&mut s.shift_drag) {
                    // Let FancyZones finish positioning the app before reserving the strip.
                    SetTimer(s.h(), 7, 180, None);
                }
            }
            _ => {}
        }
    }
    pub unsafe fn message(
        &mut self,
        i: usize,
        h: HWND,
        m: u32,
        w: usize,
        l: isize,
    ) -> Option<isize> {
        let mut p = zeroed();
        GetCursorPos(&mut p);
        if self.stacks[i].native_move {
            match m {
                WM_MOVING => {
                    // The shell moves only the strip. Preview the selected app
                    // without resizing it or raising it over the zone overlay.
                    let s = &self.stacks[i];
                    if l != 0
                        && !s.off
                        && !s.mini
                        && !s.covered()
                        && let Some(t) = s.items.get(s.selected).filter(|t| t.valid())
                    {
                        let app = t.win as HWND;
                        let mut outer = zeroed();
                        if IsIconic(app) == 0
                            && IsZoomed(app) == 0
                            && GetWindowRect(app, &mut outer) != 0
                        {
                            let target = &*(l as *const RECT);
                            let visible = bounds(app);
                            SetWindowPos(
                                app,
                                null_mut(),
                                target.left + outer.left - visible.left,
                                target.top + height(h) + outer.top - visible.top,
                                0,
                                0,
                                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                            );
                        }
                    }
                    return Some(1);
                }
                WM_TIMER if w == 6 => {
                    KillTimer(h, 6);
                    let s = &mut self.stacks[i];
                    let r = bounds(h);
                    let zoom = IsZoomed(h) != 0;
                    if zoom {
                        ShowWindow(h, SW_RESTORE);
                    }
                    SetWindowLongW(h, GWL_STYLE, (WS_POPUP | WS_VISIBLE) as _);
                    SetWindowLongW(h, GWL_EXSTYLE, s.prev_style);
                    let width = r.right - r.left;
                    let size = r.bottom - r.top;
                    let snapped = size > height(h) + 30;
                    let unchanged =
                        !snapped && r.left == s.area[0] && r.top == s.area[1] && width == s.area[2];
                    // A dropped zone is the entire stack, including its toolbar.
                    s.edge = unchanged && s.edge;
                    s.maximized = unchanged && s.maximized;
                    s.expanded = false;
                    s.hover = None;
                    s.area = [r.left, r.top, width, if snapped { size } else { s.area[3] }];
                    if !snapped && !unchanged {
                        fit(&mut s.area);
                    }
                    s.native_move = false;
                    SetWindowPos(
                        h,
                        null_mut(),
                        0,
                        0,
                        0,
                        0,
                        SWP_FRAMECHANGED | SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                    s.layout(true);
                    self.save();
                    return Some(0);
                }
                WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | 0x02a3 | WM_DPICHANGED => {
                    return Some(0);
                }
                WM_PAINT => {
                    paint(h, |dc, mut r| {
                        panel(dc, r, if self.light { 0xfafafc } else { 0x18191d }, 0);
                        r.bottom = height(h);
                        self.row(i, dc, r, -100);
                    });
                    return Some(0);
                }
                _ => {}
            }
        }
        match m {
            taskbar::TAP_MSG if self.win_taskbar => {
                self.reveal = true;
                SetTimer(h, taskbar::TIMER, 180, None);
            }
            WM_TIMER if w == taskbar::TIMER => self.taskbar_tick(),
            WM_TIMER if w == 12 => {
                self.stacks[i].verify_hidden();
            }
            WM_TIMER if w == 9 => {
                KillTimer(h, 9);
                let s = &self.stacks[i];
                if !s.off && !s.mini && !s.covered() {
                    for (j, t) in s.items.iter().enumerate() {
                        let win = t.win as HWND;
                        if j != s.selected
                            && t.valid()
                            && parking::marked(win)
                            && GetForegroundWindow() != win
                            && !parking::outside(win)
                        {
                            if t.park_retry.get().is_some_and(|last| {
                                last.elapsed() < std::time::Duration::from_secs(2)
                            }) {
                                ShowWindowAsync(win, SW_SHOWMINNOACTIVE);
                            } else {
                                t.park_retry.set(Some(std::time::Instant::now()));
                                parking::park(win)
                            }
                        }
                    }
                }
            }
            WM_TIMER if w == 8 => {
                KillTimer(h, 8);
                self.stacks[i].frame_pos();
            }
            WM_TIMER if w == 7 => {
                KillTimer(h, 7);
                let s = &mut self.stacks[i];
                if s.switching
                    || s.native_move
                    || s.resizing.is_some()
                    || self.drag.is_some()
                    || GetAsyncKeyState(VK_LBUTTON as _) < 0
                {
                    SetTimer(h, 7, 180, None);
                    return Some(0);
                }
                if !s.off
                    && !s.mini
                    && !s.covered()
                    && !s.native_move
                    && !s.switching
                    && let Some(t) = s.items.get(s.selected).filter(|t| t.valid())
                {
                    let app = t.win as HWND;
                    s.follow(app);
                    KillTimer(h, 7);
                    if s.edge
                        && !s.maximized
                        && IsIconic(app) == 0
                        && IsWindowVisible(app) != 0
                        && !parking::outside(app)
                    {
                        // Avoid a resize loop if an app refuses this placement.
                        if s.last_fit
                            .is_some_and(|when| when.elapsed().as_millis() < 500)
                        {
                            return Some(0);
                        }
                        s.last_fit = Some(std::time::Instant::now());
                        s.edge = false;
                        s.expanded = false;
                        s.layout(false);
                        self.save();
                    }
                }
            }
            WM_PAINT => paint(h, |dc, r| {
                self.row(i, dc, r, -100);
            }),
            WM_ERASEBKGND => return Some(1),
            WM_MOUSEACTIVATE => return Some(MA_NOACTIVATE as _),
            WM_LBUTTONDOWN => {
                self.active = i;
                let hit = self.hit(i, l as i16 as i32);
                self.drag = Some((i, hit, p.x, p.y, self.stacks[i].area));
                SetCapture(h);
            }
            WM_MOUSEMOVE => {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut track);
                let code = self.hit(i, l as i16 as i32);
                let stack = &mut self.stacks[i];
                if stack.edge && !stack.expanded {
                    stack.expanded = true;
                    stack.place_strip(null_mut());
                }
                if stack.hover != Some(code) {
                    stack.hover = Some(code);
                    InvalidateRect(h, null(), 0);
                }

                if let Some((_, -1, x, y, [a, b, _, _])) = self.drag {
                    let s = &mut self.stacks[i];
                    if (p.x - x).abs() + (p.y - y).abs() < 5 {
                        return Some(0);
                    }
                    s.maximized = false;
                    s.edge = false;
                    s.area[0] = a + p.x - x;
                    s.area[1] = b + p.y - y;
                    s.layout(false)
                }
            }
            0x02a3 => {
                let s = &mut self.stacks[i];
                s.hover = None;
                if self.drag.is_none() && s.expanded {
                    s.expanded = false;
                    if s.edge && !s.mini && !s.off {
                        s.place_strip(null_mut());
                    }
                }
                InvalidateRect(h, null(), 0);
            }
            WM_CAPTURECHANGED => self.drag = None,
            WM_LBUTTONUP => {
                let drag = self.drag.take();
                ReleaseCapture();
                if let Some((_, hit, x, y, old)) = drag {
                    if (p.x - x).abs() + (p.y - y).abs() > 5 && hit >= -1 {
                        if hit == -1 {
                            let k = self.stacks.iter().enumerate().position(|(k, s)| {
                                let [x, y, w, h] = s.area;
                                k != i
                                    && !s.off
                                    && !s.mini
                                    && p.x >= x
                                    && p.y >= y
                                    && p.x < x + w
                                    && p.y < y + h
                            });
                            if let Some(k) = k {
                                self.stacks[i].area = old;
                                self.swap(i, k)
                            }
                            fit(&mut self.stacks[i].area);
                            self.stacks[i].layout(true)
                        } else if let Some(k) = self.over(p).filter(|k| !self.stacks[*k].locked) {
                            let dest = self.hit(k, p.x - self.stacks[k].area[0]);
                            self.transfer(i, k, hit as usize, dest as usize);
                            self.stacks[i].layout(false);
                            self.stacks[k].layout(true);
                            self.active = k
                        }
                        self.save()
                    } else {
                        match hit {
                            -1 | -2 | -3 => self.popup(i, hit),
                            -4 => {
                                let s = &self.stacks[i];
                                self.lock(
                                    i,
                                    if s.covered() && !s.locked {
                                        Some(s.selected)
                                    } else {
                                        None
                                    },
                                )
                            }
                            -5 => {
                                self.stacks[i].mini = true;
                                self.stacks[i].layout(false)
                            }
                            -6 => {
                                let s = &mut self.stacks[i];
                                if s.locked || s.items.iter().any(|t| t.locked) {
                                    self.popup(i, -3)
                                } else {
                                    s.release();
                                    s.off = true;
                                    for t in &mut s.items {
                                        t.win = 0
                                    }
                                    s.layout(false);
                                    self.save()
                                }
                            }
                            0.. => {
                                let j = hit as usize;
                                if self.stacks[i].items[j].locked {
                                    self.lock(i, Some(j))
                                } else {
                                    self.select(i, j)
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            WM_RBUTTONUP => {
                self.active = i;
                self.popup(i, self.hit(i, l as i16 as i32))
            }
            WM_HOTKEY if (1..=9).contains(&w) => {
                let k = self.active;
                if w <= self.stacks[k].items.len() {
                    self.user_select(k, w - 1)
                }
            }
            TRAY => match l as u32 {
                WM_RBUTTONUP => self.popup(self.active, -3),
                WM_LBUTTONUP => {
                    let k = self.active;
                    self.user_select(k, self.stacks[k].selected)
                }
                _ => {}
            },
            EVENT => self.event(w as _, l as _),
            WM_DPICHANGED => {
                SetTimer(h, 2, 150, None);
            }
            WM_TIMER if w == 2 => {
                KillTimer(h, 2);
                let s = &mut self.stacks[i];
                if !s.off && !s.mini {
                    if let Some(t) = s.items.get(s.selected).filter(|t| t.valid()) {
                        s.follow(t.win as _);
                    }
                    s.place_strip(null_mut());
                }
            }
            WM_TIMER if w == 4 => {
                KillTimer(h, 4);
                let s = &mut self.stacks[i];
                s.switching = false;
                if !s.off
                    && !s.covered()
                    && !s.mini
                    && s.items
                        .get(s.selected)
                        .is_some_and(|t| t.valid() && IsIconic(t.win as _) != 0)
                {
                    s.layout(true)
                }
                if let Some(t) = s.items.get(s.selected).filter(|t| t.valid()) {
                    s.follow(t.win as _);
                    if s.edge && !s.mini && !s.off {
                        s.place_strip(null_mut())
                    }
                }
                self.save()
            }

            WM_TIMER if w == 5 => {
                KillTimer(h, 5);
                let current = GetForegroundWindow();
                if self.owner(current as _).is_none()
                    && let Some(t) = inspect(current)
                    && let Some((k, j)) = self.vacancy(&t, None)
                {
                    self.attach(k, j, t);
                    self.select(k, j);
                }
            }
            WM_TIMER if w == 1 => {
                KillTimer(h, 1);
                self.save()
            }
            WM_TIMER if w == 3 => {
                self.bind();
                if let Some((k, j, n)) = self.pending {
                    if self
                        .stacks
                        .get(k)
                        .and_then(|s| s.items.get(j))
                        .is_some_and(|t| !t.valid())
                        && n > 0
                    {
                        self.pending = Some((k, j, n - 1));
                        return Some(0);
                    }
                    if let Some(s) = self.stacks.get(k) {
                        s.layout(true)
                    }
                    self.pending = None
                }
                KillTimer(h, 3);
            }
            WM_DISPLAYCHANGE if i == 0 => {
                self.displays();
                for s in &mut self.stacks {
                    fit(&mut s.area);
                    s.layout(false)
                }
                self.save()
            }
            WM_WTSSESSION_CHANGE if w == 7 && self.auto_lock => {
                for s in &mut self.stacks {
                    if !s.off {
                        s.locked = true;
                        s.layout(false)
                    }
                }
                self.save()
            }
            WM_CLOSE => {
                if !self.guarded() || self.auth(h) {
                    self.quit()
                }
            }
            WM_ENDSESSION if w != 0 => self.save(),
            _ => return None,
        }
        Some(0)
    }
}
pub unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    // Run the system drag outside the RefCell borrow: the modal Windows
    // move loop re-enters this procedure. FancyZones ignores popup toolbars.
    if matches!(m, WM_NCCALCSIZE | WM_NCPAINT | WM_NCACTIVATE)
        && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION != 0
    {
        return if m == WM_NCACTIVATE { 1 } else { 0 };
    }
    if (m == WM_LBUTTONDOWN || m == WM_MOUSEMOVE) && w & 5 == 5
    /* MK_LBUTTON | MK_SHIFT */
    {
        let begin = APP.with(|c| {
            let Ok(mut guard) = c.try_borrow_mut() else {
                return false;
            };
            let Some(a) = guard.as_mut() else {
                return false;
            };
            let Some(i) = a.stacks.iter().position(|s| s.h() == h) else {
                return false;
            };
            if m == WM_MOUSEMOVE && !a.drag.is_some_and(|d| d.0 == i) {
                return false;
            }
            let s = &mut a.stacks[i];
            if s.native_move || s.off || s.mini || s.covered() {
                return false;
            }
            SetWindowRgn(h, null_mut(), 1);
            s.native_move = true;
            s.frame_pos();
            s.prev_style = GetWindowLongW(h, GWL_EXSTYLE);
            a.active = i;
            a.drag = None;
            true
        });
        if begin {
            ReleaseCapture();
            SetWindowLongW(
                h,
                GWL_EXSTYLE,
                GetWindowLongW(h, GWL_EXSTYLE) & !(WS_EX_TOOLWINDOW as i32),
            );
            SetWindowLongW(h, GWL_STYLE, (WS_OVERLAPPEDWINDOW | WS_VISIBLE) as _);
            SetWindowPos(
                h,
                HWND_TOP,
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOSIZE | SWP_NOMOVE,
            );
            SetForegroundWindow(h);
            let mut point = zeroed();
            GetCursorPos(&mut point);
            let xy = point.x as u16 as usize | ((point.y as u16 as usize) << 16);
            DefWindowProcW(h, WM_NCLBUTTONDOWN, HTCAPTION as _, xy as _);
            SetTimer(h, 6, 160, None);
            return 0;
        }
    }
    if m >= 0xc000
        && m == RegisterWindowMessageW(wide("TaskbarCreated").as_ptr())
        && h as usize == ROOT.load(Ordering::Relaxed)
    {
        tray(h, NIM_ADD);
        APP.with(|c| {
            if let Ok(mut app) = c.try_borrow_mut()
                && let Some(a) = app.as_mut()
                && a.win_taskbar
            {
                a.taskbar_mode(true);
            }
        });
        return 0;
    }
    let result = APP.with(|c| {
        let Ok(mut a) = c.try_borrow_mut() else {
            return None;
        };
        let a = a.as_mut()?;
        if a.stacks.iter().any(|s| s.backing == h as usize) {
            if m == WM_PAINT {
                paint(h, |dc, r| {
                    panel(dc, r, if a.light { 0xfafafc } else { 0x18191d }, 0)
                });
                return Some(0);
            }
            return None;
        }
        if let Some(i) = a.stacks.iter().position(|s| s.frame == h as usize) {
            return a.frame_message(i, h, m);
        }
        let i = a.stacks.iter().position(|s| s.h() == h)?;
        a.message(i, h, m, w, l)
    });
    result.unwrap_or_else(|| DefWindowProcW(h, m, w, l))
}
