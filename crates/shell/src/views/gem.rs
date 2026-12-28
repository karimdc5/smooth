//! Liquid glass for small things on a page: the tiles that the apps next to the tray icons are set in, and
//! whatever else is to look like them.
//!
//! `pane` goes below what is in the glass and `shine` over it. Both are part of the painted page: nothing is
//! blurred or animated here, so they cost nothing between two paintings.
use crate::state::IconRef;
use crate::ui::Ui;
use smooth_compose::Bitmap;
use smooth_compose::painter::{Outline, Paint, Painter};
use smooth_core::color::{rgb, Color};
use smooth_core::{rect, Rect};

/// The side of a tile.
const SIDE: f32 = 28.0;
/// How far its corners reach along its sides.
const CORNER: f32 = 12.5;
/// The picture of an app in it, and one from a program's tray icon. Those come small and are blurred by any stretching.
pub const APP: f32 = 18.0;
pub const TRAY: f32 = 16.0;
/// Glass without a colour of its own.
pub const CLEAR: Color = rgb(0x9fb0cc);

/// However large the glass, its reflections are only as high as this.
const REFLECTION: f32 = 14.0;
/// The same for the light that gathers at the bottom.
const GLOW: f32 = 12.0;

/// A box whose sides run into its corners without a visible seam.
fn shape(r: Rect, corner: f32) -> Outline {
    bent(r, corner, 0.26)
}
/// The same with the round corners that panels, fields and pills have.
fn round(r: Rect, corner: f32) -> Outline {
    bent(r, corner, 0.4477)
}
fn bent(r: Rect, corner: f32, full: f32) -> Outline {
    let e = corner.min(r.w / 2.0).min(r.h / 2.0);
    let k = e * full;
    let (l, t, b, q) = (r.x, r.y, r.bottom(), r.right());
    Outline::from(l, t + e)
        .curve((l, t + k), (l + k, t), (l + e, t))
        .line(q - e, t)
        .curve((q - k, t), (q, t + k), (q, t + e))
        .line(q, b - e)
        .curve((q, b - k), (q - k, b), (q - e, b))
        .line(l + e, b)
        .curve((l + k, b), (l, b - k), (l, b - e))
        .close()
}

/// The glass itself: a coloured body, light that gathers at its bottom and a little shadow.
pub fn pane(p: &mut Painter, r: Rect, corner: f32, tint: Color, dark: bool) {
    let all = shape(r, corner);
    for (d, a) in [(1.6, 0.10), (0.8, 0.16)] {
        p.draw(&shape(r.offset(0.0, d), corner), Paint::Flat(Color::BLACK.alpha(if dark { a } else { a * 0.6 })));
    }
    // What is behind the bar would make some tiles darker than others.
    p.draw(&all, Paint::Flat(if dark { rgb(0x2b2530).alpha(0.62) } else { rgb(0xeef0f5).alpha(0.45) }));
    let light = tint.mix(Color::WHITE, 0.4);
    let deep = tint.mix(Color::BLACK, if dark { 0.3 } else { 0.05 });
    p.draw(&all, Paint::Linear(&[(0.0, light.alpha(0.36)), (0.5, deep.alpha(0.40)), (1.0, tint.alpha(0.50))], (r.x, r.y), (r.x, r.bottom())));
    p.within(&all, |p| {
        let (at, reach) = ((r.cx(), r.bottom() + 1.0), (r.w * 0.62, (r.h * 0.42).min(GLOW)));
        p.draw(&Outline::oval(at.0, at.1, reach.0, reach.1), Paint::Radial(&[(0.0, light.alpha(0.70)), (0.55, tint.alpha(0.24)), (1.0, tint.alpha(0.0))], at, reach));
    });
}
/// A sign on a tile of tinted glass, for pages that show things off.
pub fn tile(ui: &mut Ui, r: Rect, tint: Color, glyph: char) {
    tinted(ui.p, r, r.h * 0.40, tint);
    ui.p.icon(glyph, r, r.h * 0.5, ink(tint, ui.c.dark));
}
/// What is reflected in it, faint enough to leave what is below as it is.
pub fn shine(p: &mut Painter, r: Rect, corner: f32) {
    let white = |a| Color::WHITE.alpha(a);
    let high = (r.h * 0.5).min(REFLECTION);
    p.within(&shape(r, corner), |p| {
        // The bright part ends in a curve, as on a drop.
        let top = Outline::oval(r.cx(), r.y + high * 0.06, r.w * 0.80, high * 0.92);
        p.draw(&top, Paint::Linear(&[(0.0, white(0.40)), (0.5, white(0.13)), (1.0, white(0.02))], (r.x, r.y), (r.x, r.y + high)));
    });
    // An edge that catches the light from above, and a little of it from below.
    let edge = [(0.0, white(0.80)), (0.3, white(0.26)), (0.65, white(0.10)), (1.0, white(0.44))];
    p.trace(&shape(r.inset(0.5, 0.5), corner - 0.5), 1.0, Paint::Linear(&edge, (r.x + r.w * 0.3, r.y), (r.x + r.w * 0.7, r.bottom())));
}

