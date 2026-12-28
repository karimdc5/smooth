//! The names of all files on this computer, for Start and for Rogue: one list in a file, searched where it lies.
//!
//! It is brought up to date when somebody is about to search, from what Windows has written down of the changes. All disks
//! are only looked through the first time, and that waits while a game runs or the computer lives on its battery.
//! Only names are kept, nothing of what is in the files, and nothing leaves this computer.
use smooth_core::date::DAY;
use smooth_core::find::{key, Again, Ask, Book, Disk, Entry, Eyes, Found, List, Root, Rules};
use smooth_platform::disk::{self, Lister, Mapped};
use smooth_platform::{apps, power, util};
use std::collections::HashMap;
use std::io::{Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The list while it is being searched.
static OPEN: Mutex<Option<Mapped>> = Mutex::new(None);
/// One at a time brings it up to date.
static WORK: Mutex<()> = Mutex::new(());
/// Folders the user has left out.
static SPARED: Mutex<Vec<String>> = Mutex::new(vec![]);
/// Those are others than the last time, or nobody has looked yet.
static OTHERS: AtomicBool = AtomicBool::new(true);
/// A game is running.
static BUSY: AtomicBool = AtomicBool::new(false);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn place() -> PathBuf {
    util::data_dir().join("names.idx")
}
/// Do something with the list. `None` if there is none yet.
fn with<T>(f: impl FnOnce(List) -> T) -> Option<T> {
    let mut o = lock(&OPEN);
    if o.is_none() {
        *o = Mapped::open(&place());
    }
    let list = List::read(o.as_ref()?.bytes())?;
    Some(f(list))
}
/// Nobody is searching any more.
pub fn rest() {
    *lock(&OPEN) = None;
}
pub fn spare(folders: &[String]) {
    let mut s = lock(&SPARED);
    if *s != folders {
        *s = folders.to_vec();
        OTHERS.store(true, SeqCst);
    }
}
pub fn busy(game: bool) {
    BUSY.store(game, SeqCst);
}
/// Nothing is to be found any more, so nothing is kept.
pub fn forget() {
    let _one = lock(&WORK);
    rest();
    let _ = std::fs::remove_file(place());
}

/// How much may be done to bring the list up to date.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Care {
    /// Somebody may be about to search: only what Windows says has changed.
    Glance,
    /// Somebody is searching: also what can only be found by looking.
    Look,
    /// Nobody is waiting.
    Whole,
}

struct Seeing {
    lister: Lister,
    care: Care,
    /// Only where people keep things.
    near: bool,
    /// Not much, whatever happens.
    quiet: bool,
    looked: usize,
    told: Instant,
}
impl Eyes for Seeing {
    fn list(&mut self, path: &str) -> Option<Vec<Entry>> {
        self.looked += 1;
        // A few are quick. With more of them, whoever else needs the disk goes first.
        if self.looked == 300 {
            util::in_background();
        }
        self.lister.list(path)
    }
    fn go_on(&mut self, near: bool) -> bool {
        if self.told.elapsed() > Duration::from_millis(500) {
            self.told = Instant::now();
            self.quiet = quiet();
        }
        match self.care {
            _ if self.quiet && !(near && self.care == Care::Look) => self.looked < 200,
            Care::Glance => self.looked < 2000,
            _ => near || !self.near,
        }
    }
}
/// A game, or nobody has plugged it in.
fn quiet() -> bool {
    BUSY.load(SeqCst) || power::battery().is_some_and(|b| !b.plugged)
}
fn rules() -> Rules {
    let text = |p: PathBuf| p.to_string_lossy().trim_end_matches('\\').to_string();
    let home = if std::env::var_os("SMOOTH_DISK").is_some() { vec![] } else { apps::homes().into_iter().map(text).collect() };
    let mut spared: Vec<String> = lock(&SPARED).iter().map(|s| s.trim_end_matches('\\').to_string()).collect();
    // What Smooth keeps for itself, such as the chats with Rogue.
    spared.push(text(util::data_dir()));
    Rules { home, spared }
}
/// The disks, and what has to be looked at on each.
fn roots(old: &List, care: Care) -> Vec<Root> {
    let now = util::now();
    let known = old.disks();
    // A test has a folder for a disk.
    let paths = std::env::var("SMOOTH_DISK").map_or_else(|_| disk::all(), |d| vec![d.trim_end_matches('\\').to_string()]);
    let mut out: Vec<Root> = vec![];
    for d in paths.iter().filter_map(|p| disk::about(p)) {
        let was = known.iter().find(|k| k.path == d.path && k.serial == d.serial);
        let (mut changed, mut again, mut disk) = (Default::default(), Again::No, Disk { walked: now, whole: now, ..d });
        if let Some(was) = was {
            (disk.walked, disk.whole) = (was.walked, was.whole);
            if disk.journal != 0 && was.journal == disk.journal {
                match disk::changed(was) {
                    // Most of it is in folders that are not in the list.
                    Some((mut c, usn)) => {
                        let known = old.numbers(was);
                        c.retain(|id| known.contains(id));
                        (changed, disk.usn) = (c, usn);
                    }
                    None => again = Again::All,
                }
            } else if disk.journal != 0 || care != Care::Glance && now - was.whole > DAY {
                again = Again::All;
            } else if care != Care::Glance && now - was.walked > 300 {
                again = Again::Theirs;
            }
            if again != Again::No {
                disk.walked = now;
            }
            if again == Again::All {
                disk.whole = now;
            }
        }
        out.push(Root { disk, there: true, changed, again });
    }
    // One that is unplugged may come back within a month. Another one with its letter takes its place.
    let away = known.into_iter().filter(|k| !out.iter().any(|r| r.disk.path == k.path) && now - k.walked < 30 * DAY).collect::<Vec<_>>();
    out.extend(away.into_iter().map(|disk| Root { disk, ..Default::default() }));
    out
}

