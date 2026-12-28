//! What a window shows, as a list that a model can read, and doing something with one thing of it. Whether that may be
//! done is not decided here: see `pilot.rs` in the shell, which asks for everything through `Thing`.
use crate::hands::*;
use crate::util::hwnd;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    /// Only to be read.
    #[default]
    Words,
    Button,
    Link,
    Field,
    Check,
    Radio,
    Pick,
    /// A row, a tab, an entry of a menu.
    Item,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Thing {
    pub role: Role,
    pub name: String,
    /// The words that stand before it.
    pub near: String,
    pub value: String,
    /// A password. What is in it is never read.
    pub secret: bool,
    /// One has to scroll to see it.
    pub away: bool,
    pub on: bool,
    pub off: bool,
}
/// A window as it was a moment ago. Belongs to the thread that made it.
pub struct View {
    pub form: Form,
    pub things: Vec<Thing>,
    held: Vec<(IUIAutomationElement, Option<usize>)>,
    area: RECT,
}
/// More than that no model reads through.
const MOST: usize = 700;

impl View {
    /// `patient`: a page may still be loading, so wait until there is something on it.
    pub fn read(window: isize, patient: bool) -> windows::core::Result<View> {
        let form = Form::blank(window)?;
        let mut v = View { form, things: vec![], held: vec![], area: RECT::default() };
        let since = Instant::now();
        loop {
            let how = unsafe { v.look() };
            if how.is_ok() && (v.things.len() > 2 || !patient) || since.elapsed() > Duration::from_secs(if patient { 7 } else { 3 }) {
                return how.map(|_| v);
            }
            std::thread::sleep(Duration::from_millis(300));
        }
    }
    unsafe fn look(&mut self) -> windows::core::Result<()> {
        unsafe {
            let ui = self.form.ui.clone();
            let of = |id: UIA_CONTROLTYPE_ID| ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(id.0));
            let page = self.form.whole()?;
            self.area = page.CurrentBoundingRectangle()?;
            let c = ui.CreateCacheRequest()?;
            // Firefox keeps the words of a row, such as a message in a chat, out of the usual view.
            c.SetTreeFilter(&ui.RawViewCondition()?)?;
            for p in [UIA_NamePropertyId, UIA_ControlTypePropertyId, UIA_IsPasswordPropertyId, UIA_IsEnabledPropertyId, UIA_IsOffscreenPropertyId, UIA_ValueValuePropertyId, UIA_ValueIsReadOnlyPropertyId, UIA_ToggleToggleStatePropertyId, UIA_SelectionItemIsSelectedPropertyId, UIA_IsSelectionItemPatternAvailablePropertyId, UIA_HelpTextPropertyId, UIA_IsRequiredForFormPropertyId] {
                c.AddProperty(p)?;
            }
            let mut any = of(UIA_TextControlTypeId)?;
            for t in [UIA_EditControlTypeId, UIA_CheckBoxControlTypeId, UIA_RadioButtonControlTypeId, UIA_ComboBoxControlTypeId, UIA_SpinnerControlTypeId, UIA_ButtonControlTypeId, UIA_SplitButtonControlTypeId, UIA_HyperlinkControlTypeId, UIA_ListItemControlTypeId, UIA_DataItemControlTypeId, UIA_TreeItemControlTypeId, UIA_MenuItemControlTypeId, UIA_TabItemControlTypeId, UIA_DocumentControlTypeId] {
                any = ui.CreateOrCondition(&any, &of(t)?)?;
            }
            let all = page.FindAllBuildCache(TreeScope_Descendants, &any, &c)?;
            (self.things, self.held) = (vec![], vec![]);
            self.form.clear();
            let mut before: Vec<String> = vec![];
            // The question of the last choice, and its name.
            let mut asked = (String::new(), String::new());
            for i in 0..all.Length()? {
                if self.things.len() >= MOST {
                    break;
                }
                let e = all.GetElement(i)?;
                let kind = e.CachedControlType()?;
                let flag = |p| e.GetCachedPropertyValue(p).ok().and_then(|v| bool::try_from(&v).ok()).unwrap_or(false);
                let help = || e.CachedHelpText().unwrap_or_default().to_string();
                let long = |t: &str, n: usize| t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(n).collect::<String>();
                let mut name = long(&e.CachedName().unwrap_or_default().to_string(), 600);
                #[allow(non_upper_case_globals)]
                let role = match kind {
                    UIA_TextControlTypeId => Role::Words,
                    UIA_CheckBoxControlTypeId => Role::Check,
                    UIA_RadioButtonControlTypeId => Role::Radio,
                    UIA_ComboBoxControlTypeId => Role::Pick,
                    UIA_ButtonControlTypeId | UIA_SplitButtonControlTypeId => Role::Button,
                    UIA_HyperlinkControlTypeId => Role::Link,
                    // The text of an editor. On a page it is only a frame around the rest.
                    UIA_DocumentControlTypeId if browser(self.form.window) || flag(UIA_ValueIsReadOnlyPropertyId) => continue,
                    UIA_EditControlTypeId | UIA_SpinnerControlTypeId | UIA_DocumentControlTypeId => Role::Field,
                    // On a page most of these are only paragraphs, and their words come on their own.
                    UIA_ListItemControlTypeId | UIA_DataItemControlTypeId | UIA_TreeItemControlTypeId if !flag(UIA_IsSelectionItemPatternAvailablePropertyId) => continue,
                    _ => Role::Item,
                };
                if role == Role::Words {
                    // The words of a button come again as a text inside of it.
                    let again = self.things.iter().rev().take(4).any(|t| t.role != Role::Words && !name.is_empty() && t.name.contains(&name)) || before.last() == Some(&name);
                    if name.chars().any(char::is_alphanumeric) && !again {
                        before.push(name.clone());
                        self.form.said.push(name.clone());
                        self.things.push(Thing { name, away: flag(UIA_IsOffscreenPropertyId), ..Default::default() });
                        self.held.push((e, None));
                    }
                    continue;
                }
                if name.is_empty() {
                    name = long(&help(), 120);
                }
                let secret = e.CachedIsPassword().is_ok_and(|p| p.as_bool());
                let low = name.to_lowercase();
                let robot = low.contains("captcha") || low.contains("not a robot");
                self.form.left.password |= secret;
                self.form.left.robot |= robot;
                let mut near = before[before.len().saturating_sub(2)..].join(" ");
                if matches!(role, Role::Field | Role::Check | Role::Radio | Role::Pick) {
                    // What stands before the next one belongs to that. Of a row of choices all have the same question.
                    before.clear();
                    if role == Role::Radio {
                        if near.is_empty() || near == asked.1 {
                            near = asked.0.clone();
                        }
                        asked = (near.clone(), name.clone());
                    }
                }
                let on = e.GetCachedPropertyValue(UIA_ToggleToggleStatePropertyId).ok().and_then(|v| i32::try_from(&v).ok()) == Some(1) && role == Role::Check || flag(UIA_SelectionItemIsSelectedPropertyId);
                let value = if secret || !matches!(role, Role::Field | Role::Pick) { String::new() } else { e.GetCachedPropertyValue(UIA_ValueValuePropertyId).map(|v| long(&v.to_string(), 400)).unwrap_or_default() };
                let off = !e.CachedIsEnabled().is_ok_and(|b| b.as_bool()) || role == Role::Field && flag(UIA_ValueIsReadOnlyPropertyId);
                let kind = match role {
                    Role::Field => Some(Kind::Text),
                    Role::Check => Some(Kind::Check),
                    Role::Radio => Some(Kind::Radio),
                    Role::Pick => Some(Kind::Pick),
                    _ => None,
                };
                let spot = kind.filter(|_| !secret && !robot && !off).map(|kind| {
                    let needed = e.CachedIsRequiredForForm().is_ok_and(|b| b.as_bool()) || name.ends_with('*');
                    self.form.hold(Spot { kind, name: name.chars().take(160).collect(), near: near.clone(), value: if on { "on".into() } else { value.clone() }, needed, options: vec![] }, e.clone())
                });
                self.things.push(Thing { role, name, near, value, secret: secret || robot, away: flag(UIA_IsOffscreenPropertyId), on, off });
                self.held.push((e, spot));
            }
            Ok(())
        }
    }
    /// Press it, as one would with the mouse. `mouse`: move there; without it, or if something lies over it, it is told to act.
    pub fn press(&self, i: usize, mouse: bool, stop: &AtomicBool) -> Result<(), Trouble> {
        let e = &self.held.get(i).ok_or(Trouble::NoSuch)?.0;
        let mut hand = self.form.ready(e, stop)?;
        if mouse && self.form.click(e, &mut hand)? {
            return hand.wait(350);
        }
        unsafe {
            let done = pattern::<IUIAutomationInvokePattern>(e, UIA_InvokePatternId).and_then(|p| p.Invoke()).is_ok()
                || pattern::<IUIAutomationSelectionItemPattern>(e, UIA_SelectionItemPatternId).and_then(|p| p.Select()).is_ok()
                || pattern::<IUIAutomationTogglePattern>(e, UIA_TogglePatternId).and_then(|p| p.Toggle()).is_ok()
                || pattern::<IUIAutomationExpandCollapsePattern>(e, UIA_ExpandCollapsePatternId).and_then(|p| p.Expand()).is_ok()
                || pattern::<IUIAutomationLegacyIAccessiblePattern>(e, UIA_LegacyIAccessiblePatternId).and_then(|p| p.DoDefaultAction()).is_ok();
            if !done {
                return Err(Trouble::Gone);
            }
        }
        hand.wait(350)
    }
    /// Write into it, or choose in it, in place of what is there.
    pub fn write(&mut self, i: usize, words: &str, mouse: bool, stop: &AtomicBool) -> Result<(), Trouble> {
        let spot = self.held.get(i).and_then(|h| h.1).ok_or(Trouble::NoSuch)?;
        self.form.fill(spot, words, mouse, stop)
    }
    /// Enter, with the keyboard in that field and nowhere else.
    pub fn enter(&self, i: usize, stop: &AtomicBool) -> Result<(), Trouble> {
        let e = &self.held.get(i).ok_or(Trouble::NoSuch)?.0;
        let hand = self.form.ready(e, stop)?;
        unsafe { e.SetFocus() }.map_err(|_| Trouble::Gone)?;
        hand.wait(100)?;
        self.form.focused(e)?;
        hand.keys(&[crate::keys::press(VK_RETURN, false), crate::keys::press(VK_RETURN, true)]);
        hand.wait(400)
    }
    /// Turn the wheel over the middle of it. `by`: how many notches, up if positive.
    pub fn scroll(&self, by: i32, stop: &AtomicBool) -> Result<(), Trouble> {
        let mut hand = self.form.front(stop)?;
        let p = POINT { x: (self.area.left + self.area.right) / 2, y: (self.area.top + self.area.bottom) / 2 };
        if root(unsafe { WindowFromPoint(p) }) != self.form.window {
            return Err(Trouble::Gone);
        }
        hand.go(p)?;
        for _ in 0..by.abs().min(15) {
            let mut w = mouse(MOUSEEVENTF_WHEEL);
            w.Anonymous.mi.mouseData = (120 * by.signum()) as u32;
            hand.keys(&[w]);
            hand.wait(40)?;
        }
        hand.wait(350)
    }
    /// Where the window is on the screen: left, top, width, height.
    pub fn frame(&self) -> (i32, i32, i32, i32) {
        let mut r = RECT::default();
        let _ = unsafe { GetWindowRect(hwnd(self.form.window), &mut r) };
        (r.left, r.top, r.right - r.left, r.bottom - r.top)
    }
    /// What is there, going by Windows. Without a name if nobody knows. None: it is not in this window.
    pub fn at(&self, x: i32, y: i32) -> Option<Thing> {
        let p = POINT { x, y };
        unsafe {
            if root(WindowFromPoint(p)) != self.form.window {
                return None;
            }
            let Ok(e) = self.form.ui.ElementFromPoint(p) else { return Some(Thing { role: Role::Button, ..Default::default() }) };
            if let Some(i) = self.held.iter().position(|h| self.form.ui.CompareElements(&h.0, &e).is_ok_and(|b| b.as_bool())) {
                let t = self.things[i].clone();
                if t.role != Role::Words {
                    return Some(t);
                }
            }
            // The whole window or a picture tells nothing about what is painted on it.
            let kind = e.CurrentControlType().unwrap_or_default();
            let told = [UIA_ButtonControlTypeId, UIA_HyperlinkControlTypeId, UIA_ListItemControlTypeId, UIA_TabItemControlTypeId, UIA_MenuItemControlTypeId, UIA_TextControlTypeId].contains(&kind);
            let name = if told { e.CurrentName().unwrap_or_default().to_string() } else { String::new() };
            Some(Thing { role: Role::Button, name, secret: e.CurrentIsPassword().is_ok_and(|p| p.as_bool()), ..Default::default() })
        }
    }
    /// Press a point that `at` was asked about.
    pub fn press_at(&self, x: i32, y: i32, stop: &AtomicBool) -> Result<(), Trouble> {
        let mut hand = self.form.front(stop)?;
        let p = POINT { x, y };
        hand.go(p)?;
        if root(unsafe { WindowFromPoint(p) }) != self.form.window {
            return Err(Trouble::Gone);
        }
        hand.keys(&[mouse(MOUSEEVENTF_LEFTDOWN), mouse(MOUSEEVENTF_LEFTUP)]);
        hand.wait(350)
    }
}
/// Escape is down right now.
pub fn escape() -> bool {
    unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) < 0 }
}
pub fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}
/// A window that asks something in front of another one is worked with in its place.
pub fn on_top(window: isize) -> isize {
    unsafe {
        let p = GetLastActivePopup(hwnd(window));
        if !p.is_invalid() && IsWindowVisible(p).as_bool() && IsWindow(Some(p)).as_bool() { p.0 as isize } else { window }
    }
}
