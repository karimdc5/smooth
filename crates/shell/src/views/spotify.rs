//! Spotify: the song it has, where it is in it, how loud it is, and the words as they are sung.
use super::bar::percent;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::{Align, TextStyle};
use smooth_core::color::{rgb, Color};
use smooth_core::date::countdown;
use smooth_core::i18n::{polish, tr};
use smooth_core::{rect, Rect};
use smooth_platform::lyrics::{active, LyricsState};
use smooth_platform::media::{Cmd, Track};

const W: f32 = 396.0;
const PAD: f32 = 18.0;
const COVER: f32 = 92.0;
const SEEK: f32 = 34.0;
const KEYS: f32 = 44.0;
const VOLUME: f32 = 36.0;
const WORDS: f32 = 224.0;
/// A line while it is sung, and before and after that.
const SUNG: (f32, u16) = (19.0, 700);
const REST: (f32, u16) = (15.0, 600);
const PLAIN: f32 = 14.0;
/// Between two lines.
const AIR: f32 = 12.0;
/// The first and the last line can get to the middle too.
const ENDS: f32 = WORDS / 2.0 - 24.0;

/// Only this view says it, so both languages are here.
fn say(en: &'static str, pl: &'static str) -> &'static str {
    if polish() {
        pl
    } else {
        en
    }
}

/// The colour of Spotify's cover, if that is wanted and there is one.
pub fn color(st: &State) -> Color {
    st.spotify_cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}
/// Spotify's green, dark enough to be seen on light glass.
fn green(st: &State) -> Color {
    rgb(if st.pal.dark { 0x1ed760 } else { 0x12833b })
}

pub fn cover(ui: &Ui, t: &Track, r: Rect, radius: f32) {
    match &ui.st.spotify_cover {
        Some(k) => ui.p.image(&k.1, r, radius, 1.0),
        None => {
            ui.p.fill(r, radius, ui.c.track);
            ui.picture(&IconRef::App(t.app.clone()), r.center(r.w * 0.5, r.h * 0.5));
        }
    }
}

/// In how many seconds the panel has something else to show: another second, or another line.
pub fn next_change(st: &State) -> Option<f64> {
    let t = st.spotify.as_ref().filter(|t| t.playing)?;
    let now = t.now();
    if t.duration > 0.0 && now >= t.duration {
        return None;
    }
    let second = now.floor() + 1.0 - now;
    let line = match &st.lyrics {
        LyricsState::Synced(l) if st.spotify_lyrics_open => l.get(active(l, now).map_or(0, |i| i + 1)).map(|l| l.time - now),
        _ => None,
    };
    Some(line.map_or(second, |l| l.min(second)))
}

/// Which words are on show. Others cross-fade with them.
pub fn words_of(st: &State) -> String {
    match &st.spotify {
        Some(t) if st.spotify_lyrics_open => format!("{}\n{}\n{:?}", t.title, t.artist, std::mem::discriminant(&st.lyrics)),
        _ => String::new(),
    }
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let mut h = PAD + COVER + 14.0 + SEEK + 4.0 + KEYS + PAD;
    if st.spotify_sound().is_some() {
        h += 12.0 + VOLUME;
    }
    if st.spotify_lyrics_open {
        h += 14.0 + WORDS;
    }
    (W, h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let whole = ui.p.area();
    let Some(t) = &st.spotify else {
        return ui.empty(whole, g::CAST, "Spotify", say("Nothing is playing there", "Nic tam nie gra"));
    };
    let tint = color(st);
    ui.p.fill_gradient(whole, super::radius(&What::Spotify, whole.h), &[(0.0, tint.alpha(0.36)), (0.5, tint.alpha(0.13)), (1.0, tint.alpha(0.05))], false);
    let mut a = whole.inset(PAD, PAD);

    let mut top = a.cut_top(COVER);
    let art = top.cut_left(COVER);
    cover(ui, t, art, 15.0);
    ui.p.stroke(art, 15.0, 1.0, c.line);
    top.cut_left(14.0);
    let mic = top.cut_right(38.0).center(36.0, 36.0);
    top.cut_right(10.0);
    let on = st.spotify_lyrics_open;
    let ink = if on { green(st) } else { c.dim };
    ui.p.circle(mic.cx(), mic.cy(), 18.0, if on { ink.alpha(0.2) } else { c.track });
    ui.p.icon(g::MIC, mic, 17.0, ink);
    let label = say("Lyrics", "Tekst piosenki");
    let s = ui.spot(mic, label, 18.0, Act::SpotifyLyrics);
    s.role = Role::Toggle(on);
    s.tip = Some(label.into());
    ui.text(&t.title, rect(top.x, top.cy() - 24.0, top.w, 25.0), 17.0, 600, c.text);
    ui.text(if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist }, rect(top.x, top.cy() + 3.0, top.w, 19.0), 13.0, 400, c.dim);

    a.cut_top(14.0);
    seek(ui, t, a.cut_top(SEEK), tint);
    a.cut_top(4.0);
    transport(ui, t, a.cut_top(KEYS));
    if st.spotify_sound().is_some() {
        a.cut_top(12.0);
        volume(ui, a.cut_top(VOLUME), tint);
    }
    if on {
        a.cut_top(14.0);
        words(ui, a);
    }
}

