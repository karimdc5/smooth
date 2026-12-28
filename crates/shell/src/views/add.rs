//! The page for adding apps to the bar: the installed ones as tiles, a click puts one on the bar or takes it off.
//! What is missing can be dropped here or looked for: a program, a folder, a website.
use super::{gem, settings};
use crate::shelf::{Seat, Tile};
use crate::state::*;
use crate::ui::*;
use smooth_core::catalog::{Group, Head, View};
use smooth_core::color::{rgb, Color};
use smooth_core::config::Island;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const SIDE: f32 = 24.0;
const TOP: f32 = 82.0;
const NAV: f32 = 178.0;
/// The two groups on the bar, and how much each icon in them takes.
const CARD: f32 = 84.0;
const SLOT: f32 = 38.0;
const FIELD: f32 = 42.0;
const FOOT: f32 = 60.0;
const HEAD: f32 = 32.0;
const CELL: f32 = 104.0;
const GAP: f32 = 8.0;
/// No tile is narrower than this.
const NARROW: f32 = 104.0;
const ICON: f32 = 40.0;
/// Room at the sides of what scrolls, for the edges of the glass.
const EDGE: f32 = 4.0;

const TALL: f32 = settings::H + 70.0;

const TINT: Color = rgb(0x7aa2f7);

pub fn size(ctx: Ctx) -> (f32, f32) {
    (settings::W.min(ctx.w - 24.0), TALL.min(ctx.h - 90.0))
}

fn view(v: View) -> (char, &'static str) {
    match v {
        View::All => (g::APPS, tr("All")),
        View::Used => (g::CLOCK, tr("Most used")),
        View::Own => (g::ADD, tr("Added by you")),
        View::Of(Group::Browsers) => (g::GLOBE, tr("Browsers")),
        View::Of(Group::Chat) => (g::CHAT, tr("Chat")),
        View::Of(Group::Media) => (g::HEADPHONES, tr("Music and video")),
        View::Of(Group::Games) => (g::GAME, tr("Games")),
        View::Of(Group::Work) => (g::FILE, tr("Work")),
        View::Of(Group::Creative) => (g::BRUSH, tr("Creative")),
        View::Of(Group::Tools) => (g::SETTINGS, tr("Tools")),
    }
}
/// `None` is for what runs in the background.
fn heading(h: Option<Head>) -> Option<&'static str> {
    match h {
        None => Some(tr("Running in the background")),
        Some(Head::None) => None,
        Some(Head::Popular) => Some(tr("Popular")),
        Some(Head::Rest) => Some(tr("Everything else")),
        Some(Head::Windows) => Some(tr("Small Windows tools")),
    }
}
fn columns(w: f32) -> usize {
    (((w + GAP) / (NARROW + GAP)) as usize).max(1)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let all = ui.p.area();
    gem::sheet(ui.p, all, 28.0);
    gem::rim(ui.p, all, 28.0);
    let mut a = all.inset(SIDE, 0.0);
    a.cut_bottom(SIDE - 4.0);

    let mut top = a.cut_top(TOP);
    let done = top.cut_right(100.0).center(100.0, 38.0);
    ui.button(done, None, tr("Done"), Kind::Primary, Act::Close);
    gem::light(ui.p, done, 14.0);
    gem::tile(ui, top.cut_left(40.0).center(40.0, 40.0), TINT, g::APPS);
    top.cut_left(14.0);
    ui.text(tr("Add apps"), rect(top.x, top.y + 17.0, top.w, 28.0), 21.0, 600, c.text);
    ui.text(tr("Pick a group, then click the apps you want in it."), rect(top.x, top.y + 45.0, top.w - 12.0, 19.0), 13.0, 400, c.dim);

    // As they are on the bar, from left to right.
    let at = |i: Island| st.cfg.bar.order.iter().position(|x| *x == i).unwrap_or(usize::MAX);
    let first = at(Island::Tray) < at(Island::Apps);
    for (r, tray) in a.cut_top(CARD).columns(2, 12.0).into_iter().zip([first, !first]) {
        group(ui, r, tray);
    }
    a.cut_top(16.0);

    let mut nav = a.cut_left(NAV);
    a.cut_left(20.0);
    let looking = !st.draft(Field::Apps).trim().is_empty();
    for (v, n) in st.add_views() {
        let r = nav.cut_top(37.0).inset(0.0, 1.5);
        let on = v == st.add.view && !looking;
        let (glyph, name) = view(v);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::AddView(v)).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(glyph, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(10.0);
        ui.right(&n.to_string(), q.cut_right(26.0), 11.5, 400, c.faint);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
    }

    ui.field(a.cut_top(FIELD), Field::Apps, tr("Search your apps"), Some(g::SEARCH), 14.5);
    foot(ui, a.cut_bottom(FOOT));
    a.cut_bottom(10.0);

    let shelves = st.tiles();
    // A heading brings its own space.
    a.cut_top(if shelves.first().is_some_and(|s| heading(s.0).is_some()) { 6.0 } else { 14.0 });
    if shelves.is_empty() {
        let (title, sub) = if st.apps.is_empty() { (tr("Looking for your apps"), "") } else { (tr("Nothing found"), tr("You can add it yourself, right below")) };
        return ui.empty(a, g::SEARCH, title, sub);
    }
    let n = columns(a.w);
    let total = shelves.iter().map(|(h, v)| if heading(*h).is_some() { HEAD } else { 0.0 } + v.len().div_ceil(n) as f32 * (CELL + GAP)).sum::<f32>();
    ui.out.body = Some((a.inset(-EDGE, 0.0), total + 2.0));
}

