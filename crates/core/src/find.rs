//! Finding files by a few simple words: what was typed, what fits it best, and the list of names that is searched.
//!
//! The list is one block of bytes with a column for each thing that is known of a file. It is searched where it lies, so
//! a file that is mapped into memory needs no loading and no memory of its own.
use crate::date::{Date, DAY};
use crate::search::fold;
use std::collections::{HashMap, HashSet, VecDeque};

// What is typed.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Picture,
    Video,
    Music,
    Pdf,
    Word,
    Paper,
    Sheet,
    Slides,
    Note,
    Archive,
    Installer,
    Folder,
}
impl Kind {
    fn named(word: &str) -> Option<Kind> {
        use Kind::*;
        Some(match word {
            "photo" | "photos" | "picture" | "pictures" | "image" | "images" | "pic" | "pics" | "zdjecie" | "zdjecia" | "obraz" | "obrazy" => Picture,
            "video" | "videos" | "movie" | "movies" | "film" | "films" | "filmy" | "wideo" => Video,
            "music" | "song" | "songs" | "audio" | "muzyka" | "piosenka" | "piosenki" => Music,
            "pdf" | "pdfs" => Pdf,
            "word" => Word,
            "document" | "documents" | "doc" | "docs" | "dokument" | "dokumenty" => Paper,
            "excel" | "spreadsheet" | "spreadsheets" | "arkusz" | "arkusze" => Sheet,
            "powerpoint" | "slides" | "presentation" | "presentations" | "prezentacja" | "prezentacje" => Slides,
            "note" | "notes" | "notatka" | "notatki" => Note,
            "zip" | "archive" | "archives" | "archiwum" => Archive,
            "installer" | "installers" | "instalator" => Installer,
            "folder" | "folders" | "foldery" => Folder,
            _ => return None,
        })
    }
    /// `end`: the ending of a name in small letters.
    pub fn holds(self, end: &[u8], folder: bool) -> bool {
        let any = |all: &[&str]| !folder && all.iter().any(|e| e.as_bytes() == end);
        match self {
            Kind::Picture => any(&["jpg", "jpeg", "png", "heic", "heif", "webp", "gif", "bmp", "tif", "tiff", "avif", "dng", "cr2", "cr3", "nef", "arw"]),
            Kind::Video => any(&["mp4", "mov", "mkv", "avi", "webm", "m4v", "wmv", "mpg", "mpeg"]),
            Kind::Music => any(&["mp3", "flac", "wav", "m4a", "ogg", "opus", "aac", "wma"]),
            Kind::Pdf => any(&["pdf"]),
            Kind::Word => any(&["docx", "doc", "docm", "rtf", "odt"]),
            Kind::Paper => any(&["docx", "doc", "docm", "rtf", "odt", "pdf", "pages", "txt", "md"]),
            Kind::Sheet => any(&["xlsx", "xls", "xlsm", "ods", "csv", "tsv", "numbers"]),
            Kind::Slides => any(&["pptx", "ppt", "pptm", "odp", "key"]),
            Kind::Note => any(&["txt", "md", "one"]),
            Kind::Archive => any(&["zip", "rar", "7z", "tar", "gz"]),
            Kind::Installer => any(&["exe", "msi", "msix"]),
            Kind::Folder => folder,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Word {
    text: Vec<u8>,
    letters: u32,
    kind: Option<Kind>,
}
impl Word {
    fn new(text: &str) -> Word {
        Word { text: text.into(), letters: letters(text), kind: Kind::named(text) }
    }
    /// So many slips of the finger are forgiven.
    fn slips(&self) -> usize {
        match self.text.len() {
            _ if !self.text.iter().all(u8::is_ascii_lowercase) => 0,
            0..4 => 0,
            4..8 => 1,
            _ => 2,
        }
    }
}
/// What somebody is looking for.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Ask {
    words: Vec<Word>,
    /// From when until when it was changed or made.
    span: Option<(i64, i64)>,
    /// Every word as it was typed, if some were taken for a time: a name may hold them.
    plain: Vec<Word>,
}

/// These say nothing about a name, unless there is nothing else.
const FILLERS: [&str; 18] = ["the", "a", "an", "my", "from", "of", "in", "and", "with", "file", "files", "that", "moj", "moje", "moja", "plik", "pliki", "z"];

fn plain(text: &str) -> String {
    text.chars().map(fold).collect()
}
impl Ask {
    /// `now`: seconds on the clock of the user; `ahead`: how far that clock is ahead of UTC.
    pub fn new(typed: &str, now: i64, ahead: i64) -> Ask {
        let typed = plain(typed);
        let mut all: Vec<&str> = typed.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).take(8).collect();
        let every: Vec<Word> = all.iter().map(|w| Word::new(w)).collect();
        let span = take_time(&mut all, Date::of(now)).map(|(a, b)| (a.days() * DAY - ahead, b.days() * DAY - ahead));
        if all.iter().any(|w| !FILLERS.contains(w)) || span.is_some() {
            all.retain(|w| !FILLERS.contains(w));
        }
        Ask { words: all.iter().map(|w| Word::new(w)).collect(), span, plain: if span.is_some() { every } else { vec![] } }
    }
    pub fn is_empty(&self) -> bool {
        self.words.is_empty() && self.span.is_none()
    }
    /// The words to look for inside of files.
    pub fn inside(&self) -> Vec<String> {
        self.words.iter().filter(|w| w.kind.is_none()).map(|w| String::from_utf8_lossy(&w.text).into_owned()).collect()
    }
}
/// Take the words for a time out of what was typed: from the first day until before the second.
fn take_time(all: &mut Vec<&str>, today: Date) -> Option<(Date, Date)> {
    let month = |d: Date| Date { d: 1, ..d };
    let year = |d: Date| Date { m: 1, d: 1, ..d };
    // Some weeks begin on Sunday, so that one counts for both.
    let week = today.week_start(true);
    for i in 0..all.len() {
        let (n, span) = match (all[i], all.get(i + 1).copied().unwrap_or("")) {
            ("today" | "dzis" | "dzisiaj", _) => (1, (today, today.add(1))),
            ("yesterday" | "wczoraj", _) => (1, (today.add(-1), today)),
            ("this", "week") | ("ten", "tydzien") => (2, (week.add(-1), today.add(1))),
            ("last", "week") | ("zeszly" | "ostatni", "tydzien") => (2, (week.add(-8), week)),
            ("this", "month") | ("ten", "miesiac") => (2, (month(today), today.add(1))),
            ("last", "month") | ("zeszly" | "ostatni", "miesiac") => (2, (month(today).add_months(-1), month(today))),
            ("this", "year") | ("ten", "rok") => (2, (year(today), today.add(1))),
            ("last", "year") | ("zeszly" | "ostatni", "rok") => (2, (Date { y: today.y - 1, ..year(today) }, year(today))),
            _ => continue,
        };
        all.drain(i..i + n);
        return Some(span);
    }
    None
}

/// Which letters there are, a bit for each. Most names are ruled out by that alone.
fn letters(text: &str) -> u32 {
    text.chars().fold(0, |m, c| {
        m | match c {
            'a'..='z' => 1 << (c as u32 - 'a' as u32),
            'A'..='Z' => 1 << (c as u32 - 'A' as u32),
            '0'..='9' => DIGIT,
            c if c.is_ascii() => 0,
            c => FOREIGN | match fold(c) { f @ 'a'..='z' => 1 << (f as u32 - 'a' as u32), _ => OTHER },
        }
    })
}
const DIGIT: u32 = 1 << 26;
const OTHER: u32 = 1 << 27;
/// Not only ASCII: has to be folded before it is compared.
const FOREIGN: u32 = 1 << 31;

// How well a name fits.

/// A name made ready for comparing.
#[derive(Default)]
struct Name {
    low: Vec<u8>,
    /// Where a word begins.
    start: Vec<bool>,
    /// Without the ending.
    stem: usize,
}
impl Name {
    fn set(&mut self, name: &str, foreign: bool, folder: bool) {
        self.low.clear();
        self.start.clear();
        let mut before = ' ';
        for c in name.chars() {
            let from = self.low.len();
            if foreign {
                self.low.extend(fold(c).encode_utf8(&mut [0; 4]).as_bytes());
            } else {
                self.low.push(c.to_ascii_lowercase() as u8);
            }
            let starts = c.is_alphanumeric() && (!before.is_alphanumeric() || c.is_uppercase() && before.is_lowercase() || c.is_ascii_digit() != before.is_ascii_digit());
            self.start.resize(self.low.len(), false);
            self.start[from] = starts;
            before = c;
        }
        self.stem = if folder { None } else { self.low.iter().rposition(|c| *c == b'.').filter(|i| *i > 0) }.unwrap_or(self.low.len());
    }
    fn ending(&self) -> &[u8] {
        self.low.get(self.stem + 1..).unwrap_or_default()
    }
    /// The same scale as for apps, see `search::score`.
    fn holds(&self, w: &[u8]) -> Option<i32> {
        let n = w.len();
        let mut best = None;
        for i in 0..(self.low.len() + 1).saturating_sub(n) {
            if self.low[i] != w[0] || self.low[i..i + n] != *w {
                continue;
            }
            let s = match i {
                0 if n == self.stem || n == self.low.len() => 1000,
                0 => 800,
                _ if i > self.stem => BY_KIND,
                // A whole word says more than the beginning of one.
                _ if self.start[i] => 600 + 30 * !self.low.get(i + n).is_some_and(|c| c.is_ascii_alphanumeric()) as i32,
                _ => 300 - i.min(40) as i32,
            };
            best = best.max(Some(s + n as i32 * 4));
        }
        best
    }
    /// The same with slips of the finger, or written as one word.
    fn nearly(&self, w: &Word) -> Option<i32> {
        let most = w.slips();
        if most > 0 {
            let near = (0..self.stem).filter(|i| self.start[*i]).filter_map(|i| slips(&w.text, &self.low[i..self.stem], most)).min();
            if let Some(n) = near {
                return Some(230 - 50 * n as i32);
            }
        }
        // `newyork` finds `new_york`.
        if w.text.len() < 4 {
            return None;
        }
        (0..self.stem).filter(|i| self.start[*i]).any(|i| {
            let mut rest = self.low[i..self.stem].iter().filter(|c| c.is_ascii_alphanumeric() || !c.is_ascii());
            w.text.iter().all(|c| rest.next() == Some(c))
        }).then_some(260)
    }
}
const BY_KIND: i32 = 420;
const BY_FOLDER: i32 = 150;

/// How many slips lie between `w` and the beginning of `name`, if no more than `most`: a letter too many, too few, a wrong
/// one, or two the wrong way round.
fn slips(w: &[u8], name: &[u8], most: usize) -> Option<usize> {
    let wide = (w.len() + most).min(name.len()).min(39);
    let end = name[..wide].iter().position(|c| !c.is_ascii_alphanumeric()).unwrap_or(wide);
    let name = &name[..end];
    if w.len() > name.len() + most || w.len() > 39 {
        return None;
    }
    let (mut two, mut one, mut row) = ([0usize; 40], [0usize; 40], [0usize; 40]);
    (0..=name.len()).for_each(|j| one[j] = j);
    for i in 1..=w.len() {
        row[0] = i;
        let mut least = i;
        for j in 1..=name.len() {
            let mut n = (one[j] + 1).min(row[j - 1] + 1).min(one[j - 1] + (w[i - 1] != name[j - 1]) as usize);
            if i > 1 && j > 1 && w[i - 1] == name[j - 2] && w[i - 2] == name[j - 1] {
                n = n.min(two[j - 2] + 1);
            }
            row[j] = n;
            least = least.min(n);
        }
        if least > most {
            return None;
        }
        (two, one) = (one, row);
    }
    // More may follow in the name, as somebody is still typing.
    one[..=name.len()].iter().min().copied().filter(|n| *n <= most)
}

// The list.

const FOLDER: u8 = 1;
/// Only in the cloud: to read it would fetch it.
const AWAY: u8 = 2;
/// What is in this folder has to be looked at (again).
const UNREAD: u8 = 4;
/// Left out by the user.
const SPARED: u8 = 8;
/// How likely it is meant: 0 for where people keep things, 1 elsewhere, 2 where a program is written, 3 where one is installed.
const RANK: u8 = 0x30;
/// A disk that is not there now.
const GONE: u8 = 0x40;
/// On the way to where people keep things: in the path of all of them, so its name says nothing.
const TRUNK: u8 = 0x80;

const MAGIC: &[u8; 8] = b"SmFind01";
const HEAD: usize = 24;
const DISK: usize = 40;
const FOLDER_ROW: usize = 20;
/// Nobody has as many, and it all has to fit in 32 bits.
const MOST: usize = 4_000_000;

/// A disk in the list, and since when what is known of it holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Disk {
    /// Without a backslash at the end.
    pub path: String,
    pub serial: u32,
    /// The number of the folder at its top.
    pub id: u64,
    /// The journal of changes that Windows keeps, and the place in it. 0: there is none.
    pub journal: u64,
    pub usn: i64,
    /// When it was last looked through, but for the programs, and when all of it was. For a disk without a journal.
    pub walked: i64,
    pub whole: i64,
}
/// What a folder says of something in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub name: String,
    pub folder: bool,
    /// Seconds since 1970, in UTC.
    pub time: u32,
    pub made: u32,
    pub size: u32,
    pub away: bool,
    /// Hidden, or it belongs to the system.
    pub hidden: bool,
    /// Leads somewhere else.
    pub link: bool,
    /// The number of a folder on its disk.
    pub id: u64,
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    b.get(i * 4..i * 4 + 4).map_or(0, |x| u32::from_le_bytes(x.try_into().unwrap()))
}
fn u64_at(b: &[u8], at: usize) -> u64 {
    b.get(at..at + 8).map_or(0, |x| u64::from_le_bytes(x.try_into().unwrap()))
}