fn seek(ui: &mut Ui, t: &Track, mut r: Rect, tint: Color) {
    let c = ui.c;
    let now = t.now();
    let line = r.cut_top(16.0);
    let bar = line.center(line.w, 5.0);
    ui.p.fill(bar, 2.5, c.track);
    if t.duration > 0.0 {
        let v = (now / t.duration).clamp(0.0, 1.0) as f32;
        let lit = tint.mix(c.text, 0.25);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(5.0), bar.h), 2.5, lit);
        if t.can_seek {
            ui.p.circle(bar.x + bar.w * v, bar.cy(), 6.0, c.text);
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::SpotifySeek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
        ui.right(&countdown(t.duration as i64), r, 11.5, 400, c.dim);
    }
    ui.text(&countdown(now as i64), r, 11.5, 400, c.dim);
}

fn transport(ui: &mut Ui, t: &Track, r: Rect) {
    let c = ui.c;
    let play = r.center(44.0, 44.0);
    for (can, x, glyph, label, cmd) in [(t.can_prev, -62.0, g::PREV, tr("Previous"), Cmd::SpotifyPrev), (t.can_next, 62.0, g::NEXT, tr("Next"), Cmd::SpotifyNext)] {
        let b = play.offset(x, 0.0).center(38.0, 38.0);
        ui.p.icon(glyph, b, 18.0, if can { c.text } else { c.faint });
        if can {
            ui.spot(b, label, 19.0, Act::Media(cmd));
        }
    }
    ui.p.circle(play.cx(), play.cy(), 22.0, c.text);
    ui.p.icon(if t.playing { g::PAUSE } else { g::PLAY }, play, 18.0, if c.dark { rgb(0x111114) } else { Color::WHITE });
    ui.spot(play, if t.playing { tr("Pause") } else { tr("Play") }, 22.0, Act::Media(Cmd::SpotifyToggle));
}

fn volume(ui: &mut Ui, mut r: Rect, tint: Color) {
    let (st, c) = (ui.st, ui.c);
    let Some(s) = st.spotify_sound() else { return };
    let glyph = match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    };
    let mute = r.cut_left(34.0).center(32.0, 32.0);
    ui.icon_button(mute, glyph, if s.muted { tr("Unmute") } else { tr("Mute") }, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
    r.cut_left(8.0);
    ui.right(&if s.muted { tr("Muted").to_string() } else { percent(s.volume) }, r.cut_right(56.0), 11.5, 400, c.dim);
    let line = r.center(r.w, 20.0);
    let bar = line.center(line.w, 5.0);
    let v = s.volume.clamp(0.0, 1.0);
    ui.p.fill(bar, 2.5, c.track);
    // Muted, it still shows how loud it is going to be.
    let lit = if s.muted { c.faint } else { tint.mix(c.text, 0.25) };
    ui.p.fill(rect(bar.x, bar.y, bar.w * v, bar.h), 2.5, lit);
    ui.p.circle(bar.x + bar.w * v, bar.cy(), 6.0, if s.muted { c.dim } else { c.text });
    let s = ui.spot(line, &format!("{} Spotify", tr("Volume")), 0.0, Act::Slide(Slide::App(s.exe.clone())));
    s.role = Role::Slider;
    s.glow = None;
    s.value = v;
}