/// One of the two groups with what is in it now. The open one gives up an app when it is clicked, the other one is opened.
fn group(ui: &mut Ui, r: Rect, tray: bool) {
    let (st, c) = (ui.st, ui.c);
    let on = st.add.tray == tray;
    let name = if tray { tr("Tray icons") } else { tr("App icons") };
    ui.p.fill(r, 18.0, if on { c.accent.alpha(0.14) } else { c.well });
    ui.p.stroke(r, 18.0, if on { 1.5 } else { 1.0 }, if on { c.accent } else { c.line });
    ui.spot(r, name, 18.0, Act::AddBeside(tray)).role = Role::Radio(on);
    let all: Vec<Seat> = if tray { st.seats() } else { st.pins().iter().map(|p| Seat::App(p.clone())).collect() };
    let mut a = r.inset(15.0, 0.0);
    let mut top = a.cut_top(36.0);
    top.cut_top(6.0);
    ui.right(&all.len().to_string(), top.cut_right(30.0), 12.0, 400, c.faint);
    ui.text(name, top, 13.0, 600, if on { c.text } else { c.dim });
    if all.is_empty() {
        return ui.text(tr("Nothing here yet"), a.cut_top(36.0), 12.5, 400, c.faint);
    }
    let room = ((a.w + SLOT - 30.0) / SLOT) as usize;
    let shown = if all.len() > room { room - 1 } else { all.len() };
    for s in &all[..shown] {
        let q = a.cut_left(SLOT);
        let q = rect(q.x, q.y + 4.0, 30.0, 30.0);
        let (name, act) = match s {
            Seat::Icon(i) => (st.tray_name(*i), st.icon_seat(*i).1),
            Seat::App(id) if tray => (st.seat_name(id), Act::Keep(id.clone(), false)),
            Seat::App(id) => (st.app_name(id), Act::Unpin(id.clone())),
        };
        match s {
            _ if !tray => app_of(ui, s, q.center(27.0, 27.0)),
            Seat::Icon(i) => {
                let tint = crate::here::of_tray(&st.tray[*i].pin_key).map_or(gem::CLEAR, |k| k.tint);
                gem::set(ui, q, gem::TRAY, tint, |ui, r| ui.picture(&IconRef::File(format!("tray:{i}")), r));
            }
            Seat::App(id) => {
                let tint = crate::here::by_id(id).map_or(gem::CLEAR, |k| k.tint);
                gem::set(ui, q, gem::APP, tint, |ui, r| picture(ui, id, r));
            }
        }
        if on {
            let b = rect(q.right() - 9.0, q.y - 4.0, 13.0, 13.0);
            ui.p.circle(b.cx(), b.cy(), 6.5, c.solid);
            ui.p.icon(g::CLOSE, b, 6.5, c.text);
            let label = format!("{name}: {}", tr("Take off the bar"));
            ui.spot(q.inset(-3.0, -3.0), &label, 11.0, act).tip = Some(label.clone());
        }
    }
    if shown < all.len() {
        ui.text(&format!("+{}", all.len() - shown), rect(a.x + 2.0, a.y + 4.0, 34.0, 30.0), 12.0, 600, c.dim);
    }
}
fn app_of(ui: &mut Ui, s: &Seat, r: Rect) {
    if let Seat::App(id) = s {
        picture(ui, id, r);
    }
}

