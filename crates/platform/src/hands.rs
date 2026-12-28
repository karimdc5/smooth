//! The mouse and the keyboard, moved for the user in one window: what can be filled in there, and filling it in.
//! There is no way in here to press a button, a link or Enter, so nothing can be sent off by accident.
use crate::util::hwnd;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Text,
    Check,
    /// One of several, of which only one can be on.
    Radio,
    /// A list that opens.
    Pick,
}
/// Something that can be filled in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spot {
    pub kind: Kind,
    pub name: String,
    /// The words right before it, such as the question that "Yes" and "No" belong to.
    pub near: String,
    /// What is in it. For a box, whether it is ticked: "on" or nothing.
    pub value: String,
    pub needed: bool,
    /// What a list has to choose from.
    pub options: Vec<String>,
}
/// What the page has that is left to the user.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Left {
    pub password: bool,
    pub robot: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Escape was pressed, or the user took the mouse.
    Stopped,
    /// The window or the field is not there any more, or another one came to the front.
    Gone,
    /// It was done, but something else stands there now.
    Other,
    /// There is no such thing in the list.
    NoSuch,
}

/// The fields of one window, held on to while they are filled in. Belongs to the thread that made it.
pub struct Form {
    pub(crate) window: isize,
    pub(crate) ui: IUIAutomation,
    spots: Vec<(Spot, IUIAutomationElement)>,
    pub left: Left,
    /// What stands on the page, from top to bottom.
    pub said: Vec<String>,
}

const MOST: usize = 150;

