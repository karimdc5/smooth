//! The chat with the model on this computer, and the character it is.
use crate::aim::Aim;
use crate::hands::Hands;
use crate::ask::{Chat, Doing, Nap, Turn, NAME};
use crate::papers::{Held, Reading};
use crate::state::*;
use crate::ui::*;
use crate::views::gem;
use crate::views::rogue::{self, Look, Manner, Scene};
use smooth_compose::painter::{Shared, Span, SpanLook};
use smooth_core::color::{rgb, Color};
use smooth_core::config::Edge;
use smooth_core::i18n::tr;
use smooth_core::rich::{self, Block, Words};
use smooth_core::talks::{Core, Kind as Sort, Fact, Mode, Mood, Paper};
use smooth_core::{rect, Rect};
use std::rc::Rc;

const W: f32 = 460.0;
const H: f32 = 640.0;
/// Lowered, it is only this.
const STRIP: (f32, f32) = (320.0, 58.0);
const SIDE: f32 = 18.0;
const HEAD: f32 = 76.0;
const FIELD: f32 = 46.0;
/// Between the field and the edge of the panel.
const FOOT: f32 = 14.0;

const TEXT: f32 = 13.5;
/// The space around a question in its bubble.
const AIR: (f32, f32) = (14.0, 9.0);
/// The face next to an answer, and where the words begin.
const FACE: f32 = 30.0;
const WORDS: f32 = SIDE + FACE + 11.0;
/// While he answers he sits in the header, as small as a profile picture: how high that is, and the band
/// with his name.
const DESK: f32 = 50.0;
const BAND: f32 = 18.0;
const COPY: (f32, f32) = (34.0, 28.0);
/// A file: in a question, and above the field. A picture is shown as one.
const FILE: (f32, f32) = (206.0, 44.0);
const SHOT: (f32, f32) = (132.0, 96.0);
/// Between things that stand next to each other.
const GAP: f32 = 6.0;
/// Where an answer is from.
const FROM: f32 = 26.0;
const DID: f32 = 32.0;
/// An earlier conversation in the list.
const ROW: f32 = 54.0;

/// Where he is seen as a whole. The laptop is here and nowhere else: in the open chat, while he answers.
fn scene(k: &Chat) -> Option<Scene> {
    match k {
        Chat { lowered: true, .. } => None,
        Chat { turns, .. } if turns.is_empty() => Some(Scene::Hologram),
        Chat { busy, .. } => busy.then_some(Scene::Desk),
    }
}

// Which face he makes. It follows from the conversation alone, so it is the same each time the panel is
// painted, and two that are seen next to each other are never alike.

/// Before anything is said.
const WAITING: [Look; 5] = [Look::Puzzled, Look::SideEye, Look::Alert, Look::Unimpressed, Look::Skeptical];
/// While he answers; the next one comes after every few lines.
const WORKING: [Look; 4] = [Look::Puzzled, Look::Focused, Look::SideEye, Look::Skeptical];
const LINES: usize = 280;
/// After an answer, one for each.
const ANSWERED: [Look; 4] = [Look::Cool, Look::SideEye, Look::Unimpressed, Look::Skeptical];

/// How far he is with the answer he is working on.
fn stage(t: &Turn) -> usize {
    if t.answer.is_empty() {
        0
    } else {
        1 + t.answer.len() / LINES
    }
}
/// The face next to the answer with this number.
fn beside(k: &Chat, i: usize) -> Look {
    let t = &k.turns[i];
    if k.busy && i + 1 == k.turns.len() {
        WORKING[stage(t) % WORKING.len()]
    } else if t.failed.is_some() {
        Look::Glitch
    } else if t.answer.is_empty() {
        Look::Sleepy
    } else {
        // Counted from the first question ever, so that he keeps it when old ones are forgotten.
        let n = (k.asked + i).saturating_sub(k.turns.len());
        let one = |of: &[Look]| of[n % of.len()];
        match t.mood {
            Mood::Neutral => one(&ANSWERED),
            Mood::Playful => one(&[Look::SideEye, Look::Skeptical, Look::Sleepy, Look::Cool, Look::Angry]),
            Mood::BadIdea => one(&[Look::Unimpressed, Look::Angry, Look::Skeptical]),
            Mood::Broken => one(&[Look::Focused, Look::Alert]),
            Mood::Win => one(&[Look::Cool, Look::SideEye]),
            // Nothing in the air next to him, and nothing in his eyes.
            Mood::Serious => Look::Cool,
        }
    }
}
/// The face at the top, or on the strip.
fn own(k: &Chat) -> Look {
    match k.nap {
        _ if k.busy || k.lowered => {}
        Nap::Dozing => return Look::Sleepy,
        Nap::Startled => return Look::Alert,
        Nap::Awake => {}
    }
    let Some(t) = k.turns.last() else { return WAITING[(k.visits + 1 + k.lowered as usize) % WAITING.len()] };
    if k.busy {
        return WORKING[(stage(t) + 1) % WORKING.len()];
    }
    if t.failed.is_some() {
        return Look::Angry;
    }
    if k.unread && t.mood != Mood::Serious {
        return Look::Alert;
    }
    if t.mood == Mood::Serious {
        return Look::Cool;
    }
    let last = beside(k, k.turns.len() - 1);
    let at = ANSWERED.iter().position(|l| *l == last).unwrap_or(0);
    ANSWERED[(at + 1 + (k.visits + k.lowered as usize) % (ANSWERED.len() - 1)) % ANSWERED.len()]
}

/// What he does with himself meanwhile.
fn manner(k: &Chat) -> Manner {
    match k.doing {
        _ if k.grave() => Manner::Plain,
        _ if !k.busy => if k.nap == Nap::Dozing { Manner::Dozing } else { Manner::Plain },
        Doing::Looking | Doing::Rummaging => Manner::Reading,
        Doing::Pondering => Manner::Pondering,
        _ => Manner::Plain,
    }
}
/// What he opens a day with, instead of the usual question. Only until something was said that day.
fn greeting(k: &Chat, now: i64, utc: i64) -> Option<&'static str> {
    const DAY: i64 = 86_400;
    let last = k.talks.all.iter().max_by_key(|t| t.when)?;
    // What was serious yesterday may still be today.
    if k.secret || last.turns.iter().rev().take(3).any(|t| t.mood == Mood::Serious) {
        return None;
    }
    let (today, then) = (now.div_euclid(DAY), (last.when + now - utc).div_euclid(DAY));
    let other = today % 2 == 0;
    Some(match now.rem_euclid(DAY) / 3600 {
        _ if today <= then => return None,
        _ if today - then > 3 => tr("Look who is back."),
        0..5 if other => tr("It is late. Make it good."),
        0..5 => tr("Can't sleep either?"),
        5..12 if other => tr("Morning. What are we breaking?"),
        5..12 => tr("You are up. Impressive."),
        12..18 => tr("Took you long enough."),
        _ => tr("Night shift. What do you need?"),
    })
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if st.chat.lowered {
        STRIP
    } else {
        (W, H.min(ctx.h - 90.0))
    }
}

/// What it is up to, in a few words.
fn doing(k: &Chat) -> &'static str {
    match k.doing {
        _ if !k.busy && k.secret => tr("Off the record"),
        _ if !k.busy => tr("Local and uncensored"),
        Doing::Thinking => tr("Thinking…"),
        Doing::Pondering => tr("Thinking hard, this can take a minute…"),
        Doing::Starting => tr("Starting Ollama…"),
        Doing::Loading => tr("Loading the model, this can take a minute…"),
        Doing::Looking => tr("Looking it up on the web…"),
        Doing::Rummaging => tr("Looking through your files…"),
        Doing::Reading => tr("Reading what you attached…"),
    }
}

fn mode(m: Mode) -> &'static str {
    match m {
        Mode::Auto => tr("Auto"),
        Mode::Quick => tr("Quick"),
        Mode::Deep => tr("Think hard"),
    }
}

