//! The text that is selected in the window in front, and the keys that ask for it.
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// More is not a passage any more.
const MOST: i32 = 60_000;
/// A program that is busy may not answer at all.
const PATIENCE: Duration = Duration::from_millis(700);
const HOTKEY: i32 = 0x52;

/// Ctrl+Alt and this key for this window, or no longer. Returns false if another program has it already.
pub fn hotkey(window: isize, on: bool, key: VIRTUAL_KEY) -> bool {
    unsafe {
        let h = crate::util::hwnd(window);
        let _ = UnregisterHotKey(Some(h), HOTKEY);
        !on || RegisterHotKey(Some(h), HOTKEY, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, key.0 as u32).is_ok()
    }
}

/// What is selected in the window in front. Blocks for a moment. `quiet`: leave the keys and the clipboard alone.
pub fn text(front: isize, owner: isize, quiet: bool) -> Option<String> {
    // Asking Firefox would switch on its support for screen readers, which makes it slower until it is closed.
    if class(front) == "MozillaWindowClass" {
        return (!quiet && !terminal(front)).then(|| by_copying(owner)).flatten().and_then(tidy);
    }
    let (tx, rx) = channel();
    crate::util::thread("picked", move || {
        // Browsers only begin to tell once somebody has asked.
        let _ = tx.send(ask().or_else(|| {
            std::thread::sleep(Duration::from_millis(180));
            ask()
        }));
    });
    rx.recv_timeout(PATIENCE).ok().flatten().and_then(tidy)
}
fn tidy(t: String) -> Option<String> {
    let t = t.replace("\r\n", "\n").replace('\r', "\n");
    (!t.trim().is_empty()).then(|| t.trim_matches('\n').chars().take(MOST as usize).collect())
}
fn class(h: isize) -> String {
    let mut b = [0u16; 80];
    let n = unsafe { GetClassNameW(crate::util::hwnd(h), &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
/// Ctrl+C ends what is running in one, also on a web page.
fn terminal(h: isize) -> bool {
    let mut b = [0u16; 300];
    let n = unsafe { GetWindowTextW(crate::util::hwnd(h), &mut b) };
    let t = String::from_utf16_lossy(&b[..n.max(0) as usize]).to_lowercase();
    ["terminal", "console", "shell", "ssh"].iter().any(|w| t.contains(w))
}
fn by_copying(owner: isize) -> Option<String> {
    // The keys that asked for it are still down, and would make something else of it.
    let since = Instant::now();
    while crate::keys::busy() {
        if since.elapsed() > Duration::from_secs(1) {
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    crate::clipboard::borrowed(owner)
}
fn ask() -> Option<String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let a: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let walk = a.ControlViewWalker().ok()?;
        let mut e = a.GetFocusedElement().ok()?;
        if e.CurrentIsPassword().is_ok_and(|p| p.as_bool()) {
            return None;
        }
        // On a web page the keyboard may be in a link, and only the page knows about text.
        for _ in 0..12 {
            if let Some(t) = selected(&e) {
                return Some(t);
            }
            e = walk.GetParentElement(&e).ok()?;
        }
        None
    }
}
unsafe fn selected(e: &IUIAutomationElement) -> Option<String> {
    unsafe {
        let p: IUIAutomationTextPattern = e.GetCurrentPattern(UIA_TextPatternId).ok()?.cast().ok()?;
        let all = p.GetSelection().ok()?;
        let parts: Vec<String> = (0..all.Length().ok()?).filter_map(|i| Some(all.GetElement(i).ok()?.GetText(MOST).ok()?.to_string())).collect();
        Some(parts.join("\n")).filter(|t| !t.trim().is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Shows what is selected in the window in front, which should be a made-up one.
    #[test]
    #[ignore]
    fn what_is_selected() {
        let front = unsafe { GetForegroundWindow() }.0 as isize;
        let since = Instant::now();
        println!("asked {}: {:?} {:?}", class(front), text(front, 0, true), since.elapsed());
        if class(front) == "MozillaWindowClass" {
            let since = Instant::now();
            let h = unsafe { CreateWindowExW(Default::default(), windows::core::w!("STATIC"), None, WS_POPUP, 0, 0, 0, 0, None, None, None, None) }.unwrap().0 as isize;
            let before = crate::clipboard::print();
            println!("asked by copying: {:?} {:?}", by_copying(h), since.elapsed());
            // Only whether it is the same, never what it is.
            // Others look at what is new first.
            std::thread::sleep(Duration::from_millis(900));
            let after = crate::clipboard::print();
            println!("asked: clipboard as before: {}", before.is_some() && before == after);
            let sizes = |v: &Option<Vec<(u32, usize, u64)>>| v.iter().flatten().map(|x| (x.0, x.1, x.2 % 1000)).collect::<Vec<_>>();
            println!("asked: {:?} then {:?}", sizes(&before), sizes(&after));
        }
    }
}
