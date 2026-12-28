//! What the page for adding apps shows: the installed ones that people keep at hand first, then all others,
//! without what installers leave lying around.
use crate::search::{fold, score};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Browsers,
    Chat,
    Media,
    Games,
    Work,
    Creative,
    Tools,
}
impl Group {
    pub const ALL: [Group; 7] = [Group::Browsers, Group::Chat, Group::Media, Group::Games, Group::Work, Group::Creative, Group::Tools];
}

/// Which part of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    All,
    /// What the user spends time in, by Smooth's own count on this computer.
    Used,
    Of(Group),
    /// What the user added.
    Own,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Entry<'a> {
    pub id: &'a str,
    pub name: &'a str,
    /// The program behind it, if known.
    pub target: &'a str,
    /// Added by the user.
    pub own: bool,
}

/// A heading and what is below it, as places in the list of entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    None,
    Popular,
    Rest,
    /// Small programs that come with Windows.
    Windows,
}
pub type Shelf = (Head, Vec<usize>);

use Group::*;
/// The names people look for, best known first. With a star, more words may follow: a year, a version, an edition.
const POPULAR: [(&str, Group); 104] = [
    ("google chrome*", Browsers),
    ("firefox*", Browsers),
    ("mozilla firefox*", Browsers),
    ("microsoft edge*", Browsers),
    ("explorer", Tools),
    ("file explorer", Tools),
    ("eksplorator plikow", Tools),
    ("discord*", Chat),
    ("spotify", Media),
    ("steam", Games),
    ("whatsapp*", Chat),
    ("brave*", Browsers),
    ("opera*", Browsers),
    ("visual studio code*", Work),
    ("outlook*", Work),
    ("microsoft outlook*", Work),
    ("microsoft teams*", Chat),
    ("word", Work),
    ("microsoft word*", Work),
    ("excel", Work),
    ("microsoft excel*", Work),
    ("powerpoint", Work),
    ("microsoft powerpoint*", Work),
    ("slack", Chat),
    ("zoom", Chat),
    ("zoom workplace", Chat),
    ("telegram*", Chat),
    ("epic games launcher", Games),
    ("obs studio*", Creative),
    ("adobe photoshop*", Creative),
    ("notion*", Work),
    ("chatgpt", Work),
    ("claude", Work),
    ("cursor", Work),
    ("terminal*", Tools),
    ("windows terminal*", Tools),
    ("notepad", Tools),
    ("notatnik", Tools),
    ("calculator", Tools),
    ("kalkulator", Tools),
    ("settings", Tools),
    ("ustawienia", Tools),
    ("photos", Media),
    ("microsoft store", Tools),
    ("vlc media player", Media),
    ("xbox", Games),
    ("battle.net", Games),
    ("riot client", Games),
    ("league of legends", Games),
    ("valorant", Games),
    ("minecraft*", Games),
    ("roblox*", Games),
    ("ea", Games),
    ("ea app", Games),
    ("ubisoft connect", Games),
    ("gog galaxy", Games),
    ("rockstar games launcher", Games),
    ("vivaldi", Browsers),
    ("zen browser", Browsers),
    ("arc", Browsers),
    ("tor browser", Browsers),
    ("librewolf", Browsers),
    ("signal", Chat),
    ("messenger", Chat),
    ("skype*", Chat),
    ("thunderbird", Work),
    ("mozilla thunderbird", Work),
    ("onenote*", Work),
    ("obsidian", Work),
    ("libreoffice*", Work),
    ("todoist", Work),
    ("adobe acrobat*", Work),
    ("visual studio 20*", Work),
    ("android studio", Work),
    ("intellij idea*", Work),
    ("pycharm*", Work),
    ("github desktop", Work),
    ("docker desktop", Work),
    ("sublime text*", Work),
    ("adobe premiere*", Creative),
    ("adobe illustrator*", Creative),
    ("adobe after effects*", Creative),
    ("adobe lightroom*", Creative),
    ("davinci resolve*", Creative),
    ("figma", Creative),
    ("canva", Creative),
    ("blender*", Creative),
    ("gimp*", Creative),
    ("krita", Creative),
    ("inkscape", Creative),
    ("audacity", Creative),
    ("fl studio*", Creative),
    ("ableton live*", Creative),
    ("capcut", Creative),
    ("clipchamp", Creative),
    ("paint*", Creative),
    ("snipping tool", Tools),
    ("itunes", Media),
    ("apple music", Media),
    ("tidal", Media),
    ("netflix", Media),
    ("plex*", Media),
    ("bitwarden", Tools),
    ("1password", Tools),
];