/// Tinted glass for a sign: one soft light from above and an edge as thin as a hair.
pub fn tinted(p: &mut Painter, r: Rect, corner: f32, tint: Color) {
    let down = ((r.x, r.y), (r.x, r.bottom()));
    p.draw(&shape(r, corner), Paint::Linear(&[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.13))], down.0, down.1));
    let edge = [(0.0, tint.mix(Color::WHITE, 0.3).alpha(0.42)), (1.0, tint.alpha(0.14))];
    p.trace(&shape(r.inset(0.5, 0.5), corner - 0.5), 1.0, Paint::Linear(&edge, down.0, down.1));
}
/// What a sign on it is painted in.
pub fn ink(tint: Color, dark: bool) -> Color {
    if dark {
        tint.mix(Color::WHITE, 0.38)
    } else {
        tint.mix(Color::BLACK, 0.35)
    }
}

/// A whole panel as one thick sheet of glass: light on its upper part and along the inside of its edge. It goes
/// below everything, and `rim` over it. The blur behind a panel is not made here.
pub fn sheet(p: &mut Painter, r: Rect, corner: f32) {
    const SHEEN: f32 = 28.0;
    let white = |a| Color::WHITE.alpha(a);
    p.within(&round(r, corner), |p| {
        p.draw(&round(r, corner), Paint::Linear(&[(0.0, white(0.10)), (1.0, white(0.0))], (r.x, r.y), (r.x, r.y + SHEEN)));
        p.trace(&round(r.inset(3.5, 3.5), corner - 3.5), 3.0, Paint::Flat(white(0.05)));
    });
}
/// The edge of a larger piece: light that comes from the upper left and leaves at the lower right.
pub fn rim(p: &mut Painter, r: Rect, corner: f32) {
    let white = |a| Color::WHITE.alpha(a);
    let edge = [(0.0, white(0.42)), (0.3, white(0.14)), (0.65, white(0.06)), (1.0, white(0.24))];
    p.trace(&round(r.inset(0.5, 0.5), corner - 0.5), 1.0, Paint::Linear(&edge, (r.x, r.y), (r.right(), r.bottom())));
}
/// The same soft light on a button that has a colour already.
pub fn light(p: &mut Painter, r: Rect, corner: f32) {
    let white = |a| Color::WHITE.alpha(a);
    p.draw(&round(r, corner), Paint::Linear(&[(0.0, white(0.12)), (1.0, white(0.0))], (r.x, r.y), (r.x, r.bottom())));
    p.trace(&round(r.inset(0.5, 0.5), corner - 0.5), 1.0, Paint::Linear(&[(0.0, white(0.28)), (1.0, white(0.04))], (r.x, r.y), (r.x, r.bottom())));
}
/// A pill of glass for buttons, which go on top of it. Fainter than a tile: there is writing next to it.
pub fn pill(p: &mut Painter, r: Rect, dark: bool) {
    let corner = r.h / 2.0;
    let white = |a| Color::WHITE.alpha(a);
    let all = round(r, corner);
    p.draw(&round(r.offset(0.0, 1.0), corner), Paint::Flat(Color::BLACK.alpha(if dark { 0.16 } else { 0.07 })));
    let body = if dark { [(0.0, white(0.15)), (0.55, white(0.06)), (1.0, white(0.11))] } else { [(0.0, white(0.75)), (0.55, white(0.40)), (1.0, white(0.60))] };
    p.draw(&all, Paint::Linear(&body, (r.x, r.y), (r.x, r.bottom())));
    p.within(&all, |p| {
        let high = r.h * 0.45;
        p.draw(&Outline::oval(r.cx(), r.y, r.w * 0.62, high), Paint::Linear(&[(0.0, white(0.16)), (1.0, white(0.0))], (r.x, r.y), (r.x, r.y + high)));
    });
    rim(p, r, corner);
}

/// What a program shows next to the clock, set in a tile: the logo of its app, so that it looks the same whether it is
/// running or not. Their own icons are often plain white, and then the glass is all one sees of them.
pub fn running(ui: &mut Ui, i: usize, r: Rect) {
    let st = ui.st;
    let app = st.behind(&st.tray[i]);
    let tint = app.as_deref().and_then(crate::here::by_id).map_or(CLEAR, |k| k.tint);
    match app.and_then(|k| st.icon(&k)) {
        Some(b) => set(ui, r, APP, tint, |ui, r| logo(ui, i, &b, r)),
        None => set(ui, r, TRAY, tint, |ui, r| ui.picture(&IconRef::File(format!("tray:{i}")), r)),
    }
}
/// The logo of the app behind a tray icon. If there is something on that icon at the moment, such as a call or a
/// message, a small light has its colour.
pub fn logo(ui: &mut Ui, i: usize, b: &Bitmap, r: Rect) {
    ui.p.image_fit(b, r, 1.0);
    if let Some(s) = ui.st.tray[i].image.as_ref().and_then(|p| smooth_core::color::signal(&b.bgra, &p.bgra)) {
        let (x, y, size) = (r.right() - r.w * 0.1, r.bottom() - r.h * 0.1, 1.2 + r.h * 0.145);
        ui.p.circle(x, y, size, ui.c.solid);
        ui.p.circle(x, y, size * 0.72, smooth_core::color::vivid(s));
    }
}
/// A picture of that size set in a tile, in the middle of `r`.
pub fn set(ui: &mut Ui, r: Rect, size: f32, tint: Color, picture: impl FnOnce(&mut Ui, Rect)) {
    let q = r.center(SIDE, SIDE);
    let q = rect(q.x.round(), q.y.round(), q.w, q.h);
    pane(ui.p, q, CORNER, tint, ui.c.dark);
    picture(ui, q.center(size, size));
    shine(ui.p, q, CORNER);
}
