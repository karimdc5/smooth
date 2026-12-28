//! The tutorial: everything there is, on a few pages. It comes up once by itself, after the welcome, and can be
//! opened again from the settings.
use super::gem;
use super::rogue::Scene;
use super::settings;
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{rgb, Color};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const SIDE: f32 = 30.0;
const HEAD: f32 = 56.0;
const FOOT: f32 = 66.0;
/// The title of a page and the line below it.
const TITLE: f32 = 88.0;
const GAP: f32 = 10.0;
const PAD: f32 = 14.0;
/// Narrower than this, the cards stand in one column.
const TWO: f32 = 620.0;
/// What he takes away from the title, beside the button above him.
const HIM: f32 = 216.0;
/// From one dot to the next.
const STEP: f32 = 24.0;
/// Room at the sides of what scrolls, for the edges of the glass.
const EDGE: f32 = 8.0;

/// One thing it can do.
struct Card {
    glyph: char,
    name: &'static str,
    text: &'static str,
    /// The keys for it, if there are any.
    keys: &'static str,
    /// The original Smooth does not have it.
    new: bool,
}
struct Sheet {
    glyph: char,
    title: &'static str,
    sub: &'static str,
    /// All of it is Rogue's, so it is new and needs Ollama.
    rogue: bool,
    cards: &'static [Card],
}

const fn old(glyph: char, name: &'static str, keys: &'static str, text: &'static str) -> Card {
    Card { glyph, name, text, keys, new: false }
}
const fn new(glyph: char, name: &'static str, keys: &'static str, text: &'static str) -> Card {
    Card { glyph, name, text, keys, new: true }
}