/// In small letters and without accents, spaces at both ends and signs such as ®.
fn plain(name: &str) -> String {
    let s: String = name.chars().filter(|c| !matches!(c, '®' | '™' | '©')).map(fold).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// Its place among the names above.
fn known(e: &Entry) -> Option<(usize, Group)> {
    let n = plain(e.name);
    let fits = |k: &str| match k.strip_suffix('*') {
        Some(k) => n.strip_prefix(k).is_some_and(|r| k.ends_with(|c: char| c.is_ascii_digit()) || !r.starts_with(|c: char| c.is_alphanumeric())),
        None => n == k,
    };
    POPULAR.iter().position(|(k, _)| fits(k)).map(|i| (i, POPULAR[i].1))
}
pub fn group(e: &Entry) -> Option<Group> {
    if e.id.starts_with("steam://") {
        return Some(Games);
    }
    known(e).map(|k| k.1)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Clutter {
    /// An app like any other.
    No,
    /// Comes up only when looked for.
    Helper,
    /// Nobody wants this on a bar.
    Never,
}
fn clutter(e: &Entry) -> Clutter {
    if e.own {
        return Clutter::No;
    }
    let n = plain(e.name);
    let program = plain(e.target.rsplit('\\').next().unwrap_or(""));
    let words: Vec<&str> = n.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let any = |list: &[&str]| words.iter().any(|w| list.contains(w));
    if any(&["uninstall", "uninstaller", "deinstall", "odinstaluj", "deinstallieren"]) || program.starts_with("unins") {
        return Clutter::Never;
    }
    // One word is enough for these; the others also stand in the names of real apps.
    let one = ["readme", "changelog", "documentation", "dokumentacja", "faq", "troubleshooter", "troubleshooting", "updater"];
    let two = ["release notes", "safe mode", "crash report", "crash reporter", "error report", "check for updates", "user guide", "user manual", "support center", "report a bug", "web site"];
    let last = ["help", "pomoc", "manual", "website", "license", "homepage", "diagnostics", "repair"];
    if any(&one) || two.iter().any(|t| n.contains(t)) || words.len() > 1 && words.last().is_some_and(|w| last.contains(w)) {
        return Clutter::Helper;
    }
    Clutter::No
}
/// Whether a program is a small part of Windows, by the folder it is in. `windows` is that of Windows.
fn part_of_windows(e: &Entry, windows: &str) -> bool {
    // The folders of the system go by these names in the ids of apps.
    const KNOWN: [&str; 3] = ["{1ac14e77-02e7-4e5d-b744-2eb1ae5198b7}", "{f38bf404-1d43-42f2-9305-67de0b28fc23}", "{d65231b0-b2f1-4857-a4ce-a8e7c6ea7d27}"];
    let below = |p: &str| !windows.is_empty() && p.to_lowercase().strip_prefix(&windows.to_lowercase()).is_some_and(|r| r.starts_with('\\'));
    let id = e.id.to_lowercase();
    !e.own && (below(e.target) || below(e.id) || id.starts_with("microsoft.windows.") && !id.contains('!') || KNOWN.iter().any(|k| id.starts_with(k)))
}

/// Those worth showing, each once. An app is often in the Start menu twice; the one on the bar stays, or else the first.
fn once(all: &[Entry], pins: &[String], helpers: bool) -> Vec<usize> {
    let mut out: Vec<usize> = vec![];
    for (i, e) in all.iter().enumerate() {
        match clutter(e) {
            Clutter::Never => continue,
            Clutter::Helper if !helpers => continue,
            _ => {}
        }
        let same = |o: &Entry| plain(o.name) == plain(e.name) && (o.target.is_empty() || e.target.is_empty() || o.target.eq_ignore_ascii_case(e.target));
        match out.iter().position(|k| same(&all[*k])) {
            Some(at) if pins.iter().any(|p| p == e.id) && !pins.iter().any(|p| p == all[out[at]].id) => out[at] = i,
            Some(_) => {}
            None => out.push(i),
        }
    }
    out
}

/// Longer than this, in seconds, and an app counts as used.
const USED: i64 = 600;
fn used(all: &[Entry], list: &[usize], time: &[(String, i64)]) -> Vec<usize> {
    let of = |i: &usize| time.iter().find(|t| t.0 == all[*i].id).map_or(0, |t| t.1);
    let mut v: Vec<usize> = list.iter().copied().filter(|i| of(i) >= USED).collect();
    v.sort_by_key(|i| -of(i));
    v.truncate(20);
    v
}

/// The parts that have anything in them, and how much.
pub fn views(all: &[Entry], pins: &[String], time: &[(String, i64)]) -> Vec<(View, usize)> {
    let list = once(all, pins, false);
    let mut v = vec![(View::All, list.len()), (View::Used, used(all, &list, time).len())];
    v.extend(Group::ALL.map(|g| (View::Of(g), list.iter().filter(|i| group(&all[**i]) == Some(g)).count())));
    v.push((View::Own, list.iter().filter(|i| all[**i].own).count()));
    v.retain(|x| x.0 == View::All || x.1 > 0);
    v
}

/// What one part shows. With something to look for it is all of them, the best first.
pub fn shelves(all: &[Entry], pins: &[String], time: &[(String, i64)], view: View, query: &str, windows: &str) -> Vec<Shelf> {
    let query = query.trim();
    if !query.is_empty() {
        let mut v: Vec<(i32, usize)> = once(all, pins, true).into_iter().filter_map(|i| Some((score(query, all[i].name)?, i))).collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.0));
        return if v.is_empty() { vec![] } else { vec![(Head::None, v.into_iter().map(|x| x.1).collect())] };
    }
    let list = once(all, pins, false);
    let rank = |i: &usize| known(&all[*i]).map_or(usize::MAX, |k| k.0);
    let mut v = match view {
        View::All => {
            let (mut top, rest): (Vec<_>, Vec<_>) = list.into_iter().partition(|i| rank(i) != usize::MAX);
            top.sort_by_key(rank);
            let (system, rest) = rest.into_iter().partition(|i| part_of_windows(&all[*i], windows));
            vec![(Head::Popular, top), (Head::Rest, rest), (Head::Windows, system)]
        }
        View::Used => vec![(Head::None, used(all, &list, time))],
        View::Own => vec![(Head::None, list.into_iter().filter(|i| all[*i].own).collect())],
        View::Of(g) => {
            let mut v: Vec<_> = list.into_iter().filter(|i| group(&all[*i]) == Some(g)).collect();
            v.sort_by_key(rank);
            vec![(Head::None, v)]
        }
    };
    v.retain(|s| !s.1.is_empty());
    v
}