/// The list, wherever its bytes are. Bytes that make no sense give wrong names, never a crash.
#[derive(Clone, Copy)]
pub struct List<'a> {
    disks: &'a [u8],
    letters: &'a [u8],
    ends: &'a [u8],
    parents: &'a [u8],
    times: &'a [u8],
    made: &'a [u8],
    /// The size of a file, or the row of a folder.
    sizes: &'a [u8],
    flags: &'a [u8],
    folders: &'a [u8],
    names: &'a [u8],
}
/// Something in the list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub name: String,
    pub path: String,
    pub folder: bool,
    pub time: i64,
    pub size: u32,
    pub away: bool,
    pub score: i32,
}

impl<'a> List<'a> {
    pub const EMPTY: List<'static> = List { disks: &[], letters: &[], ends: &[], parents: &[], times: &[], made: &[], sizes: &[], flags: &[], folders: &[], names: &[] };

    pub fn read(b: &'a [u8]) -> Option<List<'a>> {
        if b.get(..8)? != MAGIC {
            return None;
        }
        let [n, disks, folders, names] = [2, 3, 4, 5].map(|i| u32_at(b, i) as usize);
        let mut rest = b.get(HEAD..)?;
        let mut cut = |len: usize| {
            let (a, r) = rest.split_at_checked(len)?;
            rest = r;
            Some(a)
        };
        (n <= MOST).then_some(())?;
        let l = List {
            disks: cut(disks.checked_mul(DISK)?)?,
            letters: cut(n * 4)?,
            ends: cut(n * 4)?,
            parents: cut(n * 4)?,
            times: cut(n * 4)?,
            made: cut(n * 4)?,
            sizes: cut(n * 4)?,
            folders: cut(folders.checked_mul(FOLDER_ROW)?)?,
            flags: cut(n)?,
            names: cut(names)?,
        };
        rest.is_empty().then_some(l)
    }
    pub fn len(&self) -> usize {
        self.flags.len()
    }
    pub fn is_empty(&self) -> bool {
        self.flags.is_empty()
    }
    fn name(&self, i: usize) -> &'a str {
        let from = if i == 0 { 0 } else { u32_at(self.ends, i - 1) as usize };
        self.names.get(from..u32_at(self.ends, i) as usize).and_then(|b| std::str::from_utf8(b).ok()).unwrap_or("")
    }
    fn flag(&self, i: usize) -> u8 {
        self.flags.get(i).copied().unwrap_or(0)
    }
    fn rank(&self, i: usize) -> u8 {
        (self.flag(i) & RANK) >> 4
    }
    /// A disk is its own parent.
    fn parent(&self, i: usize) -> usize {
        (u32_at(self.parents, i) as usize).min(i)
    }
    /// What is in a folder.
    fn within(&self, i: usize) -> std::ops::Range<usize> {
        let row = u32_at(self.sizes, i) as usize * FOLDER_ROW;
        let r = self.folders.get(row..row + FOLDER_ROW).unwrap_or(&[]);
        let (from, n) = (u32_at(r, 1) as usize, u32_at(r, 2) as usize);
        // Always further on, so that nothing goes round in circles.
        if from <= i || from.saturating_add(n) > self.len() { 0..0 } else { from..from + n }
    }
    fn id(&self, i: usize) -> u64 {
        u64_at(self.folders, u32_at(self.sizes, i) as usize * FOLDER_ROW + 12)
    }
    pub fn path(&self, mut i: usize) -> String {
        let mut parts = vec![self.name(i)];
        while self.parent(i) != i {
            i = self.parent(i);
            parts.push(self.name(i));
        }
        parts.reverse();
        parts.join("\\")
    }
    pub fn disks(&self) -> Vec<Disk> {
        self.disks
            .as_chunks::<DISK>()
            .0
            .iter()
            .map(|d| Disk { path: self.name(u32_at(d, 0) as usize).into(), serial: u32_at(d, 1), id: self.id(u32_at(d, 0) as usize), journal: u64_at(d, 8), usn: u64_at(d, 16) as i64, walked: u64_at(d, 24) as i64, whole: u64_at(d, 32) as i64 })
            .collect()
    }
    /// How far it is on each disk by now, and where in the file that is, for when nothing else is new.
    pub fn marks(&self, now: &[Disk]) -> (u64, Vec<u8>) {
        let mut b = self.disks.to_vec();
        for (d, was) in b.as_chunks_mut::<DISK>().0.iter_mut().zip(self.disks()) {
            if let Some(n) = now.iter().find(|n| n.path == was.path && n.serial == was.serial && n.journal == was.journal) {
                for (i, x) in [n.usn, n.walked, n.whole].into_iter().enumerate() {
                    d[16 + i * 8..24 + i * 8].copy_from_slice(&x.to_le_bytes());
                }
            }
        }
        (HEAD as u64, b)
    }
    /// The numbers of all folders of a disk that are in the list, to see whether a change there matters.
    pub fn numbers(&self, disk: &Disk) -> HashSet<u64> {
        let Some(k) = self.disks().iter().position(|d| d == disk) else { return HashSet::new() };
        // Each row comes after that of the folder it is in, so one pass will do.
        let top = u32_at(self.disks, k * DISK / 4) as usize;
        let mut own = vec![false; self.folders.len() / FOLDER_ROW];
        let mut out = HashSet::new();
        for (row, r) in self.folders.as_chunks::<FOLDER_ROW>().0.iter().enumerate() {
            let i = u32_at(r, 0) as usize;
            let up = self.row(self.parent(i));
            if i == top || up < row && own[up] {
                own[row] = true;
                out.insert(u64_at(r, 12));
            }
        }
        out
    }
    /// Is there a folder nobody has looked into yet?
    pub fn unread(&self) -> bool {
        self.flags.iter().any(|f| f & UNREAD != 0)
    }
    fn found(&self, i: usize, score: i32) -> Found {
        let folder = self.flag(i) & FOLDER != 0;
        Found { name: self.name(i).into(), path: self.path(i), folder, time: u32_at(self.times, i) as i64, size: if folder { 0 } else { u32_at(self.sizes, i) }, away: self.flag(i) & AWAY != 0, score }
    }
    /// All files but those of programs, for whoever has rules of their own. `wanted` hears the name first, and whether
    /// it is from where a program is written.
    pub fn files(&self, wanted: impl Fn(&str, bool) -> bool) -> Vec<Found> {
        let state = self.states(&[]);
        let seen = |i: &usize| self.flag(*i) & (FOLDER | SPARED) == 0 && self.rank(*i) < 3 && state[self.row(self.parent(*i))] & OUT == 0;
        (0..self.len()).filter(seen).filter(|i| wanted(self.name(*i), self.rank(*i) == 2)).map(|i| self.found(i, 0)).collect()
    }

