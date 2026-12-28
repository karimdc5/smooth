//! Colours: the accent taken from the wallpaper and the palettes built from it.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

pub const fn rgb(hex: u32) -> Color {
    Color { r: ((hex >> 16) & 255) as f32 / 255.0, g: ((hex >> 8) & 255) as f32 / 255.0, b: (hex & 255) as f32 / 255.0, a: 1.0 }
}

impl Color {
    pub const WHITE: Color = rgb(0xffffff);
    pub const BLACK: Color = rgb(0);
    pub const fn alpha(self, a: f32) -> Color {
        Color { a, ..self }
    }
    pub fn mix(self, o: Color, t: f32) -> Color {
        let m = |a: f32, b: f32| a + (b - a) * t;
        Color { r: m(self.r, o.r), g: m(self.g, o.g), b: m(self.b, o.b), a: m(self.a, o.a) }
    }
    pub fn luminance(self) -> f32 {
        let f = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(self.r) + 0.7152 * f(self.g) + 0.0722 * f(self.b)
    }
    pub fn contrast(self, o: Color) -> f32 {
        let (a, b) = (self.luminance(), o.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    pub fn hsl(self) -> (f32, f32, f32) {
        let (mx, mn) = (self.r.max(self.g).max(self.b), self.r.min(self.g).min(self.b));
        let (l, d) = ((mx + mn) / 2.0, mx - mn);
        if d < 1e-5 {
            return (0.0, 0.0, l);
        }
        let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-5);
        let h = if mx == self.r {
            ((self.g - self.b) / d).rem_euclid(6.0)
        } else if mx == self.g {
            (self.b - self.r) / d + 2.0
        } else {
            (self.r - self.g) / d + 4.0
        };
        (h * 60.0, s.min(1.0), l)
    }
    pub fn from_hsl(h: f32, s: f32, l: f32) -> Color {
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let hp = h.rem_euclid(360.0) / 60.0;
        let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
        let (r, g, b) = match hp as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = l - c / 2.0;
        Color { r: r + m, g: g + m, b: b + m, a: 1.0 }
    }
    pub fn hex(self) -> String {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{:02x}{:02x}{:02x}", q(self.r), q(self.g), q(self.b))
    }
    pub fn parse(s: &str) -> Option<Color> {
        let h = s.trim().trim_start_matches('#');
        (h.len() == 6).then(|| u32::from_str_radix(h, 16).ok()).flatten().map(rgb)
    }
}

/// The hue covering the most of an image, weighted towards colours that read as colours.
/// `None` for a grey image.
pub fn accent(rgba: &[u8]) -> Option<Color> {
    let mut w = [0f32; 36];
    let mut sum = [(0f32, 0f32, 0f32); 36];
    let mut n = 0f32;
    for p in rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 128) {
        let c = Color { r: p[0] as f32 / 255.0, g: p[1] as f32 / 255.0, b: p[2] as f32 / 255.0, a: 1.0 };
        let (h, s, l) = c.hsl();
        n += 1.0;
        let k = s * (1.0 - (2.0 * l - 1.0).abs()).powf(0.7);
        if k < 0.06 {
            continue;
        }
        let i = (h / 10.0) as usize % 36;
        w[i] += k;
        sum[i].0 += c.r * k;
        sum[i].1 += c.g * k;
        sum[i].2 += c.b * k;
    }
    let smooth = |i: usize| w[i] + 0.6 * (w[(i + 1) % 36] + w[(i + 35) % 36]);
    let i = (0..36).max_by(|&a, &b| smooth(a).total_cmp(&smooth(b)))?;
    if w[i] < n * 0.004 || w[i] == 0.0 {
        return None;
    }
    let c = Color { r: sum[i].0 / w[i], g: sum[i].1 / w[i], b: sum[i].2 / w[i], a: 1.0 };
    Some(vivid(c))
}

