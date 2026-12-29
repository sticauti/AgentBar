use super::*;
pub fn rgb(hex: u32) -> u32 {
    hex.swap_bytes() >> 8
}
pub unsafe fn panel(dc: HDC, r: RECT, color: u32, radius: i32) {
    let b = CreateSolidBrush(rgb(color));
    let old = SelectObject(dc, b);
    let p = SelectObject(dc, GetStockObject(NULL_PEN));
    RoundRect(
        dc,
        r.left,
        r.top,
        r.right + 1,
        r.bottom + 1,
        radius * 2,
        radius * 2,
    );
    SelectObject(dc, p);
    SelectObject(dc, old);
    DeleteObject(b);
}
pub unsafe fn label(dc: HDC, mut r: RECT, s: &str, size: i32, color: u32, bold: bool, align: u32) {
    let f = CreateFontW(
        -size,
        0,
        0,
        0,
        if bold { 600 } else { 400 },
        0,
        0,
        0,
        DEFAULT_CHARSET as _,
        0,
        0,
        CLEARTYPE_QUALITY as _,
        0,
        wide(
            if s.starts_with(|c: char| (0xe000..=0xf8ff).contains(&(c as u32))) {
                "Segoe Fluent Icons"
            } else {
                "Segoe UI Variable Text"
            },
        )
        .as_ptr(),
    );
    let prev = SelectObject(dc, f);
    SetBkMode(dc, TRANSPARENT as _);
    SetTextColor(dc, rgb(color));
    DrawTextW(
        dc,
        wide(s).as_ptr(),
        -1,
        &mut r,
        DT_NOPREFIX | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | align,
    );
    SelectObject(dc, prev);
    DeleteObject(f);
}
pub unsafe fn paint(h: HWND, draw: impl FnOnce(HDC, RECT)) {
    let mut ps = zeroed();
    let out = BeginPaint(h, &mut ps);
    let mut r = zeroed();
    GetClientRect(h, &mut r);
    let dc = CreateCompatibleDC(out);
    let bm = CreateCompatibleBitmap(out, r.right, r.bottom);
    let old = SelectObject(dc, bm);
    draw(dc, r);
    BitBlt(out, 0, 0, r.right, r.bottom, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bm);
    DeleteDC(dc);
    EndPaint(h, &ps);
}
