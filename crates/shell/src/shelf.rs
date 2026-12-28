//! Putting apps on the bar from the page that lists them, and adding what is in no list.
use crate::app::App;
use crate::here::ALWAYS;
use crate::jobs::{Link, Msg};
use crate::state::*;
use crate::views::topic;
use smooth_core::catalog::{self, Entry, Shelf, View};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::tasks::Shortcut;
use smooth_platform as os;
use smooth_platform::util::thread;

/// What stands next to the tray icons.
#[derive(Clone, Debug, PartialEq)]
pub enum Seat {
    /// The icon of a running program, by its number.
    Icon(usize),
    /// An app that keeps its place, whether it is running or not.
    App(String),
}
/// How the entry of an app begins that was put there by itself and not by its tray icon.
const KEEP: &str = "keep:";

impl State {
    /// The app that a pinned tray icon stands for, also when it is not running.
    fn app_of_pin(&self, key: &str) -> Option<String> {
        if let Some(id) = key.strip_prefix(KEEP) {
            return Some(id.into());
        }
        if let Some(id) = crate::here::of_tray(key).map(|k| k.id.to_string()).or_else(|| self.cfg.bar.tray_apps.get(key).cloned()) {
            return Some(id);
        }
        // Pinned before this was written down: Windows may know the program.
        if let Some(id) = self.tray_seen.iter().filter(|s| s.0 == key).find_map(|s| self.app_of_program(&s.1)).filter(|id| self.app(id).is_some() || std::path::Path::new(id).is_file()) {
            return Some(id);
        }
        // Or else the key has the name of the program, which is often that of the app.
        let program = key.strip_prefix("app:")?.rsplit_once(':')?.0;
        let mut fits = self.apps.iter().filter(|a| a.name.to_lowercase() == program || os::util::file_stem(&a.target).to_lowercase() == program);
        let first = fits.next()?;
        fits.all(|a| a.name == first.name).then(|| first.id.clone())
    }
    /// Everything next to the tray icons, in its order and each app once.
    pub fn seats(&self) -> Vec<Seat> {
        let pins = &self.cfg.bar.tray_pins;
        let live = |key: &String| self.tray.iter().position(|t| t.available() && t.pin_key == *key);
        let mut there: Vec<String> = pins.iter().filter_map(live).filter_map(|i| self.behind(&self.tray[i])).collect();
        let always = ALWAYS.into_iter().filter(|k| k.on_bar(pins)).map(|k| Seat::App(k.id.into()));
        let mut v: Vec<Seat> = always.collect();
        for key in pins {
            if let Some(i) = live(key) {
                v.push(Seat::Icon(i));
            } else if let Some(id) = self.app_of_pin(key).filter(|id| !there.contains(id)) {
                there.push(id.clone());
                if !v.contains(&Seat::App(id.clone())) {
                    v.push(Seat::App(id));
                }
            }
        }
        v
    }
    /// Those of them that are apps whose icon is not there, without the two that have a switch of their own.
    pub fn resting(&self) -> Vec<String> {
        let own = |id: &String| ALWAYS.iter().any(|k| k.id == id);
        self.seats().into_iter().filter_map(|s| if let Seat::App(id) = s { Some(id) } else { None }).filter(|id| !own(id)).collect()
    }
    /// Whether an app has a place next to the tray icons.
    pub fn kept(&self, id: &str) -> bool {
        self.cfg.bar.order.contains(&smooth_core::config::Island::Tray)
            && self.seats().iter().any(|s| match s {
                Seat::App(a) => a == id,
                Seat::Icon(i) => self.behind(&self.tray[*i]).is_some_and(|a| a == id),
            })
    }
    /// Whether the page for adding apps shows this one as chosen.
    pub fn chosen(&self, id: &str) -> bool {
        if self.add.tray { self.kept(id) } else { self.on_bar(id) }
    }
    pub fn seat_name(&self, id: &str) -> String {
        crate::here::by_id(id).map_or_else(|| self.app_name(id), |k| k.name.into())
    }
    /// Whether an app has a place on the bar.
    pub fn on_bar(&self, id: &str) -> bool {
        self.pins().iter().any(|p| p == id) || self.kept(id)
    }
    fn entries(&self) -> Vec<Entry<'_>> {
        self.apps.iter().map(|a| Entry { id: &a.id, name: &a.name, target: &a.target, own: self.cfg.bar.added.contains_key(&a.id) }).collect()
    }
    /// How long each app was in front, in all the days that are remembered.
    fn time(&self) -> Vec<(String, i64)> {
        let mut all = std::collections::BTreeMap::<&String, i64>::new();
        for (app, secs) in self.screen.days.values().flatten() {
            *all.entry(app).or_default() += secs;
        }
        all.into_iter().map(|(a, s)| (a.clone(), s)).collect()
    }
    fn shown_pins(&self) -> Vec<String> {
        let mut v = self.pins().to_vec();
        v.extend(self.seats().into_iter().filter_map(|s| match s {
            Seat::App(id) => Some(id),
            Seat::Icon(i) => self.behind(&self.tray[i]),
        }));
        v
    }
    pub fn add_views(&self) -> Vec<(View, usize)> {
        catalog::views(&self.entries(), &self.shown_pins(), &self.time())
    }
    pub fn shelves(&self) -> Vec<Shelf> {
        let windows = std::env::var("SystemRoot").unwrap_or_default();
        catalog::shelves(&self.entries(), &self.shown_pins(), &self.time(), self.add.view, self.draft(Field::Apps), &windows)
    }
    /// The list of apps with those the user added.
    pub fn with_added(&self, mut v: Vec<os::apps::App>) -> Vec<os::apps::App> {
        v.retain(|a| !self.cfg.bar.added.contains_key(&a.id));
        for (id, name) in &self.cfg.bar.added {
            // Its windows belong to it, so that they gather at its button.
            let target = if id.to_lowercase().ends_with(".exe") { id.clone() } else { String::new() };
            v.push(os::apps::App { id: id.clone(), name: name.clone(), target, ..Default::default() });
        }
        v.sort_by_key(|a| a.name.chars().flat_map(|c| smooth_core::search::fold(c).to_lowercase()).collect::<String>());
        v
    }
}