const SHEETS: [Sheet; 9] = [
    Sheet {
        glyph: g::LAMP,
        title: "Rogue, your own AI",
        sub: "He lives on the bar and thinks on this PC. Only what he looks up goes online.",
        rogue: true,
        cards: &[
            new(g::PERSON, "Ask him anything", "", "Click his red face on the bar. A green light on it says that an answer is ready."),
            new(g::SPEED, "Three ways to think", "", "Auto chooses for you, Quick is light on the PC while you play, Think hard takes its time."),
            new(g::GLOBE, "He looks things up", "", "News, prices, weather, sports, or a web page you give him, with links to where he read it."),
            new(g::ATTACH, "He reads what you give him", "", "Drop or paste up to 6 at once: PDF, Word, Excel, PowerPoint, code, text and pictures."),
            new(g::BOLT, "Watch him think", "", "His thoughts run by while he works, and a button stops him at any time."),
            new(g::EDIT, "Change your question", "", "Correct what you asked, let him try again, or copy the answer."),
            new(g::DOWN, "Keep him at the side", "", "Lower the chat to a small strip while he works, and raise it when you want it back."),
            new(g::SUN, "He has moods", "", "He greets you, sits down at his desk, rolls his eyes, and dozes off when it gets quiet."),
        ],
    },
    Sheet {
        glyph: g::CHECK,
        title: "Tell Rogue to do it",
        sub: "Write it like you would say it, in the same chat.",
        rogue: true,
        cards: &[
            new(g::TIMER, "Timers and reminders", "", "“Remind me to call the bank at 5.” It beeps and shows up on the bar."),
            new(g::TODO, "To-dos and calendar", "", "“Put milk on my list.” “Dentist on Friday at 3.”"),
            new(g::APPS, "Apps", "", "He opens them for you. To close one, he gives you a button to press."),
            new(g::VOLUME[3], "Music and sound", "", "Play, pause, next song, previous song, volume and mute."),
            new(g::BACK, "Take it back", "", "Undo is one click away, below what he did."),
            new(g::KEYBOARD, "Rogue from anywhere", "Ctrl+Alt+R", "Opens and closes him over any program, and brings along the text you selected."),
            new(g::TEXT, "Help with selected text", "", "Explain, fix, shorten, or translate it into English with one click."),
            new(g::PASTE, "Put it back", "", "Puts his version right in place of the text you selected."),
        ],
    },
    Sheet {
        glyph: g::SCREEN,
        title: "Rogue at your screen",
        sub: "The screen button next to the paperclip. He only looks or helps when you ask.",
        rogue: true,
        cards: &[
            new(g::CAMERA, "Look at my screen", "", "He sees what you see, so you can ask about it."),
            new(g::TARGET, "Show him where", "", "Say “in the bakery tab”, or drag the target onto any window or tab."),
            new(g::ACCESS, "Mouse and keyboard", "", "Say “control my pc and …” and he clicks, types and opens what he needs."),
            new(g::CHAT, "Messages", "", "He checks whom a message goes to, and asks when he is not sure."),
            new(g::STOP, "Stop him at once", "Esc", "Press Esc or just move the mouse, and he lets go."),
            new(g::INFO, "He asks first", "", "Before he buys, deletes, downloads, installs or closes something."),
            new(g::SHIELD, "What he never touches", "", "Terms, passwords, bank details, robot checks, security settings and terminals."),
        ],
    },
    Sheet {
        glyph: g::CORE,
        title: "Rogue's core",
        sub: "The fingerprint button in his chat. All of it stays on this PC, and you can change it.",
        rogue: true,
        cards: &[
            new(g::PERSON, "Soul", "", "Who he is and how he talks. Rewrite him, or bring the original back."),
            new(g::MEMORY, "Memory", "", "What he knows about you. Add, correct or delete it."),
            new(g::BRUSH, "Your style", "", "How you like your answers. He picks it up as you talk."),
            new(g::FOLDER, "Files", "", "He finds and reads files on this PC, and never changes them. Leave folders out, or switch it off."),
            new(g::BOLT, "Skills", "", "What worked on this PC before, and what you put right."),
            new(g::LAMP, "Learn from older chats", "", "Let him read them once, and he notes what they say about you."),
            new(g::PAST, "Earlier chats", "", "The clock button. All your chats, with a search."),
            new(g::HIDE, "Off the record", "", "The crossed-out eye. This chat then leaves nothing behind."),
        ],
    },
    Sheet {
        glyph: g::APPS,
        title: "The bar",
        sub: "Floating islands of glass. Drag them, or the apps on them, into any order.",
        rogue: false,
        cards: &[
            new(g::PIN, "Apps that stay", "", "What you keep next to the tray icons stays when it is closed or force quit. A click opens it on that screen."),
            new(g::MORE, "Keep it or take it off", "", "Pin icons in quick settings opens the page for them. Or right-click one on the bar; with Shift if it has a menu of its own."),
            new(g::ADD, "Add any app", "", "Right-click the bar and choose Add apps. Pick App icons or Tray icons, then click the apps you want there. Your own programs, folders and websites too."),
            new(g::HEADPHONES, "Headset battery", "", "For the Corsair VOID MAX WIRELESS."),
            new(g::BOLT, "AI limits", "", "What is left or used of your Claude Code, Codex and T3 Code plans. Claude Code now updates by itself."),
            new(g::BRUSH, "Liquid glass", "", "In Rogue's chat, the pinned apps, and right here."),
            old(g::WINDOW, "Live previews", "", "Point at an app to see its windows. Drag one to where it should go, on any screen."),
            old(g::CPU, "Everything at a glance", "", "Memory, processor, disks, network, weather, GitHub, screen time and wallpaper."),
            old(g::SCREEN, "On every screen", "", "At the bottom or the top. It can also hide by itself."),
            old(g::PLAY, "Out of the way for games", "", "It hides and lets go of the keyboard while a game fills the screen."),
        ],
    },
    Sheet {
        glyph: g::WINDOW,
        title: "Alt+Tab, windows and keys",
        sub: "Find the right window, and put it on the right screen.",
        rogue: false,
        cards: &[
            new(g::SCREEN, "Bring a window here", "Alt+;", "While Alt+Tab is open, this brings the chosen window to the screen you are on."),
            new(g::SHIELD, "Shield on a window", "", "It runs as administrator, and Windows does not let Smooth move it."),
            old(g::APPS, "Live window switcher", "Alt+Tab", "Shows your windows as they are right now."),
            old(g::SEARCH, "Type to filter", "", "Keep Alt held and type a name. A number jumps to that window, Del closes it."),
            old(g::KEYBOARD, "Apps by number", "Win+1…9", "Opens that app on the bar, or goes to it. With Shift you get a new window."),
            old(g::ADD, "Middle click", "", "Opens another window of an app, or closes the app if you choose so in the settings."),
            old(g::MORE, "Right click", "", "On an app in Start: pin it, run it as administrator, find its file or uninstall it."),
            old(g::VOLUME[3], "Volume keys", "", "The pill shows the volume, instead of the Windows bubble."),
        ],
    },
    Sheet {
        glyph: g::HOME,
        title: "The pill",
        sub: "The one in the middle. It shows what matters now, and a click opens the home panel.",
        rogue: false,
        cards: &[
            new(g::PLAY, "Spotify", "", "Its own panel in the colours of the cover, with seeking, volume and the words as they are sung."),
            old(g::HEADPHONES, "Music", "", "What is playing in any other player, with a live sound wave."),
            old(g::TIMER, "Timer and focus", "", "Count down, or keep notifications quiet while you work."),
            old(g::BELL, "Notifications", "", "They come out of the pill, and wait in the home panel."),
            old(g::KEY, "Login codes", "", "A code from a message is one click from the clipboard."),
            old(g::CALENDAR, "Calendar and to-dos", "", "“Dentist at 3 pm tomorrow” is enough to add it."),
            old(g::STASH, "Stash", "", "Drop files on the pill and drag them out again wherever you need them."),
            old(g::MIC, "Who is listening", "", "Shows when a program uses the microphone or the camera."),
        ],
    },
    Sheet {
        glyph: g::SEARCH,
        title: "Start, search and quick settings",
        sub: "Everything is a key away.",
        rogue: false,
        cards: &[
            old(g::SEARCH, "Start and search", "Win", "Apps, Steam games, settings, files, sums and the web."),
            new(g::FOLDER, "Find any file", "", "On every drive, by name, kind or day: “pdf yesterday”. Drag it out to where you need it."),
            old(g::CALC, "Words with a meaning", "", "Try “timer 10”, or “yt”, “gh”, “wiki” or “maps” and what you look for."),
            old(g::PASTE, "What you copied", "Win+V", "Texts, links, files and pictures, with a search. Enter puts it where you were typing."),
            old(g::PICTURE, "Screenshots", "", "They wait in the pill. Drag one into a chat, or draw on it first."),
            old(g::SETTINGS, "Quick settings", "Win+A", "Wi-Fi, Bluetooth, brightness, power mode and night light."),
            old(g::VOLUME[3], "Volume for every app", "", "The arrow next to the volume in quick settings."),
            old(g::PICKER, "Colour picker", "", "Takes any colour from the screen. It is in quick settings."),
            old(g::MORE, "Icons in the background", "Win+B", "What other programs keep near the clock. Pin the ones you want on the bar."),
        ],
    },
    Sheet {
        glyph: g::SETTINGS,
        title: "Make it yours",
        sub: "That was all of it. You find this tutorial again in Settings, under General.",
        rogue: false,
        cards: &[
            old(g::BRUSH, "Colours", "", "Dark or light, with a colour of your own or the one of your wallpaper."),
            old(g::SPEED, "Motion", "", "Springy or calm, in three speeds."),
            old(g::TEXT, "Size and typeface", "", "Four sizes, and any font you have."),
            old(g::GLOBE, "Weather, calendars, GitHub", "", "Add your town, your calendars and your user name in the settings."),
            old(g::CODE, "T3 Code agents", "", "The pill can tell you when one is done or has a question."),
            old(g::DOWNLOAD, "Updates", "", "The pill says when there is a new version. It waits for your click, or you skip that one."),
            old(g::SHIELD, "Private", "", "No account and no tracking."),
            old(g::RESTART, "Your taskbar comes back", "", "Quit at any time, and Windows is as it was."),
        ],
    },
];
/// The greeting and the sheets.
pub const PAGES: u8 = SHEETS.len() as u8 + 1;