/// Bring the list up to date. Returns whether anything in it is different now.
pub fn refresh(care: Care) -> bool {
    let _one = lock(&WORK);
    let mut new = false;
    // First where people keep things, so that there is something to find soon.
    for near in [true, false] {
        let file = Mapped::open(&place());
        let old = file.as_ref().and_then(|f| List::read(f.bytes())).unwrap_or(List::EMPTY);
        if !near && !old.unread() || !near && care == Care::Glance {
            break;
        }
        let roots = roots(&old, care);
        let mut eyes = Seeing { lister: Lister::default(), care, near, quiet: quiet(), looked: 0, told: Instant::now() };
        let still = near && OTHERS.swap(false, SeqCst) || old.unread() || roots.len() != old.disks().len() || roots.iter().any(|r| r.again != Again::No || !r.changed.is_empty());
        // Only how far it is has to be written down.
        let mark = || -> std::io::Result<()> {
            let (at, marks) = old.marks(&roots.iter().map(|r| r.disk.clone()).collect::<Vec<_>>());
            let mut f = std::fs::OpenOptions::new().write(true).open(place())?;
            f.seek(SeekFrom::Start(at))?;
            f.write_all(&marks)
        };
        if !still && !old.is_empty() {
            let _ = mark();
            break;
        }
        let book = Book::new(old, &roots, &rules(), &mut eyes);
        if book.same_as(&old) {
            let _ = mark();
            continue;
        }
        drop(file);
        new |= save(&book).is_ok();
    }
    new
}
/// What Windows says at once, and what has to be looked for, but wait for that no longer than this. It goes on by itself then.
pub fn refresh_for(time: Duration) {
    // Without a list yet, this would be the long way.
    if with(|_| ()).is_some() {
        refresh(Care::Glance);
    }
    let (tx, rx) = std::sync::mpsc::channel();
    util::thread("names", move || {
        refresh(Care::Look);
        let _ = tx.send(());
    });
    let _ = rx.recv_timeout(time);
}
fn save(book: &Book) -> std::io::Result<()> {
    let next = place().with_extension("new");
    let _ = std::fs::create_dir_all(util::data_dir());
    let mut f = std::io::BufWriter::with_capacity(1 << 16, std::fs::File::create(&next)?);
    book.write(&mut f)?;
    f.into_inner().map_err(|e| e.into_error())?;
    // A file that is open cannot be replaced.
    let mut o = lock(&OPEN);
    *o = None;
    std::fs::rename(next, place())
}

/// Files by a few words, the best ones first. `None` if there is no list yet.
pub fn search(typed: &str, most: usize) -> Option<Vec<Found>> {
    let now = util::now();
    let ask = Ask::new(typed, util::local_now(), util::local_now() - now);
    let used = used(now);
    with(|l| l.search(&ask, now, &used, most))
}
/// The words to look for inside of files.
pub fn inside(typed: &str) -> Vec<String> {
    Ask::new(typed, 0, 0).inside()
}
/// What the index of Windows says. It knows real files, so it isn't asked while made-up ones stand for the disk.
pub fn windows<T, E>(ask: impl FnOnce() -> Result<Vec<T>, E>) -> Vec<T> {
    if std::env::var_os("SMOOTH_DISK").is_some() { vec![] } else { ask().unwrap_or_default() }
}
/// Is this in a folder that was left out?
pub fn left_out(path: &str) -> bool {
    let low = path.to_lowercase();
    lock(&SPARED).iter().any(|s| low.strip_prefix(s.to_lowercase().trim_end_matches('\\')).is_some_and(|r| r.starts_with('\\')))
}
/// All files whose names are `wanted`, but none of installed programs. It also hears whether a program is written there.
pub fn files(wanted: impl Fn(&str, bool) -> bool) -> Vec<Found> {
    with(|l| l.files(wanted)).unwrap_or_default()
}

// What was opened before is meant more often.

