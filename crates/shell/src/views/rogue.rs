//! Rogue, the character of the local model: somebody in a dark hood with headphones on, of whom one sees
//! nothing but two glowing eyes. He is a face on the bar, a hologram in the chat, and sits at a desk there
//! while he works on an answer. Everything is curves and soft light, so he is as sharp in the bar as he is
//! large in the chat.
use smooth_compose::parts::{Act, Joint, Limb};
use smooth_compose::{Outline, Paint, Painter, Pose};
use smooth_core::color::{rgb, Color};
use smooth_core::{rect, Rect};
use smooth_motion::Cycle;
use std::time::Duration;

type Point = (f32, f32);

pub const RED: Color = rgb(0xff2b3f);
/// Where the light is strongest.
const HOT: Color = rgb(0xff5563);
/// Light that has lost its strength.
const EMBER: Color = rgb(0x8c1a34);
const NIGHT: Color = rgb(0x060308);
const WHITE: Color = Color::WHITE;
const BLACK: Color = Color::BLACK;

/// What his eyes say, and what hangs in the air next to him. He never beams.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// The one he is known by, on the bar.
    Sly,
    /// The same with less effort: the hologram.
    Cool,
    Alert,
    Angry,
    Sleepy,
    Fond,
    Puzzled,
    /// Something is broken.
    Glitch,
    SideEye,
    Unimpressed,
    Skeptical,
    Focused,
}
impl Look {
    /// Those he makes in the chat.
    pub const CHAT: [Look; 11] = [Look::Cool, Look::Alert, Look::Angry, Look::Sleepy, Look::Fond, Look::Puzzled, Look::Glitch, Look::SideEye, Look::Unimpressed, Look::Skeptical, Look::Focused];
}

#[derive(Clone, Copy)]
enum Eye {
    /// Half a moon under a straight lid: how high the lid is at the temple and at the nose, and how far
    /// down the eye goes.
    Lid(f32, f32, f32),
    Round,
    Heart,
    Bar,
}
#[derive(Clone, Copy, PartialEq)]
enum Mark {
    None,
    Shout,
    Vein,
    Snore,
    Heart,
    Question,
}
struct Features {
    eyes: [Eye; 2],
    /// Where he looks.
    gaze: Point,
    /// How his head is held.
    tilt: f32,
    mark: Mark,
}

fn features(look: Look) -> Features {
    use Eye::*;
    let f = |eye, gaze, tilt, mark| Features { eyes: [eye, eye], gaze, tilt, mark };
    match look {
        Look::Sly => f(Lid(-32.0, 7.0, 46.0), (0.0, 0.0), -3.0, Mark::None),
        Look::Cool => f(Lid(-24.0, 7.0, 32.0), (0.0, 4.0), -1.0, Mark::None),
        Look::Alert => f(Round, (0.0, 0.0), 0.0, Mark::Shout),
        Look::Angry => f(Lid(-40.0, 14.0, 34.0), (0.0, 12.0), -6.0, Mark::Vein),
        Look::Sleepy => f(Lid(-5.0, 1.0, 17.0), (0.0, 24.0), 5.0, Mark::Snore),
        Look::Fond => f(Heart, (0.0, 0.0), -3.0, Mark::Heart),
        Look::Puzzled => f(Lid(-34.0, 4.0, 46.0), (4.0, 0.0), 7.0, Mark::Question),
        Look::Glitch => f(Bar, (0.0, 8.0), 0.0, Mark::None),
        Look::SideEye => f(Lid(-15.0, -7.0, 32.0), (30.0, 2.0), 0.0, Mark::None),
        Look::Unimpressed => f(Lid(-3.0, -3.0, 36.0), (0.0, 4.0), 0.0, Mark::None),
        Look::Skeptical => Features { eyes: [Lid(2.0, 8.0, 27.0), Lid(-44.0, -26.0, 42.0)], gaze: (0.0, 4.0), tilt: 4.0, mark: Mark::None },
        Look::Focused => f(Lid(-15.0, 5.0, 23.0), (6.0, 16.0), 2.0, Mark::None),
    }
}

/// How finely he can be drawn.
#[derive(Clone, Copy)]
struct Pen {
    /// How many of his units go into a pixel.
    unit: f32,
    /// From 0 to 1: the smaller he is, the bolder his features have to be to be read.
    tiny: f32,
    /// Made of light: his edges shine all around.
    holo: bool,
}
impl Pen {
    /// For a head that is `k` pixels per unit.
    fn new(k: f32, holo: bool) -> Pen {
        Pen { unit: 1.0 / k.max(1e-4), tiny: ((46.0 - HEAD.w * k) / 18.0).clamp(0.0, 1.0), holo }
    }
    /// A line never gets thinner than can be seen.
    fn line(&self, w: f32) -> f32 {
        w.max(self.unit * 0.95)
    }
}

/// What his head takes up, in units of its own. The marks next to it are inside.
const HEAD: Rect = rect(34.0, 44.0, 566.0, 490.0);
/// What he turns his head around.
const NAPE: Point = (300.0, 320.0);

/// The face alone, as large as fits into `r`.
pub fn face(p: &mut Painter, r: Rect, look: Look) {
    let k = (r.w / HEAD.w).min(r.h / HEAD.h);
    let to = (r.cx() - HEAD.cx() * k, r.cy() - HEAD.cy() * k);
    p.posed(Pose { to, scale: (k, k), ..Default::default() }, |p| portrait(p, look, Pen::new(k, false)));
}

/// Head, eyes and mark.
fn portrait(p: &mut Painter, look: Look, pen: Pen) {
    let f = features(look);
    let whole = |p: &mut Painter| {
        p.posed(Pose { degrees: f.tilt, pivot: NAPE, ..Default::default() }, |p| {
            head(p, pen, f.mark, false);
            eyes(p, &f, pen);
        });
    };
    if look == Look::Glitch {
        // Torn into strips that are not where they should be. Few and far aside: in the chat he is so small
        // that thin strips, moved by a pixel or less, would only look like jagged edges.
        for (top, low, aside) in [(-100.0, 128.0, 0.0), (128.0, 214.0, 33.0), (214.0, 410.0, 0.0), (410.0, 472.0, -30.0), (472.0, 700.0, 0.0)] {
            // Each reaches a pixel under the next, or what is behind him would shine through the soft cut.
            let low = low + pen.unit;
            p.within(&Outline::from(-100.0, top).line(700.0, top).line(700.0, low).line(-100.0, low).close(), |p| p.posed(Pose { to: (aside, 0.0), ..Default::default() }, whole));
        }
        // Light along the cuts that fades out at both ends.
        for (x, y, w) in [(100.0, 128.0, 170.0), (420.0, 214.0, 170.0), (40.0, 410.0, 150.0), (330.0, 472.0, 170.0)] {
            p.trace(&Outline::from(x, y).line(x + w, y), pen.line(5.0), Paint::Linear(&[(0.0, RED.alpha(0.0)), (0.5, HOT), (1.0, RED.alpha(0.0))], (x, y), (x + w, y)));
        }
    } else {
        whole(p);
    }
    mark(p, f.mark, pen);
}

/// A line of light with its glow.
fn neon(p: &mut Painter, way: &Outline, width: f32, col: Color) {
    p.trace(way, width * 4.0, Paint::Flat(col.alpha(0.10)));
    p.trace(way, width * 2.2, Paint::Flat(col.alpha(0.20)));
    p.trace(way, width, Paint::Flat(col));
}

fn hood() -> Outline {
    Outline::from(335.0, 53.0)
        .curve((268.0, 62.0), (172.0, 138.0), (128.0, 205.0))
        .curve((88.0, 268.0), (58.0, 350.0), (64.0, 405.0))
        .curve((68.0, 445.0), (118.0, 455.0), (170.0, 466.0))
        .curve((215.0, 476.0), (250.0, 500.0), (270.0, 527.0))
        .curve((295.0, 500.0), (330.0, 480.0), (390.0, 468.0))
        .curve((450.0, 458.0), (515.0, 452.0), (526.0, 420.0))
        .curve((544.0, 350.0), (520.0, 230.0), (480.0, 160.0))
        .curve((445.0, 100.0), (385.0, 58.0), (335.0, 53.0))
        .close()
}
/// What one looks into.
fn opening() -> Outline {
    Outline::from(238.0, 150.0)
        .curve((180.0, 175.0), (112.0, 270.0), (86.0, 350.0))
        .curve((74.0, 390.0), (78.0, 418.0), (108.0, 432.0))
        .curve((160.0, 452.0), (230.0, 456.0), (270.0, 488.0))
        .curve((310.0, 460.0), (380.0, 448.0), (440.0, 438.0))
        .curve((486.0, 430.0), (506.0, 410.0), (490.0, 370.0))
        .curve((450.0, 270.0), (350.0, 170.0), (238.0, 150.0))
        .close()
}