/// Where whatever is not in the list comes in.
fn foot(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(r, 18.0, if st.add.over { c.accent.alpha(0.18) } else { c.well });
    ui.p.stroke(r, 18.0, 1.0, if st.add.over { c.accent } else { c.line });
    let mut a = r.inset(12.0, 0.0);
    match &st.add.step {
        Step::Rest => {
            for (glyph, name, act) in [(g::GLOBE, tr("Website"), Act::AddSite), (g::FOLDER, tr("Folder"), Act::AddPlace(true)), (g::APPS, tr("Program"), Act::AddPlace(false))] {
                let w = ui.p.measure(name, 13.0, 600).ceil() + 48.0;
                let q = a.cut_right(w).center(w, 36.0);
                ui.button(q, Some(glyph), name, Kind::Normal, act);
                a.cut_right(7.0);
            }
            a.cut_left(4.0);
            ui.p.icon(g::DOWNLOAD, a.cut_left(18.0), 16.0, if st.add.over { c.accent } else { c.dim });
            a.cut_left(11.0);
            ui.text(tr("Something missing?"), rect(a.x, r.cy() - 18.0, a.w, 18.0), 13.0, 600, c.text);
            ui.text(tr("Drop it here, or find it"), rect(a.x, r.cy(), a.w, 17.0), 12.0, 400, c.dim);
        }
        Step::Site => {
            ui.icon_button(a.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Cancel"), Act::AddRest);
            a.cut_right(6.0);
            ui.button(a.cut_right(84.0).center(84.0, 36.0), None, tr("Add"), Kind::Primary, Act::Submit(Field::Site));
            a.cut_right(8.0);
            ui.field(a.center(a.w, 38.0), Field::Site, tr("Address of the website"), Some(g::GLOBE), 14.0);
        }
        Step::Name(id) => {
            ui.button(a.cut_right(84.0).center(84.0, 36.0), None, tr("Save"), Kind::Primary, Act::Submit(Field::AppName));
            a.cut_right(8.0);
            picture(ui, id, a.cut_left(34.0).center(32.0, 32.0));
            a.cut_left(10.0);
            ui.field(a.center(a.w, 38.0), Field::AppName, tr("What to call it"), Some(g::EDIT), 14.0);
        }
    }
}

/// The icon of an app. A website goes by its first letter: nothing is asked for on the internet.
fn picture(ui: &mut Ui, id: &str, r: Rect) {
    if id.starts_with("http") && !ui.st.cfg.bar.icons.contains_key(id) {
        gem::tinted(ui.p, r, r.h * 0.3, TINT);
        let letter: String = ui.st.app_name(id).chars().next().unwrap_or('?').to_uppercase().collect();
        ui.center(&letter, r, r.h * 0.48, 600, gem::ink(TINT, ui.c.dark));
        return;
    }
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |k| k.as_str());
    ui.picture(&IconRef::App(key.into()), r);
}

pub fn body(ui: &mut Ui) {
    let st = ui.st;
    let mut a = ui.p.area().inset(EDGE, 0.0);
    let n = columns(a.w);
    for (h, list) in st.tiles() {
        if let Some(t) = heading(h) {
            ui.text(t, a.cut_top(HEAD).inset(4.0, 0.0), 12.5, 600, ui.c.dim);
        }
        for row in list.chunks(n) {
            let line = a.cut_top(CELL);
            a.cut_top(GAP);
            for (t, r) in row.iter().zip(line.columns(n, GAP)) {
                match t {
                    Tile::App(i) => cell(ui, &st.apps[*i], r),
                    Tile::Icon(i) => icon(ui, *i, r),
                }
            }
        }
    }
}

