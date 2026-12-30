use super::*;
pub fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
impl State {
    pub unsafe fn row(&self, i: usize, dc: HDC, r: RECT, mouse: i32) -> i32 {
        let s = &self.stacks[i];
        let b = r.bottom;
        let w = r.right;
        let draw = !dc.is_null();
        let (base, border, fg, secondary, hover, selected, accent) = if self.light {
            (
                0xfafafc, 0xdedee6, 0x20212a, 0x555968, 0xeeeef4, 0xe2e9ff, 0x405ae0,
            )
        } else {
            (
                0x18191d, 0x33343b, 0xf4f5fa, 0xb8bbc7, 0x292b32, 0x323747, 0x9bb3ff,
            )
        };
        if draw {
            panel(dc, r, border, 0);
            panel(dc, rect(1, 1, w - 2, b - 2), base, 8);
            if b >= 20 && !s.edge {
                panel(dc, rect(1, b - 10, w - 2, 10), base, 0);
            }
        }
        if b < 20 {
            if draw {
                panel(dc, rect(6, 2, w - 12, b - 4), accent, 3)
            }
            return -1;
        }
        let u = |v: i32| (v * b + 24) / 48;
        let mut hit = -1;
        let unit = u(34).min(w / 8);
        let title = (s.name.chars().count() as i32 * 7 + 58).clamp(102, 212);
        let left = if w < u(530) {
            u(46)
        } else {
            u(title).min(w / 4)
        };
        let right = w - unit * 5 - u(12);
        if mouse < left && mouse >= 0 {
            hit = -1
        }
        if draw {
            if s.hover == Some(-1) {
                panel(dc, rect(6, u(6), left - 10, b - u(12)), hover, u(8))
            }
            if left > u(55) {
                label(
                    dc,
                    rect(u(17), 0, left - u(46), b),
                    &s.name,
                    u(14),
                    fg,
                    true,
                    0,
                )
            }
            label(
                dc,
                rect(left - u(32), 0, u(22), b),
                "\u{e70d}",
                u(11),
                secondary,
                false,
                DT_CENTER,
            );
            for x in [left, right] {
                panel(dc, rect(x, b / 4, 1, b / 2), border, 0)
            }
        }
        for (j, glyph) in [
            "\u{e710}",
            "\u{e713}",
            if s.covered() { "\u{e72e}" } else { "\u{e785}" },
            "\u{e921}",
            "\u{e8bb}",
        ]
        .iter()
        .enumerate()
        {
            let x = right + u(6) + j as i32 * unit;
            let code = -2 - j as i32;
            if mouse >= x && mouse < x + unit {
                hit = code
            }
            if draw {
                let hot = s.hover == Some(code);
                if hot {
                    panel(
                        dc,
                        rect(x + 1, (b - unit) / 2, unit - 2, unit),
                        if j == 4 { 0xc42b38 } else { hover },
                        u(8),
                    )
                }
                label(
                    dc,
                    rect(x, 0, unit, b),
                    glyph,
                    u(if j >= 3 { 12 } else { 16 }),
                    if hot && j == 4 {
                        0xffffff
                    } else if j == 2 && s.covered() {
                        0xf5ac50
                    } else {
                        secondary
                    },
                    false,
                    DT_CENTER,
                )
            }
        }
        if s.locked || s.items.is_empty() {
            if draw {
                label(
                    dc,
                    rect(left + 6, 0, right - left - 12, b),
                    if s.warning.get() {
                        "Window still visible — lock incomplete"
                    } else if s.locked {
                        "Unlock stack"
                    } else {
                        "Add a window or drag one here"
                    },
                    u(14),
                    secondary,
                    false,
                    DT_CENTER,
                )
            }
            if mouse >= left && mouse < right {
                hit = if s.locked { -4 } else { -2 }
            }
        } else {
            let avail = (right - left - u(16)).max(1);
            let step = (avail / s.items.len() as i32)
                .min(if self.compact { u(48) } else { u(144) })
                .max(1);
            let named = !self.compact && step >= u(96);
            let start = left + u(8) + (avail - step * s.items.len() as i32) / 2;
            for (j, t) in s.items.iter().enumerate() {
                let x = start + j as i32 * step;
                let active = s.selected == j;
                if mouse >= x && mouse < x + step {
                    hit = j as i32
                }
                if !draw || step < 10 {
                    continue;
                }
                let hot = s.hover == Some(j as i32);
                if active || hot {
                    panel(
                        dc,
                        rect(x + 2, u(5), step - 4, b - u(10)),
                        if active { selected } else { hover },
                        u(10),
                    )
                }
                if active {
                    panel(
                        dc,
                        rect(x + step / 2 - u(10), b - u(5), u(20), u(3)),
                        accent,
                        u(2),
                    )
                }
                let d = u(30).min(step - 8);
                let px = x + if named { u(12) } else { (step - d) / 2 };
                if self.light && t.name() == "ChatGPT" {
                    panel(
                        dc,
                        rect(px - 1, (b - d) / 2 - 1, d + 2, d + 2),
                        0x26272a,
                        u(9),
                    );
                }
                if t.locked || !art::draw(dc, t, px, (b - d) / 2, d) {
                    label(
                        dc,
                        rect(px, 0, d, b),
                        &if t.locked {
                            "\u{e72e}".into()
                        } else {
                            t.name().chars().take(1).collect::<String>()
                        },
                        u(16),
                        fg,
                        true,
                        DT_CENTER,
                    )
                }
                if named {
                    label(
                        dc,
                        rect(px + d + u(9), 0, step - u(60), b),
                        &t.name(),
                        u(14),
                        if active || hot { fg } else { secondary },
                        active,
                        0,
                    )
                }
            }
        }
        hit
    }
    pub unsafe fn hit(&self, i: usize, x: i32) -> i32 {
        let mut r = zeroed();
        GetClientRect(self.stacks[i].h(), &mut r);
        self.row(i, null_mut(), r, x)
    }
    pub unsafe fn lock(&mut self, i: usize, j: Option<usize>) {
        let h = self.stacks[i].h();
        let locked = j.map_or(self.stacks[i].locked, |n| self.stacks[i].items[n].locked);
        if locked && !self.auth(h) || self.pin.is_empty() && !self.setup(h) {
            return;
        }
        let s = &mut self.stacks[i];
        if let Some(n) = j {
            s.items[n].locked = !locked
        } else {
            s.locked = !locked
        }
        s.layout(locked);
        self.save()
    }
    pub unsafe fn popup(&mut self, i: usize, hit: i32) {
        let s = &self.stacks[i];
        let h = s.h();
        let mut choices = vec![];
        let mut entries = Vec::new();
        let mut add = |id, title: &str, check| entries.push((id, title.to_string(), check));
        if hit == -2 && !s.locked {
            choices = list();
            choices.retain(|t| self.owner(t.win).is_none());
            add(50, "Browse for an app…", false);
            add(0, "", false);
            for (k, t) in choices.iter().enumerate() {
                add(
                    1000 + k,
                    &format!(
                        "{}   ·   {}",
                        t.name(),
                        t.title.chars().take(72).collect::<String>()
                    )
                    .replace('&', "&&"),
                    false,
                )
            }
        } else if hit >= 0 && !s.locked {
            let t = &s.items[hit as usize];
            add(
                30,
                if t.locked {
                    "Unlock window…"
                } else {
                    "Lock window"
                },
                false,
            );
            if !t.locked {
                add(31, "Remove from stack", false);
                add(32, "Close window", false);
                for (k, d) in self.stacks.iter().enumerate() {
                    if k != i && !d.locked && !d.off {
                        add(300 + k, &format!("Move to {}", d.name), false)
                    }
                }
            }
        } else {
            if !s.locked {
                for (k, t) in s.items.iter().enumerate() {
                    let mut title = t.name();
                    if !t.locked && s.items.iter().filter(|q| q.path == t.path).count() > 1 {
                        title.push_str(&format!(
                            "  ·  {}",
                            t.title.chars().take(48).collect::<String>()
                        ))
                    }
                    if t.locked {
                        title.push_str("  ·  Locked")
                    }
                    if k < 9 && !self.no_keys {
                        title.push_str(&format!("\t{}", k + 1))
                    }
                    add(
                        10000 + k,
                        &title.replace('&', "&&"),
                        k == s.selected && !s.mini,
                    );
                }
                if !s.items.is_empty() {
                    add(0, "", false)
                }
                if self.stacks.iter().any(|d| d.bar != s.bar && !d.off) {
                    add(900, "Swap With", false);
                    for (k, d) in self.stacks.iter().enumerate() {
                        if k != i && !d.off {
                            add(500 + k, &d.name.replace('&', "&&"), false)
                        }
                    }
                    add(0, "", false);
                }
            }
            add(
                100 + i,
                if s.mini || s.off {
                    "Show stack"
                } else {
                    "Bring to front"
                },
                false,
            );
            add(901, "Stacks", false);
            add(1, "New stack…", false);
            for (k, d) in self.stacks.iter().enumerate() {
                add(
                    100 + k,
                    &format!(
                        "{}{}",
                        d.name,
                        if d.locked {
                            "   ·   Locked"
                        } else if d.off {
                            "   ·   Off"
                        } else if d.mini {
                            "   ·   Minimized"
                        } else {
                            ""
                        }
                    ),
                    k == i,
                )
            }
            add(902, "", false);
            if !s.locked {
                add(2, "Add window…", false);
                add(3, "Rename…", false);
                add(4, "Move to center", false);
                add(5, "Minimize stack", false);
                add(
                    6,
                    if s.off {
                        "Turn on"
                    } else {
                        "Turn off and restore windows"
                    },
                    false,
                );
                add(7, "Delete stack…", false);
            }
            add(
                8,
                if s.locked {
                    "Unlock stack…"
                } else {
                    "Lock stack"
                },
                false,
            );
            add(901, "Settings", false);
            add(9, "Lock all", false);
            add(10, "Unlock all…", false);
            add(0, "", false);
            add(11, "Show app names", !self.compact);
            add(12, "Light appearance", self.light);
            add(13, "Ctrl + Alt + Win + 1–9", !self.no_keys);
            add(14, "Lock when Windows locks", self.auto_lock);
            add(15, "Set or change password…", false);
            add(16, "Start at sign-in", startup(None));
            add(19, "Show taskbar only with Windows key", self.win_taskbar);
            add(0, "", false);
            add(17, "How to use AgentBar", false);
            add(902, "", false);
            add(18, "Quit AgentBar", false);
        }
        let id = menu(h, &entries, s, &self.stacks, hit, &choices);
        if id >= 100000 {
            let (a, b) = ((id - 100000) / 1000, (id - 100000) % 1000);
            if self.stacks[a].items[b].locked {
                self.lock(a, Some(b));
                if self.stacks[a].items[b].locked {
                    return;
                }
            }
            self.select(a, b);
            return;
        }
        if id >= 10000 {
            let k = id - 10000;
            if s.items[k].locked {
                self.lock(i, Some(k));
                if self.stacks[i].items[k].locked {
                    return;
                }
            }
            self.select(i, k);
            return;
        }
        let j = hit.max(0) as usize;
        match id {
            1 => {
                if let Some(name) = ask(h, "New stack name", "", false) {
                    self.create(name)
                }
            }
            2 => return self.popup(i, -2),
            3 => {
                if let Some(name) = ask(h, "Stack name", &s.name, false) {
                    self.stacks[i].name = name
                }
            }
            4 => {
                let r = workarea(h);
                self.stacks[i].edge = false;
                self.stacks[i].maximized = false;
                let a = &mut self.stacks[i].area;
                a[0] = (r.left + r.right - a[2]) / 2;
                a[1] = (r.top + r.bottom - a[3]) / 2;
                fit(a)
            }
            5 => self.stacks[i].mini = true,
            6 | 7 => {
                if s.items.iter().any(|t| t.locked) && !self.auth(h) {
                    return;
                }
                if id == 7
                    && MessageBoxW(
                        h,
                        wide("Delete this stack and restore its windows?").as_ptr(),
                        wide("AgentBar").as_ptr(),
                        MB_YESNO | MB_DEFBUTTON2,
                    ) != IDYES
                {
                    return;
                }
                let s = &mut self.stacks[i];
                s.release();
                s.off = !s.off;
                s.mini = false;
                if id == 7 {
                    self.delete(i);
                    self.save();
                    return;
                }
                for t in &mut s.items {
                    t.win = 0;
                    t.locked = false
                }
                self.bind()
            }
            8 => return self.lock(i, None),
            9 | 10 => {
                if id == 9 && self.pin.is_empty() && !self.setup(h) || id == 10 && !self.auth(h) {
                    return;
                }
                for d in &mut self.stacks {
                    if !d.off {
                        d.locked = id == 9;
                        if id == 10 {
                            for t in &mut d.items {
                                t.locked = false
                            }
                        }
                        d.layout(false)
                    }
                }
            }
            11 => self.compact = !self.compact,
            12 => {
                self.light = !self.light;
                for s in &self.stacks {
                    if s.backing != 0 {
                        InvalidateRect(s.backing as _, null(), 0);
                    }
                }
            }
            13 => {
                self.no_keys = !self.no_keys;
                self.keys()
            }
            14 => {
                if self.pin.is_empty() && !self.setup(h) {
                    return;
                }
                self.auto_lock = !self.auto_lock
            }
            15 => {
                if self.pin.is_empty() || self.auth(h) {
                    self.setup(h);
                }
            }
            16 => {
                startup(Some(!startup(None)));
            }
            19 => self.taskbar_mode(!self.win_taskbar),
            17 => note(
                h,
                "Use + to add a window or drag its title bar onto the strip. Drag icons to reorder or transfer. Drag the stack name to move. Drag the outside edges or corners to resize the stack. Right-click for options. Click the stack name to choose a window or swap with another stack. Shift-drag the strip into a FancyZones zone to keep the full strip visible. Hover the top tab on a maximized window. The padlock toggles the privacy lock. The tray icon restores stacks.\n\nPrivacy locks hide managed windows from the desktop and normal task switching. Pinned shortcuts can launch new windows. Use Win+L to protect your entire session.",
            ),
            18 => {
                if self.guarded() && !self.auth(h) {
                    return;
                }
                self.quit();
                return;
            }
            30 => return self.lock(i, Some(j)),
            31 => {
                let s = &mut self.stacks[i];
                s.items.remove(j).restore();
                s.repair(j)
            }
            32 => {
                let t = &s.items[j];
                if t.valid() {
                    PostMessageW(t.win as _, WM_CLOSE, 0, 0);
                }
                return;
            }
            50 => {
                use windows_sys::Win32::UI::Controls::Dialogs::*;
                let mut path = [0; 4096];
                let filter = wide("Programs\0*.exe\0\0");
                let mut dlg = OPENFILENAMEW {
                    lStructSize: size_of::<OPENFILENAMEW>() as _,
                    hwndOwner: h,
                    lpstrFilter: filter.as_ptr(),
                    lpstrFile: path.as_mut_ptr(),
                    nMaxFile: 4096,
                    Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
                    ..zeroed()
                };
                if GetOpenFileNameW(&mut dlg) != 0 {
                    let path = String::from_utf16_lossy(
                        &path[..path.iter().position(|c| *c == 0).unwrap_or(0)],
                    );
                    self.add(
                        i,
                        Item {
                            path,
                            ..Default::default()
                        },
                    );
                }
                return;
            }
            100..=299 => {
                let k = id - 100;
                let j = self.stacks[k].selected;
                self.select(k, j);
                return;
            }
            300..=499 => {
                let k = id - 300;
                self.transfer(i, k, j, usize::MAX);
                self.stacks[k].layout(true)
            }
            500..=699 => {
                self.stacks[id - 500].mini = false;
                self.swap(i, id - 500)
            }
            1000.. => {
                self.add(i, choices.remove(id - 1000));
                return;
            }
            _ => return,
        }
        self.stacks[i].layout(false);
        for d in &self.stacks {
            InvalidateRect(d.h(), null(), 0);
        }
        self.save()
    }
}
unsafe fn startup(set: Option<bool>) -> bool {
    use windows_sys::Win32::System::Registry::*;
    let mut key = null_mut();
    if RegOpenKeyExW(
        HKEY_CURRENT_USER,
        wide(r"Software\Microsoft\Windows\CurrentVersion\Run").as_ptr(),
        0,
        KEY_QUERY_VALUE | KEY_SET_VALUE,
        &mut key,
    ) != 0
    {
        return false;
    }
    let name = wide("AgentBar");
    if let Some(on) = set {
        if on {
            if let Ok(path) = std::env::current_exe() {
                let value = wide(&format!("\"{}\"", path.display()));
                RegSetValueExW(
                    key,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    value.as_ptr() as _,
                    value.len() as u32 * 2,
                );
            }
        } else {
            RegDeleteValueW(key, name.as_ptr());
        }
    }
    let found = RegQueryValueExW(
        key,
        name.as_ptr(),
        null(),
        null_mut(),
        null_mut(),
        null_mut(),
    ) == 0;
    RegCloseKey(key);
    found
}