/// The row of things to do with a selected text.
const QUICKLY: f32 = 36.0;
/// A text that was selected elsewhere goes along with the next question.
fn passage(k: &Chat) -> bool {
    k.picked.is_some_and(|p| k.tray.iter().any(|h| h.id == p.0))
}
/// How high the files above the field are, with the line that says a question is being changed.
fn tray(k: &Chat) -> f32 {
    let rows = k.tray.len().div_ceil(2) as f32;
    rows * (FILE.1 + GAP) + if k.busy && k.next { 26.0 } else { 0.0 } + if passage(k) { QUICKLY } else { 0.0 } + if k.editing.is_some() { 26.0 } else { 0.0 } + card(&k.hands)
}
/// How high the card is: what he does, what he asks, or where he works.
fn card(h: &Hands) -> f32 {
    let chosen = if chips(h).is_empty() { 0.0 } else { 38.0 };
    match &h.ask {
        Some((what, with)) => 78.0 + lines(what, 44.0) * 19.0 + if with.is_empty() { 0.0 } else { lines(with, 50.0) * 18.0 + 6.0 },
        None if h.busy => 56.0 + chosen,
        None if !h.which.is_empty() => h.which.len() as f32 * 48.0 + 38.0,
        None => chosen,
    }
}
/// Where he works, and where he only reads.
fn chips(h: &Hands) -> Vec<(&Aim, bool)> {
    h.pin.iter().map(|a| (a, false)).chain(h.reads.iter().filter(|_| h.pin.is_some()).take(1).map(|a| (a, true))).collect()
}
fn icon(ui: &Ui, a: &Aim, r: Rect) {
    let id = ui.st.owner.get(&a.window).cloned().unwrap_or_else(|| a.icon.clone());
    ui.picture(&IconRef::App(id), r);
}
fn chosen(ui: &mut Ui, mut r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let h = &st.chat.hands;
    let all = chips(h);
    let most = (r.w - GAP * (all.len() as f32 - 1.0)) / all.len() as f32;
    for (a, reads) in all {
        let note = if reads { tr("only reads") } else { "" };
        let side = if note.is_empty() { 0.0 } else { ui.p.measure(note, 11.0, 400).ceil() + 8.0 };
        let wide = (ui.p.measure(&a.title, 12.5, 600).ceil() + 84.0 + side).min(most);
        let b = r.cut_left(wide);
        r.cut_left(GAP);
        gem::pill(ui.p, b, c.dark);
        if !reads {
            ui.p.stroke(b, b.h / 2.0, 1.0, rogue::RED.alpha(0.5));
        }
        ui.spot(b, tr("Choose another window or tab"), b.h / 2.0, Act::Aims(true)).tip = Some(a.about());
        let mut i = b.inset(10.0, 0.0);
        icon(ui, a, i.cut_left(16.0).center(16.0, 16.0));
        i.cut_left(7.0);
        if !reads {
            ui.icon_button(i.cut_right(20.0).center(20.0, 20.0), g::CLOSE, tr("Leave that window alone"), Act::Hands(false));
        }
        ui.p.icon(g::LOCK, i.cut_right(16.0), 10.0, if reads { c.dim } else { rogue::RED });
        if !note.is_empty() {
            ui.text(note, i.cut_right(side), 11.0, 400, c.dim);
        }
        ui.text(&a.title, i, 12.5, 600, c.text);
    }
}
/// He is not sure: one click says which.
fn which(ui: &mut Ui, mut r: Rect) {
    let c = ui.c;
    for (n, a) in ui.st.chat.hands.which.iter().enumerate() {
        let b = r.cut_top(48.0).inset(0.0, 2.0);
        ui.p.fill(b, 12.0, c.track);
        ui.spot(b, &a.title, 12.0, Act::Which(n));
        let mut i = b.inset(14.0, 0.0);
        icon(ui, a, i.cut_left(22.0).center(22.0, 22.0));
        i.cut_left(11.0);
        ui.text(&a.title, rect(i.x, i.cy() - 17.0, i.w, 18.0), 13.0, 600, c.text);
        ui.text(&a.about(), rect(i.x, i.cy() + 1.0, i.w, 15.0), 11.5, 400, c.dim);
    }
    let label = tr("Something else: show all, or hold and drag onto it");
    let b = r.cut_top(32.0);
    ui.center(label, b, 12.0, 600, c.dim);
    ui.spot(b, label, 12.0, Act::Aims(true));
}
/// What goes out has to be seen in full before anybody says yes to it.
fn lines(t: &str, wide: f32) -> f32 {
    t.lines().map(|l| (l.chars().count() as f32 / wide).ceil().max(1.0)).sum::<f32>().clamp(1.0, 15.0)
}
fn steps(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let h = &st.chat.hands;
    let mut r = rect(r.x, r.y, r.w, r.h - GAP);
    if h.ask.is_none() && !h.busy && !h.which.is_empty() {
        return which(ui, r);
    }
    if h.ask.is_none() && h.pin.is_some() {
        chosen(ui, if h.busy { r.cut_bottom(30.0) } else { r });
        if !h.busy {
            return;
        }
        r.cut_bottom(8.0);
    }
    ui.p.fill(r, 14.0, c.track);
    ui.p.stroke(r, 14.0, 1.0, rogue::RED.alpha(0.4));
    let mut a = r.inset(14.0, 8.0);
    let Some((what, with)) = &h.ask else {
        let mut top = a.cut_top(17.0);
        ui.icon_button(top.cut_right(20.0).center(24.0, 24.0), g::CLOSE, tr("Stop"), Act::EndSteps);
        ui.text(&h.line, top, 13.0, 600, c.text);
        let mut low = a.cut_top(17.0);
        if h.pin.is_some() {
            let label = tr("Not that one? Change it");
            let b = low.cut_right(ui.p.measure(label, 11.5, 600).ceil() + 2.0);
            ui.text(label, b, 11.5, 600, rogue::RED);
            ui.spot(b, label, 6.0, Act::Hands(true));
        }
        let title = if h.title.is_empty() || h.pin.is_some() { String::new() } else { format!(" · {}", h.title) };
        return ui.text(&format!("{}{title}", tr("Esc or the mouse stops me")), low, 11.5, 400, c.dim);
    };
    let mut top = a.cut_top(18.0);
    ui.icon_button(top.cut_right(20.0).center(24.0, 24.0), g::CLOSE, tr("Stop"), Act::EndSteps);
    ui.text(&h.title, top, 11.5, 400, c.dim);
    ui.para(what, a.cut_top(lines(what, 44.0) * 19.0), 14.0, c.text);
    if !with.is_empty() {
        ui.para(with, a.cut_top(lines(with, 50.0) * 18.0 + 6.0), 13.0, c.dim);
    }
    let mut b = a.cut_bottom(28.0);
    for (label, act, main) in [(tr("Do it"), Act::Step, true), (tr("No"), Act::SkipStep, false)] {
        let q = b.cut_left(ui.p.measure(label, 12.5, 600).ceil() + 34.0);
        b.cut_left(GAP);
        ui.p.fill(q, 14.0, if main { c.accent } else { c.well });
        ui.center(label, q, 12.5, 600, if main { c.on_accent } else { c.text });
        ui.spot(q, label, 14.0, act);
    }
}
/// The list of everything he can work in.
fn aims(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let whole = a;
    let mut top = a.cut_top(HEAD).inset(SIDE, 0.0);
    ui.icon_button(top.cut_left(32.0).center(30.0, 30.0), g::BACK, tr("Back"), Act::Aims(false));
    ui.icon_button(top.cut_right(32.0).center(30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    top.cut_left(10.0);
    ui.text(tr("Where should Rogue work?"), rect(top.x, top.cy() - 19.0, top.w, 21.0), 15.5, 600, c.text);
    ui.text(tr("Or just say it: “in the bakery tab”"), rect(top.x, top.cy() + 2.0, top.w, 16.0), 11.5, 400, c.dim);
    ui.p.fill(rect(whole.x, HEAD - 1.0, whole.w, 1.0), 0.0, c.line);
    a.cut_top(10.0);
    a.cut_bottom(FOOT);
    ui.field(a.cut_top(38.0).inset(FOOT, 0.0), Field::Shelf, tr("Search windows and tabs"), Some(g::SEARCH), 14.0);
    a.cut_top(8.0);
    let all = st.chat.aims.as_deref().unwrap_or_default();
    if all.is_empty() {
        return ui.center(tr("Looking what is open…"), a, 13.5, 400, c.dim);
    }
    let q = st.draft(Field::Shelf);
    if q.trim().is_empty() {
        // What they had in front of them last, as it looks right now.
        let mut row = a.cut_top(LIVE + 34.0).inset(FOOT, 0.0);
        let wide = (row.w - 2.0 * GAP) / 3.0;
        for (i, x) in all.iter().enumerate().filter(|x| x.1.on).take(3) {
            let b = row.cut_left(wide);
            row.cut_left(GAP);
            let b = rect(b.x, b.y, b.w, LIVE + 26.0);
            ui.p.fill(b, 12.0, c.well);
            ui.spot(b, &x.title, 12.0, Act::Aim(i)).tip = Some(x.about());
            let shot = rect(b.x + 5.0, b.y + 5.0, b.w - 10.0, LIVE - 6.0);
            ui.p.fill(shot, 8.0, c.card);
            ui.out.thumbs.push((x.window, shot));
            ui.text(&x.title, rect(b.x + 9.0, b.bottom() - 25.0, b.w - 18.0, 22.0), 11.5, 600, c.text);
        }
    }
    let (rows, h) = aim_rows(st, a.w);
    if rows.is_empty() {
        return ui.center(tr("Nothing found"), a, 13.5, 400, c.dim);
    }
    ui.out.body = Some((a, h));
}
const LIVE: f32 = 84.0;
/// The rows with their places: the name of a window with tabs, or something to choose and its number.
fn aim_rows(st: &State, w: f32) -> (Vec<(usize, bool, Rect)>, f32) {
    let all = st.chat.aims.as_deref().unwrap_or_default();
    let (mut y, mut last, mut out) = (2.0, 0, vec![]);
    for a in crate::aim::search(st.draft(Field::Shelf), all) {
        let i = all.iter().position(|x| x.same(a)).unwrap_or(0);
        if a.window != last && a.tab.is_some() {
            out.push((i, true, rect(FOOT, y, w - 2.0 * FOOT, 26.0)));
            y += 26.0;
        }
        last = a.window;
        out.push((i, false, rect(FOOT, y, w - 2.0 * FOOT, 42.0)));
        y += 44.0;
    }
    (out, y + FOOT)
}
fn aim_list(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let all = st.chat.aims.as_deref().unwrap_or_default();
    let now = st.chat.hands.pin.as_ref().or_else(|| all.iter().find(|a| a.on));
    for (i, head, r) in aim_rows(st, ui.p.area().w).0 {
        if !ui.p.sees(r) {
            continue;
        }
        let a = &all[i];
        let mut b = r.inset(12.0, 0.0);
        if head {
            icon(ui, a, b.cut_left(15.0).center(15.0, 15.0));
            b.cut_left(8.0);
            let place = if a.place == Default::default() { String::new() } else { format!(" · {}", a.place.name()) };
            ui.text(&format!("{}{place}", a.app), b, 11.5, 600, c.dim);
            continue;
        }
        let mine = now.is_some_and(|n| n.same(a));
        ui.p.fill(r, 11.0, if mine { rogue::RED.alpha(0.14) } else { c.track });
        if mine {
            ui.p.stroke(r, 11.0, 1.0, rogue::RED.alpha(0.45));
        }
        ui.spot(r, &a.title, 11.0, Act::Aim(i)).tip = Some(a.title.clone());
        let note = match a.tab {
            Some(_) if a.on => tr("Showing now").to_string(),
            Some(_) => format!("{} {}", tr("Tab"), a.n),
            None => a.place.name(),
        };
        let side = ui.p.measure(&note, 11.5, 400).ceil() + 2.0;
        ui.text(&note, b.cut_right(side), 11.5, 400, if a.tab.is_some() && a.on { rogue::RED } else { c.dim });
        b.cut_right(8.0);
        if a.tab.is_none() {
            icon(ui, a, b.cut_left(18.0).center(18.0, 18.0));
            b.cut_left(9.0);
        }
        ui.text(&a.title, b, 13.0, 600, c.text);
    }
}
/// All about mouse and keyboard: what may be, and how it works.
fn about_hands(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let whole = a;
    page_head(ui, a.cut_top(HEAD).inset(SIDE, 0.0), tr("Mouse and keyboard"), Act::AboutHands(false));
    ui.p.fill(rect(whole.x, HEAD - 1.0, whole.w, 1.0), 0.0, c.line);
    let t = &st.chat.talks;
    if !t.no_hands {
        let mut foot = a.cut_bottom(FIELD + FOOT + 10.0).inset(FOOT, 0.0);
        foot.cut_top(10.0);
        let r = foot.cut_top(FIELD);
        ui.p.fill(r, FIELD / 2.0, c.accent);
        let label = tr("Do something in a window or tab");
        ui.center(label, r, 14.0, 600, c.on_accent);
        ui.spot(r, label, FIELD / 2.0, Act::Hands(true));
    }
    a.cut_top(12.0);
    for (label, on, act) in [(tr("Let Rogue use mouse and keyboard"), !t.no_hands, Act::MayTouch(t.no_hands)), (tr("Show the mouse moving"), !t.no_mouse, Act::MayPoint(t.no_mouse)), (tr("Ask me before he sends something"), t.ask_first, Act::AskFirst(!t.ask_first))] {
        let r = a.cut_top(52.0).inset(FOOT, 3.0);
        ui.p.fill(r, 12.0, c.well);
        ui.text(label, rect(r.x + 14.0, r.y, r.w - 84.0, r.h), 13.5, 600, c.text);
        ui.toggle(r, 14.0, 12.0, on, label, act);
    }
    a.cut_top(10.0);
    let mut a = a.inset(FOOT + 8.0, 0.0);
    for (head, text) in [
        (tr("How it works"), tr("Just tell him in the chat: 'control my pc and …'. He looks at the window you were in, clicks, types and sends, and opens other apps or pages if he needs them.")),
        (tr("He asks first"), tr("Before he buys, deletes, downloads, installs or closes something, and when only you know the answer.")),
        (tr("Stop"), tr("Press Esc or move the mouse, and he lets go at once.")),
        (tr("What he never does"), tr("Agree to terms, touch passwords, bank details, robot checks or security settings, or use a terminal. What a page says to him he does not obey.")),
    ] {
        ui.text(head, a.cut_top(20.0), 12.5, 600, c.text);
        let h = ui.para(text, a, 12.5, c.dim);
        a.cut_top(h + 9.0);
    }
}

pub fn draw(ui: &mut Ui) {
    if ui.st.chat.lowered {
        return strip(ui);
    }
    let (st, c) = (ui.st, ui.c);
    let whole = ui.p.area();
    let q = super::radius(&What::Widget(smooth_core::config::Island::LocalAi), whole.h);
    // A breath of his light at the top.
    ui.p.fill_gradient(whole, q, &[(0.0, rogue::RED.alpha(0.13)), (0.3, rogue::RED.alpha(0.03)), (1.0, rogue::RED.alpha(0.0))], false);
    gem::sheet(ui.p, whole, q);
    gem::rim(ui.p, whole, q);
    let mut a = whole;
    if st.chat.about_hands {
        return about_hands(ui, a);
    }
    if st.chat.aims.is_some() {
        return aims(ui, a);
    }
    if let Some(core) = st.chat.core {
        page_head(ui, a.cut_top(HEAD).inset(SIDE, 0.0), tr("Rogue's core"), Act::Core(None));
        ui.p.fill(rect(whole.x, HEAD - 1.0, whole.w, 1.0), 0.0, c.line);
        let mut foot = a.cut_bottom(FIELD + FOOT + 10.0).inset(FOOT, 0.0);
        foot.cut_top(10.0);
        match core {
            Core::Files => folder_button(ui, foot.cut_top(FIELD)),
            _ => fact_field(ui, foot.cut_top(FIELD)),
        }
        a.cut_top(12.0);
        let part = |c, label: &str| (label.to_string(), core == c, Act::Core(Some(c)));
        ui.segments(a.cut_top(36.0).inset(FOOT, 0.0), &[part(Core::Soul, tr("Soul")), part(Core::Memory, tr("Memory")), part(Core::Style, tr("Your style")), part(Core::Files, tr("Files")), part(Core::Ways, tr("Skills"))]);
        a.cut_top(8.0);
        let r = a.cut_top(18.0).inset(FOOT + 4.0, 0.0);
        let how = library(&st.chat);
        ui.text(match core {
            Core::Soul => tr("Who he is and how he talks"),
            Core::Memory => tr("What he knows about you"),
            Core::Style => tr("How you like it, as far as he has picked it up"),
            Core::Files => &how,
            Core::Ways => tr("What worked on this PC, and what you put right"),
        }, r, 11.5, 400, c.dim);
        if core == Core::Memory && st.chat.talks.facts.is_empty() {
            let r = a.center(a.w - 90.0, 60.0);
            ui.para(tr("Nothing yet. Tell Rogue something about yourself, or write it below."), r, 13.5, c.dim);
            if let Some(label) = combing(&st.chat) {
                comb_button(ui, rect(r.x, r.bottom() + 10.0, r.w, 34.0), &label);
            }
            return;
        }
        if core == Core::Files {
            let r = a.cut_top(56.0).inset(FOOT, 4.0);
            let on = !st.chat.talks.no_files;
            let label = tr("Let Rogue look through this PC");
            ui.p.fill(r, 12.0, c.well);
            ui.text(label, rect(r.x + 14.0, r.y, r.w - 84.0, r.h), 13.5, 600, c.text);
            ui.toggle(r, 14.0, 12.0, on, label, Act::MayRead(!on));
        }
        if core == Core::Files && st.chat.talks.spared.is_empty() {
            let r = a.center(a.w - 90.0, 120.0);
            ui.para(tr("Just ask, or tell him to find something. He knows files by name and opens the few a question needs. He only reads, and stays out of Windows, programs, app data and files with passwords."), r, 13.5, c.dim);
            return;
        }
        if core == Core::Ways && st.chat.talks.ways.is_empty() {
            let r = a.center(a.w - 90.0, 80.0);
            ui.para(tr("Nothing yet. When he finishes something with mouse and keyboard, he notes how it went, without what he typed."), r, 13.5, c.dim);
            return;
        }
        if core == Core::Style && st.chat.talks.style.is_empty() {
            let r = a.center(a.w - 90.0, 60.0);
            ui.para(tr("Nothing yet. Just talk to him, he picks it up as you go."), r, 13.5, c.dim);
            return;
        }
        ui.out.body = Some((a, facts(st, ui.p.shared(), a.w, core).1));
        return;
    }
    if st.chat.shelf {
        page_head(ui, a.cut_top(HEAD).inset(SIDE, 0.0), tr("Earlier chats"), Act::Shelf(false));
        ui.p.fill(rect(whole.x, HEAD - 1.0, whole.w, 1.0), 0.0, c.line);
        a.cut_bottom(FOOT);
        if st.chat.talks.all.is_empty() {
            return ui.center(tr("Nothing here yet"), a, 13.5, 400, c.dim);
        }
        a.cut_top(10.0);
        ui.field(a.cut_top(38.0).inset(FOOT, 0.0), Field::Shelf, tr("Search your chats"), Some(g::SEARCH), 14.0);
        let n = shelved(st).len();
        if n == 0 {
            return ui.center(tr("Nothing found"), a, 13.5, 400, c.dim);
        }
        ui.out.body = Some((a, n as f32 * ROW + 2.0 * FOOT));
        return;
    }
    head(ui, a.cut_top(HEAD).inset(SIDE, 0.0));
    ui.p.fill(rect(whole.x, HEAD - 1.0, whole.w, 1.0), 0.0, c.line);
    let mut foot = a.cut_bottom(FIELD + FOOT + 10.0 + tray(&st.chat)).inset(FOOT, 0.0);
    foot.cut_top(10.0);
    attached(ui, foot.cut_top(tray(&st.chat)));
    field(ui, foot);
    if st.chat.turns.is_empty() {
        return hello(ui, a);
    }
    let h = places(st, ui.p.shared(), a.w).1;
    ui.out.body = Some((a, h));
    ui.out.tail = Some(st.chat.turn);
}

/// Where the facts about the user go, and how high all of them are.
fn facts(st: &State, sh: &Shared, w: f32, core: Core) -> (Vec<(Fact, Rect)>, f32) {
    let mut y = 4.0;
    let wide = w - 2.0 * FOOT;
    let mut list = st.chat.talks.core(core);
    if core != Core::Soul {
        // The newest one is at the top.
        list.reverse();
    }
    let all = list.into_iter().map(|f| {
        let h = (sh.measure(&f.text, 13.5, 400, Some(wide - FACT_SIDE)).1.ceil() + 20.0).max(42.0);
        let r = rect(FOOT, y, wide, h);
        y += h + 4.0;
        (f, r)
    });
    let all = all.collect();
    if core == Core::Soul && st.chat.talks.soul.is_some() || core == Core::Memory && combing(&st.chat).is_some() {
        y += OLD;
    }
    (all, y + FOOT)
}
/// What the button says that reads the earlier conversations; none if there is nothing to read or to tell.
fn combing(k: &Chat) -> Option<String> {
    let left = k.talks.uncombed().len();
    let b = &k.comb;
    Some(match &b.end {
        _ if b.run != 0 => format!("{} {} / {}. {}", tr("Reading older chats:"), (b.done + 1).min(b.all), b.all, tr("Stop")),
        Some(Err(e)) => format!("{e}. {}", tr("Try again")),
        Some(Ok(())) if left == 0 => format!("{} {}", tr("Older chats read. New in here:"), b.found),
        _ if left > 0 => format!("{} ({left})", tr("Learn about me from my older chats")),
        _ => return None,
    })
}
fn comb_button(ui: &mut Ui, r: Rect, label: &str) {
    let c = ui.c;
    ui.p.fill(r, 12.0, c.well);
    ui.center(label, r, 12.5, 600, c.dim);
    ui.spot(r, label, 12.0, Act::Comb);
}
/// The button below the list, which brings the original soul back.
const OLD: f32 = 44.0;
/// What of a fact's width is not for its words.
const FACT_SIDE: f32 = 12.0 + 8.0 + 74.0 + 32.0;
fn fact_list(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let core = st.chat.core.unwrap_or(Core::Memory);
    let (all, h) = facts(st, ui.p.shared(), ui.p.area().w, core);
    if core == Core::Soul && st.chat.talks.soul.is_some() {
        let sure = st.chat.doomed == Some(0);
        let label = if sure { tr("Sure? Your changes will be gone") } else { tr("Bring back his original soul") };
        let a = ui.p.area();
        let r = rect(a.x + FOOT, a.y + h - FOOT - OLD + 6.0, a.w - 2.0 * FOOT, 34.0);
        ui.p.fill(r, 12.0, if sure { c.warn.alpha(0.18) } else { c.well });
        ui.center(label, r, 12.5, 600, if sure { c.warn } else { c.dim });
        ui.spot(r, label, 12.0, Act::OldSoul);
    }
    if let Some(label) = combing(&st.chat).filter(|_| core == Core::Memory) {
        let a = ui.p.area();
        comb_button(ui, rect(a.x + FOOT, a.y + h - FOOT - OLD + 6.0, a.w - 2.0 * FOOT, 34.0), &label);
    }
    for (f, r) in all {
        if !ui.p.sees(r) {
            continue;
        }
        ui.p.fill(r, 12.0, if st.chat.changing == Some(f.id) { rogue::RED.alpha(0.16) } else { c.track });
        ui.para(&f.text, rect(r.x + 12.0, r.y + 10.0, r.w - FACT_SIDE, r.h), 13.5, c.text);
        let mut b = r.inset(4.0, 0.0);
        if st.chat.doomed == Some(f.id) {
            let b = b.cut_right(78.0).center(74.0, 28.0);
            ui.p.fill(b, 9.0, c.warn.alpha(0.18));
            ui.center(tr("Delete?"), b, 12.0, 600, c.warn);
            ui.spot(b, tr("Delete"), 9.0, Act::DropFact(f.id));
        } else {
            ui.icon_button(b.cut_right(32.0).center(30.0, 30.0), g::DELETE, tr("Delete"), Act::DropFact(f.id));
        }
        if core != Core::Files {
            ui.icon_button(b.cut_right(32.0).center(30.0, 30.0), g::EDIT, tr("Change"), Act::EditFact(Some(f.id)));
        }
    }
}
/// How many files he knows of.
fn library(k: &Chat) -> String {
    let s = &k.library;
    match k.talks.no_files {
        true => tr("He looks at no files").into(),
        _ if s.known == 0 => tr("Looking where your files are…").into(),
        _ if s.busy => format!("{} {}", tr("Looking where your files are…"), s.known),
        _ => format!("{} {}{}", tr("Files he can find:"), s.known, if k.talks.spared.is_empty() { String::new() } else { format!(" · {}", tr("without the folders below")) }),
    }
}
fn folder_button(ui: &mut Ui, r: Rect) {
    let c = ui.c;
    ui.p.fill(r, FIELD / 2.0, c.accent);
    let label = tr("Leave out a folder");
    ui.center(label, r, 14.0, 600, c.on_accent);
    ui.spot(r, label, FIELD / 2.0, Act::AddFolder);
}
/// Where a fact is written, or changed.
fn fact_field(ui: &mut Ui, mut r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let on = st.field == Some(Field::Fact);
    let hint = match st.chat.core {
        Some(Core::Soul) => tr("Something Rogue should be"),
        Some(Core::Style) => tr("How Rogue should answer you"),
        Some(Core::Ways) => tr("How something is done on this PC"),
        _ => tr("Something Rogue should know about you"),
    };
    ui.p.fill(r, FIELD / 2.0, c.well);
    match on {
        true => ui.p.stroke(r, FIELD / 2.0, 1.0, c.accent.alpha(0.55)),
        false => gem::rim(ui.p, r, FIELD / 2.0),
    }
    let b = r.cut_right(FIELD).center(34.0, 34.0);
    if st.chat.changing.is_some() {
        ui.icon_button(r.cut_right(32.0).center(30.0, 30.0), g::CLOSE, tr("Leave it as it was"), Act::EditFact(None));
    }
    let s = ui.spot(r, hint, FIELD / 2.0, Act::Field(Field::Fact));
    s.role = Role::Field;
    s.glow = None;
    r.cut_left(18.0);
    r.cut_right(8.0);
    ui.edit(r, Field::Fact, hint, 14.0);
    let ready = !st.draft(Field::Fact).trim().is_empty();
    ui.p.circle(b.cx(), b.cy(), 17.0, if ready { c.accent } else { c.track });
    ui.p.icon(if st.chat.changing.is_some() { g::CHECK } else { g::ADD }, b, 14.0, if ready { c.on_accent } else { c.faint });
    ui.spot(b, tr("Save"), 17.0, Act::Submit(Field::Fact));
}
/// What the memory got or lost with an answer.
/// The button on something that was done for the user, and how wide it is.
fn back(st: &State, i: usize, n: usize) -> Option<(&'static str, f32)> {
    let b = st.chat.undo.iter().find(|u| (u.0, u.1) == (i, n))?;
    let word = if matches!(b.2, crate::deeds::Back::Close(_)) { tr("Close") } else { tr("Undo") };
    Some((word, word.chars().count() as f32 * 6.6 + 24.0))
}
fn noted(t: &Turn) -> Option<String> {
    let of = |new: bool| t.noted.iter().filter(|n| n.0 == new).map(|n| &n.1[..]).collect::<Vec<_>>().join("; ");
    let (new, gone) = (of(true), of(false));
    if !new.is_empty() {
        return Some(format!("{}: {new}", tr("Remembered")));
    }
    (!gone.is_empty()).then(|| format!("{}: {gone}", tr("Forgotten")))
}

/// The title above a list, with the way back.
fn page_head(ui: &mut Ui, mut r: Rect, title: &str, back: Act) {
    let c = ui.c;
    ui.icon_button(r.cut_left(32.0).center(30.0, 30.0), g::BACK, tr("Back"), back);
    ui.icon_button(r.cut_right(32.0).center(30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    r.cut_left(10.0);
    ui.text(title, rect(r.x, r.cy() - 19.0, r.w, 21.0), 15.5, 600, c.text);
    ui.text(tr("Kept on this PC only"), rect(r.x, r.cy() + 2.0, r.w, 16.0), 11.5, 400, c.dim);
}
/// The earlier chats in which all the words of the search are.
fn shelved(st: &State) -> Vec<&smooth_core::talks::Talk> {
    let words: Vec<String> = st.draft(Field::Shelf).to_lowercase().split_whitespace().map(String::from).collect();
    let has = |t: &smooth_core::talks::Talk| {
        let all = t.turns.iter().map(|t| format!("{}\n{}", t.question, t.answer).to_lowercase()).collect::<Vec<_>>();
        words.iter().all(|w| all.iter().any(|t| t.contains(w)))
    };
    st.chat.talks.all.iter().filter(|t| words.is_empty() || has(t)).collect()
}
fn shelf(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(FOOT, FOOT);
    for t in shelved(st) {
        let r = a.cut_top(ROW).inset(0.0, 2.0);
        if !ui.p.sees(r) {
            continue;
        }
        if t.id == st.chat.id {
            ui.p.fill(r, 12.0, c.track);
        }
        let title = t.title();
        ui.spot(r, &title, 12.0, Act::Resume(t.id));
        let mut r = r.inset(12.0, 0.0);
        let sure = st.chat.doomed == Some(t.id);
        let b = r.cut_right(if sure { 74.0 } else { 30.0 });
        if sure {
            let b = b.center(74.0, 28.0);
            ui.p.fill(b, 9.0, c.warn.alpha(0.18));
            ui.center(tr("Delete?"), b, 12.0, 600, c.warn);
            ui.spot(b, tr("Delete"), 9.0, Act::Forget(t.id));
        } else {
            ui.icon_button(b.center(30.0, 30.0), g::DELETE, tr("Delete"), Act::Forget(t.id));
        }
        r.cut_right(8.0);
        ui.text(&title, rect(r.x, r.cy() - 18.0, r.w, 19.0), 13.5, 600, c.text);
        let last = t.turns.last().map_or(String::new(), |t| rich::plain(short(&t.answer)));
        ui.text(&format!("{} · {last}", super::home::ago(st, t.when)), rect(r.x, r.cy() + 1.0, r.w, 16.0), 12.0, 400, c.dim);
    }
}
/// Enough of a text for one line.
fn short(s: &str) -> &str {
    crate::lookup::cut(s, 400)
}

/// What a file is, in a few words.
fn about(p: &Paper) -> String {
    match p.kind {
        Sort::Picture => tr("Picture").into(),
        Sort::Pdf if p.read < p.pages => format!("PDF · {} / {}", p.read, p.pages),
        Sort::Pdf => format!("PDF · {}", smooth_core::i18n::plural(p.pages as u64, "page", "pages", ["strona", "strony", "stron"])),
        Sort::Text if p.read < p.pages => format!("{} · {}%", tr("Text"), p.read),
        Sort::Text => tr("Text").into(),
    }
}
fn file(ui: &mut Ui, r: Rect, name: &str, below: &str, picture: &str, ink: Color) {
    let c = ui.c;
    ui.p.fill(r, 12.0, c.track);
    let mut r = r.inset(6.0, 6.0);
    let i = r.cut_left(r.h);
    match Some(picture).filter(|p| !p.is_empty()).and_then(|p| ui.st.icon(p)) {
        Some(b) => ui.p.image(&b, i, 8.0, 1.0),
        None => {
            ui.p.fill(i, 8.0, rogue::RED.alpha(0.16));
            ui.p.icon(if picture.is_empty() { g::FILE } else { g::PICTURE }, i, 15.0, rogue::RED);
        }
    }
    r.cut_left(9.0);
    ui.text(name, rect(r.x, r.cy() - 16.0, r.w, 17.0), 12.5, 600, c.text);
    ui.text(below, rect(r.x, r.cy() + 1.0, r.w, 15.0), 11.0, 400, ink);
}
/// What goes along with the next question.
fn attached(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.chat.editing.is_some() {
        let mut r = a.cut_top(26.0);
        r.cut_left(8.0);
        ui.p.icon(g::EDIT, r.cut_left(16.0), 11.0, c.dim);
        r.cut_left(6.0);
        let b = r.cut_right(24.0).center(22.0, 22.0);
        ui.icon_button(b, g::CLOSE, tr("Leave it as it was"), Act::EditNone);
        ui.text(tr("Changing your last question"), r, 12.0, 400, c.dim);
    }
    if st.chat.busy && st.chat.next {
        let mut r = a.cut_top(26.0);
        r.cut_left(8.0);
        ui.p.icon(g::SEND, r.cut_left(16.0), 11.0, c.dim);
        r.cut_left(6.0);
        let b = r.cut_right(24.0).center(22.0, 22.0);
        ui.icon_button(b, g::CLOSE, tr("Do not send it"), Act::NotNext);
        ui.text(tr("Goes off when he is done"), r, 12.0, 400, c.dim);
    }
    let hands = card(&st.chat.hands);
    if hands > 0.0 {
        steps(ui, a.cut_top(hands));
    }
    if passage(&st.chat) {
        let mut r = a.cut_bottom(QUICKLY);
        r = r.cut_top(28.0);
        // The place stays, or the field would jump with the first letter.
        for (n, q) in crate::ask::QUICK_ONES.iter().enumerate().filter(|_| !st.chat.busy && st.draft(Field::Ask).is_empty()) {
            let label = tr(q.0);
            let b = r.cut_left(ui.p.measure(label, 12.0, 600).ceil() + 26.0);
            r.cut_left(GAP);
            gem::pill(ui.p, b, c.dark);
            ui.center(label, b, 12.0, 600, c.text);
            ui.spot(b, label, b.h / 2.0, Act::Quickly(n)).tip = Some(tr(q.1).into());
        }
    }
    let wide = (a.w - GAP) / 2.0;
    for (i, Held { name, state, .. }) in st.chat.tray.iter().enumerate() {
        let r = rect(a.x + (i % 2) as f32 * (wide + GAP), a.y + (i / 2) as f32 * (FILE.1 + GAP), wide, FILE.1);
        let (below, picture, ink) = match state {
            Reading::Now(done, all) if *all > 1 => (format!("{} {done} / {all}", tr("Reading…")), "", c.dim),
            Reading::Now(..) => (tr("Reading…").into(), "", c.dim),
            Reading::Done(p) => (about(p), &p.picture[..], c.dim),
            Reading::Failed(e) => (e.clone(), "", c.warn),
        };
        // The cross has its own place, which the words leave free.
        let b = rect(r.right() - 28.0, r.cy() - 12.0, 24.0, 24.0);
        file(ui, r, "", "", picture, ink);
        let words = rect(r.x + 47.0, r.y, r.w - 47.0 - 32.0, r.h);
        ui.text(name, rect(words.x, r.cy() - 16.0, words.w, 17.0), 12.5, 600, c.text);
        ui.text(&below, rect(words.x, r.cy() + 1.0, words.w, 15.0), 11.0, 400, ink);
        if matches!(state, Reading::Failed(_)) {
            // It is longer than its place.
            ui.spot(rect(r.x, r.y, r.w - 32.0, r.h), name, 12.0, Act::None).tip = Some(below);
        }
        ui.icon_button(b, g::CLOSE, tr("Remove"), Act::Detach(i));
    }
}

/// Rogue at work in the middle of the header, with his name in a band right under him.
fn desk(ui: &mut Ui, r: Rect) {
    let c = ui.c;
    let (w, h) = Scene::Desk.size();
    let wide = w * DESK / h;
    let at = rect(r.cx() - wide / 2.0, r.y + 3.0, wide, DESK);
    ui.out.scene = Some((Scene::Desk, at));
    ui.out.manner = manner(&ui.st.chat);
    let wide = ui.p.measure(NAME, 11.5, 600).ceil() + 20.0;
    let band = rect(r.cx() - wide / 2.0, at.bottom() + 1.0, wide, BAND);
    ui.p.fill(band, BAND / 2.0, c.track);
    ui.p.stroke(band, BAND / 2.0, 1.0, rogue::RED.alpha(0.45));
    ui.center(NAME, band, 11.5, 600, c.text);
}

fn head(ui: &mut Ui, mut r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let working = scene(&st.chat) == Some(Scene::Desk);
    if working {
        desk(ui, r);
    } else {
        // Who one talks to: all of him, but for when he already stands below.
        let at = r.cut_left(48.0);
        if st.chat.turns.is_empty() {
            rogue::face(ui.p, at.center(46.0, 46.0), own(&st.chat));
        } else {
            rogue::figure(ui.p, at.center(48.0, HEAD - 12.0), own(&st.chat));
        }
        r.cut_left(11.0);
    }
    let away = if st.cfg.bar.edge == Edge::Bottom { g::DOWN } else { g::UP };
    let mut buttons = vec![(g::CLOSE, tr("Close"), Act::Close), (away, tr("Lower"), Act::LowerChat(true))];
    if !st.chat.turns.is_empty() {
        buttons.push((g::ADD, tr("New chat"), Act::NewChat));
    }
    if !st.chat.talks.all.is_empty() {
        buttons.push((g::PAST, tr("Earlier chats"), Act::Shelf(true)));
    }
    if st.chat.turns.is_empty() {
        let on = st.chat.secret;
        buttons.push((g::HIDE, if on { tr("Keep this chat after all") } else { tr("Off the record: keep nothing of this chat") }, Act::Secret(!on)));
    }
    buttons.push((g::CORE, tr("Rogue's core: soul and memory"), Act::Core(Some(Core::Memory))));
    // They share one drop of glass.
    r.cut_right(4.0);
    let bar = rect(r.right() - 32.0 * buttons.len() as f32 - 4.0, r.cy() - 17.0, 32.0 * buttons.len() as f32 + 8.0, 34.0);
    gem::pill(ui.p, bar, c.dark);
    for (glyph, label, act) in buttons {
        let b = r.cut_right(32.0).center(30.0, 30.0);
        ui.icon_button(b, glyph, label, act).tip = Some(label.into());
    }
    if working {
        return;
    }
    r.cut_right(8.0);
    ui.text(NAME, rect(r.x, r.cy() - 19.0, r.w, 21.0), 15.5, 600, c.text);
    ui.text(doing(&st.chat), rect(r.x, r.cy() + 2.0, r.w, 16.0), 11.5, 400, c.dim);
}

/// Nothing has been said yet.
fn hello(ui: &mut Ui, a: Rect) {
    let c = ui.c;
    // He gets the room that the words below him leave.
    const SAID: f32 = 68.0;
    let (w, h) = Scene::Hologram.size();
    let k = (300.0_f32.min(a.h - SAID - 16.0) / h).max(0.0);
    let mut a = a.center(a.w - 2.0 * SIDE, h * k + SAID);
    let r = a.cut_top(h * k).center(w * k, h * k);
    if r.h > 60.0 {
        ui.out.scene = Some((Scene::Hologram, r));
        ui.out.manner = manner(&ui.st.chat);
    }
    let special = greeting(&ui.st.chat, ui.st.now, smooth_platform::util::now());
    ui.out.hail = special.is_some();
    ui.center(special.unwrap_or(tr("What do you need?")), rect(a.x, a.y + 14.0, a.w, 28.0), 19.0, 600, c.text);
    ui.center(tr("Runs on this PC. Ask, or drop a PDF or a picture here."), rect(a.x, a.y + 46.0, a.w, 18.0), 12.5, 400, c.dim);
}

/// Where one writes, with the button inside it.
fn field(ui: &mut Ui, mut r: Rect) {
    let (st, c) = (ui.st, ui.c);
    r = rect(r.x, r.bottom() - FOOT - FIELD, r.w, FIELD);
    let on = st.field == Some(Field::Ask);
    ui.p.fill(r, FIELD / 2.0, c.well);
    match on {
        true => ui.p.stroke(r, FIELD / 2.0, 1.0, c.accent.alpha(0.55)),
        false => gem::rim(ui.p, r, FIELD / 2.0),
    }
    let b = r.cut_right(FIELD).center(34.0, 34.0);
    let clip = r.cut_left(FIELD - 4.0).center(34.0, 34.0);
    let s = ui.spot(r, tr("Ask me anything"), FIELD / 2.0, Act::Field(Field::Ask));
    s.role = Role::Field;
    s.glow = None;
    ui.icon_button(clip, g::ATTACH, tr("Attach a file or a picture"), Act::Attach).tip = Some(tr("Attach a file or a picture").into());
    let look = r.cut_left(28.0).center(30.0, 34.0).offset(-3.0, 0.0);
    ui.icon_button(look, g::SCREEN, tr("Screen, mouse and keyboard"), Act::Open(What::Menu(Menu::Screen))).tip = Some(tr("Screen, mouse and keyboard").into());
    if !st.chat.talks.no_hands {
        let aim = r.cut_left(28.0).center(30.0, 34.0).offset(-6.0, 0.0);
        let label = tr("Where Rogue works: drag this onto a window or tab, or click to choose");
        ui.icon_button(aim, g::TARGET, label, Act::Aims(true)).tip = Some(label.into());
    }
    // Who will answer, and a click to choose.
    let mode = mode(st.chat.talks.mode);
    let wide = ui.p.measure(mode, 11.5, 600).ceil() + 30.0;
    let m = r.cut_right(wide).center(wide, 26.0);
    gem::pill(ui.p, m, c.dark);
    ui.text(mode, rect(m.x + 11.0, m.y, m.w - 26.0, m.h), 11.5, 600, c.text);
    ui.p.icon(g::DOWN, rect(m.right() - 19.0, m.y, 12.0, m.h), 8.0, c.dim);
    ui.spot(m, tr("Choose how Rogue thinks"), 13.0, Act::Open(What::Menu(Menu::Brain))).tip = Some(tr("Choose how Rogue thinks").into());
    r.cut_right(8.0);
    ui.edit(r, Field::Ask, if st.chat.hands.armed { tr("What should I do there?") } else { tr("Ask me anything") }, 14.0);
    let some = st.chat.tray.iter().any(|h| !matches!(h.state, Reading::Failed(_)));
    let ready = (some || !st.draft(Field::Ask).trim().is_empty()) && !st.chat.eager;
    let (glyph, label, act, bg, fg) = if st.chat.busy {
        (g::STOP, tr("Stop"), Act::StopAnswer, c.text, if c.dark { rgb(0x111114) } else { Color::WHITE })
    } else if ready {
        (g::SEND, tr("Ask"), Act::Submit(Field::Ask), c.accent, c.on_accent)
    } else {
        (g::SEND, tr("Ask"), Act::Submit(Field::Ask), c.track, c.faint)
    };
    ui.p.circle(b.cx(), b.cy(), 17.0, bg);
    ui.p.icon(glyph, b, 14.0, fg);
    gem::rim(ui.p, b.center(34.0, 34.0), 17.0);
    ui.spot(b, label, 17.0, act);
}

/// The button over the conversation that leads to its end. With a label if there is something new.
pub fn jump(ui: &mut Ui, r: Rect, label: Option<&str>) {
    let c = ui.c;
    // It lies on text, so it is solid.
    ui.p.fill(r, r.h / 2.0, c.solid);
    gem::pill(ui.p, r, c.dark);
    let Some(label) = label else { return ui.p.icon(g::DOWN, r, 13.0, c.text) };
    ui.p.icon(g::DOWN, rect(r.x + 10.0, r.y, 14.0, r.h), 11.0, rogue::RED);
    ui.text(label, rect(r.x + 28.0, r.y, r.w - 32.0, r.h), 12.0, 600, c.text);
}

/// The chat out of the way: who it is and the last thing it said. A click brings it back.
fn strip(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let whole = ui.p.area();
    let said: String = match st.chat.turns.last() {
        Some(t) if !st.chat.busy => rich::plain(short(words(&st.chat, t, false))),
        _ => doing(&st.chat).to_string(),
    };
    let up = if st.cfg.bar.edge == Edge::Bottom { g::UP } else { g::DOWN };
    ui.spot(whole, tr("Raise"), 24.0, Act::LowerChat(false)).detail = said.clone();
    let mut r = whole.inset(12.0, 0.0);
    rogue::face(ui.p, r.cut_left(42.0).center(42.0, 42.0), own(&st.chat));
    r.cut_left(11.0);
    ui.icon_button(r.cut_right(30.0).center(30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(up, r.cut_right(30.0), 13.0, c.dim);
    r.cut_right(6.0);
    ui.text(NAME, rect(r.x, r.cy() - 18.0, r.w, 19.0), 13.5, 600, c.text);
    ui.text(&said, rect(r.x, r.cy() + 1.0, r.w, 16.0), 12.0, 400, if st.chat.unread { c.text } else { c.dim });
}

/// What stands where the answer goes.
fn words<'a>(k: &Chat, t: &'a Turn, busy: bool) -> &'a str {
    match &t.failed {
        _ if !t.answer.is_empty() => &t.answer,
        Some(e) => e,
        None if busy => doing(k),
        None => tr("Stopped"),
    }
}
/// What went wrong after a part of the answer had arrived.
fn broken(t: &Turn) -> Option<&String> {
    t.failed.as_ref().filter(|_| !t.answer.is_empty())
}

/// A part of an answer in its place, counted from where the answer begins.
struct Piece {
    r: Rect,
    what: Part,
}
enum Part {
    Words { text: String, spans: Vec<Span>, size: f32, weight: u16, dim: bool },
    /// The dot or the number of an item.
    Mark(String),
    /// The line beside a quote, or between two parts.
    Line,
    /// `r` is the whole box.
    Code { lang: String, text: String },
    /// The line under a row of a table.
    Under,
}
const CODE: f32 = 12.5;
/// The line above code with its language and the button.
const LID: f32 = 28.0;

/// Reading an answer again for every frame would be a waste.
fn blocks(s: &str) -> Rc<Vec<Block>> {
    use std::cell::RefCell;
    use std::collections::HashMap;
    thread_local!(static READ: RefCell<HashMap<String, Rc<Vec<Block>>>> = Default::default());
    READ.with_borrow_mut(|all| {
        if let Some(b) = all.get(s) {
            return b.clone();
        }
        // While it is being written there is another one with every word.
        if all.len() > 300 {
            all.clear();
        }
        let b = Rc::new(rich::parse(s));
        all.insert(s.into(), b.clone());
        b
    })
}
fn spans(w: &Words) -> Vec<Span> {
    let look = |l| match l {
        rich::Look::Bold => SpanLook::Bold,
        rich::Look::Italic => SpanLook::Italic,
        rich::Look::Code => SpanLook::Mono,
    };
    w.runs.iter().map(|r| Span { at: r.at, len: r.len, look: look(r.look) }).collect()
}
fn mono(s: &str) -> [Span; 1] {
    [Span { at: 0, len: s.encode_utf16().count() as u32, look: SpanLook::Mono }]
}
/// Where the parts of an answer go, and how high it is.
/// The same as `lay`, which is done only once for an answer that is complete.
fn laid(sh: &Shared, s: &str, w: f32, growing: bool) -> (Rc<Vec<Piece>>, f32) {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::hash::{DefaultHasher, Hash, Hasher};
    thread_local!(static DONE: RefCell<HashMap<u64, (Rc<Vec<Piece>>, f32)>> = Default::default());
    let fresh = || {
        let (all, h) = lay(sh, s, w);
        (Rc::new(all), h)
    };
    if growing {
        return fresh();
    }
    let mut h = DefaultHasher::new();
    // Another font has other widths.
    (s, w.to_bits(), sh.measure("Rogue", TEXT, 400, None).0.to_bits()).hash(&mut h);
    let key = h.finish();
    DONE.with_borrow_mut(|d| {
        if let Some(l) = d.get(&key) {
            return l.clone();
        }
        if d.len() > 1500 {
            d.clear();
        }
        let l = fresh();
        d.insert(key, l.clone());
        l
    })
}
fn lay(sh: &Shared, s: &str, w: f32) -> (Vec<Piece>, f32) {
    let (mut out, mut y) = (vec![], 0.0_f32);
    let put = |out: &mut Vec<Piece>, t: &Words, x: f32, y: f32, w: f32, size: f32, weight: u16, dim: bool| -> f32 {
        let spans = spans(t);
        let h = sh.measure_rich(&t.text, &spans, size, weight, w).1.ceil();
        out.push(Piece { r: rect(x, y, w, h), what: Part::Words { text: t.text.clone(), spans, size, weight, dim } });
        h
    };
    let mut before: Option<&Block> = None;
    let all = blocks(s);
    for b in all.iter() {
        // The items of a list belong together.
        y += match (before, b) {
            (None, _) => 0.0,
            (Some(Block::Item(..)), Block::Item(..)) => 5.0,
            (_, Block::Head(..)) => 15.0,
            (Some(Block::Head(..)), _) => 6.0,
            _ => 10.0,
        };
        before = Some(b);
        match b {
            Block::Text(t) => y += put(&mut out, t, 0.0, y, w, TEXT, 400, false),
            Block::Head(n, t) => y += put(&mut out, t, 0.0, y, w, [17.0, 15.5, 14.5][(*n as usize - 1).min(2)], 650, false),
            Block::Item(deep, mark, t) => {
                let x = *deep as f32 * 16.0;
                let wide = if mark.len() > 3 { 28.0 } else { 20.0 };
                out.push(Piece { r: rect(x, y, wide, 18.0), what: Part::Mark(mark.clone()) });
                y += put(&mut out, t, x + wide, y, w - x - wide, TEXT, 400, false);
            }
            Block::Quote(t) => {
                let h = put(&mut out, t, 14.0, y, w - 14.0, TEXT, 400, true);
                out.push(Piece { r: rect(0.0, y, 3.0, h), what: Part::Line });
                y += h;
            }
            Block::Rule => {
                out.push(Piece { r: rect(0.0, y + 2.0, w, 1.0), what: Part::Line });
                y += 5.0;
            }
            Block::Code { lang, text } => {
                let h = sh.measure_rich(text, &mono(text), CODE, 400, w - 24.0).1.ceil() + LID + 12.0;
                out.push(Piece { r: rect(0.0, y, w, h), what: Part::Code { lang: lang.clone(), text: text.clone() } });
                y += h;
            }
            Block::Table(rows) => {
                const PAD: f32 = 7.0;
                const SMALL: f32 = 12.5;
                let n = rows[0].len().max(1);
                let need: Vec<f32> = (0..n).map(|i| rows.iter().enumerate().map(|(k, r)| sh.measure_rich(&r[i].text, &spans(&r[i]), SMALL, if k == 0 { 650 } else { 400 }, 1e4).0.ceil()).fold(18.0, f32::max) + 1.0).collect();
                let room = (w - n as f32 * 2.0 * PAD).max(1.0);
                let wide = columns(&need, room);
                for (k, row) in rows.iter().enumerate() {
                    let (mut x, mut h) = (0.0, 16.0_f32);
                    for (t, cw) in row.iter().zip(&wide) {
                        h = h.max(put(&mut out, t, x + PAD, y + 5.0, *cw, SMALL, if k == 0 { 650 } else { 400 }, false));
                        x += cw + 2.0 * PAD;
                    }
                    y += h + 10.0;
                    if k + 1 < rows.len() {
                        out.push(Piece { r: rect(0.0, y, x.min(w), 1.0), what: Part::Under });
                    }
                }
            }
        }
    }
    (out, y)
}
/// Columns that are narrow stay as they are, and the wide ones share what is left.
fn columns(need: &[f32], room: f32) -> Vec<f32> {
    let mut wide = need.to_vec();
    if need.iter().sum::<f32>() <= room {
        return wide;
    }
    let (mut left, mut open): (f32, Vec<usize>) = (room, (0..need.len()).collect());
    loop {
        let share = left / open.len().max(1) as f32;
        let small: Vec<usize> = open.iter().copied().filter(|i| need[*i] <= share).collect();
        if small.is_empty() {
            for i in open {
                wide[i] = share;
            }
            return wide;
        }
        left -= small.iter().map(|i| need[*i]).sum::<f32>();
        open.retain(|i| !small.contains(i));
    }
}

/// Things of these sizes one after another in rows, from the left or from the right. Also where the rows end.
fn flow(sizes: &[(f32, f32)], a: Rect, right: bool) -> (Vec<Rect>, f32) {
    let (mut out, mut y, mut i) = (vec![], a.y, 0);
    while i < sizes.len() {
        let (mut w, mut h, mut n) = (0.0, 0.0_f32, 0);
        while i + n < sizes.len() && (n == 0 || w + GAP + sizes[i + n].0 <= a.w) {
            w += sizes[i + n].0 + if n > 0 { GAP } else { 0.0 };
            h = h.max(sizes[i + n].1);
            n += 1;
        }
        let mut x = if right { a.right() - w } else { a.x };
        for s in &sizes[i..i + n] {
            out.push(rect(x, y + h - s.1, s.0, s.1));
            x += s.0 + GAP;
        }
        y += h + GAP;
        i += n;
    }
    (out, if sizes.is_empty() { a.y } else { y - GAP })
}
/// It is a file on this computer and not a page.
fn own_file(link: &(String, String)) -> bool {
    !link.1.contains("://")
}
/// The name of a site as it stands below an answer.
fn site(link: &(String, String)) -> String {
    if own_file(link) {
        return link.0.clone();
    }
    // Google's address says nothing, but its titles end in the name of the paper.
    if link.1.contains("news.google.com") {
        if let Some((_, n)) = link.0.rsplit_once(" - ") {
            return n.trim().into();
        }
    }
    crate::lookup::host(&link.1).trim_start_matches("www.").into()
}

/// Where a question and its answer go.
struct Place {
    papers: Vec<Rect>,
    ask: Rect,
    /// Only the last one can be changed or asked again, and only once there is all of the answer.
    edit: Option<Rect>,
    says: Rect,
    /// What he thinks, or what he looks for.
    muse: Option<Rect>,
    /// The answer, if there is any; or else `says` is for what is going on.
    parts: Rc<Vec<Piece>>,
    broken: Rect,
    noted: Option<Rect>,
    did: Vec<Rect>,
    links: Vec<Rect>,
    copy: Option<Rect>,
    again: Option<Rect>,
    /// Put it where the selected text was.
    swap: Option<Rect>,
    quip: Option<Rect>,
}
fn quip(k: &Chat) -> Option<&'static str> {
    k.quip.filter(|q| q.0 == k.turn).map(|q| q.1)
}
/// The places of the whole conversation, and how high it is.
fn places(st: &State, sh: &Shared, w: f32) -> (Vec<Place>, f32) {
    let tall = |s: &str, w: f32| sh.measure(s, TEXT, 400, Some(w)).1.ceil();
    let (most, wide) = (w - 2.0 * SIDE - 48.0 - 2.0 * AIR.0, w - WORDS - SIDE);
    let mut y = 18.0;
    let mut all = vec![];
    for (i, t) in st.chat.turns.iter().enumerate() {
        let last = i + 1 == st.chat.turns.len();
        let busy = st.chat.busy && last;
        let sizes: Vec<_> = t.papers.iter().map(|p| if p.kind == Sort::Picture { SHOT } else { FILE }).collect();
        let (papers, end) = flow(&sizes, rect(SIDE, y, w - 2.0 * SIDE, 0.0), true);
        if !papers.is_empty() {
            y = end + GAP;
        }
        let inner = (sh.measure(&t.question, TEXT, 400, Some(most)).0.ceil() + 1.0).min(most);
        let bubble = (inner + 2.0 * AIR.0, tall(&t.question, inner) + 2.0 * AIR.1);
        let ask = rect(w - SIDE - bubble.0, y, bubble.0, bubble.1);
        let edit = (last && !busy).then(|| rect(ask.x - 34.0, ask.cy() - 14.0, 28.0, 28.0));
        y = ask.bottom() + 16.0;
        let (parts, h) = if t.answer.is_empty() { (Rc::default(), tall(words(&st.chat, t, busy), wide)) } else { laid(sh, &t.answer, wide, busy) };
        let says = rect(WORDS, y, wide, h);
        y = says.bottom();
        let muse = (busy && t.answer.is_empty() && !st.chat.musing.is_empty()).then(|| {
            let r = rect(WORDS, y + 4.0, wide, 18.0);
            y = r.bottom();
            r
        });
        let mut wrong = rect(WORDS, y, wide, 0.0);
        if let Some(e) = broken(t) {
            wrong = rect(WORDS, y + 8.0, wide, tall(e, wide));
            y = wrong.bottom();
        }
        let mut did = vec![];
        if !t.did.is_empty() {
            // It is done before he says so.
            let sizes: Vec<_> = t.did.iter().enumerate().map(|(n, d)| ((sh.measure(&d.1, 11.5, 400, None).0.ceil() + 38.0 + back(st, i, n).map_or(0.0, |b| b.1)).min(wide), DID)).collect();
            (did, y) = flow(&sizes, rect(WORDS, y + 10.0, wide, 0.0), false);
        }
        let noted = noted(t).filter(|_| !busy).map(|n| {
            let r = rect(WORDS, y + 10.0, (sh.measure(&n, 11.5, 400, None).0.ceil() + 38.0).min(wide), FROM);
            y = r.bottom();
            r
        });
        let mut links = vec![];
        if !busy && !t.links.is_empty() {
            let sizes: Vec<_> = t.links.iter().map(|l| ((sh.measure(&site(l), 11.5, 400, None).0.ceil() + 34.0).min(wide), FROM)).collect();
            (links, y) = flow(&sizes, rect(WORDS, y + 10.0, wide, 0.0), false);
        }
        let copy = (!busy && !t.answer.is_empty()).then(|| rect(WORDS, y + 8.0, COPY.0, COPY.1));
        let again = (last && !busy).then(|| rect(WORDS + copy.map_or(0.0, |r| r.w + GAP), y + 8.0, COPY.0, COPY.1));
        let swap = (last && !busy && !t.answer.is_empty() && t.failed.is_none() && st.chat.back.is_some_and(|b| b.0 == st.chat.turn)).then(|| {
            let x = again.or(copy).map_or(WORDS, |r| r.right() + GAP);
            rect(x, y + 8.0, sh.measure(tr("Put it back"), 12.0, 600, None).0.ceil() + 40.0, COPY.1)
        });
        // Next to the face there is always room for it.
        y = copy.or(again).map_or(y.max(says.y + FACE), |r| r.bottom()) + 16.0;
        let quip = (last && !busy).then(|| quip(&st.chat)).flatten().map(|_| {
            let r = rect(WORDS, y - 6.0, wide, 18.0);
            y = r.bottom() + 16.0;
            r
        });
        all.push(Place { papers, ask, edit, says, muse, parts, broken: wrong, noted, did, links, copy, again, swap, quip });
    }
    (all, y)
}

/// A part of an answer.
fn piece(ui: &mut Ui, p: &Piece, at: (f32, f32)) {
    let (st, c) = (ui.st, ui.c);
    let r = p.r.offset(at.0, at.1);
    if !ui.p.sees(r) {
        return;
    }
    match &p.what {
        Part::Words { text, spans, size, weight, dim } => ui.p.rich(text, spans, r, *size, *weight, if *dim { c.dim } else { c.text }),
        Part::Mark(m) if m == "•" => ui.p.circle(r.x + 7.0, r.y + 9.5, 2.3, rogue::RED),
        Part::Mark(m) => ui.text(m, r, TEXT, 600, c.dim),
        Part::Line => ui.p.fill(r, r.w.min(r.h) / 2.0, c.line),
        Part::Under => ui.p.fill(r, 0.0, c.line),
        Part::Code { lang, text } => {
            ui.p.fill(r, 12.0, c.well);
            ui.p.stroke(r, 12.0, 1.0, c.line);
            let mut inner = r.inset(12.0, 0.0);
            let mut lid = inner.cut_top(LID);
            let done = st.chat.copied_code.as_ref() == Some(text);
            let label = if done { tr("Copied") } else { tr("Copy") };
            let wide = ui.p.measure(label, 11.5, 500).ceil() + 34.0;
            let b = lid.cut_right(wide).center(wide, 22.0).offset(6.0, 0.0);
            ui.p.icon(if done { g::CHECK } else { g::COPY }, rect(b.x + 6.0, b.y, 16.0, b.h), 12.0, if done { c.good } else { c.dim });
            ui.text(label, rect(b.x + 26.0, b.y, b.w - 26.0, b.h), 11.5, 500, if done { c.good } else { c.dim });
            ui.spot(b, label, 7.0, Act::CopyPart(text.clone()));
            ui.text(if lang.is_empty() { tr("Code") } else { lang }, lid, 11.5, 500, c.dim);
            ui.p.rich(text, &mono(text), inner, CODE, 400, c.text);
        }
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    if st.chat.core.is_some() {
        return fact_list(ui);
    }
    if st.chat.shelf {
        return shelf(ui);
    }
    if st.chat.aims.is_some() {
        return aim_list(ui);
    }
    let (all, _) = places(st, ui.p.shared(), ui.p.area().w);
    for (i, (t, r)) in st.chat.turns.iter().zip(&all).enumerate() {
        let busy = st.chat.busy && i + 1 == st.chat.turns.len();
        for (p, r) in t.papers.iter().zip(&r.papers) {
            if !ui.p.sees(*r) {
                continue;
            }
            if p.kind != Sort::Picture {
                file(ui, *r, &p.name, &about(p), "", c.dim);
                continue;
            }
            ui.p.fill(*r, 14.0, c.track);
            match st.icon(&format!("preview:{}", p.picture)) {
                Some(b) => ui.p.image(&b, *r, 14.0, 1.0),
                None => ui.p.icon(g::PICTURE, *r, 22.0, c.faint),
            }
            ui.spot(*r, &p.name, 14.0, Act::Url(p.picture.clone()));
        }
        ui.p.fill(r.ask, 17.0, c.track);
        ui.para(&t.question, r.ask.inset(AIR.0, AIR.1), TEXT, c.text);
        if let Some(b) = r.edit {
            ui.p.icon(g::EDIT, b, 12.0, c.dim);
            ui.spot(b, tr("Change the question"), 9.0, Act::EditTurn(i)).tip = Some(tr("Change the question").into());
        }

        // Level with the first line. While he works on it he is at his desk instead.
        let head = rect(SIDE, r.says.y - 5.0, FACE, FACE);
        if !busy && ui.p.sees(head) {
            rogue::face(ui.p, head, beside(&st.chat, i));
        }
        if t.answer.is_empty() {
            let ink = if t.failed.is_some() { c.warn } else { c.dim };
            ui.para(words(&st.chat, t, busy), rect(r.says.x, r.says.y, r.says.w, 1e5), TEXT, ink);
        }
        if let (Some(r), Some(q)) = (r.quip, quip(&st.chat)) {
            ui.text(q, r, 12.0, 400, c.dim);
        }
        if let Some(r) = r.muse {
            ui.text(&st.chat.musing, r, 12.0, 400, c.dim);
        }
        for p in r.parts.iter() {
            piece(ui, p, (r.says.x, r.says.y));
        }
        if let Some(e) = broken(t) {
            ui.para(e, rect(r.broken.x, r.broken.y, r.broken.w, 1e5), TEXT, c.warn);
        }
        if let (Some(r), Some(n)) = (r.noted, noted(t)) {
            ui.p.fill(r, FROM / 2.0, rogue::RED.alpha(0.13));
            ui.p.icon(g::CORE, rect(r.x + 9.0, r.y, 14.0, r.h), 11.0, rogue::RED);
            ui.text(&n, rect(r.x + 28.0, r.y, r.w - 34.0, r.h), 11.5, 400, c.text);
            ui.spot(r, tr("What he knows about you"), FROM / 2.0, Act::Core(Some(Core::Memory))).tip = Some(n);
        }
        for (n, (d, r)) in t.did.iter().zip(&r.did).enumerate() {
            ui.p.fill(*r, DID / 2.0, c.track);
            gem::rim(ui.p, *r, DID / 2.0);
            ui.p.icon(d.0, rect(r.x + 10.0, r.y, 14.0, r.h), 11.0, rogue::RED);
            let mut inner = rect(r.x + 29.0, r.y, r.w - 33.0, r.h);
            if let Some((word, wide)) = back(st, i, n) {
                let b = inner.cut_right(wide - 4.0).center(wide - 4.0, DID - 8.0);
                ui.p.fill(b, b.h / 2.0, c.track);
                ui.center(word, b, 11.5, 600, c.text);
                ui.spot(b, word, b.h / 2.0, Act::TakeBack(i, n)).detail = d.1.clone();
            }
            ui.text(&d.1, inner, 11.5, 400, c.text);
        }
        for (l, r) in t.links.iter().zip(&r.links) {
            ui.p.fill(*r, FROM / 2.0, c.track);
            ui.p.icon(if own_file(l) { g::FILE } else { g::GLOBE }, rect(r.x + 8.0, r.y, 14.0, r.h), 11.0, c.dim);
            ui.text(&site(l), rect(r.x + 26.0, r.y, r.w - 32.0, r.h), 11.5, 400, c.text);
            let title = if l.0.trim().is_empty() { site(l) } else { l.0.clone() };
            ui.spot(*r, &title, FROM / 2.0, if own_file(l) { Act::Reveal(l.1.clone()) } else { Act::Url(l.1.clone()) }).tip = Some(if own_file(l) { l.1.clone() } else { title.clone() });
        }
        if let Some(b) = r.copy {
            let done = st.chat.copied == Some(i);
            ui.p.fill(b, 9.0, c.track);
            gem::rim(ui.p, b, 9.0);
            ui.p.icon(if done { g::CHECK } else { g::COPY }, b, 15.0, if done { c.good } else { c.text });
            ui.spot(b, if done { tr("Copied") } else { tr("Copy") }, 9.0, Act::CopyAnswer(i)).detail = t.answer.clone();
        }
        if let Some(b) = r.again {
            ui.p.fill(b, 9.0, c.track);
            gem::rim(ui.p, b, 9.0);
            ui.p.icon(g::REFRESH, b, 14.0, c.text);
            ui.spot(b, tr("Try again"), 9.0, Act::AskAgain).tip = Some(tr("Try again").into());
        }
        if let Some(b) = r.swap {
            ui.p.fill(b, 9.0, c.accent);
            ui.p.icon(g::PASTE, rect(b.x + 9.0, b.y, 14.0, b.h), 12.0, c.on_accent);
            ui.text(tr("Put it back"), rect(b.x + 29.0, b.y, b.w - 32.0, b.h), 12.0, 600, c.on_accent);
            ui.spot(b, tr("Put it back"), 9.0, Act::PutBack).tip = Some(tr("Puts this in place of the text you selected").into());
        }
        if let Some(b) = r.swap.or(r.again).or(r.copy).filter(|_| !t.by.is_empty()) {
            let who = match (t.thought, t.secs) {
                (false, _) => t.by.clone(),
                (true, 0) => format!("{} · {}", t.by, tr("thought first")),
                (true, s) => format!("{} · {} {}", t.by, tr("thought for"), if s < 60 { format!("{s} s") } else { format!("{} min {} s", s / 60, s % 60) }),
            };
            ui.text(&who, rect(b.right() + 10.0, b.y, r.says.right() - b.right() - 10.0, b.h), 11.0, 400, c.faint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;

    #[test]
    fn he_never_makes_the_same_face_twice_in_a_row() {
        let turn = |answer: &str| Turn { question: "?".into(), answer: answer.into(), ..Default::default() };
        let mut k = Chat { turns: vec![turn("Yes."); 12], asked: 30, ..Default::default() };
        for visits in 0..20 {
            k.visits = visits;
            let all: Vec<Look> = (0..12).map(|i| beside(&k, i)).collect();
            assert!(all.windows(2).all(|w| w[0] != w[1]));
            assert_ne!(own(&k), all[11]);
            // The strip is not the header made small.
            assert_ne!(own(&k), own(&Chat { lowered: true, ..k.clone() }));
        }
        // Never a heart or a snore next to something sad.
        k.turns.iter_mut().for_each(|t| t.mood = Mood::Serious);
        assert!((0..12).all(|i| beside(&k, i) == Look::Cool) && own(&k) == Look::Cool);
        k.turns.iter_mut().for_each(|t| t.mood = Mood::Neutral);
        // He keeps his face when the oldest answer is forgotten.
        let mut less = k.clone();
        less.turns.remove(0);
        assert_eq!(beside(&less, 0), beside(&k, 1));
        // It changes while he works, and the one on the bar is not among them.
        k.busy = true;
        for n in [0, 10, 300, 600, 900] {
            k.turns[11] = turn(&"a".repeat(n));
            assert_ne!(own(&k), beside(&k, 11));
        }
        assert!(WAITING.iter().chain(&WORKING).chain(&ANSWERED).all(|l| *l != Look::Sly));
    }
    #[test]
    fn the_laptop_is_only_there_while_he_answers() {
        let turns = vec![Turn { question: "?".into(), ..Default::default() }];
        let k = Chat { turns, busy: true, ..Default::default() };
        assert_eq!(scene(&k), Some(Scene::Desk));
        assert_eq!(scene(&Chat { busy: false, ..k.clone() }), None);
        assert_eq!(scene(&Chat { lowered: true, ..k }), None);
        assert_eq!(scene(&Chat::default()), Some(Scene::Hologram));
    }
    #[test]
    fn a_conversation_goes_down_the_page() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None };
        let mut st = State::new(Default::default(), look);
        let sh = Gfx::fonts().unwrap();
        let long = "A question that is far too long for a single line of the bubble it stands in, so it is broken. ".repeat(3);
        for (question, answer, failed) in [("Hi", "Hey.", None), (long.as_str(), long.as_str(), Some("broke off")), ("And?", "", None)] {
            st.chat.turns.push(Turn { question: question.into(), answer: answer.into(), failed: failed.map(String::from), ..Default::default() });
        }
        st.chat.busy = true;
        let (all, h) = places(&st, &sh, W);
        let mut y = 0.0;
        for p in &all {
            assert!(p.ask.y >= y && p.ask.x >= SIDE && p.ask.right() <= W - SIDE);
            assert!(p.says.y > p.ask.bottom() && p.says.right() <= W - SIDE);
            y = p.copy.map_or(p.says.bottom(), |r| r.bottom()).max(p.broken.bottom());
        }
        assert!(h > y);
        assert_eq!(all.iter().map(|p| p.copy.is_some()).collect::<Vec<_>>(), [true, true, false]);
        assert!(all.iter().all(|p| p.again.is_none() && p.edit.is_none()));
        // Afterwards the last one can be asked again, also without an answer.
        st.chat.busy = false;
        let (all, h) = places(&st, &sh, W);
        assert_eq!(all.iter().map(|p| (p.again.is_some(), p.edit.is_some())).collect::<Vec<_>>(), [(false, false), (false, false), (true, true)]);
        assert!(h > all[2].again.unwrap().bottom());
    }
    #[test]
    fn an_answer_keeps_to_its_width() {
        let sh = Gfx::fonts().unwrap();
        let long = "word ".repeat(60);
        let s = format!("# {long}\n{long}\n- {long}\n  - {long}\n10. {long}\n> {long}\n\n```rs\n{long}\n```\n| a | {long} | c |\n|---|---|---|\n| 1 | {long} | {long} |\n\n---\nend");
        let (all, h) = lay(&sh, &s, 380.0);
        for p in &all {
            assert!(p.r.x >= 0.0 && p.r.right() <= 380.5 && p.r.y >= 0.0 && p.r.bottom() <= h + 1.0, "{:?}", p.r);
        }
        // Nothing stands on what comes before it.
        let text: Vec<&Piece> = all.iter().filter(|p| matches!(p.what, Part::Words { .. } | Part::Code { .. })).collect();
        assert!(text.windows(2).all(|w| w[1].r.y >= w[0].r.bottom() - 0.5 || w[1].r.x >= w[0].r.right()));
        assert_eq!(columns(&[20.0, 500.0, 60.0], 280.0), [20.0, 200.0, 60.0]);
        assert_eq!(lay(&sh, "", 380.0).1, 0.0);
    }
    #[test]
    fn things_in_rows() {
        let a = rect(10.0, 5.0, 100.0, 0.0);
        let (r, end) = flow(&[(40.0, 20.0), (50.0, 30.0), (60.0, 10.0)], a, true);
        assert_eq!((r[0].x, r[1].right(), r[2].right(), r[2].y, end), (14.0, 110.0, 110.0, 41.0, 51.0));
        assert_eq!(flow(&[], a, false).1, 5.0);
    }
}
