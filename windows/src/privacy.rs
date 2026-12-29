use super::*;
use std::sync::OnceLock;
pub fn key() -> *const u16 {
    static KEY: OnceLock<Vec<u16>> = OnceLock::new();
    KEY.get_or_init(|| wide("AgentBar.Private.By")).as_ptr()
}
pub unsafe fn marked(w: HWND) -> bool {
    GetPropW(w, key()) as usize == GetCurrentProcessId() as usize
}

// Remove the actual shell window. A minimized or parked window still has a
// thumbnail. Keep the HWND and its process so unlocking does not relaunch it.
pub unsafe fn conceal(w: HWND) -> bool {
    if !marked(w) && SetPropW(w, key(), GetCurrentProcessId() as usize as _) == 0 {
        return false;
    }
    if IsWindowVisible(w) == 0 {
        return true;
    }
    // If a launcher asks Windows to show this HWND, the previous position
    // should be off the visible desktop while we receive the shell event.
    if IsIconic(w) == 0 && IsZoomed(w) == 0 && !parking::outside(w) {
        parking::park(w);
    }
    ShowWindowAsync(w, SW_HIDE) != 0
}
pub unsafe fn reveal(w: HWND) {
    if marked(w) {
        RemovePropW(w, key());
        ShowWindowAsync(w, SW_SHOWNA);
    }
}
pub unsafe fn recover(w: HWND, pid: isize) {
    if GetPropW(w, key()) as isize == pid {
        RemovePropW(w, key());
        // Never leave an app inaccessible after a crash. No foreground activation.
        ShowWindowAsync(w, SW_SHOWMINNOACTIVE);
    }
}
impl Stack {
    pub unsafe fn privacy_state(&self) {
        update_modal_rule(self);
        if self.locked || self.items.iter().any(|t| t.locked) {
            SetTimer(self.h(), 12, 400, None);
        } else {
            KillTimer(self.h(), 12);
            self.warning.set(false);
        }
        if !self.locked {
            for mut t in self.extra.borrow_mut().drain(..) {
                t.restore()
            }
        }
    }
    pub unsafe fn verify_hidden(&self) {
        let mut failed = false;
        for t in self
            .items
            .iter()
            .filter(|t| self.locked || t.locked)
            .chain(self.extra.borrow().iter())
        {
            if !t.valid() {
                continue;
            }
            let w = t.win as HWND;
            if IsWindowVisible(w) != 0 {
                failed = true;
                if !conceal(w) {
                    ShowWindowAsync(w, SW_SHOWMINNOACTIVE);
                }
            }
        }
        if self.warning.replace(failed) != failed {
            InvalidateRect(self.h(), null(), 0);
        }
    }
}
impl State {
    // A pinned shortcut can start a replacement process or create a separate
    // top-level window. Keep new windows temporary, not permanent stack slots.
    pub unsafe fn protect_appearance(&mut self, w: HWND, e: u32) -> bool {
        if !self.guarded() {
            return false;
        }
        if let Some((i, j)) = self.owner(w as _) {
            let s = &self.stacks[i];
            if !s.off && (s.locked || s.items[j].locked) && s.items[j].valid() {
                conceal(w);
                return true;
            }
            return false;
        }
        if marked(w) {
            conceal(w);
            return true;
        }
        if e != EVENT_OBJECT_SHOW || GetAncestor(w, GA_ROOT) != w || IsWindowVisible(w) == 0 {
            return false;
        }
        let Some(t) = inspect(w) else { return false };
        if let Some((i, j)) = self.vacancy(&t, None) {
            let s = &self.stacks[i];
            if s.locked || s.items[j].locked {
                conceal(w);
                self.attach(i, j, t);
                self.save();
                return true;
            }
        }
        // Do not claim another stack's intentionally separate app window.
        if self
            .stacks
            .iter()
            .any(|s| !s.locked && s.items.iter().any(|q| same_app(&q.path, &t.path)))
        {
            return false;
        }
        if let Some(s) = self
            .stacks
            .iter()
            .find(|s| s.locked && !s.off && s.items.iter().any(|q| same_app(&q.path, &t.path)))
        {
            conceal(w);
            let mut list = s.extra.borrow_mut();
            list.retain(|q| q.valid());
            if !list.iter().any(|q| q.win == t.win) {
                list.push(t);
            }
            return true;
        }
        false
    }
}

// Windows dispatches shell events inside modal menus and password prompts
// while the main State is already borrowed. Keep only routing data here.
struct ModalRule {
    bar: usize,
    paths: Vec<String>,
    extras: std::rc::Weak<std::cell::RefCell<Vec<Item>>>,
}
thread_local! {static RULES:std::cell::RefCell<Vec<ModalRule>>=const{std::cell::RefCell::new(Vec::new())};}
fn update_modal_rule(stack: &Stack) {
    RULES.with(|r| {
        let mut rules = r.borrow_mut();
        rules.retain(|rule| rule.bar != stack.bar && rule.extras.strong_count() > 0);
        if stack.locked && !stack.off {
            rules.push(ModalRule {
                bar: stack.bar,
                paths: stack.items.iter().map(|t| t.path.clone()).collect(),
                extras: std::rc::Rc::downgrade(&stack.extra),
            });
        }
    });
}
pub unsafe fn modal_show(w: HWND) {
    if RULES.with(|r| r.borrow().is_empty()) {
        return;
    }
    let Some(t) = inspect(w) else { return };
    let target = RULES.with(|r| {
        r.borrow()
            .iter()
            .find(|rule| rule.paths.iter().any(|path| same_app(path, &t.path)))
            .and_then(|rule| rule.extras.upgrade())
    });
    if let Some(extra) = target
        && let Ok(mut list) = extra.try_borrow_mut()
    {
        conceal(w);
        if !list.iter().any(|q| q.win == t.win) {
            list.push(t)
        }
    }
}
