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

impl State {
    /// Whether an app has a place on the bar. Two of them have theirs next to the tray icons.
    pub fn on_bar(&self, id: &str) -> bool {
        self.pins().iter().any(|p| p == id) || ALWAYS.iter().any(|k| k.id == id && self.cfg.bar.order.contains(&smooth_core::config::Island::Tray) && k.on_bar(&self.cfg.bar.tray_pins))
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
        let kept = ALWAYS.iter().map(|k| k.id).filter(|id| self.on_bar(id)).map(String::from);
        self.pins().iter().cloned().chain(kept).collect()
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
    pub fn put_on_bar(&mut self, id: &str, on: bool) {
        if on == self.st.on_bar(id) {
            return;
        }
        let mut v = self.st.pins().to_vec();
        let kept = ALWAYS.into_iter().find(|k| k.id == id);
        v.retain(|p| p != id);
        if on && kept.is_none() {
            v.push(id.to_string());
        }
        let pins = (v != self.st.pins()).then_some(v);
        self.set(|c| {
            if let Some(off) = kept.and_then(|k| k.off) {
                c.bar.tray_pins.retain(|p| p != off);
                if on {
                    c.bar.seat_tray();
                } else {
                    c.bar.tray_pins.push(off.to_string());
                }
            }
            if on {
                c.bar.hidden_apps.retain(|h| h != id);
            }
            c.bar.pins = pins.or(c.bar.pins.take());
        });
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
            self.put_on_bar(&id, true);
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
        self.st.add.step = s;
        if self.adding() {
            self.set_field(Some(field));
        }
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
    fn added_ones_are_in_the_list_once() {
        let mut st = state();
        st.cfg.bar.added = [(r"C:\G\run.exe".to_string(), "My game".to_string()), ("https://example.com".into(), "Example".into())].into();
        let v = st.with_added(st.apps.clone());
        assert_eq!(v.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Example", "My game", "Notes", "Paint"]);
        assert_eq!(v[1].target, r"C:\G\run.exe", "its windows are found by its program");
        assert_eq!(st.with_added(v.clone()), v);
    }
}
