//! Files and pictures that are given to the local model: reading them, away from the interface.
use crate::jobs::{Link, Msg};
use smooth_core::i18n::tr;
use smooth_core::talks::{Kind, Paper};
use smooth_platform::image::{self, Pixels};
use smooth_platform::util::{self, thread};
use smooth_platform::{paper, web};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};

/// What can be read, for the window in which one is chosen.
pub const KNOWN: &str = "*.pdf;*.docx;*.xlsx;*.pptx;*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.gif;*.txt;*.md;*.csv;*.json;*.xml;*.html;*.log;*.ini;*.toml;*.yaml;*.yml;*.py;*.js;*.ts;*.rs;*.c;*.cpp;*.h;*.cs;*.java;*.css;*.sql;*.ps1;*.bat;*.sh";
const PICTURES: [&str; 9] = ["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "heic"];
const OFFICE: [&str; 9] = ["docx", "docm", "dotx", "xlsx", "xlsm", "xltx", "pptx", "pptm", "ppsx"];
/// As many can go with one question.
pub const MOST: usize = 6;
/// Pages of a PDF that are read, and what is kept of any text.
const PAGES: usize = 80;
const LONGEST: usize = 300_000;
/// Larger files are not text that anybody wrote.
const HEAVIEST: u64 = 20 << 20;
/// The longer side of a picture as the model gets it.
const SIDE: u32 = 1600;
/// A screen is full of small letters.
const SCREEN: u32 = 2560;

/// Something that was attached and may still be read.
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub id: u64,
    pub name: String,
    pub state: Reading,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Reading {
    /// Pages done, pages in all; 0 while that is not known.
    Now(usize, usize),
    Done(Paper),
    Failed(String),
}
pub enum Take {
    File(String),
    Png(Vec<u8>),
    Picture(Pixels),
    Text(String),
    /// What was selected in another program.
    Picked(String),
    /// A screen as it is now, without these windows: x, y, width, height.
    Screen((i32, i32, i32, i32), Vec<isize>),
}

/// Where our copies of pictures are.
pub fn folder() -> PathBuf {
    util::data_dir().join("chat")
}
/// Only what is ours.
pub fn drop_pictures(all: Vec<String>) {
    for p in all {
        if Path::new(&p).starts_with(folder()) {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Take away the pictures that no conversation shows.
pub fn sweep(talks: &smooth_core::talks::Talks) {
    let used: Vec<String> = talks.all.iter().flat_map(|t| &t.turns).flat_map(|t| &t.papers).map(|p| p.picture.clone()).collect();
    thread("sweep", move || {
        let all = std::fs::read_dir(folder()).into_iter().flatten().flatten().map(|f| f.path().to_string_lossy().into_owned());
        drop_pictures(all.filter(|p| p.ends_with(".png") && !used.contains(p)).collect());
    });
}

/// Begin to read it. What comes of it arrives as `Msg::Paper`.
pub fn take(link: &Link, what: Take) -> Held {
    static LAST: AtomicU64 = AtomicU64::new(0);
    let id = LAST.fetch_add(1, SeqCst) + 1;
    let name = match &what {
        Take::File(p) => Path::new(p).file_name().map_or(p.clone(), |n| n.to_string_lossy().into_owned()),
        Take::Text(_) => tr("Pasted text").into(),
        // Its beginning, so that one sees whether it is the right one.
        Take::Picked(t) => {
            let line = t.split_whitespace().collect::<Vec<_>>().join(" ");
            let short: String = line.chars().take(48).collect();
            format!("“{short}{}”", if short.len() < line.len() { "…" } else { "" })
        }
        Take::Screen(..) => tr("Your screen").into(),
        _ => tr("Picture").into(),
    };
    let (link, called) = (link.clone(), name.clone());
    thread("paper", move || {
        let far = |done, all| link.send(Msg::Paper(id, Reading::Now(done, all)));
        let r = match what {
            Take::File(p) => file(&p, far),
            Take::Png(b) => image::decode(&b, SIDE).map_err(|e| e.message()).and_then(picture),
            Take::Picture(p) => picture(shrunk(p, SIDE)),
            Take::Screen((x, y, w, h), ours) => image::screen(x, y, w, h, &ours).ok_or_else(|| tr("The screen could not be read").to_string()).and_then(|p| picture(shrunk(p, SCREEN))),
            Take::Text(t) | Take::Picked(t) => Ok(kept(t, 0, 0)),
        };
        link.send(Msg::Paper(id, r.map_or_else(Reading::Failed, |p| Reading::Done(Paper { name: called, ..p }))));
    });
    Held { id, name, state: Reading::Now(0, 0) }
}
/// A text, and how much of it there was room for: pages of a PDF, or else percent.
fn kept(t: String, pages: usize, read: usize) -> Paper {
    let all = t.len();
    let text = lookup_cut(t);
    let (pages, read) = match text.len() {
        n if n == all => (pages, read),
        n if pages == 0 => (100, (n * 100 / all).max(1)),
        // The last one that was begun.
        _ => (pages, text.rfind("[page ").and_then(|i| text[i + 6..].split(']').next()?.parse().ok()).unwrap_or(read)),
    };
    Paper { text, pages, read, ..Default::default() }
}
fn lookup_cut(mut t: String) -> String {
    t.truncate(crate::lookup::cut(&t, LONGEST).len());
    t
}
fn shrunk(p: Pixels, side: u32) -> Pixels {
    let k = p.w.max(p.h) as f32 / side as f32;
    if k <= 1.0 { p } else { p.shrink((p.w as f32 / k).round().max(1.0) as u32, (p.h as f32 / k).round().max(1.0) as u32) }
}

pub fn file(path: &str, far: impl Fn(usize, usize)) -> Result<Paper, String> {
    file_upto(path, PAGES, far)
}
/// The same, with so many pages of a PDF.
pub fn file_upto(path: &str, pages: usize, far: impl Fn(usize, usize)) -> Result<Paper, String> {
    let unknown = || tr("Rogue cannot read this kind of file").to_string();
    let ext = Path::new(path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let meta = std::fs::metadata(path).map_err(|_| tr("There is no such file").to_string())?;
    if meta.is_dir() {
        return Err(unknown());
    }
    if ext == "pdf" {
        let d = paper::pdf(path, pages, |done, all| {
            far(done, all);
            true
        })
        .map_err(|_| tr("This PDF does not open. It may be locked with a password.").to_string())?;
        let read = d.pages.len();
        let text = d.pages.iter().enumerate().map(|(i, t)| format!("[page {}]\n{t}\n", i + 1)).collect::<String>();
        if d.pages.iter().all(|p| p.trim().is_empty()) {
            return Err(tr("No words were found in this PDF").into());
        }
        return Ok(Paper { kind: Kind::Pdf, ..kept(text, d.count, read) });
    }
    if PICTURES.contains(&&ext[..]) {
        let side = SIDE;
        // The live tests try it as large as a screen.
        #[cfg(test)]
        let side = if path.contains("desk") { SCREEN } else { side };
        return picture(image::load(path, side).map_err(|_| unknown())?);
    }
    let office = OFFICE.contains(&&ext[..]);
    if meta.len() > if office { HEAVIEST * 3 } else { HEAVIEST } {
        return Err(unknown());
    }
    let b = std::fs::read(path).map_err(|e| e.to_string())?;
    if office {
        let t = smooth_core::office::text(&ext, &b).ok_or_else(|| tr("This file does not open. It may be damaged or locked with a password.").to_string())?;
        return if t.trim().is_empty() { Err(tr("No words were found in this file").into()) } else { Ok(kept(t, 0, 0)) };
    }
    if ["doc", "xls", "ppt"].contains(&&ext[..]) {
        return Err(tr("This is the old Office format. Save it as .docx, .xlsx or .pptx.").into());
    }
    Ok(kept(written(&b).ok_or_else(unknown)?, 0, 0))
}
/// The text of a file, if it is one.
fn written(b: &[u8]) -> Option<String> {
    if let Some(b) = b.strip_prefix(&[0xff, 0xfe]) {
        return Some(String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()));
    }
    let b = b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(b);
    if b.contains(&0) {
        return None;
    }
    let t = String::from_utf8_lossy(b);
    // Older programs write letters of their own, but never many that make no sense.
    let odd = t.chars().filter(|c| *c == '\u{fffd}' || c.is_control() && !c.is_whitespace()).count();
    (!t.trim().is_empty() && odd * 20 <= t.chars().count()).then(|| t.into_owned())
}
fn picture(p: Pixels) -> Result<Paper, String> {
    let dir = folder();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    static N: AtomicU64 = AtomicU64::new(0);
    let to = dir.join(format!("{}-{}.png", util::now(), N.fetch_add(1, SeqCst)));
    image::save_png(&to, &p).map_err(|e| e.message())?;
    // For a model that cannot see. Without a language pack there are no words, and that is no reason to fail.
    let text = paper::words(&p).unwrap_or_default();
    Ok(Paper { kind: Kind::Picture, text, picture: to.to_string_lossy().into_owned(), ..Default::default() })
}

/// The way pictures travel in JSON.
pub fn base64(b: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { ABC[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}
/// Whether Ollama has a model and whether that can see; None if it has it not.
pub fn sees(port: u16, model: &str) -> Option<bool> {
    let mut b = vec![];
    web::post_here(port, "/api/show", &serde_json::json!({ "model": model }).to_string(), |x| {
        b.extend_from_slice(x);
        true
    })
    .ok()?;
    let v: serde_json::Value = serde_json::from_slice(&b).ok()?;
    Some(v["capabilities"].as_array().is_some_and(|c| c.iter().any(|c| c == "vision")))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_cut_says_so() {
        let p = kept("x".repeat(LONGEST * 2), 0, 0);
        assert_eq!((p.text.len(), p.pages, p.read), (LONGEST, 100, 50));
        assert_eq!((kept("short".into(), 0, 0).pages, kept("[page 1]\na".into(), 3, 3).read), (0, 3));
        let book: String = (1..=80).map(|i| format!("[page {i}]\n{}\n", "y".repeat(10_000))).collect();
        assert_eq!((kept(book.clone(), 200, 80).pages, kept(book, 200, 80).read), (200, 30));
    }
    #[test]
    fn pictures_as_text() {
        assert_eq!([&b""[..], b"f", b"fo", b"foo", b"foob"].map(base64), ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]);
    }
    #[test]
    fn what_is_text() {
        assert_eq!(written("\u{feff}zażółć".as_bytes()), Some("zażółć".into()));
        assert_eq!(written(&[0xff, 0xfe, b'a', 0]), Some("a".into()));
        assert_eq!(written(b"caf\xe9 and a good deal more of it"), Some("caf\u{fffd} and a good deal more of it".into()));
        assert_eq!((written(b"MZ\0\0"), written(b" "), written(&[0xfe; 40])), (None, None, None));
    }
}