/// Something found by its path: what it is called, and what it starts.
pub struct Found {
    pub name: String,
    pub link: Shortcut,
}
/// Find out what these are, away from the interface: a disk may be asleep.
pub fn look_at(link: &Link, paths: Vec<String>) {
    let link = link.clone();
    thread("add", move || {
        let all: Vec<Found> = paths.iter().filter_map(|p| os::apps::shortcut(p).map(|(name, link)| Found { name, link })).collect();
        link.send(Msg::Added(all));
    });
}
pub fn choose(link: &Link, folder: bool) {
    let link = link.clone();
    thread("choose", move || {
        let all = if folder { crate::pick::folder().into_iter().collect() } else { crate::pick::programs() };
        if !all.is_empty() {
            look_at(&link, all);
        }
    });
}

/// The installed app that a shortcut starts, or else what to start for it.
fn known(apps: &[os::apps::App], s: &Shortcut) -> (String, bool) {
    let same = |a: &str, b: &str| !b.is_empty() && a.eq_ignore_ascii_case(b);
    match apps.iter().find(|a| same(&a.id, &s.id)).or_else(|| apps.iter().find(|a| same(&a.target, &s.program))) {
        Some(a) => (a.id.clone(), true),
        None if !s.program.is_empty() => (s.program.clone(), false),
        None => (s.file.clone(), false),
    }
}

