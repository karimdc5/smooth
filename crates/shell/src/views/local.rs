//! The chat with the model on this computer, and the character it is.
use crate::ask::{Chat, Turn, NAME};
use crate::state::*;
use crate::ui::*;
use crate::views::rogue::{self, Look, Scene};
use smooth_compose::painter::Shared;
use smooth_core::color::{rgb, Color};
use smooth_core::config::Edge;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const W: f32 = 420.0;
const H: f32 = 560.0;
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
const ANSWERED: [Look; 8] = [Look::Cool, Look::Alert, Look::SideEye, Look::Fond, Look::Unimpressed, Look::Angry, Look::Skeptical, Look::Sleepy];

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
        ANSWERED[(k.asked + i).saturating_sub(k.turns.len()) % ANSWERED.len()]
    }
}
/// The face at the top, or on the strip.
fn own(k: &Chat) -> Look {
    let Some(t) = k.turns.last() else { return WAITING[(k.visits + 1 + k.lowered as usize) % WAITING.len()] };
    if k.busy {
        return WORKING[(stage(t) + 1) % WORKING.len()];
    }
    if t.failed.is_some() {
        return Look::Angry;
    }
    if k.unread {
        return Look::Alert;
    }
    let last = beside(k, k.turns.len() - 1);
    let at = ANSWERED.iter().position(|l| *l == last).unwrap_or(0);
    ANSWERED[(at + 1 + (k.visits + k.lowered as usize) % (ANSWERED.len() - 1)) % ANSWERED.len()]
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if st.chat.lowered {
        STRIP
    } else {
        (W, H.min(ctx.h - 90.0))
    }
}

/// What it is up to, in a few words.
fn doing(st: &State) -> &'static str {
    if st.chat.busy {
        tr("Thinking…")
    } else {
        tr("Local and uncensored")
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
    let mut a = whole;
    head(ui, a.cut_top(HEAD).inset(SIDE, 0.0));
    ui.p.fill(rect(whole.x, HEAD - 1.0, whole.w, 1.0), 0.0, c.line);
    field(ui, a.cut_bottom(FIELD + FOOT + 10.0).inset(FOOT, 0.0));
    if st.chat.turns.is_empty() {
        return hello(ui, a);
    }
    let h = places(st, ui.p.shared(), a.w).1;
    ui.out.body = Some((a, h));
    ui.out.tail = Some(st.chat.turn);
}

/// Rogue at work in the middle of the header, with his name in a band right under him.
fn desk(ui: &mut Ui, r: Rect) {
    let c = ui.c;
    let (w, h) = Scene::Desk.size();
    let wide = w * DESK / h;
    let at = rect(r.cx() - wide / 2.0, r.y + 3.0, wide, DESK);
    ui.out.scene = Some((Scene::Desk, at));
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
    for (glyph, label, act) in buttons {
        ui.icon_button(r.cut_right(32.0).center(30.0, 30.0), glyph, label, act).tip = Some(label.into());
    }
    if working {
        return;
    }
    r.cut_right(8.0);
    ui.text(NAME, rect(r.x, r.cy() - 19.0, r.w, 21.0), 15.5, 600, c.text);
    ui.text(doing(st), rect(r.x, r.cy() + 2.0, r.w, 16.0), 11.5, 400, c.dim);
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
    }
    ui.center(tr("What do you need?"), rect(a.x, a.y + 14.0, a.w, 28.0), 19.0, 600, c.text);
    ui.center(tr("Runs on this PC. No filter, no cloud."), rect(a.x, a.y + 46.0, a.w, 18.0), 12.5, 400, c.dim);
}

/// Where one writes, with the button inside it.
fn field(ui: &mut Ui, mut r: Rect) {
    let (st, c) = (ui.st, ui.c);
    r = rect(r.x, r.bottom() - FOOT - FIELD, r.w, FIELD);
    let on = st.field == Some(Field::Ask);
    ui.p.fill(r, FIELD / 2.0, c.well);
    ui.p.stroke(r, FIELD / 2.0, 1.0, if on { c.accent.alpha(0.55) } else { c.line });
    let b = r.cut_right(FIELD).center(34.0, 34.0);
    let s = ui.spot(r, tr("Ask me anything"), FIELD / 2.0, Act::Field(Field::Ask));
    s.role = Role::Field;
    s.glow = None;
    r.cut_left(18.0);
    r.cut_right(6.0);
    ui.edit(r, Field::Ask, tr("Ask me anything"), 14.0);
    let ready = !st.draft(Field::Ask).trim().is_empty();
    let (glyph, label, act, bg, fg) = if st.chat.busy {
        (g::STOP, tr("Stop"), Act::StopAnswer, c.text, if c.dark { rgb(0x111114) } else { Color::WHITE })
    } else if ready {
        (g::SEND, tr("Ask"), Act::Submit(Field::Ask), c.accent, c.on_accent)
    } else {
        (g::SEND, tr("Ask"), Act::Submit(Field::Ask), c.track, c.faint)
    };
    ui.p.circle(b.cx(), b.cy(), 17.0, bg);
    ui.p.icon(glyph, b, 14.0, fg);
    ui.spot(b, label, 17.0, act);
}

