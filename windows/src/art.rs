use super::*;
use std::{cell::RefCell, collections::HashMap, path::Path};
struct Bitmap(HBITMAP);
impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.0);
        }
    }
}
thread_local! {static CACHE:RefCell<HashMap<(String,i32),Bitmap>>=RefCell::new(HashMap::new());}

unsafe fn dib(n: i32) -> Option<(Bitmap, *mut u8)> {
    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as _,
        biWidth: n,
        biHeight: -n,
        biPlanes: 1,
        biBitCount: 32,
        ..zeroed()
    };
    let mut data = null_mut();
    let bm = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut data, null_mut(), 0);
    if bm.is_null() {
        None
    } else {
        Some((Bitmap(bm), data as _))
    }
}
fn packaged(path: &str) -> Option<(usize, Vec<u8>)> {
    if !path.contains("\\WindowsApps\\") {
        return None;
    }
    for dir in Path::new(path).ancestors().skip(1).take(3) {
        for filename in [
            "Square44x44Logo.targetsize-256_altform-unplated.png",
            "Square44x44Logo.scale-400.png",
            "Square44x44Logo.scale-200.png",
            "Square44x44Logo.png",
        ] {
            let Ok(file) = std::fs::File::open(dir.join("Assets").join(filename)) else {
                continue;
            };
            let mut dec = png::Decoder::new(std::io::BufReader::new(file));
            dec.set_transformations(png::Transformations::normalize_to_color8());
            let mut r = dec.read_info().ok()?;
            let n = r.info().width as usize;
            if n > 512 || n != r.info().height as usize {
                continue;
            }
            let mut buf = vec![0; r.output_buffer_size()?];
            if r.next_frame(&mut buf).ok()?.color_type != png::ColorType::Rgba {
                continue;
            }
            for p in buf.chunks_exact_mut(4) {
                p.swap(0, 2);
                for i in 0..3 {
                    p[i] = ((p[i] as u16 * p[3] as u16 + 127) / 255) as u8
                }
            }
            return Some((n, buf));
        }
    }
    None
}
unsafe fn pixels(t: &Item) -> Option<(usize, Vec<u8>)> {
    if let Some(p) = packaged(&t.path) {
        return Some(p);
    }
    let mut icon = null_mut();
    let owned = PrivateExtractIconsW(
        wide(&t.path).as_ptr(),
        0,
        128,
        128,
        &mut icon,
        null_mut(),
        1,
        0,
    ) == 1
        && !icon.is_null();
    let n = if owned {
        128
    } else {
        icon = t.icon as _;
        32
    };
    if icon.is_null() {
        return None;
    }
    let (bmp, data) = dib(n)?;
    let dc = CreateCompatibleDC(null_mut());
    let old = SelectObject(dc, bmp.0);
    DrawIconEx(dc, 0, 0, icon, n, n, 0, null_mut(), DI_NORMAL);
    GdiFlush();
    SelectObject(dc, old);
    DeleteDC(dc);
    if owned {
        DestroyIcon(icon);
    }
    let buf = std::slice::from_raw_parts(data, (n * n * 4) as usize).to_vec();
    buf.chunks_exact(4)
        .any(|p| p[3] != 0)
        .then_some((n as _, buf))
}
// Area filtering in premultiplied BGRA keeps transparent edges clean.
unsafe fn scale(t: &Item, d: i32) -> Option<Bitmap> {
    let (n, src) = pixels(t)?;
    let (bmp, data) = dib(d)?;
    let d = d as usize;
    for y in 0..d {
        for x in 0..d {
            let mut totals = [0usize; 4];
            for v in y * n / d..((y + 1) * n).div_ceil(d) {
                let wy = ((v + 1) * d).min((y + 1) * n) - (v * d).max(y * n);
                for u in x * n / d..((x + 1) * n).div_ceil(d) {
                    let wx = ((u + 1) * d).min((x + 1) * n) - (u * d).max(x * n);
                    for c in 0..4 {
                        totals[c] += src[(v * n + u) * 4 + c] as usize * wx * wy
                    }
                }
            }
            for c in 0..4 {
                *data.add((y * d + x) * 4 + c) = ((totals[c] + n * n / 2) / (n * n)) as u8
            }
        }
    }
    Some(bmp)
}
pub unsafe fn bitmap(t: &Item, d: i32) -> HBITMAP {
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        let key = (t.path.clone(), d);
        if let Some(b) = cache.get(&key) {
            return b.0;
        }
        if cache.len() >= 384 {
            return null_mut();
        }
        let Some(b) = scale(t, d) else {
            return null_mut();
        };
        let raw = b.0;
        cache.insert(key, b);
        raw
    })
}
pub unsafe fn draw(dc: HDC, t: &Item, x: i32, y: i32, d: i32) -> bool {
    let b = bitmap(t, d);
    if b.is_null() {
        return t.icon != 0
            && t.valid()
            && DrawIconEx(dc, x, y, t.icon as _, d, d, 0, null_mut(), DI_NORMAL) != 0;
    }
    let src = CreateCompatibleDC(dc);
    let old = SelectObject(src, b);
    let ok = AlphaBlend(
        dc,
        x,
        y,
        d,
        d,
        src,
        0,
        0,
        d,
        d,
        BLENDFUNCTION {
            BlendOp: 0,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: 1,
        },
    );
    SelectObject(src, old);
    DeleteDC(src);
    ok != 0
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn friendly_names() {
        for (exe, name) in [
            ("Muse.Root.exe", "Muse"),
            ("chrome.exe", "Chrome"),
            ("My.Tool.exe", "My.Tool"),
        ] {
            assert_eq!(
                Item {
                    path: exe.into(),
                    ..Default::default()
                }
                .name(),
                name
            )
        }
    }
}