/// All of the head but for the eyes. `flipped`: it is drawn as in a mirror, and writing has to be turned back.
fn head(p: &mut Painter, pen: Pen, mark: Mark, flipped: bool) {
    let cloth = if pen.holo { [rgb(0x5c1a34), rgb(0x2f1224), rgb(0x1a0a16)] } else { [rgb(0x4a2c42), rgb(0x261b2d), rgb(0x15101b)] };

    // Behind the hood: the cup on the far side and the band.
    let far = Outline::oval(72.0, 335.0, 29.0, 78.0);
    p.draw(&far, Paint::Linear(&[(0.0, rgb(0x2a1420)), (1.0, NIGHT)], (44.0, 300.0), (90.0, 340.0)));
    let edge = Outline::from(80.0, 260.0).curve((52.0, 266.0), (44.0, 300.0), (43.0, 335.0)).curve((44.0, 372.0), (52.0, 400.0), (68.0, 410.0));
    p.trace(&edge, pen.line(8.0), Paint::Linear(&[(0.0, HOT), (1.0, RED)], (60.0, 260.0), (60.0, 410.0)));
    let band = Outline::from(408.0, 92.0).curve((484.0, 100.0), (532.0, 160.0), (550.0, 262.0));
    p.trace(&band, 34.0, Paint::Linear(&[(0.0, rgb(0x2c2030)), (1.0, rgb(0x100b15))], (400.0, 60.0), (550.0, 250.0)));
    let shine = Outline::from(418.0, 77.0).curve((492.0, 88.0), (546.0, 146.0), (563.0, 218.0));
    p.trace(&shine, pen.line(8.0), Paint::Linear(&[(0.0, EMBER.alpha(0.3)), (0.5, HOT), (1.0, RED)], (420.0, 70.0), (563.0, 214.0)));

    let whole = hood();
    let hole = opening();
    p.draw(&whole, Paint::Linear(&[(0.0, cloth[0]), (0.42, cloth[1]), (1.0, cloth[2])], (150.0, 90.0), (470.0, 400.0)));
    p.within(&whole, |p| {
        // The side turned to the light, up to the seam.
        let side = Outline::from(335.0, 40.0).curve((300.0, 80.0), (262.0, 112.0), (238.0, 150.0)).curve((180.0, 175.0), (112.0, 270.0), (86.0, 350.0)).line(20.0, 420.0).line(20.0, 40.0).close();
        p.draw(&side, Paint::Linear(&[(0.0, rgb(0xb8375a).alpha(0.62)), (0.45, rgb(0x6a2a48).alpha(0.42)), (1.0, rgb(0x2a1a2c).alpha(0.0))], (140.0, 170.0), (236.0, 236.0)));
        // Round towards the back.
        p.draw(&whole, Paint::Radial(&[(0.0, BLACK.alpha(0.0)), (0.72, BLACK.alpha(0.0)), (1.0, BLACK.alpha(0.42))], (270.0, 250.0), (290.0, 330.0)));
        if pen.tiny < 1.0 {
            let seam = Outline::from(335.0, 53.0).curve((298.0, 82.0), (262.0, 114.0), (238.0, 150.0));
            p.trace(&seam, pen.line(4.0), Paint::Flat(BLACK.alpha(0.6)));
        }
    });
    let rim = if pen.holo { [HOT, RED, rgb(0xe0263c)] } else { [HOT, rgb(0xd42a48), EMBER] };
    p.trace(&whole, pen.line(if pen.holo { 7.0 } else { 5.0 }), Paint::Linear(&[(0.0, rim[0]), (0.45, rim[1]), (1.0, rim[2])], (90.0, 200.0), (520.0, 260.0)));

    p.draw(&hole, Paint::Linear(&[(0.0, rgb(0x1c0d18)), (0.35, rgb(0x0c060c)), (1.0, NIGHT)], (80.0, 330.0), (330.0, 330.0)));
    p.within(&hole, |p| {
        let cheeks = Outline::from(160.0, 200.0)
            .curve((112.0, 290.0), (108.0, 388.0), (150.0, 418.0))
            .curve((210.0, 452.0), (350.0, 450.0), (415.0, 412.0))
            .curve((450.0, 388.0), (456.0, 350.0), (450.0, 310.0))
            .line(300.0, 120.0)
            .close();
        p.draw(&cheeks, Paint::Flat(NIGHT));
        // What the eyes light up.
        p.draw(&cheeks, Paint::Radial(&[(0.0, RED.alpha(0.17)), (1.0, RED.alpha(0.0))], (270.0, 335.0), (190.0, 120.0)));
        if pen.tiny < 0.4 {
            let jaw = Outline::from(142.0, 236.0).curve((112.0, 310.0), (112.0, 392.0), (150.0, 418.0)).curve((210.0, 452.0), (350.0, 450.0), (415.0, 412.0)).curve((440.0, 394.0), (450.0, 370.0), (450.0, 340.0));
            p.trace(&jaw, pen.line(3.6).min(12.0), Paint::Linear(&[(0.0, RED.alpha(0.12)), (0.75, RED.alpha(0.9)), (1.0, RED)], (280.0, 230.0), (280.0, 440.0)));
        }
    });
    p.trace(&hole, pen.line(4.4), Paint::Linear(&[(0.0, RED), (0.6, rgb(0xe8263e)), (1.0, rgb(0xb01f38))], (180.0, 180.0), (480.0, 430.0)));

    // The cup on this side: cushion, shell, and the ring that glows.
    p.posed(Pose { degrees: -4.0, pivot: (552.0, 338.0), ..Default::default() }, |p| {
        p.draw(&Outline::oval(526.0, 334.0, 34.0, 88.0), Paint::Linear(&[(0.0, rgb(0x0b070e)), (1.0, rgb(0x2a1c2c))], (495.0, 300.0), (560.0, 380.0)));
        let shell = Outline::oval(552.0, 338.0, 43.0, 96.0);
        p.draw(&shell, Paint::Linear(&[(0.0, rgb(0x35253a)), (0.5, rgb(0x1a121f)), (1.0, NIGHT)], (512.0, 260.0), (590.0, 420.0)));
        p.trace(&shell, pen.line(3.0), Paint::Linear(&[(0.0, EMBER.alpha(0.9)), (1.0, EMBER.alpha(0.3))], (520.0, 250.0), (560.0, 430.0)));
        let ring = Outline::oval(563.0, 340.0, 24.0, 72.0);
        let wide = 13.0 + 5.0 * pen.tiny;
        p.trace(&ring, wide * 2.3, Paint::Flat(RED.alpha(0.16)));
        p.draw(&ring, Paint::Flat(NIGHT));
        p.trace(&ring, wide, Paint::Linear(&[(0.0, HOT), (0.5, RED), (1.0, HOT)], (540.0, 270.0), (585.0, 410.0)));
    });

    if pen.tiny < 0.6 {
        let turn = if flipped { -1.0 } else { 1.0 };
        p.posed(Pose { to: (416.0, 184.0), scale: (turn, 1.0), degrees: 14.0 * turn, ..Default::default() }, |p| if mark == Mark::Vein { vein(p, pen) } else { code(p, pen.line(8.5)) });
    }
}
/// `</>` around the origin.
fn code(p: &mut Painter, w: f32) {
    for way in [Outline::from(-28.0, -20.0).line(-50.0, 1.0).line(-28.0, 22.0), Outline::from(9.0, -29.0).line(-9.0, 29.0), Outline::from(28.0, -20.0).line(50.0, 1.0).line(28.0, 22.0)] {
        p.trace(&way, w * 2.4, Paint::Flat(RED.alpha(0.13)));
        p.trace(&way, w, Paint::Flat(RED));
    }
}
/// The sign of anger, in its place.
fn vein(p: &mut Painter, pen: Pen) {
    for i in 0..4 {
        p.posed(Pose { degrees: 90.0 * i as f32, ..Default::default() }, |p| {
            let way = Outline::from(13.0, -42.0).curve((13.0, -20.0), (20.0, -13.0), (42.0, -13.0));
            p.trace(&way, pen.line(11.0) * 2.0, Paint::Flat(RED.alpha(0.13)));
            p.trace(&way, pen.line(11.0), Paint::Flat(RED));
        });
    }
}