    fn row(&self, i: usize) -> usize {
        (u32_at(self.sizes, i) as usize).min(self.folders.len() / FOLDER_ROW)
    }
    /// For each folder which words are in its path, and whether it is out of reach.
    fn states(&self, words: &[Word]) -> Vec<u16> {
        let n = self.folders.len() / FOLDER_ROW;
        // One more for rows that do not exist.
        let mut out = vec![0u16; n + 1];
        out[n] = OUT;
        let mut name = Name::default();
        for (row, r) in self.folders.as_chunks::<FOLDER_ROW>().0.iter().enumerate() {
            let i = u32_at(r, 0) as usize;
            let (f, up) = (self.flag(i), self.row(self.parent(i)));
            let mut s = if up < row { out[up] } else { 0 };
            if f & (GONE | SPARED) != 0 {
                s |= OUT;
            }
            if f & TRUNK == 0 {
                let l = u32_at(self.letters, i);
                let mut ready = false;
                for (k, w) in words.iter().enumerate() {
                    if l & w.letters == w.letters & !FOREIGN {
                        if !std::mem::replace(&mut ready, true) {
                            name.set(self.name(i), l & FOREIGN != 0, true);
                        }
                        s |= (name.holds(&w.text).is_some_and(|x| x >= 600) as u16) << k;
                    }
                }
            }
            out[row] = s;
        }
        out
    }
    /// The best ones for `ask`. `used`: how much more somebody means the ones with this name, by `key`.
    pub fn search(&self, ask: &Ask, now: i64, used: &HashMap<u64, i32>, most: usize) -> Vec<Found> {
        let mut all = self.scan(&ask.words, ask.span, now, used, false);
        if !ask.plain.is_empty() {
            all.extend(self.scan(&ask.plain, None, now, used, false).into_iter().filter(|h| h.0 >= BY_KIND));
        }
        // Only if hardly anything is written like that.
        if all.len() < 4 && ask.words.iter().any(|w| w.text.len() > 3) {
            all.extend(self.scan(&ask.words, ask.span, now, used, true));
        }
        let order = |a: &(i32, u32, u32), b: &(i32, u32, u32)| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2));
        if all.len() > most * 4 {
            all.select_nth_unstable_by(most * 4, order);
            all.truncate(most * 4);
        }
        all.sort_unstable_by(order);
        let mut had = HashSet::new();
        all.into_iter().filter(|h| had.insert(h.2)).take(most).map(|(s, _, i)| self.found(i as usize, s)).collect()
    }
    /// Score, time and place of all that fit.
    fn scan(&self, words: &[Word], span: Option<(i64, i64)>, now: i64, used: &HashMap<u64, i32>, loose: bool) -> Vec<(i32, u32, u32)> {
        let mut out = vec![];
        if words.is_empty() && span.is_none() {
            return out;
        }
        let state = self.states(words);
        let mut name = Name::default();
        for (i, l) in self.letters.as_chunks::<4>().0.iter().enumerate() {
            let l = u32::from_le_bytes(*l);
            // In the name, or else in the folder or by its kind, which takes a closer look.
            let missing = |w: &Word| (w.letters & !FOREIGN & !l).count_ones() as usize;
            let some = words.is_empty() || words.iter().any(|w| missing(w) == 0 || w.kind.is_some() || loose && missing(w) <= w.slips());
            if !some {
                continue;
            }
            let up = self.parent(i);
            let near = state[self.row(up)];
            let f = self.flag(i);
            let folder = f & FOLDER != 0;
            if near & OUT != 0 || f & SPARED != 0 || up == i {
                continue;
            }
            let raw = self.name(i);
            // The ending is quick to compare, and rules out most files when somebody wants a certain kind.
            let mut end = [0u8; 8];
            let len = raw.rsplit_once('.').filter(|e| e.1.len() <= 8).map_or(0, |e| {
                end[..e.1.len()].copy_from_slice(e.1.as_bytes());
                e.1.len()
            });
            end.make_ascii_lowercase();
            let lacks = |(k, w): (usize, &Word)| missing(w) > 0 && near >> k & 1 == 0 && !(loose && missing(w) <= w.slips()) && !w.kind.is_some_and(|x| x.holds(&end[..len], folder));
            let time = u32_at(self.times, i);
            let within = span.is_none_or(|(a, b)| [time, u32_at(self.made, i)].iter().any(|t| (a..b).contains(&(*t as i64))));
            let rank = self.rank(i);
            if words.iter().enumerate().any(lacks) || !within || loose && rank > 1 {
                continue;
            }
            name.set(raw, l & FOREIGN != 0, folder);
            let (mut sum, mut named) = (0, false);
            let fits = words.iter().enumerate().all(|(k, w)| {
                let here = if missing(w) == 0 { name.holds(&w.text) } else { None }.or_else(|| if loose { name.nearly(w) } else { None });
                let by_kind = || w.kind.is_some_and(|k| k.holds(name.ending(), folder)).then_some(BY_KIND);
                let by_folder = || (near >> k & 1 == 1).then_some(BY_FOLDER);
                named |= here.is_some_and(|s| !(BY_KIND..600).contains(&s));
                here.or_else(by_kind).or_else(by_folder).map(|s| sum += s).is_some()
            });
            if !fits {
                continue;
            }
            if !named {
                // Only its kind, its folder or its time fits. Nobody means the pictures and texts of a program with that.
                let kind = words.iter().any(|w| w.kind.is_some_and(|k| k.holds(name.ending(), folder)));
                let icon = Kind::Picture.holds(name.ending(), folder) && u32_at(self.sizes, i) < 12_000;
                if rank > 1 || icon || !kind && span.is_none() || folder && !words.iter().any(|w| w.kind == Some(Kind::Folder)) {
                    continue;
                }
                sum = sum.max(BY_KIND);
            }
            let age = now - time as i64;
            let new = [(DAY, 50), (7 * DAY, 40), (30 * DAY, 25), (365 * DAY, 10)].iter().find(|x| age < x.0).map_or(0, |x| x.1);
            let place = [60, 0, -300, -350][rank as usize];
            let known = if used.is_empty() { 0 } else { used.get(&hash(&name.low)).copied().unwrap_or(0) };
            // Of those that only have the kind or the day in common, the newest is the best.
            let long = if named { (name.low.len() as i32).min(120) / 4 } else { 0 };
            let score = sum * 7 / 10 - long + new + place + known + folder as i32 * 15;
            out.push((score, time, i as u32));
        }
        out
    }
}
/// Bit of a folder whose files are not shown.
const OUT: u16 = 1 << 15;