pub fn size(ctx: Ctx) -> (f32, f32) {
    (settings::W.min(ctx.w - 24.0), settings::H.min(ctx.h - 90.0))
}
/// Where a step in that direction leads; from the last page it leads out.
pub fn turn(n: u8, on: bool) -> Act {
    match (n, on) {
        (0, false) => Act::None,
        (n, false) => Act::Open(What::Tour(n - 1)),
        (n, true) if n + 1 < PAGES => Act::Open(What::Tour(n + 1)),
        _ => Act::Close,
    }
}
fn name(n: u8) -> &'static str {
    n.checked_sub(1).and_then(|i| SHEETS.get(i as usize)).map_or(tr("Hello"), |s| tr(s.title))
}

pub fn draw(ui: &mut Ui, n: u8) {
    let c = ui.c;
    let last = n + 1 >= PAGES;
    let all = ui.p.area();
    gem::sheet(ui.p, all, 28.0);
    gem::rim(ui.p, all, 28.0);
    let mut a = all.inset(SIDE, 0.0);

    let mut head = a.cut_top(HEAD);
    mark(ui, head.cut_left(20.0).center(18.0, 18.0));
    head.cut_left(10.0);
    let out = if last { tr("Close") } else { tr("Skip") };
    let w = ui.p.measure(out, 13.0, 600).ceil() + 34.0;
    let r = head.cut_right(w).center(w, 32.0);
    gem::pill(ui.p, r, c.dark);
    ui.center(out, r, 13.0, 600, c.text);
    ui.spot(r, out, 16.0, Act::Close);
    ui.text(tr("Tutorial"), head, 14.0, 600, c.dim);

    let mut foot = a.cut_bottom(FOOT);
    foot.cut_bottom(8.0);
    let on = if last { tr("Done") } else { tr("Continue") };
    let r = foot.cut_right(128.0).center(128.0, 40.0);
    ui.button(r, None, on, Kind::Primary, turn(n, true));
    gem::light(ui.p, r, 14.0);
    if n > 0 {
        let r = foot.cut_right(104.0).center(92.0, 40.0);
        ui.button(r, None, tr("Back"), Kind::Quiet, turn(n, false));
    }
    for i in 0..PAGES {
        let r = rect(foot.x - 6.0 + i as f32 * STEP, foot.cy() - STEP / 2.0, STEP, STEP);
        let here = i == n;
        ui.p.circle(r.cx(), r.cy(), 3.5, if here { c.accent } else { c.faint });
        if here {
            ui.out.ring = Some((r.center(19.0, 19.0), 9.5));
        }
        let s = ui.spot(r, name(i), STEP / 2.0, Act::Open(What::Tour(i)));
        s.role = Role::Radio(here);
        s.tip = Some(name(i).into());
        if here {
            // For those who cannot see the page.
            s.detail = n
                .checked_sub(1)
                .map_or(String::new(), |i| SHEETS[i as usize].cards.iter().map(|k| format!("{}: {}", [tr(k.name), k.keys].join(" ").trim_end(), tr(k.text))).collect::<Vec<_>>().join(" "));
        }
    }

    // Lay it out once without painting, to know how tall it is.
    let total = page(ui, rect(0.0, 0.0, a.w, 1e5), n, false);
    ui.out.body = Some((a.inset(-EDGE, 0.0), total.max(a.h)));
    // He stands in what does not scroll, so he is only there if nothing has to.
    if total <= a.h {
        let (w, h) = Scene::Hologram.size();
        let at = match n {
            0 => {
                let k = (a.h - HELLO) / h;
                Some(rect(a.cx() - w * k / 2.0, a.y, w * k, h * k))
            }
            n if SHEETS[n as usize - 1].rogue && a.w > TWO => Some(rect(a.right() - HIM, a.y - 34.0, 141.0, 117.5)),
            _ => None,
        };
        ui.out.scene = at.filter(|r| r.h > 60.0).map(|r| (Scene::Hologram, r));
        ui.out.hail = n == 0;
    }
}