fn heart() -> Outline {
    Outline::from(0.0, 48.0)
        .curve((-14.0, 32.0), (-46.0, 14.0), (-46.0, -14.0))
        .curve((-46.0, -46.0), (-10.0, -50.0), (0.0, -24.0))
        .curve((10.0, -50.0), (46.0, -46.0), (46.0, -14.0))
        .curve((46.0, 14.0), (14.0, 32.0), (0.0, 48.0))
        .close()
}

impl Eye {
    /// Around the origin. `side`: -1 for the one on the left.
    fn shape(self, side: f32) -> Outline {
        const HALF: f32 = 45.0;
        let at = |x: f32, y: f32| (x * side, y);
        match self {
            Eye::Lid(outer, inner, deep) => {
                let (o, i) = (at(HALF, outer), at(-HALF, inner));
                Outline::from(o.0, o.1)
                    .line(i.0, i.1)
                    .curve(at(-HALF * 0.78, inner + (deep - inner) * 0.62), at(-HALF * 0.40, deep), at(HALF * 0.04, deep))
                    .curve(at(HALF * 0.62, deep), at(HALF * 1.04, outer + (deep - outer) * 0.52), o)
                    .close()
            }
            Eye::Round => Outline::oval(0.0, 0.0, 38.0, 51.0),
            Eye::Heart => heart(),
            Eye::Bar => Outline::corners(&[at(-43.0, -11.0), at(43.0, -19.0), at(43.0, 14.0), at(-43.0, 18.0)], 2.0),
        }
    }
}

fn eyes(p: &mut Painter, f: &Features, pen: Pen) {
    let grow = 1.0 + 0.42 * pen.tiny;
    // He is turned a little to the left, so that eye is further away.
    for (eye, (x, side, near)) in f.eyes.iter().zip([(191.0 - 4.0 * pen.tiny, -1.0, 0.94), (351.0 + 14.0 * pen.tiny, 1.0, 1.04)]) {
        p.posed(Pose { to: (x + f.gaze.0, 330.0 + f.gaze.1), scale: (near * grow, grow), ..Default::default() }, |p| {
            // Small, the lids have to be steeper to be seen, and the glow must not wash them out.
            let shape = match *eye {
                Eye::Lid(outer, inner, deep) => Eye::Lid(outer * (1.0 + 0.45 * pen.tiny), inner * (1.0 + 0.9 * pen.tiny), deep),
                other => other,
            }
            .shape(side);
            let glow = 1.0 - 0.65 * pen.tiny;
            p.draw(&Outline::oval(0.0, 4.0, 92.0, 78.0), Paint::Radial(&[(0.0, RED.alpha(0.46 * glow)), (0.45, RED.alpha(0.20 * glow)), (1.0, RED.alpha(0.0))], (0.0, 4.0), (92.0, 78.0)));
            p.trace(&shape, 13.0, Paint::Flat(RED.alpha(0.30 * glow)));
            p.trace(&shape, 5.0, Paint::Flat(rgb(0xff3548)));
            p.draw(&shape, Paint::Radial(&[(0.0, rgb(0xff6b76)), (0.6, rgb(0xff4757)), (1.0, rgb(0xff3548))], (0.0, 4.0), (56.0, 50.0)));
        });
    }
}

/// What hangs in the air next to his head.
fn mark(p: &mut Painter, mark: Mark, pen: Pen) {
    let w = pen.line(15.0).max(15.0 + 9.0 * pen.tiny);
    let red = Paint::Linear(&[(0.0, HOT), (1.0, RED)], (70.0, 60.0), (90.0, 220.0));
    let lines = |all: &[Outline], w: f32| {
        for o in all {
            p.trace(o, w * 2.1, Paint::Flat(RED.alpha(0.14)));
        }
        for o in all {
            p.trace(o, w, red);
        }
    };
    // A line that goes nowhere is a dot.
    let dot = |x: f32, y: f32| Outline::from(x, y).line(x + 0.1, y);
    match mark {
        Mark::None | Mark::Vein => {}
        Mark::Shout => lines(&[Outline::from(86.0, 84.0).line(103.0, 142.0), dot(111.0, 172.0), Outline::from(47.0, 130.0).line(74.0, 172.0), dot(88.0, 196.0)], w * 1.15),
        Mark::Question => lines(&[Outline::from(50.0, 98.0).curve((52.0, 58.0), (116.0, 58.0), (116.0, 98.0)).curve((116.0, 130.0), (83.0, 126.0), (83.0, 158.0)), dot(83.0, 193.0)], w),
        Mark::Snore => {
            let z = |x: f32, y: f32, q: f32| Outline::from(x, y).line(x + q, y - q * 0.16).line(x + q * 0.12, y + q).line(x + q * 1.12, y + q * 0.84);
            lines(&[z(478.0, 106.0, 54.0)], w * 0.95);
            lines(&[z(552.0, 58.0, 30.0)], w * 0.72);
        }
        Mark::Heart => {
            let k = 0.86 + 0.24 * pen.tiny;
            p.posed(Pose { to: (84.0, 118.0), scale: (k, k), degrees: -12.0, ..Default::default() }, |p| {
                p.trace(&heart(), 14.0, Paint::Flat(RED.alpha(0.16)));
                p.draw(&heart(), Paint::Linear(&[(0.0, HOT), (1.0, RED)], (0.0, -40.0), (0.0, 48.0)));
            });
        }
    }
}

// The hologram, in units of its own.

const MIDDLE: f32 = 745.0;
/// The head on the shoulders of the figure.
const NECK: (Point, f32) = ((396.0, 17.0), 1.09);
/// The figure with the light under its feet, without the rest of the stage.
const FIGURE: Rect = rect(410.0, 56.0, 670.0, 1016.0);

/// The figure on its ring, as large as fits into `r`.
pub fn figure(p: &mut Painter, r: Rect, look: Look) {
    let k = (r.w / FIGURE.w).min(r.h / FIGURE.h);
    p.posed(Pose { to: (r.cx() - FIGURE.cx() * k, r.cy() - FIGURE.cy() * k), scale: (k, k), ..Default::default() }, |p| {
        p.draw(&Outline::oval(MIDDLE, 1006.0, 330.0, 62.0), Paint::Radial(&[(0.0, RED.alpha(0.75)), (0.6, RED.alpha(0.3)), (1.0, RED.alpha(0.0))], (MIDDLE, 1006.0), (330.0, 62.0)));
        neon(p, &Outline::oval(MIDDLE, 1010.0, 300.0, 44.0), (1.2 / k).max(8.0), RED);
        body(p, 1.0 / k);
        let f = features(look);
        shoulders(p, |p| {
            let pen = Pen::new(k * NECK.1, true);
            head(p, pen, f.mark, false);
            eyes(p, &f, pen);
        });
    });
}
fn shoulders(p: &mut Painter, draw: impl FnOnce(&mut Painter)) {
    p.posed(Pose { to: NECK.0, scale: (NECK.1, NECK.1), ..Default::default() }, draw);
}