fn hash(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325, |h, c| (h ^ *c as u64).wrapping_mul(0x0100_0000_01b3))
}
/// Stands for the name of a file where the name itself should not be written down.
pub fn key(name: &str) -> u64 {
    hash(plain(name).as_bytes())
}

// Keeping it up to date.

/// Never looked into: Windows itself, what programs keep for themselves, and what tools have made.
const NOT_IN: [&str; 17] = [
    "windows", "windows.old", "appdata", "application data", "local settings", "system volume information", "recovery", "perflogs", "node_modules", "__pycache__", "venv", "site-packages", "dist-packages", "windowsapps", "onedrivetemp", "msocache", "intel",
];
const PROGRAMS: [&str; 7] = ["program files", "program files (x86)", "programdata", "steamapps", "steamlibrary", "xboxgames", "epic games"];
/// The parts of a program, which nobody opens.
const PARTS: [&str; 10] = ["dll", "mui", "sys", "pdb", "pyc", "pyd", "lib", "obj", "cat", "manifest"];

/// Which folders are whose. All of them in full and without a backslash at the end.
#[derive(Clone, Debug, Default)]
pub struct Rules {
    /// Where people keep things.
    pub home: Vec<String>,
    pub spared: Vec<String>,
}
fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || a.to_lowercase() == b.to_lowercase()
}
fn leads_to(path: &str, to: &str) -> bool {
    let (p, t) = (path.to_lowercase(), to.to_lowercase());
    t.strip_prefix(&p[..]).is_some_and(|r| r.starts_with('\\'))
}