impl App {
    pub fn adding(&self) -> bool {
        self.panel() == Some(&What::Add)
    }
    /// The same for the group that is chosen on the page. An app is in one of them.
    pub fn place(&mut self, id: &str, on: bool) {
        if !(self.adding() && self.st.add.tray) {
            return self.put_on_bar(id, on);
        }
        self.seat(id, on);
        if on && self.st.pins().iter().any(|p| p == id) {
            let mut v = self.st.pins().to_vec();
            v.retain(|p| p != id);
            self.set(|c| c.bar.pins = Some(v));
        }
    }
    pub fn put_on_bar(&mut self, id: &str, on: bool) {
        if on == self.st.on_bar(id) {
            return;
        }
        // Two of them have their place next to the tray icons.
        if !on || ALWAYS.iter().any(|k| k.id == id) {
            self.seat(id, on);
        }
        let mut v = self.st.pins().to_vec();
        v.retain(|p| p != id);
        if on && !self.st.kept(id) {
            v.push(id.to_string());
        }
        let pins = (v != self.st.pins()).then_some(v);
        self.set(|c| {
            if on {
                c.bar.hidden_apps.retain(|h| h != id);
            }
            c.bar.pins = pins.or(c.bar.pins.take());
        });
    }
    /// Give an app a place next to the tray icons that it keeps for good, or take it away.
    pub fn seat(&mut self, id: &str, on: bool) {
        if on == self.st.kept(id) {
            return;
        }
        let st = &self.st;
        let icon = st.tray.iter().find(|t| t.available() && st.behind(t).is_some_and(|a| a == id)).map(|t| t.pin_key.clone());
        let gone: Vec<String> = st.cfg.bar.tray_pins.iter().filter(|k| st.app_of_pin(k).is_some_and(|a| a == id) || icon.as_ref() == Some(*k)).cloned().collect();
        let off = ALWAYS.iter().find(|k| k.id == id).and_then(|k| k.off);
        self.set(|c| {
            let b = &mut c.bar;
            b.tray_pins.retain(|p| !gone.contains(p) && Some(p.as_str()) != off);
            b.tray_apps.retain(|k, _| !gone.contains(k));
            match (on, off) {
                (true, None) => b.tray_pins.push(icon.unwrap_or(format!("{KEEP}{id}"))),
                (false, Some(off)) => b.tray_pins.push(off.into()),
                _ => {}
            }
            if on {
                b.seat_tray();
            }
        });
    }
    /// Write down which app each pinned tray icon belongs to, while it can be told.
    pub fn know_tray(&mut self) {
        let st = &self.st;
        // Before the apps are known only the path of the program is, and that may be different after its next update.
        if st.apps.is_empty() {
            return;
        }
        let b = &st.cfg.bar;
        let pinned = st.tray.iter().filter(|t| t.available() && b.tray_pins.contains(&t.pin_key) && crate::here::of_tray(&t.pin_key).is_none());
        let new: Vec<(String, String)> = pinned.filter_map(|t| Some((t.pin_key.clone(), st.behind(t)?))).filter(|(k, id)| b.tray_apps.get(k) != Some(id)).collect();
        if !new.is_empty() {
            self.set(|c| c.bar.tray_apps.extend(new));
        }
    }
    /// Things from outside the list: they go on the bar, and into the list for good.
    pub fn add_found(&mut self, all: Vec<Found>) {
        let mut last = None;
        let many = all.len() > 1;
        for f in all {
            let (id, there) = known(&self.st.apps, &f.link);
            if id.is_empty() {
                continue;
            }
            if !there {
                self.set(|c| {
                    c.bar.added.insert(id.clone(), f.name);
                });
                self.added_changed();
                last = Some(id.clone());
            }
            self.place(&id, true);
        }
        // A single new one can be given another name right away.
        match last.filter(|_| !many && self.adding()) {
            Some(id) => self.rename(id),
            None => self.add_step(Step::Rest),
        }
    }
    pub fn add_site(&mut self, address: &str) -> bool {
        let Some(url) = smooth_core::search::as_url(address) else { return false };
        let name = catalog::site_name(&url);
        self.add_found(vec![Found { name, link: Shortcut { id: url.clone(), program: String::new(), file: url } }]);
        true
    }
    pub fn rename(&mut self, id: String) {
        self.commit_field();
        self.st.drafts.insert(Field::AppName, TextBox::new(&self.st.app_name(&id)));
        self.add_step(Step::Name(id));
        self.set_field(Some(Field::AppName));
    }
    pub fn add_step(&mut self, s: Step) {
        if s == Step::Site {
            self.st.drafts.insert(Field::Site, TextBox::default());
        }
        let field = match s {
            Step::Rest => Field::Apps,
            Step::Site => Field::Site,
            Step::Name(_) => Field::AppName,
        };
        // First the field: leaving it is what saves a name, and that needs to know whose it is.
        if self.adding() {
            self.set_field(Some(field));
        }
        self.st.add.step = s;
        self.dirty |= topic::VIEW | topic::EDIT;
    }
    /// Leave the website or the name as it was.
    pub fn add_cancel(&mut self) {
        if let Step::Name(id) = &self.st.add.step {
            let old = TextBox::new(&self.st.app_name(id));
            self.st.drafts.insert(Field::AppName, old);
        }
        self.add_step(Step::Rest);
    }
    /// The name in the field is the one it has from now on; with none it keeps the old one. Leaving the field is enough.
    pub fn named(&mut self, name: &str) {
        let Step::Name(id) = self.st.add.step.clone() else { return };
        if !name.is_empty() && self.st.cfg.bar.added.get(&id).is_some_and(|n| n != name) {
            self.set(|c| {
                if let Some(n) = c.bar.added.get_mut(&id) {
                    *n = name.to_string();
                }
            });
            self.added_changed();
        }
    }
    /// Out of the list, and off the bar. The thing itself stays where it is.
    pub fn forget_added(&mut self, id: &str) {
        self.put_on_bar(id, false);
        self.set(|c| {
            c.bar.added.remove(id);
            c.bar.icons.remove(id);
            if let Some(v) = &mut c.bar.start_pins {
                v.retain(|p| p != id);
            }
        });
        self.st.apps.retain(|a| a.id != id);
        self.added_changed();
        if self.st.add.step == Step::Name(id.to_string()) {
            self.add_step(Step::Rest);
        }
        if self.st.add.view == View::Own && self.st.cfg.bar.added.is_empty() {
            self.st.add.view = View::All;
        }
    }
    fn added_changed(&mut self) {
        let all = std::mem::take(&mut self.st.apps);
        self.st.apps = self.st.with_added(all);
        self.windows();
        self.dirty |= topic::APPS | topic::SEARCH | topic::VIEW;
    }
    /// Enter in the search: the first one goes on the bar, or off it.
    pub fn take_first(&mut self) {
        if self.st.draft(Field::Apps).trim().is_empty() {
            return;
        }
        if let Some(id) = self.st.shelves().first().and_then(|s| s.1.first()).map(|i| self.st.apps[*i].id.clone()) {
            let on = !self.st.on_bar(&id);
            self.put_on_bar(&id, on);
        }
    }
    pub fn dropped_on_page(&mut self, files: Vec<String>, text: Option<String>) {
        self.st.add.over = false;
        self.dirty |= topic::VIEW;
        if !files.is_empty() {
            look_at(&self.link, files);
        } else if let Some(t) = text.filter(|t| !t.trim().is_empty()) {
            // Browsers put the title of a page on a second line.
            if !self.add_site(t.lines().next().unwrap_or_default()) {
                self.say(tr("That is no address of a website"), "");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state() -> State {
        let look = os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None };
        let mut st = State::new(Default::default(), look);
        let app = |id: &str, name: &str, target: &str| os::apps::App { id: id.into(), name: name.into(), target: target.into(), ..Default::default() };
        st.apps = vec![app("Notes", "Notes", r"C:\P\notes.exe"), app("Paint", "Paint", "")];
        st
    }
    /// Counts only: what is installed here is nobody's business.
    #[test]
    #[ignore]
    fn a_real_list() {
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        let mut st = state();
        st.apps = os::apps::installed();
        let all = st.apps.len();
        st.apps.extend(os::apps::steam());
        println!("{all} in the Start menu, {} with games", st.apps.len());
        for (v, n) in st.add_views() {
            println!("{v:?}: {n}");
        }
        for (h, v) in st.shelves() {
            println!("{h:?}: {}", v.len());
        }
        if let Ok(p) = std::env::var("SMOOTH_CONFIG") {
            st.cfg = smooth_core::config::Config::load(std::path::Path::new(&p));
            st.tray_seen = os::tray::remembered();
            let own = st.cfg.bar.tray_pins.iter().filter(|k| !k.ends_with(":off")).count();
            println!("{own} pinned next to the tray icons, {} of them stay without running", st.resting().len());
            println!("the voice chat stays: {}", st.resting().iter().any(|k| k.contains("iscord")));
        }
    }
    #[test]
    fn something_installed_is_not_added_a_second_time() {
        let st = state();
        let s = |id: &str, program: &str, file: &str| Shortcut { id: id.into(), program: program.into(), file: file.into() };
        assert_eq!(known(&st.apps, &s(r"C:\p\NOTES.exe", r"C:\p\NOTES.exe", r"C:\p\NOTES.exe")), ("Notes".into(), true));
        assert_eq!(known(&st.apps, &s("Paint", "", r"C:\D\Paint.lnk")), ("Paint".into(), true));
        assert_eq!(known(&st.apps, &s(r"C:\G\run.exe", r"C:\G\run.exe", r"C:\D\Run.lnk")), (r"C:\G\run.exe".into(), false));
        assert_eq!(known(&st.apps, &s("Own.Name", "", r"C:\D\Profile.lnk")), (r"C:\D\Profile.lnk".into(), false), "one with arguments stays a shortcut");
    }
    #[test]
    fn a_pinned_program_keeps_its_place_when_it_ends() {
        let mut st = state();
        let off = ALWAYS.iter().filter_map(|k| k.off).map(String::from);
        st.cfg.bar.tray_pins = off.chain(["app:talk:1", "app:talk:2", "app:gone:1", "app:claude:0", "keep:Paint"].map(String::from)).collect();
        st.cfg.bar.seat_tray();
        let talk = os::apps::App { id: "com.talk.Talk".into(), name: "Talk".into(), target: r"C:\U\Talk\Update.exe".into(), ..Default::default() };
        st.apps.push(talk);
        let app = |id: &str| Seat::App(id.into());
        let claude = crate::here::of_tray("app:claude:0").unwrap().id;
        // Not running, and pinned before anybody wrote down what it is.
        assert_eq!(st.seats(), [app("com.talk.Talk"), app(claude), app("Paint")], "once, and none for what nobody knows");
        let mut icon = os::tray::Icon::default();
        (icon.pin_key, icon.exe) = ("app:talk:1".into(), r"C:\U\Talk\app-1.0.2\Talk.exe".into());
        icon.image = Some(os::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        assert_eq!(st.behind(&st.tray[0]).as_deref(), Some("com.talk.Talk"), "not the folder of this version");
        assert_eq!(st.seats(), [Seat::Icon(0), app(claude), app("Paint")]);
        assert!(st.kept("com.talk.Talk") && st.on_bar("com.talk.Talk") && !st.on_bar("Notes"));
        // One with a name of its own that says nothing: Windows remembers what it was.
        st.cfg.bar.tray_pins.push("guid:00ff".into());
        assert_eq!(st.seats().len(), 3);
        st.tray_seen.push(("guid:00ff".into(), r"C:\P\Notes.exe".into()));
        assert_eq!(st.seats().last(), Some(&app("Notes")));
        st.tray_seen.clear();
        // Ended by force: the icon goes, the place stays, by what was written down even without such a name.
        st.tray.clear();
        st.apps.last_mut().unwrap().name = "Something else".into();
        st.apps.last_mut().unwrap().target.clear();
        assert!(!st.kept("com.talk.Talk"));
        st.cfg.bar.tray_apps.insert("app:talk:1".into(), "com.talk.Talk".into());
        assert!(st.kept("com.talk.Talk"));
        assert_eq!(st.resting(), ["com.talk.Talk", claude, "Paint"]);
    }
    #[test]
    fn added_ones_are_in_the_list_once() {
        let mut st = state();
        st.cfg.bar.added = [(r"C:\G\run.exe".to_string(), "My game".to_string()), ("https://example.com".into(), "Example".into())].into();
        let v = st.with_added(st.apps.clone());
        assert_eq!(v.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Example", "My game", "Notes", "Paint"]);
        assert_eq!(v[1].target, r"C:\G\run.exe", "its windows are found by its program");
        assert_eq!(st.with_added(v.clone()), v);
    }
}