pub fn browser(window: isize) -> bool {
    let mut b = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd(window), &mut b) }.max(0) as usize;
    ["Chrome_WidgetWin_1", "MozillaWindowClass"].contains(&String::from_utf16_lossy(&b[..n]).as_str())
}
impl Form {
    pub(crate) fn blank(window: isize) -> windows::core::Result<Form> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            Ok(Form { window, ui: CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?, spots: vec![], left: Left::default(), said: vec![] })
        }
    }
    pub(crate) fn clear(&mut self) {
        (self.spots, self.left, self.said) = (vec![], Left::default(), vec![]);
    }
    pub(crate) fn hold(&mut self, s: Spot, e: IUIAutomationElement) -> usize {
        self.spots.push((s, e));
        self.spots.len() - 1
    }
    /// In a browser only the page counts, not the address above it.
    pub(crate) unsafe fn whole(&self) -> windows::core::Result<IUIAutomationElement> {
        unsafe {
            let docs = self.ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_DocumentControlTypeId.0))?;
            let top = self.ui.ElementFromHandle(hwnd(self.window))?;
            if !browser(self.window) {
                return Ok(top);
            }
            // It has not told about its page yet, and the address is not a field of it.
            self.page(&top, &docs).ok_or_else(|| E_FAIL.into())
        }
    }
    /// See what there is to fill in. The first question to a browser takes a moment, as only then it begins to tell.
    pub fn read(window: isize) -> windows::core::Result<Form> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let mut form = Form { window, ui, spots: vec![], left: Left::default(), said: vec![] };
            let since = Instant::now();
            loop {
                // A browser that is asked for the first time, or a page that still loads, may fail once or twice.
                let how = form.look();
                if how.is_ok() && !form.spots.is_empty() {
                    return Ok(form);
                }
                if since.elapsed() > Duration::from_secs(6) {
                    return how.map(|_| form);
                }
                std::thread::sleep(Duration::from_millis(300));
            }
        }
    }
    /// What there is to choose from in the lists, which takes a moment for each.
    pub fn choices(&mut self) {
        for i in 0..self.spots.len() {
            if self.spots[i].0.kind == Kind::Pick && self.spots[i].0.options.is_empty() {
                self.spots[i].0.options = self.chooses(&self.spots[i].1);
            }
        }
    }
    fn chooses(&self, e: &IUIAutomationElement) -> Vec<String> {
        unsafe {
            let Ok(item) = self.ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ListItemControlTypeId.0)) else { return vec![] };
            let mut li = e.FindAll(TreeScope_Descendants, &item);
            // A browser only has them while the list is open.
            let open = pattern::<IUIAutomationExpandCollapsePattern>(e, UIA_ExpandCollapsePatternId).ok().filter(|_| li.as_ref().map_or(true, |l| l.Length().unwrap_or(0) == 0));
            if let Some(p) = open.filter(|p| p.Expand().is_ok()) {
                std::thread::sleep(Duration::from_millis(150));
                li = e.FindAll(TreeScope_Descendants, &item);
                let _ = p.Collapse();
            }
            let Ok(li) = li else { return vec![] };
            (0..li.Length().unwrap_or(0).min(80)).filter_map(|i| Some(tidy(&li.GetElement(i).ok()?.CurrentName().ok()?.to_string()))).filter(|n| !n.is_empty()).collect()
        }
    }
    pub fn spots(&self) -> Vec<Spot> {
        self.spots.iter().map(|s| s.0.clone()).collect()
    }
    /// The page that is seen: of several, such as one in a bar at the side, the biggest.
    unsafe fn page(&self, top: &IUIAutomationElement, docs: &IUIAutomationCondition) -> Option<IUIAutomationElement> {
        unsafe {
            let all = top.FindAll(TreeScope_Descendants, docs).ok()?;
            let mut best = (0, None);
            for i in 0..all.Length().ok()?.min(60) {
                let Ok(e) = all.GetElement(i) else { continue };
                let Ok(r) = e.CurrentBoundingRectangle() else { continue };
                let size = (r.right - r.left).max(0) as i64 * (r.bottom - r.top).max(0) as i64;
                if size > best.0 && !e.CurrentIsOffscreen().is_ok_and(|b| b.as_bool()) {
                    best = (size, Some(e));
                }
            }
            best.1
        }
    }
    unsafe fn look(&mut self) -> windows::core::Result<()> {
        unsafe {
            let ui = &self.ui;
            let of = |id: UIA_CONTROLTYPE_ID| ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(id.0));
            let page = self.whole()?;
            let c = ui.CreateCacheRequest()?;
            // Firefox keeps the words of a row, such as a message in a chat, out of the usual view.
            c.SetTreeFilter(&ui.RawViewCondition()?)?;
            for p in [UIA_NamePropertyId, UIA_ControlTypePropertyId, UIA_IsPasswordPropertyId, UIA_IsRequiredForFormPropertyId, UIA_IsEnabledPropertyId, UIA_ValueValuePropertyId, UIA_ValueIsReadOnlyPropertyId, UIA_ToggleToggleStatePropertyId, UIA_SelectionItemIsSelectedPropertyId, UIA_HelpTextPropertyId] {
                c.AddProperty(p)?;
            }
            let mut any = of(UIA_TextControlTypeId)?;
            for t in [UIA_EditControlTypeId, UIA_CheckBoxControlTypeId, UIA_RadioButtonControlTypeId, UIA_ComboBoxControlTypeId, UIA_SpinnerControlTypeId] {
                any = ui.CreateOrCondition(&any, &of(t)?)?;
            }
            let all = page.FindAllBuildCache(TreeScope_Descendants, &any, &c)?;
            (self.spots, self.left, self.said) = (vec![], Left::default(), vec![]);
            // The texts since the last field, and the question that a row of choices belongs to.
            let (mut before, mut asked): (Vec<String>, String) = (vec![], String::new());
            let mut row = false;
            for i in 0..all.Length()? {
                let e = all.GetElement(i)?;
                let name = tidy(&e.CachedName().unwrap_or_default().to_string());
                let kind = e.CachedControlType()?;
                let low = name.to_lowercase();
                self.left.robot |= low.contains("captcha") || low.contains("not a robot");
                if kind == UIA_TextControlTypeId {
                    if !name.is_empty() {
                        self.said.push(name.clone());
                        before.push(name);
                    }
                    continue;
                }
                if e.CachedIsPassword().is_ok_and(|p| p.as_bool()) {
                    self.left.password = true;
                    before.clear();
                    continue;
                }
                let flag = |p| e.GetCachedPropertyValue(p).ok().and_then(|v| bool::try_from(&v).ok()).unwrap_or(false);
                #[allow(non_upper_case_globals)]
                let kind = match kind {
                    UIA_CheckBoxControlTypeId => Kind::Check,
                    UIA_RadioButtonControlTypeId => Kind::Radio,
                    UIA_ComboBoxControlTypeId => Kind::Pick,
                    _ => Kind::Text,
                };
                let choice = kind == Kind::Radio;
                // The label of the choice before is not the question.
                let last = self.spots.last().map(|s| s.0.name.clone()).unwrap_or_default();
                let words: Vec<String> = before.drain(..).filter(|w| *w != last && *w != name).collect();
                if !(choice && row && words.is_empty()) {
                    asked = words.iter().rev().take(2).rev().cloned().collect::<Vec<_>>().join(" ");
                }
                row = choice;
                // Some browsers only have it as the name of the group.
                if choice && asked.is_empty() {
                    let walk = ui.ControlViewWalker()?;
                    let mut up = walk.GetParentElement(&e).ok();
                    for _ in 0..4 {
                        let Some(p) = up else { break };
                        if p.CurrentControlType().is_ok_and(|t| t == UIA_GroupControlTypeId) {
                            asked = tidy(&p.CurrentName().unwrap_or_default().to_string());
                            // Or that of the label around it.
                            if asked == name {
                                asked.clear();
                            }
                            if !asked.is_empty() {
                                break;
                            }
                        }
                        up = walk.GetParentElement(&p).ok();
                    }
                    row = false;
                }
                if low.contains("captcha") || low.contains("not a robot") || !e.CachedIsEnabled().is_ok_and(|b| b.as_bool()) || kind == Kind::Text && flag(UIA_ValueIsReadOnlyPropertyId) || self.spots.len() >= MOST {
                    continue;
                }
                let value = match kind {
                    Kind::Check => if e.GetCachedPropertyValue(UIA_ToggleToggleStatePropertyId).ok().and_then(|v| i32::try_from(&v).ok()) == Some(1) { "on".into() } else { String::new() },
                    Kind::Radio => if flag(UIA_SelectionItemIsSelectedPropertyId) { "on".into() } else { String::new() },
                    _ => e.GetCachedPropertyValue(UIA_ValueValuePropertyId).map(|v| v.to_string()).unwrap_or_default(),
                };
                let mut options = vec![];
                if kind == Kind::Pick {
                    options = self.chooses(&e);
                }
                let needed = e.CachedIsRequiredForForm().is_ok_and(|b| b.as_bool()) || name.ends_with('*') || name.is_empty() && asked.ends_with('*');
                let spot = Spot { kind, name, near: asked.clone(), value, needed, options };
                self.spots.push((spot, e));
            }
            Ok(())
        }
    }
    /// Fill in one of them: words for a text or a list, "on" or nothing for a box or a choice.
    /// Escape stops it, and so does moving the mouse. `mouse`: use it where nothing lies over the field. `stop`: from elsewhere.
    pub fn fill(&mut self, i: usize, with: &str, mouse: bool, stop: &AtomicBool) -> Result<(), Trouble> {
        let (spot, e) = self.spots.get(i).ok_or(Trouble::NoSuch)?.clone();
        let mut hand = self.ready(&e, stop)?;
        unsafe {
            // Not a password after all, as a page can change what a field is.
            if e.CurrentIsPassword().map_or(true, |p| p.as_bool()) {
                return Err(Trouble::Gone);
            }
            match spot.kind {
                Kind::Check | Kind::Radio => {
                    let on = |e: &IUIAutomationElement| self::on(e, spot.kind);
                    if on(&e) != Some(with == "on") {
                        if !(mouse && self.click(&e, &mut hand)?) {
                            match spot.kind {
                                Kind::Check => pattern::<IUIAutomationTogglePattern>(&e, UIA_TogglePatternId).and_then(|p| p.Toggle()),
                                _ => pattern::<IUIAutomationSelectionItemPattern>(&e, UIA_SelectionItemPatternId).and_then(|p| p.Select()),
                            }
                            .map_err(|_| Trouble::Gone)?;
                        }
                        hand.wait(200)?;
                    }
                    if on(&e) == Some(with == "on") { Ok(()) } else { Err(Trouble::Other) }
                }
                Kind::Pick => {
                    // A click would open it. Typing the words chooses without that.
                    e.SetFocus().map_err(|_| Trouble::Gone)?;
                    hand.wait(120)?;
                    self.focused(&e)?;
                    hand.write(with, &|| self.focused(&e))?;
                    hand.wait(250)?;
                    if same(&value(&e), with) { Ok(()) } else { Err(Trouble::Other) }
                }
                Kind::Text => {
                    if !(mouse && self.click(&e, &mut hand)?) {
                        e.SetFocus().map_err(|_| Trouble::Gone)?;
                    }
                    hand.wait(120)?;
                    self.focused(&e)?;
                    if !value(&e).is_empty() {
                        hand.keys(&[key(VK_CONTROL, false), key(VK_A, false), key(VK_A, true), key(VK_CONTROL, true)]);
                        hand.wait(60)?;
                    }
                    hand.write(with, &|| self.focused(&e))?;
                    hand.wait(200)?;
                    if same(&value(&e), with) { Ok(()) } else { Err(Trouble::Other) }
                }
            }
        }
    }
    /// Bring the window to the front.
    pub(crate) fn front<'a>(&self, stop: &'a AtomicBool) -> Result<Hand<'a>, Trouble> {
        // What was pressed before does not count.
        unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) };
        let mut now = POINT::default();
        let _ = unsafe { GetCursorPos(&mut now) };
        let hand = Hand { window: self.window, stop, at: Some(now) };
        unsafe {
            if !IsWindow(Some(hwnd(self.window))).as_bool() {
                return Err(Trouble::Gone);
            }
            crate::wins::activate(self.window);
            let since = Instant::now();
            while root(GetForegroundWindow()) != self.window {
                hand.wait(20)?;
                if since.elapsed() > Duration::from_millis(1200) {
                    return Err(Trouble::Gone);
                }
            }
        }
        Ok(hand)
    }
    /// And have this one where it can be seen.
    pub(crate) fn ready<'a>(&self, e: &IUIAutomationElement, stop: &'a AtomicBool) -> Result<Hand<'a>, Trouble> {
        if unsafe { e.CurrentName() }.is_err() {
            return Err(Trouble::Gone);
        }
        let hand = self.front(stop)?;
        if let Ok(p) = pattern::<IUIAutomationScrollItemPattern>(e, UIA_ScrollItemPatternId) {
            let _ = unsafe { p.ScrollIntoView() };
            hand.wait(160)?;
        }
        Ok(hand)
    }
    /// The keyboard is in there and nowhere else.
    pub(crate) fn focused(&self, e: &IUIAutomationElement) -> Result<(), Trouble> {
        unsafe {
            let f = self.ui.GetFocusedElement().map_err(|_| Trouble::Gone)?;
            if self.ui.CompareElements(&f, e).is_ok_and(|b| b.as_bool()) { Ok(()) } else { Err(Trouble::Gone) }
        }
    }
    /// Go there with the mouse and click. False if something lies over it, and then nothing was clicked.
    pub(crate) fn click(&self, e: &IUIAutomationElement, hand: &mut Hand) -> Result<bool, Trouble> {
        unsafe {
            let r = e.CurrentBoundingRectangle().map_err(|_| Trouble::Gone)?;
            if r.right - r.left < 4 || r.bottom - r.top < 4 {
                return Ok(false);
            }
            // Near the beginning of a long field, as people do.
            let p = POINT { x: r.left + ((r.right - r.left) / 2).min(120), y: (r.top + r.bottom) / 2 };
            let there = |p: POINT| {
                let mine = root(WindowFromPoint(p)) == self.window;
                mine && self.ui.ElementFromPoint(p).is_ok_and(|x| {
                    let walk = self.ui.RawViewWalker();
                    let mut x = Some(x);
                    // It may be the text inside of it.
                    (0..4).any(|_| {
                        let is = x.as_ref().is_some_and(|x| self.ui.CompareElements(x, e).is_ok_and(|b| b.as_bool()));
                        x = x.as_ref().and_then(|x| walk.as_ref().ok()?.GetParentElement(x).ok());
                        is
                    })
                })
            };
            // A browser needs a moment before it can say what is where.
            let since = Instant::now();
            while !there(p) && since.elapsed() < Duration::from_millis(300) {
                hand.wait(60)?;
            }
            if !there(p) {
                #[cfg(test)]
                println!("covered: {} at {p:?}, on top {:?}", root(WindowFromPoint(p)) == self.window, self.ui.ElementFromPoint(p).and_then(|x| Ok((x.CurrentControlType()?.0, x.CurrentName()?.to_string()))));
                return Ok(false);
            }
            hand.go(p)?;
            // It may have moved meanwhile.
            if !there(p) {
                return Ok(false);
            }
            hand.keys(&[mouse(MOUSEEVENTF_LEFTDOWN), mouse(MOUSEEVENTF_LEFTUP)]);
            Ok(true)
        }
    }
}
fn on(e: &IUIAutomationElement, kind: Kind) -> Option<bool> {
    unsafe {
        match kind {
            Kind::Check => Some(pattern::<IUIAutomationTogglePattern>(e, UIA_TogglePatternId).ok()?.CurrentToggleState().ok()? == ToggleState_On),
            _ => Some(pattern::<IUIAutomationSelectionItemPattern>(e, UIA_SelectionItemPatternId).ok()?.CurrentIsSelected().ok()?.as_bool()),
        }
    }
}
fn value(e: &IUIAutomationElement) -> String {
    unsafe { pattern::<IUIAutomationValuePattern>(e, UIA_ValuePatternId).and_then(|p| p.CurrentValue()).map(|v| v.to_string()).unwrap_or_default() }
}
pub(crate) fn pattern<T: Interface>(e: &IUIAutomationElement, id: UIA_PATTERN_ID) -> windows::core::Result<T> {
    unsafe { e.GetCurrentPattern(id)?.cast() }
}
fn tidy(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(160).collect()
}
/// Some fields put in spaces or brackets of their own, as for a phone number.
fn same(a: &str, b: &str) -> bool {
    let bare = |t: &str| t.chars().filter(|c| c.is_alphanumeric() || *c == '@').flat_map(|c| c.to_lowercase()).collect::<String>();
    bare(a) == bare(b)
}
pub(crate) fn root(h: HWND) -> isize {
    unsafe { GetAncestor(h, GA_ROOT) }.0 as isize
}

