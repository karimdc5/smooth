//! The tabs of a browser, the way a screen reader sees them: which there are, where they are, and going to one of them.
//! Nothing has to be installed in the browser, and nothing here touches the mouse.
use crate::hands::pattern;
use crate::util::hwnd;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Left, top, width, height on the screen.
pub type Frame = (i32, i32, i32, i32);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tab {
    /// It stays the same for as long as the tab is in its window, whatever it shows.
    pub id: Vec<i32>,
    pub title: String,
    /// It is the one that shows.
    pub on: bool,
    pub at: Frame,
}
/// Only these are asked. Apps that are web pages inside have no tabs, and become slower once somebody asks them.
const BROWSERS: [&str; 13] = ["firefox", "chrome", "msedge", "brave", "opera", "vivaldi", "zen", "librewolf", "waterfox", "floorp", "chromium", "thorium", "arc"];
pub fn has_tabs(exe: &str) -> bool {
    let name = exe.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
    BROWSERS.contains(&name.trim_end_matches(".exe"))
}
/// More than that is looked through neither for the row of tabs nor in it.
const NODES: usize = 600;
const MOST: usize = 200;

fn frame(r: RECT) -> Frame {
    (r.left, r.top, r.right - r.left, r.bottom - r.top)
}
fn ui() -> Result<IUIAutomation> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
    }
}
unsafe fn id_of(e: &IUIAutomationElement) -> Result<Vec<i32>> {
    unsafe {
        let a = e.GetRuntimeId()?;
        let read = || -> Result<Vec<i32>> {
            (SafeArrayGetLBound(a, 1)?..=SafeArrayGetUBound(a, 1)?)
                .map(|i| {
                    let mut v = 0i32;
                    SafeArrayGetElement(a, &i, &mut v as *mut _ as _).map(|_| v)
                })
                .collect()
        };
        let ids = read();
        let _ = SafeArrayDestroy(a);
        ids
    }
}
/// All tabs, with what is needed to go there. A page has tabs of its own as well, so it is not looked into.
fn strip(window: isize) -> Result<Vec<(Tab, IUIAutomationElement)>> {
    unsafe {
        let ui = ui()?;
        let c = ui.CreateCacheRequest()?;
        for p in [UIA_ControlTypePropertyId, UIA_NamePropertyId, UIA_BoundingRectanglePropertyId, UIA_SelectionItemIsSelectedPropertyId] {
            c.AddProperty(p)?;
        }
        let every = ui.ControlViewCondition()?;
        let (mut level, mut seen, mut out) = (vec![ui.ElementFromHandle(hwnd(window))?], 0, vec![]);
        while !level.is_empty() && out.is_empty() {
            let mut below = vec![];
            for e in level {
                let Ok(all) = e.FindAllBuildCache(TreeScope_Children, &every, &c) else { continue };
                for i in 0..all.Length()? {
                    let e = all.GetElement(i)?;
                    let kind = e.CachedControlType()?;
                    seen += 1;
                    if kind == UIA_TabItemControlTypeId && out.len() < MOST {
                        let title = e.CachedName().unwrap_or_default().to_string();
                        let on = e.GetCachedPropertyValue(UIA_SelectionItemIsSelectedPropertyId).ok().and_then(|v| bool::try_from(&v).ok()).unwrap_or(false);
                        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
                        out.push((Tab { id: id_of(&e)?, title, on, at: frame(e.CachedBoundingRectangle().unwrap_or_default()) }, e));
                    } else if kind != UIA_DocumentControlTypeId && kind != UIA_TabItemControlTypeId && seen < NODES {
                        below.push(e);
                    }
                }
            }
            level = below;
        }
        Ok(out)
    }
}
/// The tabs of a browser window from left to right. None for any other window.
pub fn list(window: isize) -> Vec<Tab> {
    strip(window).map(|s| s.into_iter().map(|t| t.0).collect()).unwrap_or_default()
}
/// Go to that tab. False if it is not there any more. The browser may come to the front with it.
pub fn show(window: isize, id: &[i32]) -> bool {
    let find = || strip(window).ok()?.into_iter().find(|t| t.0.id == id);
    let Some((t, e)) = find() else { return false };
    if t.on {
        return true;
    }
    if pattern::<IUIAutomationSelectionItemPattern>(&e, UIA_SelectionItemPatternId).and_then(|p| unsafe { p.Select() }).is_err() {
        return false;
    }
    let there = |long: u64| {
        let since = Instant::now();
        while since.elapsed() < Duration::from_millis(long) {
            std::thread::sleep(Duration::from_millis(60));
            match find() {
                Some((t, _)) if t.on => return Some(true),
                Some(_) => {}
                None => return Some(false),
            }
        }
        None
    };
    // Chrome sometimes takes the first one and does nothing. The other way is what a screen reader does to press it.
    there(700).unwrap_or_else(|| {
        let pressed = pattern::<IUIAutomationLegacyIAccessiblePattern>(&e, UIA_LegacyIAccessiblePatternId).and_then(|p| unsafe { p.DoDefaultAction() });
        pressed.is_ok() && there(1200) == Some(true)
    })
}
/// Where the window is seen, without the edges that are only there to be grabbed. None if it is minimized.
pub fn bounds(window: isize) -> Option<Frame> {
    unsafe {
        let w = hwnd(window);
        let mut r = RECT::default();
        if IsIconic(w).as_bool() || DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_err() && GetWindowRect(w, &mut r).is_err() {
            return None;
        }
        Some(frame(r)).filter(|f| f.2 > 0 && f.3 > 0)
    }
}
/// The main window at that point of the screen.
pub fn under(x: i32, y: i32) -> isize {
    let h = crate::hands::root(unsafe { WindowFromPoint(POINT { x, y }) });
    if h == 0 { 0 } else { crate::wins::root_owner(h) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn who_has_tabs() {
        assert!(has_tabs(r"C:\x\Firefox.exe") && has_tabs("msedge.exe") && !has_tabs(r"C:\x\Discord.exe") && !has_tabs(""));
    }
    /// `HANDS`: the beginning of the title of a browser window with made-up tabs. `GO`: a word of the tab to go to.
    #[test]
    #[ignore]
    fn the_tabs_of_a_window() {
        let h = crate::wins::titled(&std::env::var("HANDS").unwrap()).expect("no such window");
        for _ in 0..3 {
            let since = Instant::now();
            let all = list(h);
            println!("{} tabs in {:?}", all.len(), since.elapsed());
        }
        let all = list(h);
        all.iter().for_each(|t| println!("{t:?}"));
        if let Ok(go) = std::env::var("GO") {
            let t = all.iter().find(|t| t.title.contains(&go)).expect("no such tab");
            let since = Instant::now();
            println!("went there: {} in {:?}", show(h, &t.id), since.elapsed());
            println!("now on: {:?}", list(h).into_iter().find(|t| t.on).map(|t| t.title));
        }
    }
}