/// Everything below the head. `unit`: how much of it is a pixel.
fn body(p: &mut Painter, unit: f32) {
    let line = unit.max(6.0);
    let part = |o: Outline, light: f32| {
        p.draw(&o, Paint::Flat(rgb(0x14060e)));
        p.draw(&o, Paint::Linear(&[(0.0, rgb(0x3a1524)), (0.5, rgb(0x2a0c18)), (1.0, rgb(0x6a1022))], (MIDDLE, 540.0), (MIDDLE, 1030.0)));
        p.trace(&o, line * 2.6, Paint::Flat(RED.alpha(0.16)));
        p.trace(&o, line, Paint::Linear(&[(0.0, RED.alpha(light)), (1.0, HOT.alpha(light))], (MIDDLE, 560.0), (MIDDLE, 1000.0)));
    };
    // Boots, shorts, shirt.
    part(Outline::from(566.0, 900.0).curve((562.0, 940.0), (540.0, 950.0), (535.0, 992.0)).curve((532.0, 1024.0), (560.0, 1024.0), (610.0, 1022.0)).curve((660.0, 1020.0), (700.0, 1016.0), (702.0, 996.0)).line(710.0, 900.0).close(), 1.0);
    part(Outline::from(772.0, 900.0).line(780.0, 990.0).curve((782.0, 1022.0), (810.0, 1026.0), (870.0, 1026.0)).curve((924.0, 1026.0), (944.0, 1018.0), (940.0, 988.0)).curve((936.0, 950.0), (920.0, 940.0), (918.0, 900.0)).close(), 1.0);
    part(Outline::from(562.0, 780.0).line(545.0, 906.0).curve((600.0, 926.0), (660.0, 930.0), (710.0, 928.0)).line(724.0, 868.0).line(738.0, 868.0).line(758.0, 930.0).curve((820.0, 934.0), (890.0, 926.0), (936.0, 906.0)).line(912.0, 780.0).close(), 1.0);
    part(Outline::corners(&[(630.0, 600.0), (770.0, 600.0), (766.0, 798.0), (636.0, 798.0)], 6.0), 0.35);
    // Hands, sleeves and their cuffs.
    part(Outline::oval(520.0, 806.0, 36.0, 44.0), 1.0);
    part(Outline::oval(938.0, 808.0, 46.0, 44.0), 1.0);
    part(Outline::from(590.0, 590.0).curve((548.0, 610.0), (512.0, 670.0), (500.0, 724.0)).line(566.0, 744.0).line(604.0, 640.0).close(), 0.9);
    part(Outline::from(900.0, 580.0).curve((944.0, 606.0), (980.0, 664.0), (990.0, 726.0)).line(884.0, 750.0).line(856.0, 640.0).close(), 0.9);
    part(Outline::corners(&[(492.0, 706.0), (570.0, 728.0), (560.0, 778.0), (481.0, 756.0)], 12.0), 1.0);
    part(Outline::corners(&[(868.0, 738.0), (1000.0, 710.0), (1006.0, 762.0), (880.0, 786.0)], 14.0), 1.0);
    // The open jacket, and the hood on its shoulders.
    part(Outline::from(590.0, 590.0).curve((580.0, 660.0), (560.0, 730.0), (554.0, 798.0)).curve((580.0, 812.0), (610.0, 820.0), (638.0, 820.0)).curve((646.0, 760.0), (658.0, 700.0), (656.0, 620.0)).close(), 1.0);
    part(Outline::from(744.0, 620.0).curve((742.0, 690.0), (738.0, 750.0), (738.0, 818.0)).curve((790.0, 824.0), (850.0, 822.0), (888.0, 812.0)).curve((880.0, 740.0), (858.0, 680.0), (858.0, 600.0)).close(), 1.0);
    part(Outline::from(600.0, 512.0).curve((560.0, 524.0), (536.0, 546.0), (546.0, 566.0)).curve((600.0, 588.0), (660.0, 610.0), (695.0, 652.0)).curve((736.0, 604.0), (800.0, 572.0), (880.0, 580.0)).curve((920.0, 586.0), (948.0, 602.0), (962.0, 610.0)).curve((978.0, 592.0), (990.0, 570.0), (994.0, 548.0)).curve((986.0, 520.0), (970.0, 500.0), (940.0, 490.0)).close(), 1.0);
    for (x, low) in [(655.0, 692.0), (742.0, 716.0)] {
        neon(p, &Outline::from(x, 612.0).line(x, low), line * 1.3, HOT);
    }
}

/// Where he is seen from head to toe, and moves. Both are only in the chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    /// Before anything is said: a hologram.
    Hologram,
    /// While he works on an answer: at his laptop.
    Desk,
}
impl Scene {
    /// In units of its own.
    pub const fn size(self) -> (f32, f32) {
        match self {
            Scene::Hologram => (1440.0, 1200.0),
            Scene::Desk => (180.0, 100.0),
        }
    }
    /// From back to front. What hangs on another piece names it.
    const fn pieces(self) -> &'static [(Piece, Option<usize>)] {
        match self {
            Scene::Hologram => &[(Piece::Stage, None), (Piece::Beam, None), (Piece::Figure, None), (Piece::Gaze, Some(2))],
            Scene::Desk => &DESK,
        }
    }
}

// The desk.

/// Corners of the lower half of the laptop: near him on this side, at the hinge on this side, and so on.
const DECK: [Point; 4] = [(44.0, 83.0), (94.0, 94.0), (142.0, 81.0), (92.0, 70.0)];
const LID: [Point; 4] = [(94.0, 94.0), (142.0, 81.0), (159.0, 40.0), (115.0, 43.0)];
/// A place on it: `u` from the hands to the hinge, `v` from this side to the far one.
fn deck(u: f32, v: f32) -> Point {
    let [a, b, _, d] = DECK;
    (a.0 + u * (b.0 - a.0) + v * (d.0 - a.0), a.1 + u * (b.1 - a.1) + v * (d.1 - a.1))
}
const ROWS: usize = 5;
const COLUMNS: usize = 10;
fn key(row: usize, column: usize) -> Outline {
    let (du, dv) = (0.54 / ROWS as f32, 0.88 / COLUMNS as f32);
    let (u, v) = (0.42 + row as f32 * du, 0.06 + column as f32 * dv);
    let (a, b) = (du * 0.14, dv * 0.14);
    Outline::corners(&[deck(u + a, v + b), deck(u + du - a, v + b), deck(u + du - a, v + dv - b), deck(u + a, v + dv - b)], 0.7)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    Stage,
    Beam,
    Figure,
    Gaze,
    Torso,
    Head,
    Eyes,
    Laptop,
    Glow,
    /// Keys that light up under a finger.
    Struck(usize),
    FarArm,
    FarFingers(usize),
    Lid,
    NearArm,
    NearFingers(usize),
}
const DESK: [(Piece, Option<usize>); 16] = [
    (Piece::Torso, None),
    (Piece::Head, None),
    (Piece::Eyes, Some(1)),
    (Piece::Laptop, None),
    (Piece::Glow, Some(3)),
    (Piece::Struck(0), Some(3)),
    (Piece::Struck(1), Some(3)),
    (Piece::Struck(2), Some(3)),
    (Piece::Struck(3), Some(3)),
    (Piece::FarArm, None),
    (Piece::FarFingers(0), Some(9)),
    (Piece::FarFingers(1), Some(9)),
    (Piece::Lid, None),
    (Piece::NearArm, None),
    (Piece::NearFingers(0), Some(13)),
    (Piece::NearFingers(1), Some(13)),
];

// How he moves. The head nods to the music; each hand has a rhythm of its own, so that together they
// never seem to repeat.
const BEAT: f32 = 1.16;
const NEAR: f32 = 1.7;
const FAR: f32 = 2.1;
const fn cycle(secs: f32, keys: &'static [(f32, f32)]) -> Cycle {
    Cycle { secs, keys }
}
/// Lift, strike, spring back a little too far, rest. Down is positive.
const STRIKES: [&[(f32, f32)]; 2] = [
    &[(0.0, 0.0), (0.05, -2.2), (0.10, 1.5), (0.15, -0.5), (0.19, 0.0), (0.38, 0.0), (0.43, -2.2), (0.48, 1.5), (0.53, -0.5), (0.57, 0.0), (0.74, 0.0), (0.79, -2.4), (0.84, 1.6), (0.89, -0.5), (0.93, 0.0), (1.0, 0.0)],
    &[(0.0, 0.0), (0.18, 0.0), (0.23, -2.4), (0.28, 1.6), (0.33, -0.5), (0.37, 0.0), (0.56, 0.0), (0.61, -2.2), (0.66, 1.5), (0.71, -0.5), (0.75, 0.0), (0.90, 0.0), (0.94, -1.4), (0.97, 1.2), (1.0, 0.0)],
];
/// The light under the finger comes with the strike and goes slowly.
const FLASHES: [&[(f32, f32)]; 2] = [
    &[(0.0, 0.0), (0.08, 0.0), (0.10, 1.0), (0.30, 0.0), (0.46, 0.0), (0.48, 1.0), (0.68, 0.0), (0.82, 0.0), (0.84, 1.0), (1.0, 0.0)],
    &[(0.0, 0.0), (0.26, 0.0), (0.28, 1.0), (0.48, 0.0), (0.64, 0.0), (0.66, 1.0), (0.86, 0.0), (0.95, 0.0), (0.97, 0.8), (1.0, 0.0)],
];