struct Use {
    name: u64,
    times: i32,
    last: i64,
}
fn uses() -> PathBuf {
    util::data_dir().join("used.txt")
}
/// A line for each file that was opened from the results. A number stands for its name.
fn read_uses(text: &str) -> Vec<Use> {
    let line = |l: &str| {
        let mut p = l.split(' ');
        Some(Use { name: u64::from_str_radix(p.next()?, 16).ok()?, times: p.next()?.parse().ok()?, last: p.next()?.parse().ok()? })
    };
    text.lines().filter_map(line).collect()
}
/// This file was opened from the results.
pub fn opened(name: &str) {
    let (name, now) = (key(name), util::now());
    let mut all = read_uses(&std::fs::read_to_string(uses()).unwrap_or_default());
    match all.iter_mut().find(|u| u.name == name) {
        Some(u) => (u.times, u.last) = (u.times.saturating_add(1), now),
        None => all.push(Use { name, times: 1, last: now }),
    }
    all.sort_by_key(|u| std::cmp::Reverse(u.last));
    all.truncate(300);
    let _ = std::fs::write(uses(), all.iter().map(|u| format!("{:x} {} {}\n", u.name, u.times, u.last)).collect::<String>());
}
fn worth(age: i64, times: i32) -> i32 {
    let new = [(DAY, 60), (7 * DAY, 40), (30 * DAY, 25)].iter().find(|x| age < x.0).map_or(10, |x| x.1);
    new + times.clamp(0, 5) * 20
}
fn used(now: i64) -> HashMap<u64, i32> {
    let mut out: HashMap<u64, i32> = if std::env::var_os("SMOOTH_DISK").is_some() { vec![] } else { apps::opened() }.into_iter().map(|(n, t)| (key(&n), worth(now - t, 0))).collect();
    for u in read_uses(&std::fs::read_to_string(uses()).unwrap_or_default()) {
        let w = out.entry(u.name).or_default();
        *w = (*w).max(worth(now - u.last, u.times));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_was_opened_is_kept_as_numbers() {
        let u = read_uses("ff 3 100\nnonsense\n1 x 2\n");
        assert!(u.len() == 1 && (u[0].name, u[0].times, u[0].last) == (255, 3, 100));
        assert!(worth(0, 5) > worth(0, 1) && worth(0, 1) > worth(40 * DAY, 1) && worth(0, 900) <= 160);
    }
    /// Made-up files under `MADE_UP`, looked for among all others here and in the index of Windows, which was asked before.
    #[test]
    #[ignore]
    fn next_to_the_index_of_windows() {
        let disk = std::env::var("MADE_UP").unwrap();
        refresh(Care::Whole);
        let (mut old, mut new) = (0, 0);
        let asks = std::fs::read_to_string(std::env::var("ASKS").unwrap()).unwrap();
        for (q, name) in asks.lines().filter_map(|l| l.split_once(" -> ")) {
            // Files of the user are not named here, only counted.
            let at = |v: Vec<(String, String)>| v.iter().position(|(n, p)| n == name && p.starts_with(&disk)).map_or("-".to_string(), |i| (i + 1).to_string());
            let was = at(smooth_platform::files::search(q, 8).unwrap().into_iter().map(|h| (h.name, h.path)).collect());
            let is = at(search(q, 60).unwrap().into_iter().take(6).map(|f| (f.name, f.path)).collect());
            (old, new) = (old + (was != "-") as i32, new + (is != "-") as i32);
            println!("{q:28} before {was:>2}   now {is:>2}   {name}");
        }
        println!("found before {old}, now {new}");
    }
    /// How long it takes on this computer. Says numbers only. `SMOOTH_HOME`: where the list goes.
    #[test]
    #[ignore]
    fn how_fast_it_is() {
        assert!(std::env::var_os("SMOOTH_HOME").is_some());
        let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
        let t = Instant::now();
        let n = refresh(if std::env::var_os("GLANCE").is_some() { Care::Glance } else { Care::Whole });
        println!("brought up to date in {:.0} ms, different: {n}", ms(t));
        for _ in 0..3 {
            let t = Instant::now();
            let n = refresh(Care::Glance);
            println!("a glance in {:.1} ms, different: {n}", ms(t));
        }
        let own = || {
            use windows::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
            let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
            unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as _, size_of_val(&m) as u32) }.unwrap();
            (m.PrivateUsage as f64 / 1048576.0, m.PeakPagefileUsage as f64 / 1048576.0)
        };
        rest();
        println!("memory of its own before the first search {:.1} MB, most so far {:.1} MB", own().0, own().1);
        println!("{} names, {} KB, not all seen: {}", with(|l| l.len()).unwrap(), std::fs::metadata(place()).unwrap().len() >> 10, with(|l| l.unread()).unwrap());
        for q in ["re", "report", "resume pdf", "photo", "yesterday", "invoce", "last week photos", "zanzibar quokka"] {
            let mut all: Vec<f64> = vec![];
            let mut n = 0;
            for _ in 0..15 {
                let t = Instant::now();
                n = search(q, 60).unwrap().len();
                all.push(ms(t));
            }
            let first = all[0];
            all.sort_by(f64::total_cmp);
            println!("{q}: {n} hits, first {first:.1} ms, middle {:.1} ms, slowest {:.1} ms, memory {:.1} MB", all[7], all[14], own().0);
        }
    }
}
