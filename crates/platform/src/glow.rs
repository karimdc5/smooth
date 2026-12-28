//! An edge of light around a window or a tab, with a few words on it, so that one sees which one is meant. Clicks go
//! through it. It is there only for a moment, or for as long as something is being pointed at.
use crate::tabs::Frame;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Light {
    pub at: Frame,
    /// The tab in it that is meant.
    pub tab: Option<Frame>,
    pub words: String,
    pub below: String,
}
/// What to light, and for how long; without a time until something else is said.
type Order = Option<(Light, Option<Duration>)>;
static TO: Mutex<Option<Sender<Order>>> = Mutex::new(None);
const RED: (f32, f32, f32) = (255.0, 77.0, 94.0);
/// Room for the light around it, in pixels at 100 percent.
const AROUND: f32 = 16.0;

fn tell(o: Order) {
    let mut to = TO.lock().unwrap_or_else(|e| e.into_inner());
    if to.is_none() {
        if o.is_none() {
            return;
        }
        let (tx, rx) = channel();
        *to = Some(tx);
        crate::util::thread("glow", move || run(rx));
    }
    if let Some(t) = &*to {
        let _ = t.send(o);
    }
}
/// Light it up for a moment.
pub fn flash(l: Light, long: Duration) {
    tell(Some((l, Some(long))));
}
/// Light it up until `out`.
pub fn hold(l: Light) {
    tell(Some((l, None)));
}
pub fn out() {
    tell(None);
}