/// A colour that `now` has and `usual` has not: the red of something unread or the green of a call, which programs
/// put on their small icons. Both are premultiplied BGRA. `None` if they only differ in shape or are grey.
pub fn signal(usual: &[u8], now: &[u8]) -> Option<Color> {
    // How much of a picture each hue covers, and what it looks like there.
    let hues = |px: &[u8]| {
        let (mut share, mut sum, mut n) = ([0f32; 36], [(0f32, 0f32, 0f32); 36], 0f32);
        for p in px.as_chunks::<4>().0.iter().filter(|p| p[3] > 128) {
            let v = |i: usize| (p[i] as f32 / p[3] as f32).min(1.0);
            let c = Color { r: v(2), g: v(1), b: v(0), a: 1.0 };
            let (h, s, l) = c.hsl();
            n += 1.0;
            if s > 0.45 && (0.2..0.85).contains(&l) {
                let i = (h / 10.0) as usize % 36;
                share[i] += 1.0;
                sum[i] = (sum[i].0 + c.r, sum[i].1 + c.g, sum[i].2 + c.b);
            }
        }
        (share.map(|s| s / n.max(1.0)), share, sum)
    };
    let around = |v: &[f32; 36], i: usize, reach: usize| (0..=reach * 2).map(|k| v[(i + 36 + k - reach) % 36]).sum::<f32>();
    let ((had, ..), (has, count, sum)) = (hues(usual), hues(now));
    let i = (0..36).filter(|&i| around(&has, i, 1) >= 0.02 && around(&had, i, 4) < 0.01).max_by(|&a, &b| has[a].total_cmp(&has[b]))?;
    (count[i] > 0.0).then(|| Color { r: sum[i].0 / count[i], g: sum[i].1 / count[i], b: sum[i].2 / count[i], a: 1.0 })
}

/// How much two pictures look the same, whatever their size, their margins and the places of small signs on them: 1 for
/// the same one and about 0 for any two. Both are premultiplied BGRA, with their width.
pub fn alike(a: (&[u8], u32), b: (&[u8], u32)) -> f32 {
    const N: usize = 12;
    // What is light and there, in a small square that fits what can be seen.
    let small = |(px, w): (&[u8], u32)| {
        let (px, w) = (px.as_chunks::<4>().0, w.max(1) as usize);
        let seen = || px.iter().enumerate().filter(|(_, p)| p[3] > 40).map(|(i, _)| (i % w, i / w));
        let (l, r) = (seen().map(|p| p.0).min()?, seen().map(|p| p.0).max()? + 1);
        let (t, b) = (seen().map(|p| p.1).min()?, seen().map(|p| p.1).max()? + 1);
        let part = |i: usize, from: usize, to: usize| {
            let at = |i: usize| from + (to - from) * i / N;
            at(i)..at(i + 1).max(at(i) + 1)
        };
        let cell = |x: usize, y: usize| {
            let (mut sum, mut n) = (0.0, 0.0);
            for p in part(y, t, b).flat_map(|y| part(x, l, r).filter_map(move |x| px.get(y * w + x))) {
                (sum, n) = (sum + p[0] as f32 + p[1] as f32 + p[2] as f32, n + 1.0);
            }
            sum / f32::max(n, 1.0)
        };
        let v: Vec<f32> = (0..N * N).map(|i| cell(i % N, i / N)).collect();
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        Some(v.into_iter().map(|x| x - mean).collect::<Vec<_>>())
    };
    let (Some(a), Some(b)) = (small(a), small(b)) else { return 0.0 };
    let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
    let size = (dot(&a, &a) * dot(&b, &b)).sqrt();
    if size > 1.0 { dot(&a, &b) / size } else { 0.0 }
}