fn cell(ui: &mut Ui, app: &smooth_platform::apps::App, r: Rect) {
    let st = ui.st;
    let on = st.chosen(&app.id);
    let alt = Act::Open(What::Menu(if st.cfg.bar.added.contains_key(&app.id) { Menu::Added(app.id.clone()) } else { Menu::StartApp(app.id.clone()) }));
    tile(ui, r, &app.name, on, Act::OnBar(app.id.clone(), !on), alt, |ui, r| picture(ui, &app.id, r));
}
/// Something that runs in the background, by its own icon.
fn icon(ui: &mut Ui, i: usize, r: Rect) {
    let (on, act) = ui.st.icon_seat(i);
    let name = ui.st.tray_name(i);
    tile(ui, r, &name, on, act, Act::None, |ui, r| logo(ui, i, r));
}
/// The real logo of the app a tray icon belongs to, so that one finds it whatever the app has put on that icon at the
/// moment. If there is something on it, such as a call or a message, a small light has its colour.
fn logo(ui: &mut Ui, i: usize, r: Rect) {
    let st = ui.st;
    let Some(b) = st.behind(&st.tray[i]).and_then(|k| st.icon(&k)) else {
        // They are made for the bar, and get rough when they are large.
        return ui.picture(&IconRef::File(format!("tray:{i}")), r.center(24.0, 24.0));
    };
    ui.p.image_fit(&b, r, 1.0);
    if let Some(s) = st.tray[i].image.as_ref().and_then(|p| smooth_core::color::signal(&b.bgra, &p.bgra)) {
        let (x, y) = (r.right() - 4.0, r.bottom() - 4.0);
        ui.p.circle(x, y, 7.0, ui.c.solid);
        ui.p.circle(x, y, 5.0, smooth_core::color::vivid(s));
    }
}
fn tile(ui: &mut Ui, r: Rect, name: &str, on: bool, act: Act, alt: Act, picture: impl FnOnce(&mut Ui, Rect)) {
    let c = ui.c;
    let long = ui.p.measure(name, 12.0, 400) > r.w - 12.0;
    let s = ui.spot(r, name, 18.0, act);
    s.role = Role::Toggle(on);
    s.alt = alt;
    if long {
        s.tip = Some(name.into());
    }
    if !ui.p.sees(r) {
        return;
    }
    gem::tinted(ui.p, r, 18.0, if on { c.accent } else { gem::CLEAR.alpha(1.0) });
    picture(ui, rect(r.cx() - ICON / 2.0, r.y + 18.0, ICON, ICON));
    ui.center(name, rect(r.x + 6.0, r.y + 70.0, r.w - 12.0, 20.0), 12.0, if on { 600 } else { 400 }, c.text);
    if on {
        let b = rect(r.right() - 25.0, r.y + 7.0, 18.0, 18.0);
        ui.p.fill(b, 9.0, c.accent);
        ui.p.icon(g::CHECK, b, 10.0, c.on_accent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_word_of_it_is_in_polish_too() {
        let parts = [View::All, View::Used, View::Own].into_iter().chain(Group::ALL.map(View::Of)).map(|v| view(v).1);
        let heads = [None, Some(Head::Popular), Some(Head::Rest), Some(Head::Windows)].into_iter().filter_map(heading);
        let own = [
            "Add apps",
            "Done",
            "Pick a group, then click the apps you want in it.",
            "Search your apps",
            "Looking for your apps",
            "Nothing found",
            "You can add it yourself, right below",
            "Website",
            "Folder",
            "Program",
            "Something missing?",
            "Drop it here, or find it",
            "Cancel",
            "Add",
            "Address of the website",
            "Save",
            "What to call it",
            "Rename",
            "Remove from the list",
            "That is no address of a website",
            "Programs and shortcuts",
            "All files",
            "Choose which apps are on the bar",
            "App icons",
            "Tray icons",
            "Nothing here yet",
            "Take off the bar",
            "Keep next to the tray icons",
            "Take away from the tray icons",
        ];
        let missing: Vec<_> = own.into_iter().chain(parts).chain(heads).filter(|t| !smooth_core::i18n::known(t)).collect();
        assert!(missing.is_empty(), "{missing:#?}");
    }
}