struct Sheet {
    win: HWND,
    dc: HDC,
    old: HGDIOBJ,
    bits: HBITMAP,
    size: SIZE,
    at: POINT,
}
impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.win);
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bits.into());
            let _ = DeleteDC(self.dc);
        }
    }
}
impl Sheet {
    /// It only exists while it can be seen, as a window that nobody reads the messages of would hold up others.
    fn new(l: &Light) -> Option<Sheet> {
        unsafe {
            let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let me = GetModuleHandleW(None).ok()?;
            static ONCE: std::sync::Once = std::sync::Once::new();
            ONCE.call_once(|| {
                RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), hInstance: me.into(), lpszClassName: w!("SmoothGlow"), ..Default::default() });
            });
            let k = scale(l.at);
            let pad = (AROUND * k) as i32;
            let (at, size) = (POINT { x: l.at.0 - pad, y: l.at.1 - pad }, SIZE { cx: l.at.2 + 2 * pad, cy: l.at.3 + 2 * pad });
            let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: size.cx, biHeight: -size.cy, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut px = std::ptr::null_mut();
            let bits = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut px, None, 0).ok()?;
            let dc = CreateCompatibleDC(None);
            let old = SelectObject(dc, bits.into());
            let Ok(win) = CreateWindowExW(style, w!("SmoothGlow"), None, WS_POPUP, at.x, at.y, size.cx, size.cy, None, None, Some(me.into()), None) else {
                SelectObject(dc, old);
                let _ = DeleteObject(bits.into());
                let _ = DeleteDC(dc);
                return None;
            };
            let all = std::slice::from_raw_parts_mut(px as *mut u32, (size.cx * size.cy) as usize);
            paint(dc, all, size.cx as usize, l, k, pad);
            Some(Sheet { win, dc, old, bits, size, at })
        }
    }
    fn show(&self, strong: f32) {
        unsafe {
            let how = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: (strong.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let _ = UpdateLayeredWindow(self.win, None, Some(&self.at), Some(&self.size), Some(self.dc), Some(&POINT::default()), COLORREF(0), Some(&how), ULW_ALPHA);
            let _ = SetWindowPos(self.win, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }
}
unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}
fn scale(at: Frame) -> f32 {
    unsafe {
        let m = MonitorFromPoint(POINT { x: at.0 + at.2 / 2, y: at.1 + at.3 / 2 }, MONITOR_DEFAULTTONEAREST);
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        x as f32 / 96.0
    }
}

fn run(rx: Receiver<Order>) {
    let mut sheet: Option<Sheet> = None;
    let mut now: Order = None;
    let (mut since, mut strong) = (Instant::now(), 0.0f32);
    loop {
        // Asleep while there is nothing to see.
        let got = if sheet.is_none() { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { rx.recv_timeout(Duration::from_millis(14)) };
        match got {
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(mut o) => {
                // Only the last one counts.
                while let Ok(n) = rx.try_recv() {
                    o = n;
                }
                if o.as_ref().map(|o| &o.0) != now.as_ref().map(|n| &n.0) {
                    if let Some((l, _)) = &o {
                        // From one to the next without going dark.
                        let next = Sheet::new(l);
                        strong = if sheet.is_some() { strong.max(0.6) } else { 0.0 };
                        if let Some(s) = &next {
                            s.show(strong);
                        }
                        sheet = next;
                    }
                }
                (now, since) = (o, Instant::now());
            }
        }
        let on = now.as_ref().is_some_and(|n| n.1.is_none_or(|t| since.elapsed() < t));
        let next = (strong + if on { 0.12 } else { -0.07 }).clamp(0.0, 1.0);
        if let Some(s) = &sheet {
            if next != strong {
                s.show(next);
            }
            unsafe {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
            }
        }
        strong = next;
        if !on && strong == 0.0 {
            (sheet, now) = (None, None);
        }
    }
}

/// How far a point is outside of a rounded rectangle; less than nothing inside.
fn away(x: f32, y: f32, r: (f32, f32, f32, f32), q: f32) -> f32 {
    let (dx, dy) = ((x - (r.0 + r.2 / 2.0)).abs() - r.2 / 2.0 + q, (y - (r.1 + r.3 / 2.0)).abs() - r.3 / 2.0 + q);
    (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - q
}
fn put(p: &mut u32, (r, g, b): (f32, f32, f32), a: f32) {
    let a = a.clamp(0.0, 1.0);
    if a < 0.004 {
        return;
    }
    let old = [*p & 255, *p >> 8 & 255, *p >> 16 & 255, *p >> 24].map(|c| c as f32);
    let new = [b * a, g * a, r * a, 255.0 * a];
    let c: [u32; 4] = std::array::from_fn(|i| (new[i] + old[i] * (1.0 - a)).round().min(255.0) as u32);
    *p = c[0] | c[1] << 8 | c[2] << 16 | c[3] << 24;
}
/// A line of light: strong on the edge, and softly going out to both sides.
fn edge(px: &mut [u32], wide: usize, r: (f32, f32, f32, f32), q: f32, k: f32, soft: f32, fill: f32) {
    let high = px.len() / wide.max(1);
    let far = (soft * k * 3.0).ceil();
    let (x0, x1) = ((r.0 - far).max(0.0) as usize, ((r.0 + r.2 + far).max(0.0) as usize).min(wide));
    for y in (r.1 - far).max(0.0) as usize..((r.1 + r.3 + far).max(0.0) as usize).min(high) {
        let fy = y as f32 + 0.5;
        // In the middle rows there is nothing between the two sides.
        let inner = fill == 0.0 && fy > r.1 + far + q && fy < r.1 + r.3 - far - q && r.2 > 2.0 * (far + q);
        let mut x = x0;
        while x < x1 {
            if inner && x as f32 > r.0 + far + q && (x as f32) < r.0 + r.2 - far - q {
                x = ((r.0 + r.2 - far - q).ceil() as usize).max(x + 1);
                continue;
            }
            let d = away(x as f32 + 0.5, fy, r, q);
            let line = (1.6 * k + 0.5 - (d + 1.2 * k).abs()).clamp(0.0, 1.0);
            let light = 0.5 * (-(d / (soft * k)).powi(2)).exp();
            let inside = if d < 0.0 { fill } else { 0.0 };
            put(&mut px[y * wide + x], RED, line.max(light).max(inside));
            x += 1;
        }
    }
}
/// The room it takes, and where it covers how much, with the shapes of the letters.
unsafe fn write(dc: HDC, text: &str, size: f32, bold: bool, px: &mut [u32], wide: usize, at: (i32, i32, i32), ink: (f32, f32, f32)) {
    unsafe {
        let f = CreateFontW(-(size.round() as i32), 0, 0, 0, if bold { 600 } else { 400 }, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Segoe UI"));
        let mut t: Vec<u16> = text.encode_utf16().collect();
        let (w, h) = (at.2.max(1), (size * 1.5) as i32);
        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut p = std::ptr::null_mut();
        let own = CreateCompatibleDC(Some(dc));
        if let Ok(b) = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut p, None, 0) {
            let (was, font) = (SelectObject(own, b.into()), SelectObject(own, f.into()));
            SetTextColor(own, COLORREF(0xffffff));
            SetBkMode(own, TRANSPARENT);
            let mut r = RECT { left: 0, top: 0, right: w, bottom: h };
            DrawTextW(own, &mut t, &mut r, DT_SINGLELINE | DT_VCENTER | DT_CENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
            let _ = GdiFlush();
            let letters = std::slice::from_raw_parts(p as *const u32, (w * h) as usize);
            for (i, c) in letters.iter().enumerate().filter(|c| *c.1 & 255 != 0) {
                let (x, y) = (at.0 + i as i32 % w, at.1 + i as i32 / w);
                if x >= 0 && y >= 0 && (x as usize) < wide {
                    if let Some(p) = px.get_mut(y as usize * wide + x as usize) {
                        put(p, ink, (*c & 255) as f32 / 255.0);
                    }
                }
            }
            SelectObject(own, font);
            SelectObject(own, was);
            let _ = DeleteObject(b.into());
        }
        let _ = DeleteDC(own);
        let _ = DeleteObject(f.into());
    }
}
unsafe fn length(dc: HDC, text: &str, size: f32, bold: bool) -> i32 {
    unsafe {
        let f = CreateFontW(-(size.round() as i32), 0, 0, 0, if bold { 600 } else { 400 }, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Segoe UI"));
        let was = SelectObject(dc, f.into());
        let mut s = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &text.encode_utf16().collect::<Vec<_>>(), &mut s);
        SelectObject(dc, was);
        let _ = DeleteObject(f.into());
        s.cx
    }
}
unsafe fn paint(dc: HDC, px: &mut [u32], wide: usize, l: &Light, k: f32, pad: i32) {
    let whole = (pad as f32, pad as f32, l.at.2 as f32, l.at.3 as f32);
    edge(px, wide, whole, 9.0 * k, k, 5.0, 0.0);
    // Never below the tab: it would hide the next ones.
    let mut top = whole.1 + 14.0 * k;
    if let Some(t) = l.tab {
        let r = ((t.0 - l.at.0 + pad) as f32, (t.1 - l.at.1 + pad) as f32, t.2 as f32, t.3 as f32);
        edge(px, wide, r, 8.0 * k, k, 4.0, 0.2);
        top = top.max(r.1 + r.3 + 14.0 * k);
    }
    if l.words.is_empty() {
        return;
    }
    let (big, small) = (15.0 * k, 12.0 * k);
    unsafe {
        let text = length(dc, &l.words, big, true).max(length(dc, &l.below, small, false)) as f32 + 4.0 * k;
        let w = (text + 32.0 * k).min(whole.2 - 24.0 * k).max(60.0 * k);
        let h = if l.below.is_empty() { 38.0 * k } else { 56.0 * k };
        let r = (whole.0 + (whole.2 - w) / 2.0, top, w, h);
        let q = 16.0 * k;
        for y in (r.1 as usize).saturating_sub(1)..(r.1 + r.3) as usize + 2 {
            for x in (r.0 as usize).saturating_sub(1)..((r.0 + r.2) as usize + 2).min(wide) {
                let Some(p) = px.get_mut(y * wide + x) else { continue };
                let d = away(x as f32 + 0.5, y as f32 + 0.5, r, q);
                put(p, (44.0, 24.0, 34.0), 0.93 * (0.5 - d).clamp(0.0, 1.0));
                put(p, RED, 0.6 * (0.5 + 0.6 * k - (d + 0.6 * k).abs()).clamp(0.0, 1.0));
            }
        }
        let (x, room) = ((r.0 + 16.0 * k) as i32, (w - 32.0 * k) as i32);
        write(dc, &l.words, big, true, px, wide, (x, (r.1 + 7.0 * k) as i32, room), (255.0, 255.0, 255.0));
        if !l.below.is_empty() {
            write(dc, &l.below, small, false, px, wide, (x, (r.1 + 29.0 * k) as i32, room), (214.0, 196.0, 206.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_light_is_on_the_edge() {
        let r = (20.0, 20.0, 200.0, 100.0);
        assert!(away(120.0, 70.0, r, 8.0) < -40.0 && away(20.0, 70.0, r, 8.0).abs() < 0.01 && away(10.0, 70.0, r, 8.0) == 10.0);
        let mut px = vec![0u32; 240 * 140];
        edge(&mut px, 240, r, 8.0, 1.0, 5.0, 0.0);
        let a = |x: usize, y: usize| px[y * 240 + x] >> 24;
        assert!(a(21, 70) > 240 && a(218, 70) > 240 && a(120, 21) > 240, "{} {} {}", a(21, 70), a(218, 70), a(120, 21));
        assert!(a(120, 70) == 0 && a(12, 70) > 0 && a(12, 70) < 60);
    }
    /// Lights up a made-up window for a moment. `HANDS`: the beginning of its title.
    #[test]
    #[ignore]
    fn around_a_window() {
        let h = crate::wins::titled(&std::env::var("HANDS").unwrap()).expect("no such window");
        let on = crate::tabs::list(h).into_iter().find(|t| t.on).unwrap_or_default();
        let tab = Some(on.at).filter(|a| a.2 > 0);
        let since = Instant::now();
        flash(Light { at: crate::tabs::bounds(h).unwrap(), tab, words: on.title, below: "Rogue works here".into() }, Duration::from_millis(2500));
        println!("{:?}", since.elapsed());
        std::thread::sleep(Duration::from_millis(3200));
    }
}