/// What to call a website until somebody gives it a name: `https://www.example.com/a` is “Example”.
pub fn site_name(url: &str) -> String {
    let host = url.split_once("://").map_or(url, |x| x.1).split(['/', '?', '#', ':']).next().unwrap_or("");
    let host = host.trim_start_matches("www.");
    let name = host.split('.').next().unwrap_or(host);
    crate::i18n::capital(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn e<'a>(id: &'a str, name: &'a str, target: &'a str) -> Entry<'a> {
        Entry { id, name, target, own: false }
    }
    fn names(all: &[Entry], s: &[Shelf]) -> Vec<(Head, Vec<String>)> {
        s.iter().map(|(h, v)| (*h, v.iter().map(|i| all[*i].name.to_string()).collect())).collect()
    }
    #[test]
    fn popular_ones_come_first_and_only_those_that_are_there() {
        let all = [e("a", "Abacus", ""), e("b", "Charmap", r"C:\Windows\System32\charmap.exe"), e("c", "Notepad", ""), e("d", "Google Chrome", ""), e("steam://rungameid/1", "Zebra Race", "")];
        let s = shelves(&all, &[], &[], View::All, "", r"C:\WINDOWS");
        let want = [(Head::Popular, vec!["Google Chrome", "Notepad"]), (Head::Rest, vec!["Abacus", "Zebra Race"]), (Head::Windows, vec!["Charmap"])];
        assert_eq!(names(&all, &s), want.map(|(h, v)| (h, v.into_iter().map(String::from).collect::<Vec<_>>())));
        assert_eq!(names(&all, &shelves(&all, &[], &[], View::Of(Games), "", ""))[0].1, ["Zebra Race"]);
        let v = views(&all, &[], &[]);
        assert_eq!(v, [(View::All, 5), (View::Of(Browsers), 1), (View::Of(Games), 1), (View::Of(Tools), 1)]);
    }
    #[test]
    fn editions_belong_to_their_app_but_other_words_do_not() {
        let g = |n| group(&e("x", n, ""));
        assert_eq!(g("Adobe Photoshop 2026"), Some(Creative));
        assert_eq!(g("Visual Studio 2022"), Some(Work));
        assert_eq!(g("Discord PTB"), Some(Chat));
        assert_eq!(g("Notion® Calendar"), Some(Work));
        assert_eq!([g("Wordpad"), g("Word Puzzles"), g("Operator"), g("Arcade"), g("Steamship")], [None; 5]);
    }
    #[test]
    fn leftovers_of_installers_stay_out() {
        let all = [
            e("1", "Uninstall Paint Shop", ""),
            e("2", "Paint Shop", r"C:\P\shop.exe"),
            e("3", "Paint Shop Help", ""),
            e("4", "Paint Shop", ""),
            e("5", "Shop tools", r"C:\P\unins000.exe"),
            e("6", "Get Help", ""),
            e("7", "Repair Café", ""),
        ];
        let list = |q| names(&all, &shelves(&all, &[], &[], View::All, q, "")).into_iter().flat_map(|s| s.1).collect::<Vec<_>>();
        assert_eq!(list(""), ["Paint Shop", "Repair Café"]);
        assert_eq!(list("shop"), ["Paint Shop", "Paint Shop Help"], "whoever looks for a helper finds it");
        assert!(list("uninstall").is_empty());
        let s = shelves(&all, &["4".into()], &[], View::All, "", "");
        assert!(s[0].1.contains(&3), "of two the one on the bar is shown");
    }
    #[test]
    fn two_programs_with_one_name_are_both_there() {
        let all = [e("1", "Editor", r"C:\A\editor.exe"), e("2", "Editor", r"C:\B\editor.exe"), e("3", "Editor", r"c:\a\EDITOR.exe")];
        assert_eq!(once(&all, &[], false), [0, 1]);
    }
    #[test]
    fn the_most_used_and_the_own_ones() {
        let mut all = [e("a", "Abacus", ""), e("b", "Bricks", ""), e("c", "Uninstall me", "")];
        all[2].own = true;
        let time = [("a".to_string(), 700), ("b".into(), 9000), ("gone".into(), 99999)];
        assert_eq!(shelves(&all, &[], &time, View::Used, "", ""), [(Head::None, vec![1, 0])]);
        assert_eq!(shelves(&all, &[], &time, View::Own, "", ""), [(Head::None, vec![2])], "nobody second-guesses what was added by hand");
    }
    #[test]
    fn a_site_has_a_name() {
        assert_eq!(site_name("https://www.example.com/a?b=c"), "Example");
        assert_eq!(site_name("http://docs.example.org:8080"), "Docs");
    }
}