/// What he does besides, for as long as something goes on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Manner {
    #[default]
    Plain,
    /// Something is looked up: he leans towards the screen and reads along.
    Reading,
    /// He thinks hard, and looks at the ceiling.
    Pondering,
    /// Nobody has said anything for a while.
    Dozing,
}
/// What he does once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whim {
    /// A slow no.
    Shake,
    /// Of the eyes.
    Roll,
    /// Somebody is there after all.
    Startle,
    /// Up on his toes, for a day that begins.
    Hail,
}
const fn does(limb: usize, joint: Joint, secs: f32, keys: &'static [(f32, f32)], again: bool) -> Act {
    Act { limb, joint, secs, keys, again }
}
/// Where his head and his eyes are among the pieces.
const AT_HEAD: usize = 1;
const AT_EYES: usize = 2;
const AT_FIGURE: usize = 2;
const AT_GAZE: usize = 3;
impl Manner {
    pub fn acts(self, scene: Scene) -> Vec<Act> {
        match (self, scene) {
            (Manner::Reading, Scene::Desk) => vec![
                does(0, Joint::X, 0.3, &[(1.0, 2.4)], false),
                does(AT_HEAD, Joint::X, 0.3, &[(1.0, 6.0)], false),
                does(AT_HEAD, Joint::Turn, 0.3, &[(1.0, 8.0)], false),
                // Along the line and quickly back, as eyes do.
                does(AT_EYES, Joint::X, 1.5, &[(0.0, -2.2), (0.36, 2.2), (0.46, -2.2), (0.86, 2.2), (1.0, -2.2)], true),
                does(AT_EYES, Joint::Y, 3.0, &[(0.0, 0.0), (0.20, 0.0), (0.26, 1.0), (0.46, 1.0), (0.52, 2.0), (0.92, 2.0), (1.0, 0.0)], true),
            ],
            (Manner::Pondering, Scene::Desk) => vec![
                does(AT_HEAD, Joint::Turn, 0.5, &[(1.0, -9.0)], false),
                does(AT_EYES, Joint::Y, 0.5, &[(1.0, -3.4)], false),
                does(AT_EYES, Joint::X, 6.0, &[(0.0, 1.8), (0.4, 1.8), (0.5, -1.4), (0.9, -1.4), (1.0, 1.8)], true),
            ],
            (Manner::Dozing, Scene::Hologram) => vec![
                does(AT_FIGURE, Joint::Turn, 1.6, &[(1.0, 3.2)], false),
                does(AT_FIGURE, Joint::Y, 1.6, &[(1.0, 10.0)], false),
                // The lids fall, open once more, and fall for good.
                does(AT_GAZE, Joint::Tall, 2.2, &[(0.35, 0.3), (0.55, 0.75), (1.0, 0.18)], false),
                does(AT_GAZE, Joint::Y, 2.2, &[(1.0, 16.0)], false),
            ],
            _ => vec![],
        }
    }
}
impl Whim {
    pub fn acts(self, scene: Scene) -> Vec<Act> {
        match (self, scene) {
            (Whim::Shake, Scene::Desk) => vec![
                does(AT_HEAD, Joint::Turn, 1.6, &[(0.0, 0.0), (0.16, -9.0), (0.40, 9.0), (0.64, -8.0), (0.84, 4.0), (1.0, 0.0)], false),
                does(AT_HEAD, Joint::X, 1.6, &[(0.0, 0.0), (0.16, -4.0), (0.40, 4.0), (0.64, -3.6), (0.84, 1.6), (1.0, 0.0)], false),
                does(AT_EYES, Joint::Tall, 1.6, &[(0.0, 1.0), (0.14, 0.5), (0.84, 0.5), (1.0, 1.0)], false),
            ],
            (Whim::Roll, Scene::Desk) => vec![
                does(AT_EYES, Joint::X, 1.1, &[(0.0, 0.0), (0.22, -4.0), (0.48, 0.0), (0.74, 4.0), (1.0, 0.0)], false),
                does(AT_EYES, Joint::Y, 1.1, &[(0.0, 0.0), (0.22, -2.4), (0.48, -6.0), (0.74, -2.4), (1.0, 0.0)], false),
                does(AT_HEAD, Joint::Turn, 1.1, &[(0.0, 0.0), (0.48, -7.0), (0.80, 2.0), (1.0, 0.0)], false),
            ],
            (Whim::Startle, Scene::Hologram) => vec![
                does(AT_FIGURE, Joint::Y, 0.6, &[(0.0, 0.0), (0.28, -46.0), (0.62, 0.0), (0.80, -10.0), (1.0, 0.0)], false),
                does(AT_GAZE, Joint::Tall, 0.6, &[(0.0, 1.0), (0.2, 1.25), (0.7, 1.25), (1.0, 1.0)], false),
            ],
            (Whim::Hail, Scene::Hologram) => vec![
                does(AT_FIGURE, Joint::Y, 1.1, &[(0.0, 0.0), (0.18, -52.0), (0.38, 0.0), (0.56, -30.0), (0.74, 0.0), (1.0, 0.0)], false),
                does(AT_FIGURE, Joint::Turn, 1.1, &[(0.0, 0.0), (0.20, -4.0), (0.56, 4.0), (0.80, -1.0), (1.0, 0.0)], false),
            ],
            _ => vec![],
        }
    }
}