fn words(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(r, 18.0, c.card);
    let list = r.inset(16.0, 0.0);
    match &st.lyrics {
        LyricsState::Idle | LyricsState::Loading => ui.empty(r, g::MIC, say("Looking for the lyrics…", "Szukam tekstu…"), ""),
        LyricsState::Unavailable => ui.empty(r, g::MIC, say("No lyrics for this song", "Brak tekstu tej piosenki"), say("Nobody has written them down yet", "Nikt go jeszcze nie spisał")),
        LyricsState::Synced(l) => ui.out.body = Some((list, places(ui.p.shared(), l.iter().map(|l| l.text.as_str()), list.w).1)),
        LyricsState::Plain(l) => ui.out.body = Some((list, plain_height(ui.p.shared(), &l.join("\n"), list.w))),
    }
}

/// The place of each line. There is always room for it to be the one being sung, so nothing moves
/// when its turn comes.
fn places<'a>(sh: &Shared, lines: impl Iterator<Item = &'a str>, w: f32) -> (Vec<Rect>, f32) {
    let mut y = ENDS;
    let all: Vec<_> = lines
        .map(|t| {
            let h = sh.measure(sung(t), SUNG.0, SUNG.1, Some(w)).1.ceil();
            let r = rect(0.0, y, w, h);
            y += h + AIR;
            r
        })
        .collect();
    (all, y - AIR + ENDS)
}
/// Where nobody sings there is a note.
fn sung(t: &str) -> &str {
    if t.is_empty() {
        "♪"
    } else {
        t
    }
}
fn plain_height(sh: &Shared, text: &str, w: f32) -> f32 {
    26.0 + 14.0 + sh.measure(text, PLAIN, 400, Some(w)).1.ceil() + 16.0
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let w = ui.p.area().w;
    match &st.lyrics {
        LyricsState::Synced(l) => {
            let now = st.spotify.as_ref().map_or(0.0, |t| t.now());
            let on = active(l, now);
            let (places, _) = places(ui.p.shared(), l.iter().map(|l| l.text.as_str()), w);
            for (i, (l, r)) in l.iter().zip(&places).enumerate() {
                let lit = on == Some(i);
                let (size, weight) = if lit { SUNG } else { REST };
                let color = match on {
                    _ if lit => c.text,
                    Some(k) if i < k => c.faint,
                    _ => c.dim,
                };
                let text = sung(&l.text);
                let h = ui.p.height(text, size, weight, r.w);
                ui.p.text(text, rect(r.x, r.cy() - h / 2.0, r.w, h + 1.0), TextStyle { size, weight, align: Align::Left, color, wrap: true });
            }
            // Before the first line, that one is what everybody waits for.
            ui.out.follow = places.get(on.unwrap_or(0)).copied();
        }
        LyricsState::Plain(l) => {
            ui.text(say("Not in time with the music", "Bez synchronizacji z muzyką"), rect(0.0, 14.0, w, 16.0), 11.5, 400, c.faint);
            let text = l.join("\n");
            ui.para(&text, rect(0.0, 40.0, w, 1e5), PLAIN, c.text);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_platform::lyrics::LyricLine;
    use std::time::Instant;

    fn state(position: f64, playing: bool) -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None };
        let mut st = State::new(Default::default(), look);
        st.spotify = Some(Track {
            app: "Spotify.exe".into(),
            title: "x".into(),
            artist: "y".into(),
            cover: None,
            playing,
            position,
            duration: 100.0,
            at: Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: true,
            sources: 1,
        });
        st
    }
    #[test]
    fn a_line_is_not_kept_waiting_for_the_second() {
        let mut st = state(10.5, true);
        st.lyrics = LyricsState::Synced([10.0, 10.7, 20.0].map(|time| LyricLine { time, text: "la".into() }).to_vec());
        let near = |st: &State, s: f64| (next_change(st).unwrap() - s).abs() < 0.1;
        assert!(near(&st, 0.5), "the words are not on show");
        st.spotify_lyrics_open = true;
        assert!(near(&st, 0.2));
        assert_eq!(next_change(&state(10.5, false)), None);
        assert_eq!(next_change(&state(100.0, true)), None);
    }
    #[test]
    fn the_volume_is_there_only_with_a_session() {
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let mut st = state(0.0, true);
        let without = size(&st, ctx).1;
        let session = |exe: &str| smooth_platform::audio::Session { exe: exe.into(), volume: 0.5, muted: false, playing: true };
        st.sound.sessions.push(session(r"C:\spotify\other.exe"));
        assert_eq!(size(&st, ctx).1, without);
        st.sound.sessions.push(session(r"C:\Apps\SPOTIFY.exe"));
        assert_eq!(size(&st, ctx).1, without + 12.0 + VOLUME);
    }
}
