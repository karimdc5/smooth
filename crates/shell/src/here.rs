//! Apps kept on the bar of every screen, which open on the screen where they were clicked.
use crate::app::{App, Tick};
use crate::state::State;
use smooth_core::color::{rgb, Color};
use smooth_core::i18n::tr;
use smooth_platform::wins;
use std::time::{Duration, Instant};

/// An app that keeps its place among the tray icons, whether it is running or not.
pub struct Kept {
    pub id: &'static str,
    pub name: &'static str,
    /// The colour of the glass it is set in.
    pub tint: Color,
    /// How the key of its own tray icon starts, if it has one worth showing instead.
    pub tray: Option<&'static str>,
    /// The entry among the pins that takes it off the bar. Those without one are pinned like any tray icon.
    pub off: Option<&'static str>,
    /// It can have a window on every screen. Others have one that comes over.
    pub many: bool,
}
pub const SPOTIFY: Kept = Kept { id: "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", name: "Spotify", tint: rgb(0x1ed760), tray: None, off: Some("spotify:off"), many: false };
pub const FIREFOX: Kept = Kept { id: "308046B0AF4A39CB", name: "Firefox", tint: rgb(0xff7a2f), tray: None, off: Some("firefox:off"), many: true };
const CLAUDE: Kept = Kept { id: "Claude_pzs8sxrjxfjjc!Claude", name: "Claude", tint: rgb(0xe8734a), tray: Some("app:claude:"), off: None, many: false };
const GROK: Kept = Kept { id: "electron.app.Grok Bot", name: "Grok Bot", tint: rgb(0x8fa3c8), tray: Some("app:grok bot:"), off: None, many: false };
const ALL: [&Kept; 4] = [&SPOTIFY, &FIREFOX, &CLAUDE, &GROK];

impl Kept {
    pub fn on_bar(&self, pins: &[String]) -> bool {
        self.off.is_some_and(|off| !pins.iter().any(|k| k == off))
    }
}
/// Those on the bar unless they were switched off.
pub const ALWAYS: [&Kept; 2] = [&SPOTIFY, &FIREFOX];

pub fn by_id(id: &str) -> Option<&'static Kept> {
    ALL.into_iter().find(|k| k.id == id)
}
/// The app a tray icon belongs to, by the key it is pinned with.
pub fn of_tray(key: &str) -> Option<&'static Kept> {
    ALL.into_iter().find(|k| k.tray.is_some_and(|t| key.starts_with(t)))
}

/// A window that is expected, and the screen it was asked for on.
pub struct Coming {
    id: String,
    monitor: isize,
    /// The windows the app had before.
    known: Vec<isize>,
    until: Instant,
    /// Which one it is, and when it was last told to go there.
    sent: Option<(isize, Instant)>,
    tries: u8,
}
/// Starting an app takes a while when the computer has just been switched on.
const PATIENCE: Duration = Duration::from_secs(30);
/// Some put their window back where it was right after showing it.
const SETTLE: Duration = Duration::from_millis(1500);
/// Windows move in their own time, so do not judge too soon.
const AGAIN: Duration = Duration::from_millis(300);
const TRIES: u8 = 3;

impl Coming {
    fn new(id: &str, monitor: isize, known: Vec<isize>, now: Instant) -> Coming {
        Coming { id: id.into(), monitor, known, until: now + PATIENCE, sent: None, tries: 0 }
    }
    /// Which window has to be sent over now. `windows` are those of the app and their screens, front to back.
    fn next(&mut self, windows: &[(isize, isize)], now: Instant) -> Option<isize> {
        let (h, on) = *match self.sent {
            Some((h, _)) => windows.iter().find(|w| w.0 == h),
            None => windows.iter().find(|w| !self.known.contains(&w.0)),
        }?;
        if self.sent.is_none() {
            self.until = now + SETTLE;
        }
        let early = self.sent.is_some_and(|(_, t)| now - t < AGAIN);
        if on == self.monitor || early || self.tries == TRIES {
            // It is remembered even if it is right already: it may still go elsewhere.
            self.sent = self.sent.or(Some((h, now)));
            return None;
        }
        self.sent = Some((h, now));
        self.tries += 1;
        Some(h)
    }
}

