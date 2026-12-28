//! The words of a song, from LRCLIB: a free collection that needs no account.
use crate::{web, Post};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Sender};

#[derive(Clone, Debug, PartialEq)]
pub struct LyricLine {
    /// When it is sung, in seconds.
    pub time: f64,
    /// Empty where nobody sings.
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum LyricsState {
    /// Nobody has asked.
    #[default]
    Idle,
    Loading,
    Synced(Vec<LyricLine>),
    /// Words without times.
    Plain(Vec<String>),
    Unavailable,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Query {
    pub artist: String,
    pub title: String,
    /// In seconds; 0 when not known.
    pub duration: f64,
}

/// What came of a question, and whose words these are: the song may be another one by now.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub artist: String,
    pub title: String,
    pub state: LyricsState,
}

/// The line that is being sung at `now`; none before the first.
pub fn active(lines: &[LyricLine], now: f64) -> Option<usize> {
    lines.partition_point(|l| l.time <= now).checked_sub(1)
}

/// Text as a part of an address.
fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
fn get_url(q: &Query) -> String {
    let url = format!("https://lrclib.net/api/get?artist_name={}&track_name={}", encode(&q.artist), encode(&q.title));
    // Players sometimes tell the length later than the title.
    if q.duration >= 1.0 {
        format!("{url}&duration={}", q.duration.round() as u64)
    } else {
        url
    }
}
fn search_url(q: &Query) -> String {
    format!("https://lrclib.net/api/search?track_name={}&artist_name={}", encode(&q.title), encode(&q.artist))
}

/// `mm:ss`, `mm:ss.xx` or `mm:ss.xxx`.
fn stamp(s: &str) -> Option<f64> {
    let (m, s) = s.trim().split_once(':')?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let (whole, part) = s.split_once('.').unwrap_or((s, "0"));
    if !digits(m) || !digits(whole) || !digits(part) {
        return None;
    }
    Some(m.parse::<u32>().ok()? as f64 * 60.0 + s.parse::<f64>().ok()?)
}

/// Lines in the order they are sung. What has no time, such as the name of the artist, is left out.
pub fn parse_lrc(text: &str) -> Vec<LyricLine> {
    let mut out = vec![];
    for line in text.lines() {
        let mut rest = line.trim();
        let mut times = vec![];
        // A line that is sung more than once has several times.
        while let Some((t, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')).and_then(|(t, after)| Some((stamp(t)?, after))) {
            times.push(t);
            rest = after.trim_start();
        }
        out.extend(times.into_iter().map(|time| LyricLine { time, text: rest.trim().into() }));
    }
    out.sort_by(|a, b| a.time.total_cmp(&b.time));
    out
}

/// The words in one entry of LRCLIB, if it has any.
fn entry(v: &Value) -> Option<LyricsState> {
    let text = |k: &str| v[k].as_str().filter(|t| !t.trim().is_empty());
    let synced = text("syncedLyrics").map(parse_lrc).filter(|l| l.iter().any(|l| !l.text.is_empty()));
    synced.map(LyricsState::Synced).or_else(|| Some(LyricsState::Plain(text("plainLyrics")?.trim().lines().map(|l| l.trim().to_string()).collect())))
}
/// The first of several entries that has words, better with times than without.
fn best(v: &Value) -> Option<LyricsState> {
    let mut all: Vec<_> = v.as_array()?.iter().filter_map(entry).collect();
    let at = all.iter().position(|s| matches!(s, LyricsState::Synced(_))).unwrap_or(0);
    (at < all.len()).then(|| all.swap_remove(at))
}

/// `None` when the network is in the way, so that it is worth asking again.
fn look_up(q: &Query) -> Option<LyricsState> {
    let exact = web::get(&get_url(q)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    if let Some(v) = &exact {
        if let Some(s) = entry(v) {
            return Some(s);
        }
        // Known, and known to have no words.
        if v["instrumental"].as_bool() == Some(true) {
            return Some(LyricsState::Unavailable);
        }
    }
    match web::get(&search_url(q)) {
        Ok(t) => Some(best(&serde_json::from_str(&t).ok()?).unwrap_or(LyricsState::Unavailable)),
        Err(e) => web::missing(&e).then_some(LyricsState::Unavailable),
    }
}

/// How many songs are remembered.
const KEEP: usize = 200;

/// Every question gets an answer, except those overtaken by a later one.
pub fn start(post: Post<Answer>) -> Sender<Query> {
    let (tx, rx) = channel::<Query>();
    crate::util::thread("lyrics", move || {
        let mut known: HashMap<(String, String), LyricsState> = HashMap::new();
        while let Ok(mut q) = rx.recv() {
            // Whoever skips through songs wants only the words of the last.
            while let Ok(next) = rx.try_recv() {
                q = next;
            }
            let key = (q.artist.clone(), q.title.clone());
            let state = match known.get(&key) {
                Some(s) => s.clone(),
                None => {
                    let found = look_up(&q);
                    if let Some(s) = &found {
                        if known.len() >= KEEP {
                            known.clear();
                        }
                        known.insert(key, s.clone());
                    }
                    found.unwrap_or(LyricsState::Unavailable)
                }
            };
            post(Answer { artist: q.artist, title: q.title, state });
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    fn line(time: f64, text: &str) -> LyricLine {
        LyricLine { time, text: text.into() }
    }
    #[test]
    fn addresses_are_encoded() {
        assert_eq!(encode("AC/DC & Co?"), "AC%2FDC%20%26%20Co%3F");
        assert_eq!(encode("Żółć-_.~"), "%C5%BB%C3%B3%C5%82%C4%87-_.~");
        let mut q = Query { artist: "Beyoncé".into(), title: "If I=1".into(), duration: 213.6 };
        assert_eq!(get_url(&q), "https://lrclib.net/api/get?artist_name=Beyonc%C3%A9&track_name=If%20I%3D1&duration=214");
        assert_eq!(search_url(&q), "https://lrclib.net/api/search?track_name=If%20I%3D1&artist_name=Beyonc%C3%A9");
        q.duration = 0.0;
        assert!(!get_url(&q).contains("duration"));
    }
    #[test]
    fn lrc_is_read_in_order() {
        let v = parse_lrc("[ar:Somebody]\n[length: 03:20]\r\n[01:02.345] Third\n[00:12.50]First\n[00:20.00]\nno time\n[xx:10.00] odd\n[-1:10] odd");
        assert_eq!(v, [line(12.5, "First"), line(20.0, ""), line(62.345, "Third")]);
        assert!(parse_lrc("").is_empty());
    }
    #[test]
    fn a_line_can_have_several_times() {
        let v = parse_lrc("[00:30.00][00:10.00] Again [live]\n[00:20] Once");
        assert_eq!(v, [line(10.0, "Again [live]"), line(20.0, "Once"), line(30.0, "Again [live]")]);
    }
    #[test]
    fn the_line_being_sung() {
        let v = [line(1.0, "a"), line(2.0, "b"), line(3.0, "c")];
        assert_eq!([0.5, 1.0, 2.9, 99.0].map(|t| active(&v, t)), [None, Some(0), Some(1), Some(2)]);
        assert_eq!(active(&[], 5.0), None);
    }
    #[test]
    fn answers_are_understood() {
        let read = |s: &str| serde_json::from_str::<Value>(s).unwrap();
        let synced = LyricsState::Synced(vec![line(1.0, "Hi")]);
        assert_eq!(entry(&read(r#"{"syncedLyrics":"[00:01.00] Hi","plainLyrics":"Hi"}"#)), Some(synced.clone()));
        assert_eq!(entry(&read(r#"{"syncedLyrics":null,"plainLyrics":"Hi\n\nyou\n"}"#)), Some(LyricsState::Plain(vec!["Hi".into(), "".into(), "you".into()])));
        assert_eq!(entry(&read(r#"{"syncedLyrics":"broken","plainLyrics":null}"#)), None);
        assert_eq!(best(&read(r#"[{"syncedLyrics":null,"plainLyrics":null},{"plainLyrics":"x"},{"syncedLyrics":"[00:01.00] Hi"}]"#)), Some(synced));
        assert_eq!(best(&read(r#"[{"plainLyrics":"x"}]"#)), Some(LyricsState::Plain(vec!["x".into()])));
        assert_eq!(best(&read("[]")), None);
    }
}
