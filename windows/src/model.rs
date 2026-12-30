use super::*;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Item {
    pub path: String,
    pub title: String,
    pub locked: bool,
    #[serde(skip)]
    pub win: usize,
    #[serde(skip)]
    pub pid: u32,
    #[serde(skip)]
    pub original: Option<WINDOWPLACEMENT>,
    #[serde(skip)]
    pub icon: usize,
    #[serde(skip)]
    pub park_retry: std::cell::Cell<Option<std::time::Instant>>,
    #[serde(skip)]
    pub borders: [i32; 4],
    #[serde(skip)]
    pub initial: Option<RECT>,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Stack {
    #[serde(default)]
    pub places: std::collections::BTreeMap<String, [i32; 4]>,
    pub name: String,
    pub area: [i32; 4],
    pub items: Vec<Item>,
    pub selected: usize,
    pub off: bool,
    pub locked: bool,
    #[serde(skip)]
    pub bar: usize,
    #[serde(skip)]
    pub frame: usize,
    #[serde(skip)]
    pub backing: usize,
    #[serde(skip)]
    pub extra: std::rc::Rc<std::cell::RefCell<Vec<Item>>>,
    #[serde(skip)]
    pub warning: std::cell::Cell<bool>,
    #[serde(skip)]
    pub resizing: Option<(u8, i32, i32, [i32; 4])>,
    #[serde(skip)]
    pub mini: bool,
    #[serde(skip)]
    pub switching: bool,
    #[serde(default)]
    pub edge: bool,
    #[serde(default)]
    pub maximized: bool,
    #[serde(skip)]
    pub expanded: bool,
    #[serde(skip)]
    pub last_fit: Option<std::time::Instant>,
    #[serde(skip)]
    pub hover: Option<i32>,
    #[serde(skip)]
    pub native_move: bool,
    #[serde(skip)]
    pub shift_drag: bool,
    #[serde(skip)]
    pub prev_style: i32,
}
#[derive(Default, Serialize, Deserialize)]
pub struct State {
    #[serde(skip)]
    pub display: String,
    pub stacks: Vec<Stack>,
    pub light: bool,
    pub compact: bool,
    pub no_keys: bool,
    pub pin: String,
    pub auto_lock: bool,
    #[serde(default)]
    pub win_taskbar: bool,
    #[serde(skip)]
    pub reveal: bool,
    #[serde(skip)]
    pub active: usize,
    #[serde(skip)]
    pub drag: Option<(usize, i32, i32, i32, [i32; 4])>,
    #[serde(skip)]
    pub pending: Option<(usize, usize, u8)>,
    #[serde(skip)]
    pub moving: Option<(usize, WINDOWPLACEMENT)>,
    #[serde(skip)]
    pub misses: u32,
    #[serde(skip)]
    pub retry: Option<std::time::Instant>,
    #[serde(skip)]
    pub last: Vec<u8>,
}
pub fn file() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join("AgentBar")
        .join("stacks.json")
}
impl State {
    pub fn save(&mut self) {
        let _ = self.try_save();
    }
    pub fn try_save(&mut self) -> bool {
        for s in &mut self.stacks {
            s.places.insert(self.display.clone(), s.area);
        }
        let Ok(data) = serde_json::to_vec(self) else {
            return false;
        };
        if data == self.last {
            return true;
        }
        let path = file();
        let tmp = path.with_extension("tmp");
        let _ = fs::create_dir_all(path.parent().unwrap());
        if fs::write(&tmp, &data).is_ok() && fs::rename(tmp, path).is_ok() {
            self.last = data;
            true
        } else {
            false
        }
    }
    pub fn owner(&self, w: usize) -> Option<(usize, usize)> {
        if w == 0 {
            return None;
        }
        self.stacks
            .iter()
            .enumerate()
            .find_map(|(i, s)| s.items.iter().position(|t| t.win == w).map(|j| (i, j)))
    }
    pub fn transfer(&mut self, a: usize, b: usize, j: usize, k: usize) {
        if j >= self.stacks[a].items.len() {
            return;
        }
        let item = self.stacks[a].items.remove(j);
        self.stacks[a].repair(j);
        let dst = &mut self.stacks[b];
        dst.selected = k.min(dst.items.len());
        dst.items.insert(dst.selected, item)
    }
}
impl Stack {
    pub fn repair(&mut self, j: usize) {
        self.selected = self
            .selected
            .saturating_sub((self.selected > j) as usize)
            .min(self.items.len().saturating_sub(1))
    }
    pub fn covered(&self) -> bool {
        self.locked || self.items.get(self.selected).is_some_and(|t| t.locked)
    }
    pub fn h(&self) -> HWND {
        self.bar as _
    }
}
impl Item {
    pub fn name(&self) -> String {
        let stem = std::path::Path::new(&self.path)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        match stem.to_ascii_lowercase().as_str() {
            "muse.root" | "muse" => "Muse".into(),
            "elgato.wavelink" => "Wave Link".into(),
            "chrome" => "Chrome".into(),
            "msedge" => "Edge".into(),
            "firefox" => "Firefox".into(),
            "claude" => "Claude".into(),
            "chatgpt" => "ChatGPT".into(),
            "explorer" => "File Explorer".into(),
            "code" => "VS Code".into(),
            "windowsterminal" => "Terminal".into(),
            "powershell" => "PowerShell".into(),
            _ => stem.strip_suffix(".Root").unwrap_or(&stem).to_owned(),
        }
    }
    pub unsafe fn valid(&self) -> bool {
        let mut pid = 0;
        self.win != 0 && GetWindowThreadProcessId(self.win as _, &mut pid) != 0 && pid == self.pid
    }
    pub unsafe fn restore(&mut self) {
        if self.valid() {
            privacy::reveal(self.win as _);
            parking::clear(self.win as _);
            if let Some(mut p) = self.original.take() {
                p.flags |= WPF_ASYNCWINDOWPLACEMENT;
                let h = self.win as HWND;
                SetWindowPlacement(h, &p);
                if let Some(r) = self.initial {
                    SetWindowPos(
                        h,
                        null_mut(),
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                } else {
                    SetWindowPlacement(h, &p);
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn move_and_reorder() {
        let mut a = State::default();
        a.stacks.resize_with(2, Stack::default);
        for i in 1..4 {
            a.stacks[0].items.push(Item {
                win: i,
                ..Default::default()
            })
        }
        a.transfer(0, 0, 0, 2);
        assert_eq!(a.owner(1), Some((0, 2)));
        a.transfer(0, 1, 0, 5);
        assert_eq!(a.owner(2), Some((1, 0)));
        assert_eq!(a.stacks[0].selected, 1);
    }
    #[test]
    fn persisted() {
        let mut s = State::default();
        s.stacks.push(Stack {
            locked: true,
            bar: 42,
            ..Default::default()
        });
        let d: State = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert!(d.stacks[0].covered());
        assert_eq!(d.stacks[0].bar, 0)
    }
}