/// A hand that only rests on the mouse moves it a little.
const FAR: i32 = 60;
/// Moves and types like a hand, and lets go as soon as the user wants that.
pub(crate) struct Hand<'a> {
    window: isize,
    stop: &'a AtomicBool,
    /// Where the mouse was put last.
    at: Option<POINT>,
}
impl Hand<'_> {
    fn check(&self) -> Result<(), Trouble> {
        unsafe {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let taken = self.at.is_some_and(|a| (a.x - p.x).abs() + (a.y - p.y).abs() > FAR);
            // The lowest bit: it was pressed since the last look.
            if taken || GetAsyncKeyState(VK_ESCAPE.0 as i32) != 0 || self.stop.load(SeqCst) {
                return Err(Trouble::Stopped);
            }
        }
        Ok(())
    }
    pub(crate) fn wait(&self, ms: u64) -> Result<(), Trouble> {
        let since = Instant::now();
        loop {
            self.check()?;
            let left = Duration::from_millis(ms).saturating_sub(since.elapsed());
            if left.is_zero() {
                return Ok(());
            }
            std::thread::sleep(left.min(Duration::from_millis(10)));
        }
    }
    pub(crate) fn go(&mut self, to: POINT) -> Result<(), Trouble> {
        let mut from = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut from);
        }
        const STEPS: i32 = 28;
        for i in 1..=STEPS {
            let t = i as f32 / STEPS as f32;
            let t = t * t * (3.0 - 2.0 * t);
            let p = POINT { x: from.x + ((to.x - from.x) as f32 * t) as i32, y: from.y + ((to.y - from.y) as f32 * t) as i32 };
            unsafe {
                let _ = SetCursorPos(p.x, p.y);
            }
            self.at = Some(p);
            std::thread::sleep(Duration::from_millis(9));
            self.check()?;
        }
        Ok(())
    }
    pub(crate) fn keys(&self, all: &[INPUT]) {
        unsafe {
            SendInput(all, size_of::<INPUT>() as i32);
        }
    }
    fn write(&self, text: &str, still: &dyn Fn() -> Result<(), Trouble>) -> Result<(), Trouble> {
        // A line break could send the form off.
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        for (i, c) in text.chars().enumerate() {
            self.check()?;
            if root(unsafe { GetForegroundWindow() }) != self.window {
                return Err(Trouble::Gone);
            }
            if i % 8 == 7 {
                still()?;
            }
            let mut b = [0; 2];
            for u in c.encode_utf16(&mut b) {
                self.keys(&[letter(*u, false), letter(*u, true)]);
            }
            std::thread::sleep(Duration::from_millis(12));
        }
        Ok(())
    }
}
fn key(v: VIRTUAL_KEY, up: bool) -> INPUT {
    crate::keys::press(v, up)
}
fn letter(u: u16, up: bool) -> INPUT {
    let mut i = crate::keys::press(VIRTUAL_KEY(0), up);
    unsafe {
        i.Anonymous.ki.wScan = u;
        i.Anonymous.ki.dwFlags |= KEYEVENTF_UNICODE;
    }
    i
}
pub(crate) fn mouse(what: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: what, ..Default::default() } } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn as_it_was_written() {
        assert!(same("(555) 014-2", "5550142") && same("Robin  Vale", "robin vale") && !same("Robin", "Robin Vale"));
    }
    /// What he would see there. Only reads.
    #[test]
    #[ignore]
    fn what_a_window_shows() {
        let h = crate::wins::titled(&std::env::var("HANDS").unwrap()).expect("no such window");
        let since = Instant::now();
        let v = crate::pilot::View::read(h, true).unwrap();
        println!("{:?}, {} things", since.elapsed(), v.things.len());
        for (i, t) in v.things.iter().enumerate() {
            println!("{i} {:?} {:?} = {:?} {}{}{}", t.role, t.name, t.value, if t.away { "away " } else { "" }, if t.on { "on " } else { "" }, if t.off { "off" } else { "" });
        }
    }
    /// `HANDS`: the beginning of the title of a window with a made-up form. `FILL`: "3=words|5=on" to fill something in,
    /// which moves the real mouse.
    #[test]
    #[ignore]
    fn a_made_up_form() {
        let title = std::env::var("HANDS").unwrap();
        let h = crate::wins::titled(&title).expect("no such window");
        let since = Instant::now();
        let mut f = Form::read(h).unwrap();
        println!("{:?}, {:?}", since.elapsed(), f.left);
        for (i, s) in f.spots().iter().enumerate() {
            println!("{i} {s:?}");
        }
        for x in std::env::var("FILL").unwrap_or_default().split('|').filter(|x| !x.is_empty()) {
            let (i, w) = x.split_once('=').unwrap();
            let since = Instant::now();
            println!("{x} -> {:?} in {:?}", f.fill(i.parse().unwrap(), w, std::env::var_os("KEYS").is_none(), &AtomicBool::new(false)), since.elapsed());
        }
        unsafe { f.look() }.ok();
        for (i, s) in f.spots().iter().enumerate().filter(|s| !s.1.value.is_empty()) {
            println!("now {i} {}: {}", s.name, s.value);
        }
    }
}