pub fn body(ui: &mut Ui, n: u8) {
    let a = ui.p.area().inset(EDGE, 0.0);
    page(ui, a, n, true);
}

/// What stands below him on the first page.
const HELLO: f32 = 232.0;

/// Returns the height.
fn page(ui: &mut Ui, a: Rect, n: u8, paint: bool) -> f32 {
    let Some(s) = n.checked_sub(1).and_then(|i| SHEETS.get(i as usize)) else {
        if paint {
            hello(ui, a);
        }
        return HELLO;
    };
    let c = ui.c;
    let from = a.y;
    let mut a = a;
    let top = a.cut_top(TITLE);
    if paint {
        let mut r = rect(top.x, top.y + 4.0, top.w - if s.rogue && a.w > TWO { HIM + 8.0 } else { 0.0 }, 34.0);
        let tint = colour(n as usize);
        gem::tile(ui, r.cut_left(36.0).center(36.0, 36.0), tint, s.glyph);
        r.cut_left(13.0);
        let w = ui.p.measure(tr(s.title), 25.0, 600).ceil() + 2.0;
        ui.text(tr(s.title), r.cut_left(w.min(r.w)), 25.0, 600, c.text);
        if s.rogue {
            r.cut_left(12.0);
            for (t, col) in [(tr("New"), c.accent), (tr("Needs Ollama"), c.warn)] {
                let w = badge(ui, r, t, col);
                r.cut_left(w + 6.0);
            }
        }
        ui.text(tr(s.sub), rect(top.x, top.y + 42.0, top.w - if s.rogue && a.w > TWO { HIM + 8.0 } else { 0.0 }, 20.0), 13.5, 400, c.dim);
    }
    let columns = if a.w >= TWO { 2 } else { 1 };
    let w = (a.w - GAP * (columns - 1) as f32) / columns as f32;
    for row in s.cards.chunks(columns) {
        let h = row.iter().map(|k| card_height(ui, k, w)).fold(0.0, f32::max);
        let r = a.cut_top(h);
        a.cut_top(GAP);
        if paint {
            for (i, k) in row.iter().enumerate() {
                card(ui, rect(r.x + i as f32 * (w + GAP), r.y, w, h), k, s.rogue, colour(n as usize));
            }
        }
    }
    a.y - from
}