/// The parts of a scene for the compositor.
pub fn limbs(scene: Scene) -> Vec<Limb> {
    /// How far below his seat he is when he is first seen: he rises into it.
    const RISE: Point = (0.0, 12.0);
    let ms = Duration::from_millis;
    scene
        .pieces()
        .iter()
        .map(|&(piece, on)| {
            let none = (0.0, 0.0);
            let blink: &[(f32, f32)] = &[(0.0, 1.0), (0.60, 1.0), (0.62, 0.08), (0.65, 1.0), (0.69, 1.0), (0.71, 0.08), (0.74, 1.0), (1.0, 1.0)];
            let (r, pivot, moves, from, after) = match piece {
                Piece::Stage => (rect(0.0, 0.0, 1440.0, 1200.0), (715.0, 970.0), vec![], none, ms(0)),
                Piece::Beam => (rect(0.0, 0.0, 1440.0, 1200.0), (715.0, 970.0), vec![(Joint::Shine, cycle(3.8, &[(0.0, 0.72), (0.5, 1.0), (1.0, 0.72)]))], none, ms(60)),
                // He floats, but never through the floor.
                Piece::Figure => (rect(380.0, 6.0, 670.0, 1010.0), (715.0, 970.0), vec![(Joint::Y, cycle(4.6, &[(0.0, 0.0), (0.5, -13.0), (1.0, 0.0)]))], (0.0, 60.0), ms(60)),
                Piece::Gaze => (rect(440.0, 220.0, 480.0, 260.0), (650.0, 337.0), vec![(Joint::Tall, cycle(5.3, blink))], none, ms(0)),
                Piece::Torso => (rect(22.0, 56.0, 70.0, 44.0), (54.0, 98.0), vec![(Joint::Tall, cycle(BEAT, &[(0.0, 1.0), (0.42, 0.978), (1.0, 1.0)]))], RISE, ms(0)),
                Piece::Head => (
                    rect(14.0, -4.0, 82.0, 74.0),
                    (54.0, 62.0),
                    vec![
                        (Joint::Y, cycle(BEAT, &[(0.0, 0.0), (0.42, 1.7), (0.72, -0.3), (1.0, 0.0)])),
                        (Joint::Turn, cycle(BEAT * 2.0, &[(0.0, -1.2), (0.21, 1.6), (0.5, -0.4), (0.71, 2.2), (1.0, -1.2)])),
                    ],
                    RISE,
                    ms(0),
                ),
                Piece::Eyes => {
                    let look: &[(f32, f32)] = &[(0.0, 0.0), (0.22, 0.0), (0.26, 1.0), (0.50, 1.0), (0.54, 0.0), (1.0, 0.0)];
                    (rect(32.0, 20.0, 60.0, 38.0), (62.0, 40.0), vec![(Joint::Tall, cycle(4.3, blink)), (Joint::X, cycle(5.1, look))], none, ms(0))
                }
                Piece::Laptop => (rect(0.0, 66.0, 180.0, 34.0), (90.0, 90.0), vec![], (14.0, 14.0), ms(40)),
                Piece::Glow => (rect(40.0, 62.0, 100.0, 38.0), (90.0, 82.0), vec![(Joint::Shine, cycle(BEAT * 2.0, &[(0.0, 0.62), (0.5, 1.0), (1.0, 0.62)]))], none, ms(0)),
                Piece::Struck(i) => (rect(62.0, 66.0, 46.0, 32.0), (85.0, 82.0), vec![(Joint::Shine, cycle(if i < 2 { NEAR } else { FAR }, FLASHES[i % 2]))], none, ms(0)),
                Piece::FarArm => (
                    rect(66.0, 56.0, 42.0, 34.0),
                    (76.0, 66.0),
                    vec![(Joint::X, cycle(FAR, &[(0.0, 0.0), (0.3, 1.3), (0.62, -0.9), (1.0, 0.0)])), (Joint::Y, cycle(FAR / 2.0, &[(0.0, 0.0), (0.45, -0.9), (1.0, 0.0)]))],
                    RISE,
                    ms(30),
                ),
                Piece::FarFingers(i) => (rect(80.0, 66.0, 30.0, 22.0), (90.0, 75.0), vec![(Joint::Y, cycle(FAR, STRIKES[i]))], none, ms(0)),
                Piece::Lid => (rect(86.0, 34.0, 80.0, 64.0), (118.0, 88.0), vec![], (34.0, 0.0), ms(90)),
                Piece::NearArm => (
                    rect(22.0, 58.0, 62.0, 40.0),
                    (36.0, 72.0),
                    vec![(Joint::X, cycle(NEAR, &[(0.0, 0.0), (0.34, 1.6), (0.7, -0.8), (1.0, 0.0)])), (Joint::Y, cycle(NEAR / 2.0, &[(0.0, 0.0), (0.45, -1.0), (1.0, 0.0)]))],
                    RISE,
                    ms(30),
                ),
                Piece::NearFingers(i) => (rect(58.0, 72.0, 36.0, 24.0), (70.0, 82.0), vec![(Joint::Y, cycle(NEAR, STRIKES[i]))], none, ms(0)),
            };
            Limb { on, r, pivot, moves, from, after }
        })
        .collect()
}

/// One of the `limbs`, in the units of the scene.
pub fn limb(p: &mut Painter, scene: Scene, i: usize) {
    /// How large the hologram is in the chat, for its lines.
    const LARGE: f32 = 0.22;
    let light = Pen::new(LARGE * NECK.1, true);
    // The figure was measured with some room to the left and above.
    let placed = |p: &mut Painter, draw: &dyn Fn(&mut Painter)| p.posed(Pose { to: (-30.0, -44.0), ..Default::default() }, |p| draw(p));
    match scene.pieces()[i].0 {
        Piece::Stage => placed(p, &stage),
        Piece::Beam => placed(p, &beam),
        Piece::Figure => placed(p, &|p| {
            body(p, 1.0 / LARGE);
            shoulders(p, |p| head(p, light, Mark::None, false));
        }),
        Piece::Gaze => placed(p, &|p| shoulders(p, |p| eyes(p, &features(Look::Cool), light))),
        Piece::Torso => torso(p),
        Piece::Head => at_desk(p, |p, pen| {
            head(p, pen, Mark::None, true);
            // The keyboard lights up the edge of his hood.
            p.within(&hood(), |p| p.draw(&hood(), Paint::Radial(&[(0.0, RED.alpha(0.34)), (0.5, RED.alpha(0.11)), (1.0, RED.alpha(0.0))], (90.0, 520.0), (260.0, 190.0))));
        }),
        Piece::Eyes => at_desk(p, |p, pen| eyes(p, &features(Look::Focused), pen)),
        Piece::Laptop => {
            table(p);
            base(p);
        }
        Piece::Glow => {
            let (x, y) = deck(0.68, 0.42);
            // On the desk, not in the air below it.
            p.within(&top(), |p| p.draw(&Outline::oval(x, y, 46.0, 17.0), Paint::Radial(&[(0.0, RED.alpha(0.50)), (0.4, RED.alpha(0.24)), (1.0, RED.alpha(0.0))], (x, y), (46.0, 17.0))));
        }
        Piece::Struck(i) => {
            for (row, column) in [[(1, 2), (3, 1)], [(2, 0), (2, 3)], [(1, 6), (2, 5)], [(1, 7), (3, 4)]][i] {
                let k = key(row, column);
                p.trace(&k, 2.6, Paint::Flat(RED.alpha(0.45)));
                p.trace(&k, 1.0, Paint::Flat(rgb(0xff6a5e)));
                p.draw(&k, Paint::Flat(rgb(0xffb3a6)));
            }
        }
        Piece::FarArm => far_arm(p),
        Piece::FarFingers(i) => fingers(p, &[((86.0, 76.0), deck(0.44, 0.52)), ((88.5, 74.8), deck(0.45, 0.63)), ((91.0, 73.8), deck(0.45, 0.74)), ((93.2, 73.2), deck(0.43, 0.84))], i),
        Piece::Lid => lid(p),
        Piece::NearArm => near_arm(p),
        Piece::NearFingers(i) => fingers(p, &[((66.5, 83.0), deck(0.49, 0.06)), ((69.5, 81.4), deck(0.52, 0.17)), ((72.5, 80.0), deck(0.52, 0.28)), ((75.0, 79.0), deck(0.49, 0.39))], i),
    }
}

/// A scene as a still, `secs` after it has begun.
pub fn still(p: &mut Painter, scene: Scene, r: Rect, secs: f32) {
    let all = limbs(scene);
    let k = r.w / scene.size().0;
    // Things that hang on others come right after them, so a limb can draw its own.
    fn one(p: &mut Painter, scene: Scene, all: &[Limb], i: usize, secs: f32) {
        p.posed(all[i].pose(secs), |p| {
            limb(p, scene, i);
            (0..all.len()).filter(|c| all[*c].on == Some(i)).for_each(|c| one(p, scene, all, c, secs));
        });
    }
    p.posed(Pose { to: (r.x, r.y), scale: (k, k), ..Default::default() }, |p| (0..all.len()).filter(|i| all[*i].on.is_none()).for_each(|i| one(p, scene, &all, i, secs)));
}

