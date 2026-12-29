use super::*;
pub const TRAY: u32 = WM_APP + 1;
pub unsafe fn tray(h: HWND, op: u32) {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as _,
        hWnd: h,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_TIP | NIF_ICON,
        uCallbackMessage: TRAY,
        hIcon: LoadIconW(GetModuleHandleW(null()), 1 as _),
        ..zeroed()
    };
    let tip = wide("AgentBar");
    data.szTip[..tip.len()].copy_from_slice(&tip);
    Shell_NotifyIconW(op, &data);
}
pub unsafe fn menu(
    h: HWND,
    items: &[(usize, String, bool)],
    stack: &Stack,
    stacks: &[Stack],
    hit: i32,
    choices: &[Item],
) -> usize {
    let root = CreatePopupMenu();
    let mut m = root;
    let size = (GetDpiForWindow(h) * 18 / 96) as i32;
    for (id, title, checked) in items {
        if *id == 901 {
            m = CreatePopupMenu();
            AppendMenuW(root, MF_POPUP, m as _, wide(title).as_ptr());
            continue;
        }
        if *id == 902 {
            m = root;
            continue;
        }
        if m != root && (100..300).contains(id) {
            let k = id - 100;
            let stack = &stacks[k];
            if !stack.locked && !stack.items.is_empty() {
                let sub = CreatePopupMenu();
                AppendMenuW(
                    m,
                    MF_POPUP,
                    sub as _,
                    wide(&title.replace('&', "&&")).as_ptr(),
                );
                for (j, t) in stack.items.iter().take(1000).enumerate() {
                    let name = if t.locked {
                        format!("{}  ·  Locked", t.name())
                    } else if stack.items.iter().filter(|q| q.path == t.path).count() > 1 {
                        format!(
                            "{}  ·  {}",
                            t.name(),
                            t.title.chars().take(42).collect::<String>()
                        )
                    } else {
                        t.name()
                    };
                    let cmd = 100000 + k * 1000 + j;
                    AppendMenuW(
                        sub,
                        if j == stack.selected {
                            MF_CHECKED
                        } else {
                            MF_STRING
                        },
                        cmd,
                        wide(&name.replace('&', "&&")).as_ptr(),
                    );
                    if !t.locked {
                        let info = MENUITEMINFOW {
                            cbSize: size_of::<MENUITEMINFOW>() as _,
                            fMask: MIIM_BITMAP,
                            hbmpItem: art::bitmap(t, size),
                            ..zeroed()
                        };
                        SetMenuItemInfoW(sub, cmd as _, 0, &info);
                    }
                }
                AppendMenuW(sub, MF_SEPARATOR, 0, null());
                AppendMenuW(sub, MF_STRING, *id, wide("Bring to front").as_ptr());
                continue;
            }
        }
        AppendMenuW(
            m,
            match *id {
                0 => MF_SEPARATOR,
                900 => MF_DISABLED | MF_GRAYED,
                _ if *checked => MF_CHECKED,
                _ => MF_STRING,
            },
            *id,
            wide(title).as_ptr(),
        );
        let item = match *id {
            10000.. => stack.items.get(id - 10000),
            1000.. => choices.get(id - 1000),
            500..=699 => {
                let s = &stacks[id - 500];
                if s.locked {
                    None
                } else {
                    s.items.get(s.selected)
                }
            }
            _ => None,
        };
        if let Some(t) = item.filter(|t| !t.locked) {
            let bm = art::bitmap(t, size);
            if !bm.is_null() {
                let info = MENUITEMINFOW {
                    cbSize: size_of::<MENUITEMINFOW>() as _,
                    fMask: MIIM_BITMAP,
                    hbmpItem: bm,
                    ..zeroed()
                };
                SetMenuItemInfoW(m, *id as _, 0, &info);
            }
        }
    }
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    if hit == -1 && IsWindowVisible(h) != 0 {
        let mut r = zeroed();
        GetWindowRect(h, &mut r);
        pt.x = r.left + 6;
        pt.y = r.bottom + 3;
    }
    let previous = GetForegroundWindow();
    SetForegroundWindow(h);
    let id = TrackPopupMenu(
        root,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        pt.x,
        pt.y,
        0,
        h,
        null(),
    );
    DestroyMenu(root);
    if GetForegroundWindow() == h && previous != h && IsWindow(previous) != 0 {
        SetForegroundWindow(previous);
    }
    PostMessageW(h, WM_NULL, 0, 0);
    id as usize
}