/// The windows of an app and the screens they are on, front to back.
fn windows(st: &State, id: &str) -> Vec<(isize, isize)> {
    st.wins.iter().filter(|w| st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| (w.hwnd, w.monitor)).collect()
}

impl App {
    /// A click on a kept app: whatever comes of it happens on that screen.
    pub fn app_here(&mut self, id: &str, monitor: isize) {
        let all = windows(&self.st, id);
        let here: Vec<isize> = all.iter().filter(|w| w.1 == monitor).map(|w| w.0).collect();
        if !here.is_empty() {
            return self.go_through(id, here);
        }
        let many = ALL.iter().any(|k| k.id == id && k.many);
        match all.first() {
            Some((h, _)) if !many => {
                let h = *h;
                self.move_on();
                if self.bring(h, monitor) {
                    wins::activate(h);
                }
            }
            _ => self.start_here(id, monitor),
        }
    }
    /// Start it, or open another window of it, on that screen.
    pub fn start_here(&mut self, id: &str, monitor: isize) {
        let known = windows(&self.st, id).into_iter().map(|w| w.0).collect();
        self.coming = Some(Coming::new(id, monitor, known, Instant::now()));
        self.launch(id.to_string(), false);
    }
    /// The list of windows is new: is the one that was asked for among them?
    pub fn receive(&mut self) {
        let Some(mut c) = self.coming.take() else { return };
        let now = Instant::now();
        if now > c.until {
            return;
        }
        let go = c.next(&windows(&self.st, &c.id), now);
        let (monitor, sent) = (c.monitor, c.sent.is_some());
        self.coming = Some(c);
        if go.is_some_and(|h| !self.bring(h, monitor)) {
            self.coming = None;
        } else if sent {
            self.after(Tick::Windows, AGAIN.as_millis() as u64 + 50);
        }
    }
    /// Move a window to the middle of a screen. `false` if Windows does not allow it.
    pub fn bring(&mut self, h: isize, monitor: isize) -> bool {
        let middle = self.screens.iter().find(|s| s.m.id == monitor).map(|s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
        let Some(to) = middle.and_then(|(x, y)| wins::landing(h, x, y)) else { return true };
        if !wins::move_to(h, &to) {
            self.say(tr("This window stays where it is"), tr("It runs as administrator, so Windows does not let others move it."));
            return false;
        }
        if let Some(w) = self.st.wins.iter_mut().find(|w| w.hwnd == h) {
            w.monitor = to.monitor;
        }
        self.dirty |= crate::views::topic::VIEW;
        // It takes its new place and size in its own time.
        self.later(Tick::Brought(h), 300);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_new_window_is_sent_over() {
        let t = Instant::now();
        let mut c = Coming::new("web", 2, vec![10], t);
        assert_eq!(c.next(&[(10, 1)], t), None);
        assert_eq!(c.next(&[(11, 1), (10, 1)], t), Some(11));
        assert_eq!(c.next(&[(11, 1), (10, 1)], t + Duration::from_millis(50)), None, "it is on its way");
        assert_eq!(c.next(&[(10, 1), (11, 2)], t + Duration::from_millis(400)), None, "it has arrived");
        assert_eq!(c.next(&[(11, 1), (10, 1)], t + Duration::from_millis(800)), Some(11), "it went back");
        assert!(c.until <= t + SETTLE);
    }
    #[test]
    fn a_window_that_will_not_stay_is_left_alone() {
        let t = Instant::now();
        let mut c = Coming::new("web", 2, vec![], t);
        let sent = (0..10).filter(|i| c.next(&[(11, 1)], t + AGAIN * *i).is_some()).count();
        assert_eq!(sent, TRIES as usize);
    }
    #[test]
    fn tray_icons_know_their_app() {
        assert_eq!(of_tray("app:claude:3").map(|k| k.id), Some(CLAUDE.id));
        assert_eq!(of_tray("app:grok bot:7").map(|k| k.id), Some(GROK.id));
        assert!(of_tray("app:notes:0").is_none() && of_tray("spotify:off").is_none());
    }
}