/// What he stands on: two discs, their edges lit.
fn stage(p: &mut Painter) {
    for (y, rx, ry, thick) in [(1106.0, 690.0, 100.0, 34.0), (1012.0, 552.0, 74.0, 56.0)] {
        let dark = [(0.0, rgb(0x120509)), (0.3, rgb(0x3a0d18)), (0.5, rgb(0x210810)), (0.75, rgb(0x340c16)), (1.0, rgb(0x0e0407))];
        let side = Outline::from(MIDDLE - rx, y).line(MIDDLE - rx, y + thick).curve((MIDDLE - rx, y + thick + ry * 1.33), (MIDDLE + rx, y + thick + ry * 1.33), (MIDDLE + rx, y + thick)).line(MIDDLE + rx, y).close();
        p.draw(&side, Paint::Linear(&dark, (MIDDLE - rx, y), (MIDDLE + rx, y)));
        p.trace(&side, 4.0, Paint::Flat(EMBER.alpha(0.8)));
        p.draw(&Outline::oval(MIDDLE, y, rx, ry), Paint::Radial(&[(0.0, rgb(0x4a0d1a)), (0.6, rgb(0x1f070f)), (1.0, rgb(0x12050a))], (MIDDLE, y), (rx, ry)));
        neon(p, &Outline::oval(MIDDLE, y, rx - 22.0, ry - 5.0), 8.0, RED);
    }
    for (rx, a) in [(400.0, 0.45), (330.0, 0.30)] {
        p.trace(&Outline::oval(MIDDLE, 1012.0, rx, rx * 0.136), 4.0, Paint::Flat(RED.alpha(a)));
    }
}
/// The light he is made of: it comes out of the floor and is lost on the way up.
fn beam(p: &mut Painter) {
    let (left, right, floor, ry) = (MIDDLE - 510.0, MIDDLE + 510.0, 1008.0, 66.0);
    let tube = Outline::from(left, 90.0).line(left, floor).curve((left, floor + ry * 1.33), (right, floor + ry * 1.33), (right, floor)).line(right, 90.0).close();
    p.draw(&tube, Paint::Linear(&[(0.0, RED.alpha(0.0)), (0.55, RED.alpha(0.07)), (1.0, RED.alpha(0.30))], (MIDDLE, 90.0), (MIDDLE, floor + ry)));
    for x in [left, right] {
        p.trace(&Outline::from(x, 100.0).line(x, floor), 5.0, Paint::Linear(&[(0.0, RED.alpha(0.0)), (0.5, RED.alpha(0.35)), (1.0, RED.alpha(0.85))], (x, 100.0), (x, floor)));
    }
    // Traces of data in the air on both sides.
    for (x, y, w, a) in [(275.0, 330.0, 74.0, 0.5), (275.0, 362.0, 44.0, 0.3), (300.0, 560.0, 92.0, 0.4), (270.0, 720.0, 60.0, 0.5), (270.0, 752.0, 104.0, 0.3), (1130.0, 300.0, 80.0, 0.4), (1160.0, 332.0, 50.0, 0.3), (1110.0, 520.0, 96.0, 0.5), (1150.0, 680.0, 66.0, 0.3), (1120.0, 712.0, 96.0, 0.45)] {
        p.trace(&Outline::from(x, y).line(x + w, y), 6.0, Paint::Flat(RED.alpha(a)));
    }
    p.draw(&Outline::oval(MIDDLE, 1012.0, 300.0, 44.0), Paint::Radial(&[(0.0, HOT.alpha(0.85)), (0.5, RED.alpha(0.42)), (1.0, RED.alpha(0.0))], (MIDDLE, 1012.0), (300.0, 44.0)));
}
/// Where his head is on his shoulders, turned to the screen.
fn at_desk(p: &mut Painter, draw: impl FnOnce(&mut Painter, Pen)) {
    let k = 0.122;
    let (x, y) = (HEAD.cx(), HEAD.cy());
    // Half a pixel to a unit of the desk: in the header he is as small as a profile picture.
    p.posed(Pose { to: (54.0 - x, 34.0 - y), scale: (-k, k), degrees: 5.0, pivot: (x, y), ..Default::default() }, |p| draw(p, Pen::new(k * 0.5, false)));
}

fn torso(p: &mut Painter) {
    let body = Outline::from(29.0, 90.0)
        .curve((26.0, 78.0), (28.0, 64.0), (45.0, 58.0))
        .line(66.0, 58.0)
        .curve((80.0, 63.0), (84.0, 74.0), (84.0, 90.0))
        .close();
    p.draw(&body, Paint::Linear(&[(0.0, rgb(0x3d2839)), (0.35, rgb(0x231929)), (1.0, rgb(0x120d17))], (32.0, 58.0), (82.0, 96.0)));
    p.within(&body, |p| {
        p.draw(&Outline::oval(57.0, 60.0, 24.0, 10.0), Paint::Radial(&[(0.0, BLACK.alpha(0.75)), (0.6, BLACK.alpha(0.4)), (1.0, BLACK.alpha(0.0))], (57.0, 60.0), (24.0, 10.0)));
        p.draw(&body, Paint::Radial(&[(0.0, RED.alpha(0.34)), (1.0, RED.alpha(0.0))], (84.0, 84.0), (26.0, 24.0)));
    });
    p.trace(&body, 0.8, Paint::Linear(&[(0.0, HOT), (0.6, RED.alpha(0.6)), (1.0, RED.alpha(0.2))], (27.0, 62.0), (84.0, 80.0)));
    // The strings of the hood.
    for (a, b) in [((57.0, 64.0), (56.0, 74.0)), ((66.0, 64.0), (67.5, 72.0))] {
        neon(p, &Outline::from(a.0, a.1).curve((a.0, a.1 + 3.0), (b.0, b.1 - 3.0), b), 1.3, RED);
    }
}

const TABLE: [f32; 4] = [90.0, 86.0, 86.0, 10.6];
fn top() -> Outline {
    let [x, y, rx, ry] = TABLE;
    Outline::oval(x, y, rx, ry)
}
/// A round, black desk with a thin lit edge.
fn table(p: &mut Painter) {
    let [x, y, rx, ry] = TABLE;
    p.draw(&Outline::oval(x, y + 2.8, rx, ry), Paint::Linear(&[(0.0, rgb(0x0b0b10)), (0.3, rgb(0x3a121d)), (0.55, rgb(0x1a0b12)), (1.0, rgb(0x08080b))], (x - rx, y), (x + rx, y)));
    let top = top();
    p.draw(&top, Paint::Linear(&[(0.0, rgb(0x251822)), (0.4, rgb(0x18111a)), (1.0, rgb(0x0c090e))], (x - 50.0, y - ry), (x + 40.0, y + ry)));
    let front = Outline::from(x - rx + 0.4, y).curve((x - rx + 0.4, y + ry * 0.55), (x - rx * 0.55, y + ry - 0.3), (x, y + ry - 0.3)).curve((x + rx * 0.55, y + ry - 0.3), (x + rx - 0.4, y + ry * 0.55), (x + rx - 0.4, y));
    p.trace(&front, 0.9, Paint::Linear(&[(0.0, RED.alpha(0.25)), (0.28, HOT), (0.62, RED.alpha(0.85)), (1.0, RED.alpha(0.2))], (x - rx, y), (x + rx, y)));
    // What stands on it.
    p.within(&top, |p| {
        for (x, y, rx, ry, a) in [(98.0, 89.0, 60.0, 10.0, 0.75), (42.0, 88.0, 24.0, 6.0, 0.5)] {
            p.draw(&Outline::oval(x, y, rx, ry), Paint::Radial(&[(0.0, BLACK.alpha(a)), (0.6, BLACK.alpha(a * 0.6)), (1.0, BLACK.alpha(0.0))], (x, y), (rx, ry)));
        }
    });
}

fn base(p: &mut Painter) {
    let low = DECK.map(|(x, y)| (x, y + 2.2));
    p.draw(&Outline::corners(&low, 3.0), Paint::Linear(&[(0.0, rgb(0x5a3a4a)), (0.6, rgb(0x2c1f2b)), (1.0, rgb(0x18121b))], low[0], low[1]));
    p.draw(&Outline::corners(&DECK, 3.0), Paint::Linear(&[(0.0, rgb(0x33272f)), (0.5, rgb(0x211922)), (1.0, rgb(0x141017))], DECK[0], DECK[2]));
    let (a, b) = (deck(0.05, 0.0), deck(0.97, 0.0));
    p.trace(&Outline::from(a.0, a.1).line(b.0, b.1), 0.7, Paint::Flat(HOT.alpha(0.75)));

    // Light comes up between the keys.
    let bed = Outline::corners(&[deck(0.40, 0.035), deck(0.98, 0.035), deck(0.98, 0.965), deck(0.40, 0.965)], 1.6);
    p.trace(&bed, 3.0, Paint::Flat(RED.alpha(0.16)));
    p.draw(&bed, Paint::Linear(&[(0.0, rgb(0xff4a48)), (1.0, rgb(0xe3121f))], deck(0.4, 0.0), deck(1.0, 0.4)));
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            p.draw(&key(row, column), Paint::Linear(&[(0.0, rgb(0x3a1016)), (1.0, rgb(0x1a080c))], deck(0.4, 0.0), deck(1.0, 0.5)));
        }
    }
}

