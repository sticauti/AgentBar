use super::*;
use zeroize::Zeroizing;
struct Ask<'a> {
    label: &'a str,
    initial: &'a str,
    secret: bool,
    result: Option<String>,
}
unsafe extern "system" fn dialog(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_INITDIALOG => {
            SetWindowLongPtrW(h, GWLP_USERDATA, l);
            let a = &*(l as *const Ask);
            SetWindowTextW(h, wide("AgentBar").as_ptr());
            let add = |class: &str, text: &str, id: usize, x, y, width, height, style| {
                let c = CreateWindowExW(
                    0,
                    wide(class).as_ptr(),
                    wide(text).as_ptr(),
                    WS_CHILD | WS_VISIBLE | style,
                    x,
                    y,
                    width,
                    height,
                    h,
                    id as _,
                    GetModuleHandleW(null()),
                    null(),
                );
                SendMessageW(c, WM_SETFONT, GetStockObject(DEFAULT_GUI_FONT) as usize, 1);
                c
            };
            add("STATIC", a.label, 10, 16, 12, 300, 24, 0);
            let edit = add(
                "EDIT",
                a.initial,
                20,
                16,
                40,
                288,
                26,
                WS_BORDER
                    | WS_TABSTOP
                    | ES_AUTOHSCROLL as u32
                    | if a.secret { ES_PASSWORD as u32 } else { 0 },
            );
            SendMessageW(
                edit,
                EM_SETLIMITTEXT_LOCAL,
                if a.secret { 512 } else { 60 },
                0,
            );
            add("BUTTON", "Cancel", 2, 124, 82, 85, 30, WS_TABSTOP);
            add(
                "BUTTON",
                "OK",
                1,
                219,
                82,
                85,
                30,
                WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
            );
            let mut r = zeroed();
            GetWindowRect(h, &mut r);
            let area = workarea(GetParent(h));
            SetWindowPos(
                h,
                HWND_TOP,
                (area.left + area.right - 320) / 2,
                (area.top + area.bottom - 125) / 2,
                320 + r.right - r.left,
                126 + r.bottom - r.top,
                0,
            );
            SendMessageW(edit, 0xb1, 0, -1);
            SetFocus(edit);
            return 0;
        }
        WM_COMMAND => match w & 65535 {
            1 => {
                let a = &mut *(GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Ask);
                let mut buf = Zeroizing::new([0u16; 513]);
                let n = GetDlgItemTextW(h, 20, buf.as_mut_ptr(), 513);
                let Ok(mut s) = String::from_utf16(&buf[..n as usize]) else {
                    return 1;
                };
                if !a.secret {
                    s = s.trim().to_owned();
                }
                if s.is_empty() {
                    return 1;
                }
                if a.secret && s.chars().count() > 128 {
                    drop(Zeroizing::new(s));
                    note(h, "Use at most 128 characters.");
                    return 1;
                }
                a.result = Some(s);
                EndDialog(h, 1);
                return 1;
            }
            2 => {
                EndDialog(h, 0);
                return 1;
            }
            _ => {}
        },
        _ => {}
    }
    0
}
const EM_SETLIMITTEXT_LOCAL: u32 = 0xc5;
pub unsafe fn ask(h: HWND, label: &str, initial: &str, secret: bool) -> Option<String> {
    let mut a = Ask {
        label,
        initial,
        secret,
        result: None,
    };
    let mut template = [0u32; 8];
    template[0] = WS_POPUP | WS_CAPTION | WS_SYSMENU | 0x80;
    DialogBoxIndirectParamW(
        GetModuleHandleW(null()),
        template.as_ptr() as _,
        h,
        Some(dialog),
        &mut a as *mut _ as _,
    );
    a.result
}
pub unsafe fn note(h: HWND, s: &str) {
    MessageBoxW(
        h,
        wide(s).as_ptr(),
        wide("AgentBar").as_ptr(),
        MB_OK | MB_ICONINFORMATION,
    );
}

unsafe fn secret(h: HWND, label: &str) -> Option<Zeroizing<String>> {
    ask(h, label, "", true).map(Zeroizing::new)
}
impl State {
    unsafe fn store_password(&mut self, h: HWND, value: &str) -> bool {
        let Some(sealed) = credential::encode(value) else {
            note(
                h,
                "Windows could not protect the password. No changes were made.",
            );
            return false;
        };
        let old = std::mem::replace(&mut self.pin, sealed);
        if !self.try_save() {
            self.pin = old;
            note(h, "Could not save the password. No changes were made.");
            return false;
        }
        self.misses = 0;
        self.retry = None;
        true
    }
    pub unsafe fn setup(&mut self, h: HWND) -> bool {
        loop {
            let Some(password) = secret(h, "New password (8–128 characters)") else {
                return false;
            };
            if password.chars().count() < 8 || password.trim().is_empty() {
                note(
                    h,
                    "Use 8–128 characters. Letters, numbers, spaces and symbols are welcome.",
                );
                continue;
            }
            let Some(confirm) = secret(h, "Confirm your password") else {
                return false;
            };
            if password != confirm {
                note(h, "Passwords did not match. Try again.");
                continue;
            }
            return self.store_password(h, &password);
        }
    }
    pub unsafe fn auth(&mut self, h: HWND) -> bool {
        if self.pin.is_empty() {
            return false;
        }
        if self.retry.is_some_and(|t| t > std::time::Instant::now()) {
            note(h, "Wait a moment before retrying.");
            return false;
        }
        let Some(password) = secret(
            h,
            if credential::legacy(&self.pin) {
                "Enter your existing PIN"
            } else {
                "Enter your AgentBar password"
            },
        ) else {
            return false;
        };
        match credential::verify(&self.pin, &password) {
            Some(true) => {
                self.misses = 0;
                self.retry = None;
                if credential::legacy(&self.pin) {
                    self.store_password(h, &password);
                }
                true
            }
            Some(false) => {
                self.misses = self.misses.saturating_add(1);
                self.retry = Some(
                    std::time::Instant::now()
                        + std::time::Duration::from_secs(1 << self.misses.min(6)),
                );
                note(h, "Incorrect password.");
                false
            }
            None => {
                note(
                    h,
                    "Cannot read the protected password. Use the Windows account that set it.",
                );
                false
            }
        }
    }
}
