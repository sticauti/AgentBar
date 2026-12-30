use super::*;
const LEFT: u8 = 1;
const RIGHT: u8 = 2;
const TOP: u8 = 4;
const BOTTOM: u8 = 8;

pub unsafe fn new_backing() -> usize {
    // Click-through fill behind the transparent top margin of the selected app.
    let h = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
        wide("AgentBar.ResizeFrame").as_ptr(),
        null(),
        WS_POPUP,
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        GetModuleHandleW(null()),
        null(),
    );
    SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
    h as usize
}
pub unsafe fn new_frame() -> usize {
    let class = wide("AgentBar.ResizeFrame");
    let instance = GetModuleHandleW(null());
    let wc = WNDCLASSW {
        hInstance: instance,
        lpszClassName: class.as_ptr(),
        lpfnWndProc: Some(proc),
        hbrBackground: GetStockObject(BLACK_BRUSH) as _,
        ..zeroed()
    };
    RegisterClassW(&wc);
    let f = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE,
        class.as_ptr(),
        null(),
        WS_POPUP,
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    SetLayeredWindowAttributes(f, 0, 1, LWA_ALPHA);
    f as usize
}

fn sides([x, y, w, h]: [i32; 4], px: i32, py: i32, corner: i32) -> u8 {
    let mut mask = 0;
    if px < x + corner {
        mask |= LEFT
    } else if px >= x + w - corner {
        mask |= RIGHT
    }
    if py < y + corner {
        mask |= TOP
    } else if py >= y + h - corner {
        mask |= BOTTOM
    }
    mask
}
fn resize([x, y, w, h]: [i32; 4], edge: u8, dx: i32, dy: i32) -> [i32; 4] {
    let mut r = [x, y, w, h];
    if edge & LEFT != 0 {
        let d = dx.min(w - 360);
        r[0] += d;
        r[2] -= d
    }
    if edge & RIGHT != 0 {
        r[2] = (w + dx).max(360)
    }
    if edge & TOP != 0 {
        let d = dy.min(h - 240);
        r[1] += d;
        r[3] -= d
    }
    if edge & BOTTOM != 0 {
        r[3] = (h + dy).max(240)
    }
    r
}
unsafe fn cursor(mask: u8) {
    let icon = match mask {
        1 | 2 => IDC_SIZEWE,
        4 | 8 => IDC_SIZENS,
        5 | 10 => IDC_SIZENWSE,
        6 | 9 => IDC_SIZENESW,
        _ => IDC_ARROW,
    };
    SetCursor(LoadCursorW(null_mut(), icon));
}
impl Stack {
    pub unsafe fn frame_pos(&self) {
        let f = self.frame as HWND;
        if f.is_null() {
            return;
        }
        if self.off
            || self.mini
            || self.native_move
            || self.covered()
            || self.edge
            || self.maximized
            || !self.items.get(self.selected).is_some_and(|t| t.valid())
        {
            ShowWindow(f, SW_HIDE);
            ShowWindow(self.backing as _, SW_HIDE);
            return;
        }
        let [x, y, w, h] = self.area;
        let app = self.items[self.selected].win as HWND;
        let b = height(self.h());
        let backing = self.backing as HWND;
        if IsIconic(app) == 0 && IsWindowVisible(app) != 0 && !parking::outside(app) {
            SetWindowPos(
                backing,
                app,
                x,
                y + b,
                w,
                b / 2,
                SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER,
            );
        } else {
            ShowWindow(backing, SW_HIDE);
        }
        let outer = (height(self.h()) / 12).max(3);
        let inner = (height(self.h()) / 12).max(3);
        let width = w + outer * 2;
        let total = h + outer * 2;
        let mut old = zeroed();
        GetWindowRect(f, &mut old);
        if old.right - old.left != width || old.bottom - old.top != total {
            // A hollow window lets normal clicks reach the application and bar.
            let outline = CreateRectRgn(0, 0, width, total);
            let margin = outer + inner;
            let hole = CreateRectRgn(margin, margin, width - margin, total - margin);
            CombineRgn(outline, outline, hole, RGN_DIFF);
            DeleteObject(hole);
            if SetWindowRgn(f, outline, 0) == 0 {
                DeleteObject(outline);
            }
        }
        SetWindowPos(
            f,
            if GetForegroundWindow() as usize == self.items[self.selected].win
                || self.resizing.is_some()
            {
                HWND_TOPMOST
            } else if GetWindowLongW(f, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0 {
                HWND_NOTOPMOST
            } else {
                HWND_TOP
            },
            x - outer,
            y - outer,
            width,
            total,
            SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
    }
}
impl State {
    pub unsafe fn frame_message(&mut self, i: usize, h: HWND, m: u32) -> Option<isize> {
        let mut p = zeroed();
        GetCursorPos(&mut p);
        let s = &mut self.stacks[i];
        let edge = sides(s.area, p.x, p.y, height(s.h()) / 3);
        match m {
            WM_MOUSEACTIVATE => return Some(MA_NOACTIVATE as _),
            WM_SETCURSOR => {
                cursor(s.resizing.map_or(edge, |d| d.0));
                return Some(1);
            }
            WM_LBUTTONDOWN if edge != 0 => {
                self.active = i;
                s.resizing = Some((edge, p.x, p.y, s.area));
                KillTimer(s.h(), 1);
                SetForegroundWindow(s.h());
                SetCapture(h);
                cursor(edge);
            }
            WM_MOUSEMOVE | WM_LBUTTONUP => {
                if let Some((mask, x, y, initial)) = s.resizing {
                    cursor(mask);
                    let next = resize(initial, mask, p.x - x, p.y - y);
                    if next != s.area {
                        s.area = next;
                        s.layout(false)
                    }
                    if m == WM_LBUTTONUP {
                        s.resizing = None;
                        ReleaseCapture();
                        s.layout(true);
                        self.save();
                    }
                }
            }
            WM_CAPTURECHANGED | WM_CANCELMODE => {
                if s.resizing.take().is_some() {
                    self.save()
                }
            }
            WM_CLOSE => return Some(0),
            _ => return None,
        }
        Some(0)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_handles() {
        let a = [-100, 10, 800, 600];
        for (x, y, mask) in [
            (-100, 10, 5),
            (300, 10, 4),
            (699, 10, 6),
            (699, 300, 2),
            (699, 609, 10),
            (300, 609, 8),
            (-100, 609, 9),
            (-100, 300, 1),
        ] {
            assert_eq!(sides(a, x, y, 16), mask);
            let [l, t, w, h] = resize(a, mask, 20, 30);
            assert_eq!(l + w, if mask & RIGHT != 0 { 720 } else { 700 });
            assert_eq!(t + h, if mask & BOTTOM != 0 { 640 } else { 610 });
            assert_eq!(l, if mask & LEFT != 0 { -80 } else { -100 });
            assert_eq!(t, if mask & TOP != 0 { 40 } else { 10 });
        }
        assert_eq!(resize(a, 5, 2000, 3000), [340, 370, 360, 240]);
    }
}