/// The tile with the sign of a card, and where its words start.
const TILE: f32 = 40.0;
const WORDS: f32 = PAD + TILE + 14.0;
/// The glass of a page: red where Rogue is, and calm colours that take turns elsewhere.
fn colour(n: usize) -> Color {
    match n {
        1..=4 => rgb(0xe5405a),
        7 => rgb(0x3fa796),
        n if n % 3 == 0 => rgb(0x8f7be8),
        _ => rgb(0x5b8def),
    }
}

fn card_height(ui: &Ui, k: &Card, w: f32) -> f32 {
    let text = ui.p.shared().measure(tr(k.text), 13.0, 400, Some(w - WORDS - PAD)).1;
    (PAD + 21.0 + text + PAD).ceil()
}
fn card(ui: &mut Ui, r: Rect, k: &Card, rogue: bool, colour: Color) {
    let c = ui.c;
    ui.card(r);
    gem::rim(ui.p, r, 16.0);
    gem::tile(ui, rect(r.x + PAD, (r.cy() - TILE / 2.0).round(), TILE, TILE), colour, k.glyph);
    // A card may be as tall as its neighbour with more words. Its own stay in the middle.
    let down = ((r.h - card_height(ui, k, r.w)) / 2.0).round();
    let mut top = rect(r.x + WORDS, r.y + down + PAD - 2.0, r.w - WORDS - PAD, 21.0);
    if !k.keys.is_empty() {
        let w = ui.p.measure(k.keys, 11.5, 600).ceil() + 16.0;
        let q = top.cut_right(w).center(w, 22.0);
        ui.p.fill(q.offset(0.0, 1.0), 7.0, Color::BLACK.alpha(if c.dark { 0.3 } else { 0.12 }));
        ui.p.fill(q, 7.0, c.raised);
        gem::rim(ui.p, q, 7.0);
        ui.center(k.keys, q, 11.5, 600, c.text);
        top.cut_right(8.0);
    }
    let mark = k.new && !rogue;
    let room = if mark { ui.p.measure(tr("New"), 10.5, 600).ceil() + 14.0 + 8.0 } else { 0.0 };
    let w = (ui.p.measure(tr(k.name), 14.5, 600).ceil() + 1.0).min(top.w - room);
    ui.text(tr(k.name), top.cut_left(w), 14.5, 600, c.text);
    if mark {
        top.cut_left(8.0);
        badge(ui, top, tr("New"), c.accent);
    }
    let y = r.y + down + PAD + 21.0;
    ui.para(tr(k.text), rect(r.x + WORDS, y, r.w - WORDS - PAD, r.bottom() - y), 13.0, c.dim);
}
/// At the left of `r`. Returns its width.
fn badge(ui: &Ui, r: Rect, text: &str, col: Color) -> f32 {
    let w = ui.p.measure(text, 10.5, 600).ceil() + 14.0;
    let q = rect(r.x, r.cy() - 8.5, w, 17.0);
    ui.p.fill(q, 8.5, col.alpha(0.18));
    ui.center(text, q, 10.5, 600, if ui.c.dark { col } else { col.mix(Color::BLACK, 0.35) });
    w
}