/// Same hue, in the range where it works as an accent on dark and light glass.
pub fn vivid(c: Color) -> Color {
    let (h, s, l) = c.hsl();
    readable(Color::from_hsl(h, s.clamp(0.55, 0.85), l.clamp(0.58, 0.68)))
}
/// Same colour, only lighter where it would be lost on dark glass. A grey one stays grey.
pub fn readable(mut out: Color) -> Color {
    // Blues and violets look darker than their lightness says.
    for _ in 0..8 {
        if out.contrast(rgb(0x131318)) >= 5.0 {
            break;
        }
        out = out.mix(Color::WHITE, 0.08);
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub text: Color,
    pub dim: Color,
    pub faint: Color,
    pub card: Color,
    /// Buttons and the empty part of sliders, rings and switches.
    pub track: Color,
    /// What fields and pickers sit in, and what lies on top there: the chosen item.
    pub well: Color,
    pub raised: Color,
    /// Under the pointer.
    pub glow: Color,
    pub line: Color,
    pub accent: Color,
    pub on_accent: Color,
    /// Glass tint, top and bottom.
    pub tint: (Color, Color),
    /// The opaque fallback when Windows' transparency effects are off.
    pub solid: Color,
    pub rim: Color,
    pub good: Color,
    pub warn: Color,
    pub bad: Color,
}

impl Palette {
    pub fn new(dark: bool, accent: Color, strength: f32) -> Self {
        let (h, _, _) = accent.hsl();
        let strength = strength.clamp(0.3, 0.95);
        let on_accent = if accent.contrast(rgb(0x101014)) >= accent.contrast(Color::WHITE) { rgb(0x101014) } else { Color::WHITE };
        if dark {
            let base = Color::from_hsl(h, 0.16, 0.075);
            let deep = Color::from_hsl(h, 0.20, 0.055);
            Self {
                dark,
                text: rgb(0xf6f6f8),
                dim: Color::WHITE.alpha(0.66),
                faint: Color::WHITE.alpha(0.42),
                card: Color::WHITE.alpha(0.065),
                track: Color::WHITE.alpha(0.12),
                well: Color::WHITE.alpha(0.065),
                raised: Color::WHITE.alpha(0.17),
                glow: Color::WHITE.alpha(0.065),
                line: Color::WHITE.alpha(0.09),
                accent,
                on_accent,
                tint: (base.alpha(strength), deep.alpha((strength + 0.08).min(0.97))),
                solid: Color::from_hsl(h, 0.10, 0.09),
                rim: Color::WHITE.alpha(0.16),
                good: rgb(0x4ade80),
                warn: rgb(0xfbbf24),
                bad: rgb(0xf87171),
            }
        } else {
            // White glass needs more body than black, or a dark wallpaper makes it look dirty.
            let strength = 1.0 - (1.0 - strength) * 0.62;
            let base = Color::from_hsl(h, 0.30, 0.97);
            let mut accent = accent;
            while accent.contrast(Color::WHITE) < 4.5 {
                accent = accent.mix(Color::BLACK, 0.06);
            }
            Self {
                dark,
                text: rgb(0x16161a),
                dim: Color::BLACK.alpha(0.62),
                faint: Color::BLACK.alpha(0.44),
                card: Color::WHITE.alpha(0.46),
                track: Color::BLACK.alpha(0.08),
                well: Color::BLACK.alpha(0.055),
                raised: Color::WHITE.alpha(0.88),
                glow: Color::BLACK.alpha(0.045),
                line: Color::BLACK.alpha(0.08),
                accent,
                on_accent: Color::WHITE,
                tint: (base.alpha(strength), base.mix(Color::from_hsl(h, 0.35, 0.9), 0.6).alpha((strength + 0.06).min(0.97))),
                solid: Color::from_hsl(h, 0.16, 0.95),
                rim: Color::WHITE.alpha(0.7),
                good: rgb(0x16a34a),
                warn: rgb(0xb45309),
                bad: rgb(0xdc2626),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hsl_round_trip() {
        for c in [0x336699, 0xffcc00, 0x10ff80, 0x7f7f7f, 0xd76689] {
            let (h, s, l) = rgb(c).hsl();
            assert_eq!(Color::from_hsl(h, s, l).hex(), rgb(c).hex());
        }
    }
    #[test]
    fn a_dull_colour_becomes_readable_and_keeps_its_hue() {
        let c = readable(rgb(0x7b797d));
        assert!(c.contrast(rgb(0x131318)) >= 5.0);
        assert!(c.hsl().1 < 0.1, "grey stays grey");
        assert_eq!(readable(Color::WHITE), Color::WHITE);
    }
    #[test]
    fn accent_follows_the_image() {
        let img = |hex: u32, n: usize| [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255].repeat(n);
        let mut px = img(0x808080, 600);
        px.extend(img(0xd05070, 300));
        px.extend(img(0x3060c0, 100));
        let (h, ..) = accent(&px).unwrap().hsl();
        assert!(!(20.0..=330.0).contains(&h), "{h}");
        assert_eq!(accent(&img(0x404040, 100)), None);
        assert_eq!(accent(&[]), None);
    }
    #[test]
    fn a_signal_is_a_colour_the_logo_does_not_have() {
        let img = |parts: &[(u32, usize)]| parts.iter().flat_map(|(hex, n)| [*hex as u8, (hex >> 8) as u8, (hex >> 16) as u8, 255].repeat(*n)).collect::<Vec<u8>>();
        let logo = img(&[(0x5865f2, 700), (0xffffff, 300)]);
        // In a call: a dark disc with a green ring. Something unread: the logo with a red dot.
        let hue = |now: &[(u32, usize)]| signal(&logo, &img(now)).map(|c| c.hsl().0 as u32);
        assert!(hue(&[(0x202225, 180), (0x23a55a, 60)]).is_some_and(|h| (120..160).contains(&h)));
        assert!(hue(&[(0x5865f2, 160), (0xffffff, 60), (0xed4245, 20)]).is_some_and(|h| h > 340));
        assert_eq!(hue(&[(0x4752c4, 200), (0xffffff, 40)]), None, "the same blue, a little darker");
        assert_eq!(hue(&[(0xffffff, 200), (0x303030, 40)]), None, "a grey icon is only another style");
        assert_eq!((signal(&[], &[]), signal(&logo, &[])), (None, None));
    }
    #[test]
    fn a_picture_is_like_itself_at_any_size_and_unlike_others() {
        // A ring in the middle, with margins, and three bars.
        let draw = |n: i32, f: &dyn Fn(f32, f32) -> bool| -> Vec<u8> { (0..n * n).flat_map(|i| [if f((i % n) as f32 / n as f32, (i / n) as f32 / n as f32) { 255 } else { 0 }; 4]).collect() };
        let ring = |x: f32, y: f32| (0.2..0.4).contains(&(x - 0.5).hypot(y - 0.5));
        let bars = |x: f32, y: f32| y > 0.2 && y < 0.8 && (x * 5.0) as i32 % 2 == 0;
        // With a sign in its corner, as programs do.
        let signed = |x: f32, y: f32| ring(x, y) || (x - 0.75).hypot(y - 0.75) < 0.12;
        let (large, small, other, sign) = (draw(64, &ring), draw(20, &ring), draw(32, &bars), draw(32, &signed));
        assert!(alike((&large, 64), (&large, 64)) > 0.99);
        assert!(alike((&large, 64), (&small, 20)) > 0.8);
        assert!(alike((&large, 64), (&sign, 32)) > 0.5);
        assert!(alike((&large, 64), (&other, 32)) < 0.4);
        // Nothing to compare: empty, or one colour.
        assert_eq!(alike((&[], 0), (&large, 64)), 0.0);
        assert_eq!(alike((&[255; 64], 4), (&[255; 64], 4)), 0.0);
    }
    #[test]
    fn text_is_readable_on_every_accent() {
        for h in (0..360).step_by(15) {
            for dark in [true, false] {
                let p = Palette::new(dark, vivid(Color::from_hsl(h as f32, 0.9, 0.4)), 0.7);
                assert!(p.text.contrast(p.solid) > 7.0);
                assert!(p.on_accent.contrast(p.accent) > 3.0, "hue {h} dark {dark}: {}", p.on_accent.contrast(p.accent));
            }
        }
    }
}