/// The chat out of the way: who it is and the last thing it said. A click brings it back.
fn strip(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let whole = ui.p.area();
    let said: String = match st.chat.turns.last() {
        Some(t) if !st.chat.busy => words(t, false).chars().take(120).map(|c| if c.is_control() { ' ' } else { c }).collect(),
        _ => doing(st).to_string(),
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
fn words(t: &Turn, busy: bool) -> &str {
    match &t.failed {
        _ if !t.answer.is_empty() => &t.answer,
        Some(e) => e,
        None if busy => tr("Thinking…"),
        None => tr("Stopped"),
    }
}
/// What went wrong after a part of the answer had arrived.
fn broken(t: &Turn) -> Option<&String> {
    t.failed.as_ref().filter(|_| !t.answer.is_empty())
}

/// Where a question and its answer go.
struct Place {
    ask: Rect,
    says: Rect,
    broken: Rect,
    /// Only once there is all of it.
    copy: Option<Rect>,
}
/// The places of the whole conversation, and how high it is.
fn places(st: &State, sh: &Shared, w: f32) -> (Vec<Place>, f32) {
    let tall = |s: &str, w: f32| sh.measure(s, TEXT, 400, Some(w)).1.ceil();
    let (most, wide) = (w - 2.0 * SIDE - 48.0 - 2.0 * AIR.0, w - WORDS - SIDE);
    let mut y = 18.0;
    let mut all = vec![];
    for (i, t) in st.chat.turns.iter().enumerate() {
        let busy = st.chat.busy && i + 1 == st.chat.turns.len();
        let inner = (sh.measure(&t.question, TEXT, 400, Some(most)).0.ceil() + 1.0).min(most);
        let bubble = (inner + 2.0 * AIR.0, tall(&t.question, inner) + 2.0 * AIR.1);
        let ask = rect(w - SIDE - bubble.0, y, bubble.0, bubble.1);
        y = ask.bottom() + 16.0;
        let says = rect(WORDS, y, wide, tall(words(t, busy), wide));
        y = says.bottom();
        let mut wrong = rect(WORDS, y, wide, 0.0);
        if let Some(e) = broken(t) {
            wrong = rect(WORDS, y + 8.0, wide, tall(e, wide));
            y = wrong.bottom();
        }
        let copy = (!busy && !t.answer.is_empty()).then(|| rect(WORDS, y + 8.0, COPY.0, COPY.1));
        // Next to the face there is always room for it.
        y = copy.map_or(y.max(says.y + FACE), |r| r.bottom()) + 16.0;
        all.push(Place { ask, says, broken: wrong, copy });
    }
    (all, y)
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let (all, _) = places(st, ui.p.shared(), ui.p.area().w);
    for (i, (t, r)) in st.chat.turns.iter().zip(&all).enumerate() {
        let busy = st.chat.busy && i + 1 == st.chat.turns.len();
        ui.p.fill(r.ask, 17.0, c.track);
        ui.para(&t.question, r.ask.inset(AIR.0, AIR.1), TEXT, c.text);

        // Level with the first line. While he works on it he is at his desk instead.
        let head = rect(SIDE, r.says.y - 5.0, FACE, FACE);
        if !busy && ui.p.sees(head) {
            rogue::face(ui.p, head, beside(&st.chat, i));
        }
        let ink = match t {
            t if !t.answer.is_empty() => c.text,
            t if t.failed.is_some() => c.warn,
            _ => c.dim,
        };
        ui.para(words(t, busy), rect(r.says.x, r.says.y, r.says.w, 1e5), TEXT, ink);
        if let Some(e) = broken(t) {
            ui.para(e, rect(r.broken.x, r.broken.y, r.broken.w, 1e5), TEXT, c.warn);
        }
        if let Some(b) = r.copy {
            let done = st.chat.copied == Some(i);
            ui.p.fill(b, 9.0, c.track);
            ui.p.icon(if done { g::CHECK } else { g::COPY }, b, 15.0, if done { c.good } else { c.text });
            ui.spot(b, if done { tr("Copied") } else { tr("Copy") }, 9.0,Act::CopyAnswer(i)).detail = t.answer.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;

    #[test]
    fn he_never_makes_the_same_face_twice_in_a_row() {
        let turn = |answer: &str| Turn { question: "?".into(), answer: answer.into(), failed: None };
        let mut k = Chat { turns: vec![turn("Yes."); 12], asked: 30, ..Default::default() };
        for visits in 0..20 {
            k.visits = visits;
            let all: Vec<Look> = (0..12).map(|i| beside(&k, i)).collect();
            assert!(all.windows(2).all(|w| w[0] != w[1]));
            assert_ne!(own(&k), all[11]);
            // The strip is not the header made small.
            assert_ne!(own(&k), own(&Chat { lowered: true, ..k.clone() }));
        }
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
        let turns = vec![Turn { question: "?".into(), answer: String::new(), failed: None }];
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
            st.chat.turns.push(Turn { question: question.into(), answer: answer.into(), failed: failed.map(String::from) });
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
    }
}