/// A disk as it is now.
#[derive(Clone, Debug, Default)]
pub struct Root {
    pub disk: Disk,
    pub there: bool,
    /// The numbers of the folders in which something has changed.
    pub changed: HashSet<u64>,
    /// Look into all folders again; for a disk without a journal, or if that does not reach back far enough.
    pub again: Again,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Again {
    #[default]
    No,
    /// All but those of programs.
    Theirs,
    All,
}
/// How far to go this time.
pub trait Eyes {
    /// What is in a folder; `None` if it cannot be read.
    fn list(&mut self, path: &str) -> Option<Vec<Entry>>;
    /// Whether to look into one more folder. `near`: where people keep things, or on the way there.
    fn go_on(&mut self, near: bool) -> bool;
}

#[derive(Default)]
struct Column(Vec<u8>);
impl Column {
    fn add(&mut self, x: u32) {
        self.0.extend(x.to_le_bytes());
    }
}
/// A new list, while it is being made.
#[derive(Default)]
pub struct Book {
    disks: Vec<u8>,
    letters: Column,
    ends: Column,
    parents: Column,
    times: Column,
    made: Column,
    sizes: Column,
    folders: Vec<u8>,
    flags: Vec<u8>,
    names: Vec<u8>,
    /// So many folders were looked into.
    pub looked: usize,
}
struct Job {
    node: usize,
    /// The same folder in the old list.
    old: Option<usize>,
    path: String,
    root: usize,
}
impl Book {
    pub fn view(&self) -> List<'_> {
        List { disks: &self.disks, letters: &self.letters.0, ends: &self.ends.0, parents: &self.parents.0, times: &self.times.0, made: &self.made.0, sizes: &self.sizes.0, flags: &self.flags, folders: &self.folders, names: &self.names }
    }
    /// The bytes of the list, in the order `List::read` takes them.
    pub fn write(&self, to: &mut impl std::io::Write) -> std::io::Result<()> {
        to.write_all(MAGIC)?;
        for n in [self.flags.len(), self.disks.len() / DISK, self.folders.len() / FOLDER_ROW, self.names.len()] {
            to.write_all(&(n as u32).to_le_bytes())?;
        }
        let l = self.view();
        [l.disks, l.letters, l.ends, l.parents, l.times, l.made, l.sizes, l.folders, l.flags, l.names].iter().try_for_each(|c| to.write_all(c))
    }
    /// The same files as in `old`, so there is nothing to write but how far it is.
    pub fn same_as(&self, old: &List) -> bool {
        let new = self.view();
        new.disks.len() == old.disks.len() && new.letters == old.letters && new.ends == old.ends && new.parents == old.parents && new.times == old.times && new.made == old.made && new.sizes == old.sizes && new.folders == old.folders && new.flags == old.flags && new.names == old.names
    }
    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, name: &str, parent: usize, time: u32, made: u32, size: u32, flags: u8, id: u64) -> usize {
        let i = self.flags.len();
        self.letters.add(letters(name));
        self.names.extend(name.as_bytes());
        self.ends.add(self.names.len() as u32);
        self.parents.add(parent as u32);
        self.times.add(time);
        self.made.add(made);
        self.flags.push(flags);
        if flags & FOLDER != 0 {
            self.sizes.add((self.folders.len() / FOLDER_ROW) as u32);
            for x in [i as u32, 0, 0] {
                self.folders.extend(x.to_le_bytes());
            }
            self.folders.extend(id.to_le_bytes());
        } else {
            self.sizes.add(size);
        }
        i
    }
    /// The files as they are now, from how they were and what has changed since.
    pub fn new(old: List, roots: &[Root], rules: &Rules, eyes: &mut dyn Eyes) -> Book {
        let mut b = Book::default();
        let mut jobs = VecDeque::new();
        let known = old.disks();
        for (n, r) in roots.iter().enumerate() {
            let was = known.iter().position(|d| same(&d.path, &r.disk.path) && d.serial == r.disk.serial).map(|k| u32_at(old.disks, k * DISK / 4) as usize);
            let flags = FOLDER | 1 << 4 | TRUNK | if r.there { 0 } else { GONE };
            let node = b.add(&r.disk.path, b.flags.len(), 0, 0, 0, flags, r.disk.id);
            jobs.push_back(Job { node, old: was, path: r.disk.path.clone(), root: n });
            let d = &r.disk;
            b.disks.extend((node as u32).to_le_bytes());
            b.disks.extend(d.serial.to_le_bytes());
            for x in [d.journal, d.usn as u64, d.walked as u64, d.whole as u64] {
                b.disks.extend(x.to_le_bytes());
            }
        }
        // Folders by their numbers, to know them again after they were moved. Only needed once something is looked at.
        let mut numbers: Option<HashMap<(usize, u64), usize>> = None;
        let mut had: HashSet<usize> = HashSet::new();
        // Where people keep things comes first.
        let mut later = VecDeque::new();
        while let Some(job) = jobs.pop_front().or_else(|| later.pop_front()) {
            let Job { node, old: was, path, root } = job;
            let r = &roots[root];
            let flags = b.flags[node];
            if rules.spared.iter().any(|s| same(s, &path)) {
                b.flags[node] |= SPARED;
                continue;
            }
            let was_flags = was.map_or(0, |o| old.flag(o));
            let rank = (flags & RANK) >> 4;
            let stale = was.is_none_or(|o| was_flags & (UNREAD | SPARED) != 0 || r.changed.contains(&old.id(o)) || r.again == Again::All || r.again == Again::Theirs && rank < 2);
            let look = r.there && stale && b.flags.len() < MOST / 2 && eyes.go_on(rank == 0 || flags & TRUNK != 0);
            let seen = if look { eyes.list(&path) } else { None };
            b.looked += look as usize;
            let from = b.flags.len();
            let mut next = vec![];
            match seen {
                Some(all) => {
                    let numbers = numbers.get_or_insert_with(|| {
                        let mut m = HashMap::new();
                        for row in old.folders.as_chunks::<FOLDER_ROW>().0 {
                            let i = u32_at(row, 0) as usize;
                            let mut top = i;
                            while old.parent(top) != top {
                                top = old.parent(top);
                            }
                            m.insert((top, u64_at(row, 12)), i);
                        }
                        m
                    });
                    let before: HashMap<&str, usize> = was.map_or_else(HashMap::new, |o| old.within(o).filter(|c| old.flag(*c) & FOLDER != 0).map(|c| (old.name(c), c)).collect());
                    let top = was.map(|mut t| {
                        while old.parent(t) != t {
                            t = old.parent(t);
                        }
                        t
                    }).or_else(|| known.iter().position(|d| same(&d.path, &r.disk.path) && d.serial == r.disk.serial).map(|k| u32_at(old.disks, k * DISK / 4) as usize));
                    // A program is written or kept in here.
                    let code = all.iter().any(|e| e.name == ".git" || e.name == "Cargo.toml");
                    for e in all {
                        let low = e.name.to_lowercase();
                        if e.hidden || e.link || low.starts_with(['.', '$', '~']) || low.is_empty() {
                            continue;
                        }
                        let at = format!("{path}\\{}", e.name);
                        let mut rank = if code { rank.max(2) } else { rank };
                        if e.folder {
                            if NOT_IN.contains(&&low[..]) || code && low == "target" {
                                continue;
                            }
                            if PROGRAMS.contains(&&low[..]) {
                                rank = 3;
                            }
                            if rules.home.iter().any(|h| same(h, &at)) {
                                rank = 0;
                            }
                        } else if rank == 3 && low.rsplit_once('.').is_some_and(|x| PARTS.contains(&x.1)) {
                            continue;
                        }
                        let trunk = e.folder && rules.home.iter().any(|h| leads_to(&at, h));
                        let f = (e.folder as u8 * FOLDER) | (e.away as u8 * AWAY) | (rank << 4) | (trunk as u8 * TRUNK);
                        let i = b.add(&e.name, node, e.time, e.made, e.size, f, e.id);
                        if e.folder {
                            let moved = || top.and_then(|t| numbers.get(&(t, e.id)).copied()).filter(|_| e.id != 0 && r.disk.journal != 0);
                            next.push((i, before.get(&e.name[..]).copied().or_else(moved)));
                        }
                    }
                }
                None => {
                    if stale && !look && r.there || stale && !r.there {
                        b.flags[node] |= UNREAD;
                    }
                    // Closed to us: it stays empty, or as it was.
                    for c in was.map_or(0..0, |o| old.within(o)) {
                        let folder = old.flag(c) & FOLDER != 0;
                        let f = old.flag(c) & !(UNREAD | SPARED | GONE);
                        let (size, id) = if folder { (0, old.id(c)) } else { (u32_at(old.sizes, c), 0) };
                        let i = b.add(old.name(c), node, u32_at(old.times, c), u32_at(old.made, c), size, f, id);
                        if folder {
                            next.push((i, Some(c)));
                        }
                    }
                }
            }
            let row = u32_at(&b.sizes.0, node) as usize * FOLDER_ROW;
            let n = b.flags.len() - from;
            b.folders[row + 4..row + 8].copy_from_slice(&(from as u32).to_le_bytes());
            b.folders[row + 8..row + 12].copy_from_slice(&(n as u32).to_le_bytes());
            for (i, o) in next {
                // One folder in two places at once would go on for ever.
                let o = o.filter(|o| had.insert(*o));
                let first = b.flags[i] & TRUNK != 0 || b.flags[i] & RANK == 0;
                let name = b.view().name(i).to_string();
                let job = Job { node: i, old: o, path: format!("{path}\\{name}"), root };
                if first { jobs.push_back(job) } else { later.push_back(job) }
            }
        }
        debug_assert_eq!(b.sizes.0.len(), b.flags.len() * 4);
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// Monday, 28 December 2026, three in the afternoon.
    const NOW: i64 = 1_798_470_000;
    fn now() -> i64 {
        Date::new(2026, 12, 28).at(15 * 60)
    }
    /// A disk in a map: path to entry. The numbers of folders stay with them.
    #[derive(Default, Clone)]
    struct Pretend {
        all: BTreeMap<String, Entry>,
        looked: Vec<String>,
        most: usize,
    }
    impl Pretend {
        fn put(&mut self, path: &str, days: i64, size: u32) {
            let mut at = String::new();
            let parts: Vec<&str> = path.split('\\').collect();
            for (i, p) in parts.iter().enumerate() {
                at = if i == 0 { p.to_string() } else { format!("{at}\\{p}") };
                let folder = i + 1 < parts.len() || size == 0;
                let (id, time) = (self.all.len() as u64 + 10, (now() - days * DAY) as u32);
                self.all.entry(at.clone()).or_insert(Entry { name: p.to_string(), folder, time, made: time, size, id, ..Default::default() });
            }
        }
        fn id(&self, path: &str) -> u64 {
            self.all[path].id
        }
        fn rename(&mut self, from: &str, to: &str) {
            let all: Vec<String> = self.all.keys().filter(|k| *k == from || k.starts_with(&format!("{from}\\"))).cloned().collect();
            for k in all {
                let mut e = self.all.remove(&k).unwrap();
                let new = format!("{to}{}", &k[from.len()..]);
                e.name = new.rsplit('\\').next().unwrap().into();
                self.all.insert(new, e);
            }
        }
    }
    impl Eyes for Pretend {
        fn list(&mut self, path: &str) -> Option<Vec<Entry>> {
            self.looked.push(path.into());
            Some(self.all.iter().filter(|(k, _)| k.rsplit_once('\\').is_some_and(|x| x.0 == path)).map(|x| x.1.clone()).collect())
        }
        fn go_on(&mut self, _: bool) -> bool {
            self.most == 0 || self.looked.len() < self.most
        }
    }
    fn root(changed: &[u64]) -> Vec<Root> {
        vec![Root { disk: Disk { path: "C:".into(), serial: 7, id: 5, journal: 1, usn: 5, walked: 3, whole: 2 }, there: true, changed: changed.iter().copied().collect(), again: Again::No }]
    }
    fn rules() -> Rules {
        let home = |d: &str| format!(r"C:\Users\ann\{d}");
        Rules { home: ["Desktop", "Documents", "Downloads", "Pictures"].map(home).to_vec(), spared: vec![home(r"Documents\Diary")] }
    }
    fn disk() -> Pretend {
        let mut d = Pretend::default();
        for (p, days, size) in [
            (r"C:\Users\ann\Documents\Ann_Resume-2026.final.pdf", 40, 90_000),
            (r"C:\Users\ann\Documents\old\my resume 2019.docx", 900, 30_000),
            (r"C:\Users\ann\Documents\Budget_2026.xlsx", 3, 20_000),
            (r"C:\Users\ann\Documents\Invoice March.pdf", 200, 20_000),
            (r"C:\Users\ann\Documents\Źródło żółte.txt", 5, 100),
            (r"C:\Users\ann\Documents\Diary\resume of my life.txt", 1, 100),
            (r"C:\Users\ann\Pictures\Lisbon\IMG_0001.jpg", 1, 900_000),
            (r"C:\Users\ann\Pictures\Lisbon\IMG_0002.jpg", 8, 900_000),
            (r"C:\Users\ann\Pictures\photo booth.png", 700, 900_000),
            (r"C:\Users\ann\Downloads\holiday.mp4", 0, 9_000_000),
            (r"C:\Users\ann\Downloads\new_york-map.png", 60, 80_000),
            (r"C:\Users\ann\AppData\Local\resume.pdf", 0, 100),
            (r"C:\Windows\resume.pdf", 0, 100),
            (r"C:\Program Files\Thing\resume.pdf", 0, 100),
            (r"C:\Program Files\Thing\resume.dll", 0, 100),
            (r"C:\Program Files\Thing\logo.png", 0, 500_000),
            (r"C:\Games\saves\slot1.sav", 2, 100),
            (r"C:\work\app\.git", 2, 0),
            (r"C:\work\app\resume.md", 0, 100),
        ] {
            d.put(p, days, size);
        }
        d
    }
    fn first(d: &mut Pretend) -> Book {
        Book::new(List::EMPTY, &root(&[]), &rules(), d)
    }
    fn names(b: &Book, q: &str) -> Vec<String> {
        b.view().search(&Ask::new(q, now(), 0), now(), &HashMap::new(), 50).into_iter().map(|f| f.name).collect()
    }
    #[test]
    fn simple_words_find_it() {
        assert_eq!(now(), NOW);
        let b = first(&mut disk());
        let top = |q: &str| names(&b, q).first().cloned().unwrap_or_default();
        let cv = "Ann_Resume-2026.final.pdf";
        // Any word, in any order, part of a word, and whatever stands between them.
        for q in ["resume", "resu", "2026 resume", "RESUME ann", "ann.resume", "ann-resume_2026", "resume pdf", "my resume 2026", "final", "resume from last month pdf"] {
            assert_eq!(top(q), cv, "{q}");
        }
        assert_eq!(top("resume 2019"), "my resume 2019.docx");
        assert_eq!(top("resume word"), "my resume 2019.docx");
        assert_eq!((top("zrodlo"), top("żółte")), ("Źródło żółte.txt".into(), "Źródło żółte.txt".into()));
        assert_eq!(top("lisbon"), "Lisbon");
        // The folder counts, too.
        assert_eq!(top("lisbon photo"), "IMG_0001.jpg");
        assert_eq!(names(&b, "lisbon 0002"), ["IMG_0002.jpg"]);
        assert_eq!(names(&b, "ann"), ["ann", cv]);
        assert!(names(&b, "zanzibar").is_empty() && names(&b, " -- ").is_empty());
    }
    #[test]
    fn slips_are_forgiven() {
        let b = first(&mut disk());
        for (q, n) in [("invoce", "Invoice March.pdf"), ("invocie", "Invoice March.pdf"), ("budgett", "Budget_2026.xlsx"), ("holliday", "holiday.mp4"), ("newyork", "new_york-map.png"), ("resmue 2019", "my resume 2019.docx")] {
            assert_eq!(names(&b, q).first().map(|s| &s[..]), Some(n), "{q}");
        }
        assert_eq!((slips(b"abcd", b"abdc", 1), slips(b"abcd", b"xycd", 1), slips(b"budg", b"budget", 1)), (Some(1), None, Some(0)));
        // Three letters could be anything, and so could a number.
        assert!(names(&b, "mpa").is_empty() && names(&b, "2027").is_empty());
    }
    #[test]
    fn kinds_and_days() {
        let b = first(&mut disk());
        assert_eq!(names(&b, "photo"), ["photo booth.png", "IMG_0001.jpg", "IMG_0002.jpg", "new_york-map.png"]);
        assert_eq!((names(&b, "video"), names(&b, "excel")), (vec!["holiday.mp4".to_string()], vec!["Budget_2026.xlsx".to_string()]));
        assert_eq!(names(&b, "yesterday"), ["IMG_0001.jpg"]);
        assert_eq!(names(&b, "photos from last week"), ["IMG_0001.jpg", "IMG_0002.jpg"]);
        assert_eq!(names(&b, "today"), ["holiday.mp4"]);
        assert_eq!(names(&b, "lisbon folder"), ["Lisbon"]);
        assert_eq!(Ask::new("this week", now(), 0).span.map(|s| (s.1 - s.0) / DAY), Some(2));
        // The day ends where it ends for them, not in Greenwich.
        assert_eq!(Ask::new("today", now(), 3600).span.map(|s| s.0), Some(Date::new(2026, 12, 28).at(-60)));
    }
    #[test]
    fn what_is_left_out_and_what_comes_last() {
        let b = first(&mut disk());
        let all: Vec<String> = b.view().search(&Ask::new("resume", now(), 0), now(), &HashMap::new(), 50).into_iter().map(|f| f.path).collect();
        assert!(!all.iter().any(|p| ["Diary", "AppData", "Windows", ".dll"].iter().any(|x| p.contains(x))), "{all:?}");
        assert_eq!(all[2..], [r"C:\work\app\resume.md", r"C:\Program Files\Thing\resume.pdf"]);
        let theirs = b.view().files(|n, code| !code && !n.ends_with(".sav"));
        assert!(theirs.len() == 10 && !theirs.iter().any(|f| f.path.contains("Program") || f.path.contains("Diary")), "{theirs:?}");
    }
    #[test]
    fn what_was_opened_before_comes_first() {
        let b = first(&mut disk());
        let used = HashMap::from([(key("MY Resume 2019.docx"), 200)]);
        assert_eq!(b.view().search(&Ask::new("resume", now(), 0), now(), &used, 5)[0].name, "my resume 2019.docx");
    }
    fn bytes(b: &Book) -> Vec<u8> {
        let mut v = vec![];
        b.write(&mut v).unwrap();
        v
    }
    fn paths(l: List) -> Vec<String> {
        let mut v: Vec<String> = (0..l.len()).map(|i| l.path(i)).collect();
        v.sort();
        v
    }
    #[test]
    fn it_can_be_written_and_read() {
        let b = first(&mut disk());
        let v = bytes(&b);
        let l = List::read(&v).unwrap();
        assert!(b.same_as(&l) && !l.unread() && paths(l) == paths(b.view()));
        assert_eq!(l.disks(), [root(&[])[0].disk.clone()]);
        let known = l.numbers(&l.disks()[0]);
        // Further on, and still the same files.
        let on = Disk { usn: 99, ..l.disks()[0].clone() };
        let (at, marks) = l.marks(std::slice::from_ref(&on));
        let mut w = v.clone();
        w[at as usize..at as usize + marks.len()].copy_from_slice(&marks);
        assert!(List::read(&w).unwrap().disks() == [on] && b.same_as(&List::read(&w).unwrap()));
        assert!(known.contains(&5) && known.contains(&disk().id(r"C:\Users\ann\Documents")) && !known.contains(&disk().id(r"C:\Windows")));
        // Only whole files are read.
        assert!((0..v.len()).all(|n| List::read(&v[..n]).is_none()));
    }
    #[test]
    fn nonsense_does_no_harm() {
        let good = bytes(&first(&mut disk()));
        let mut x = 88_172_645_463_325_252u64;
        for _ in 0..3000 {
            let mut v = good.clone();
            for _ in 0..12 {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                let at = HEAD + (x as usize >> 8) % (v.len() - HEAD);
                v[at] = x as u8;
            }
            let l = List::read(&v).unwrap();
            l.search(&Ask::new("resume lisbon photo", now(), 0), now(), &HashMap::new(), 9);
            l.search(&Ask::new("invoce", now(), 0), now(), &HashMap::new(), 9);
            let _ = (l.files(|_, _| true), l.disks());
            Book::new(l, &root(&[11]), &rules(), &mut disk());
        }
    }
    #[test]
    fn only_what_changed_is_looked_at() {
        let mut d = disk();
        let b = first(&mut d);
        d.looked.clear();
        let same = Book::new(b.view(), &root(&[]), &rules(), &mut d);
        assert!(d.looked.is_empty() && same.same_as(&b.view()));

        // One new, one gone, one renamed with all that is in it, one moved to where nobody else has changed anything.
        let (docs, pics, down) = (r"C:\Users\ann\Documents", r"C:\Users\ann\Pictures", r"C:\Users\ann\Downloads");
        d.put(&format!(r"{docs}\new\deep\lease.pdf"), 0, 50);
        d.all.remove(&format!(r"{docs}\Budget_2026.xlsx"));
        d.rename(&format!(r"{pics}\Lisbon"), &format!(r"{down}\Porto"));
        let changed = [docs, pics, down].map(|p| d.id(p));
        let c = Book::new(b.view(), &root(&changed), &rules(), &mut d);
        d.looked.sort();
        assert_eq!(d.looked, [docs.to_string(), format!(r"{docs}\new"), format!(r"{docs}\new\deep"), down.into(), pics.into()]);
        assert_eq!((names(&c, "lease").len(), names(&c, "budget").len(), names(&c, "lisbon").len(), names(&c, "porto photo").len()), (1, 0, 0, 2));
        // The same as if all of it had been looked at.
        assert_eq!(paths(c.view()), paths(first(&mut d).view()));
    }
    #[test]
    fn it_goes_on_where_it_stopped() {
        let mut d = disk();
        (d.most, d.looked) = (6, vec![]);
        let mut b = first(&mut d);
        // Where people keep things comes first.
        assert!(d.looked.contains(&r"C:\Users\ann\Documents".to_string()) && !d.looked.iter().any(|p| p.contains("Program")) && b.view().unread());
        let mut rounds = 0;
        while b.view().unread() {
            d.looked.clear();
            b = Book::new(b.view(), &root(&[]), &rules(), &mut d);
            rounds += 1;
        }
        d.most = 0;
        assert!(rounds > 1 && paths(b.view()) == paths(first(&mut d).view()));
    }
    #[test]
    fn a_folder_can_be_left_out_and_let_in_again() {
        let mut d = disk();
        let b = first(&mut d);
        let open = Rules { spared: vec![], ..rules() };
        let c = Book::new(b.view(), &root(&[]), &open, &mut d);
        assert_eq!(names(&c, "life").len(), 1);
        let again = Book::new(c.view(), &root(&[]), &rules(), &mut d);
        assert!(names(&again, "life").is_empty() && !String::from_utf8_lossy(&bytes(&again)).contains("of my life"));
    }
    #[test]
    fn a_disk_that_is_away_is_kept_but_not_shown() {
        let mut d = disk();
        let b = first(&mut d);
        let mut r = root(&[]);
        r[0].there = false;
        let c = Book::new(b.view(), &r, &rules(), &mut d);
        assert!(names(&c, "resume").is_empty() && c.view().len() == b.view().len());
        d.looked.clear();
        let back = Book::new(c.view(), &root(&[]), &rules(), &mut d);
        assert!(!names(&back, "resume").is_empty() && d.looked.is_empty());
    }
}