fn lid(p: &mut Painter) {
    // The side of it that we see is lit by the keys.
    let edge = LID.map(|(x, y)| (x - 1.7, y - 0.2));
    p.draw(&Outline::corners(&edge, 3.2), Paint::Linear(&[(0.0, rgb(0xff5a50)), (0.3, rgb(0xb8283c)), (0.7, rgb(0xd42f45)), (1.0, HOT)], (LID[0].0, LID[0].1), (LID[3].0, LID[3].1)));
    let back = Outline::corners(&LID, 3.2);
    p.draw(&back, Paint::Linear(&[(0.0, rgb(0x3a2b39)), (0.4, rgb(0x211a25)), (1.0, rgb(0x100c13))], (116.0, 40.0), (134.0, 92.0)));
    p.within(&back, |p| {
        // A broad, soft reflection across the metal.
        let sheen = Outline::from(128.0, 36.0).line(148.0, 36.0).line(120.0, 96.0).line(100.0, 96.0).close();
        p.draw(&sheen, Paint::Linear(&[(0.0, WHITE.alpha(0.0)), (0.5, WHITE.alpha(0.085)), (1.0, WHITE.alpha(0.0))], (114.0, 62.0), (134.0, 70.0)));
        p.trace(&back, 1.3, Paint::Linear(&[(0.0, HOT), (0.5, RED.alpha(0.6)), (1.0, RED.alpha(0.25))], (118.0, 40.0), (136.0, 92.0)));
    });
    // The sign on his hood, seen at the angle of the lid.
    let on = |x: f32, y: f32| (127.6 + x * 0.142 - y * -0.03, 65.0 - x * 0.028 + y * 0.15);
    for way in [&[(-28.0, -20.0), (-50.0, 1.0), (-28.0, 22.0)][..], &[(9.0, -29.0), (-9.0, 29.0)], &[(28.0, -20.0), (50.0, 1.0), (28.0, 22.0)]] {
        let at: Vec<Point> = way.iter().map(|&(x, y)| on(x, y)).collect();
        let line = at[1..].iter().fold(Outline::from(at[0].0, at[0].1), |o, a| o.line(a.0, a.1));
        neon(p, &line, 1.25, RED);
    }
}

/// A sleeve along `way`, with light on its edge.
fn sleeve(p: &mut Painter, way: &Outline, width: f32, light: (Point, Point)) {
    p.trace(way, width + 1.4, Paint::Linear(&[(0.0, HOT), (0.5, rgb(0xb8243c)), (1.0, EMBER)], light.0, light.1));
    p.trace(way, width, Paint::Linear(&[(0.0, rgb(0x46303f)), (0.4, rgb(0x291d2e)), (1.0, rgb(0x150f1a))], light.0, light.1));
}
/// The back of a gloved hand and the end of the sleeve above it.
fn palm(p: &mut Painter, cuff: (Point, Point), at: Point, size: Point) {
    let hand = Outline::oval(at.0, at.1, size.0, size.1);
    p.draw(&hand, Paint::Radial(&[(0.0, rgb(0x4a3344)), (0.55, rgb(0x2b1e2c)), (1.0, rgb(0x170f19))], (at.0 - 1.5, at.1 - 2.0), (size.0 * 1.25, size.1 * 1.5)));
    p.trace(&hand, 0.7, Paint::Linear(&[(0.0, HOT.alpha(0.9)), (1.0, RED.alpha(0.5))], (at.0, at.1 - size.1), (at.0, at.1 + size.1)));
    let ((ax, ay), b) = cuff;
    let way = Outline::from(ax, ay).line(b.0, b.1);
    p.trace(&way, 4.2, Paint::Flat(RED));
    p.trace(&way, 3.0, Paint::Linear(&[(0.0, rgb(0x46303f)), (1.0, rgb(0x1c141f))], (ax, ay), b));
}

fn far_arm(p: &mut Painter) {
    // It comes out of the dark side of his body, so it has no edge there.
    let way = Outline::from(74.5, 69.0).curve((77.5, 71.0), (80.0, 72.8), (84.0, 73.5));
    p.trace(&way, 11.0, Paint::Linear(&[(0.0, rgb(0x1a121d)), (0.45, rgb(0x271b2a)), (1.0, rgb(0x3c2937))], (71.0, 68.0), (87.0, 72.0)));
    palm(p, ((85.6, 69.6), (84.0, 77.6)), (90.2, 74.4), (6.2, 4.4));
}

fn near_arm(p: &mut Painter) {
    let way = Outline::from(36.0, 71.0).curve((30.0, 86.0), (36.0, 90.0), (54.0, 84.6));
    sleeve(p, &way, 14.0, ((30.0, 66.0), (48.0, 95.0)));
    // The fold at the elbow.
    p.trace(&Outline::from(41.0, 79.0).curve((42.0, 82.0), (45.0, 82.0), (48.0, 80.8)), 1.1, Paint::Flat(BLACK.alpha(0.35)));
    palm(p, ((58.0, 78.0), (60.0, 88.0)), (67.6, 82.0), (8.0, 5.6));
}

/// Every other finger of a hand, from the knuckle to the tip. The far ones lie behind.
fn fingers(p: &mut Painter, all: &[(Point, Point)], which: usize) {
    for &(a, b) in all.iter().skip(which).step_by(2).rev() {
        let (dx, dy) = (b.0 - a.0, b.1 - 1.6 - a.1);
        let way = Outline::from(a.0, a.1).curve((a.0 + dx * 0.5, a.1 - 1.4), (a.0 + dx * 0.95, a.1 + dy * 0.15), (a.0 + dx, a.1 + dy));
        p.trace(&way, 4.7, Paint::Linear(&[(0.0, HOT.alpha(0.8)), (1.0, HOT)], a, b));
        p.trace(&way, 3.5, Paint::Linear(&[(0.0, rgb(0x4a3344)), (0.55, rgb(0x2b1e2c)), (1.0, rgb(0x3a1420))], (a.0, a.1 - 1.0), (b.0, b.1 + 0.6)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_moves_in_a_circle() {
        for (l, p) in [Scene::Hologram, Scene::Desk].into_iter().flat_map(|s| limbs(s).into_iter().zip(s.pieces())) {
            for (_, c) in &l.moves {
                let (first, last) = (c.keys[0], c.keys[c.keys.len() - 1]);
                assert_eq!((first.0, last.0, first.1), (0.0, 1.0, last.1), "{p:?}");
                assert!(c.keys.windows(2).all(|k| k[0].0 < k[1].0), "{p:?}");
            }
        }
    }
    #[test]
    fn whims_end_where_they_began() {
        for s in [Scene::Hologram, Scene::Desk] {
            for a in [Whim::Shake, Whim::Roll, Whim::Startle, Whim::Hail].into_iter().flat_map(|w| w.acts(s)) {
                let rest = if a.joint == Joint::Tall { 1.0 } else { 0.0 };
                assert_eq!((a.keys[0], a.keys[a.keys.len() - 1], a.again), ((0.0, rest), (1.0, rest), false));
            }
            for a in [Manner::Reading, Manner::Pondering, Manner::Dozing].into_iter().flat_map(|m| m.acts(s)) {
                assert!(a.limb < s.pieces().len() && a.keys[a.keys.len() - 1].0 == 1.0);
                assert!(!a.again || a.keys[0] == (0.0, a.keys[a.keys.len() - 1].1));
            }
        }
        assert_eq!([Scene::Desk.pieces()[AT_HEAD].0, Scene::Desk.pieces()[AT_EYES].0, Scene::Hologram.pieces()[AT_FIGURE].0, Scene::Hologram.pieces()[AT_GAZE].0], [Piece::Head, Piece::Eyes, Piece::Figure, Piece::Gaze]);
    }
    #[test]
    fn what_hangs_on_something_comes_after_it() {
        for all in [Scene::Hologram, Scene::Desk].map(Scene::pieces) {
            for (i, (_, on)) in all.iter().enumerate() {
                assert!(on.is_none_or(|o| o < i && all[o].1.is_none()));
            }
        }
    }
}