fn hello(ui: &mut Ui, a: Rect) {
    let c = ui.c;
    let mut a = rect(a.x, a.bottom() - HELLO, a.w, HELLO);
    ui.center(tr("Hi. Here is all that Smooth can do."), a.cut_top(40.0), 27.0, 600, c.text);
    a.cut_top(4.0);
    ui.center(tr("A minute, page by page. Or skip it: it waits for you in Settings, under General."), a.cut_top(22.0), 14.0, 400, c.dim);
    a.cut_top(20.0);
    // A tile for every page, which leads right there.
    let step = 60.0_f32.min(a.w / SHEETS.len() as f32);
    let line = a.cut_top(44.0);
    let line = line.center(step * SHEETS.len() as f32, 44.0);
    for (i, s) in SHEETS.iter().enumerate() {
        let n = i + 1;
        let r = rect(line.x + i as f32 * step, line.y, step, 44.0).center(TILE, TILE);
        gem::tile(ui, rect(r.x.round(), r.y.round(), r.w, r.h), colour(n), s.glyph);
        ui.spot(r, tr(s.title), TILE * 0.4, Act::Open(What::Tour(n as u8))).tip = Some(tr(s.title).into());
    }
    a.cut_top(20.0);
    let rows = [(tr("New"), c.accent, tr("is not in the original Smooth")), (tr("Needs Ollama"), c.warn, tr("works once Ollama and a model are installed"))];
    let wide = |ui: &Ui, t: &str, s: &str| ui.p.measure(t, 10.5, 600).ceil() + 14.0 + 8.0 + ui.p.measure(s, 12.5, 400).ceil() + 2.0;
    let all = rows.iter().map(|(t, _, s)| wide(ui, t, s)).sum::<f32>() + 28.0;
    let side = all <= a.w;
    let line = a.cut_top(22.0);
    let mut x = line.cx() - all / 2.0;
    for (i, (t, col, s)) in rows.into_iter().enumerate() {
        let w = wide(ui, t, s);
        let r = if side { rect(x, line.y, w, 22.0) } else { rect(line.cx() - w / 2.0, line.y + i as f32 * 26.0, w, 22.0) };
        x += w + 28.0;
        let b = badge(ui, r, t, col);
        ui.text(s, rect(r.x + b + 8.0, r.y, r.w - b - 8.0, r.h), 12.5, 400, c.dim);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_word_of_it_is_in_polish_too() {
        let own = ["Hello", "Skip", "Close", "Tutorial", "Done", "Continue", "Back", "New", "Needs Ollama"];
        let sheets = SHEETS.iter().flat_map(|s| [s.title, s.sub].into_iter().chain(s.cards.iter().flat_map(|k| [k.name, k.text])));
        let missing: Vec<_> = own.into_iter().chain(sheets).filter(|t| !smooth_core::i18n::known(t)).collect();
        assert!(missing.is_empty(), "{missing:#?}");
    }
    #[test]
    fn its_pages_lead_through_and_out() {
        assert!(matches!(turn(0, false), Act::None));
        assert!(matches!(turn(0, true), Act::Open(What::Tour(1))));
        assert!(matches!(turn(PAGES - 1, false), Act::Open(What::Tour(n)) if n == PAGES - 2));
        assert!(matches!(turn(PAGES - 1, true), Act::Close));
    }
}
