//! Who won last and who leads, from the page of a season in the encyclopedia. Search engines like old races
//! as much as new ones, and most tables on the web are drawn by scripts.
use crate::lookup::{self, Around, Find, Want};
use smooth_core::date::Date;
use smooth_platform::web;

/// Only these questions are about a season as a whole. Who won a game last night is in the news.
const ABOUT: [&str; 25] = [
    "race", "grand", "prix", "gp", "f1", "formula", "motogp", "nascar", "indycar", "rally", "season", "league", "liga", "bundesliga", "serie", "ligue", "table", "tabela", "standings", "top", "leading", "leads", "leader", "lead", "place",
];
/// What the question wants to know, and not what it is about.
const RESULT: [&str; 37] = [
    "race", "races", "grand", "prix", "gp", "winner", "winners", "winning", "winnin", "won", "win", "wins", "result", "results", "table", "tabela", "standings", "standing", "top", "leading", "leads", "leader", "leaders", "lead", "place", "first", "points", "season", "most", "score", "scores", "ranking", "rankings",
    "position", "positions", "driver", "champion",
];
/// The newest rows of a list of winners, and the first ones of a table.
const NEWEST: usize = 3;
const FIRST: usize = 6;

/// The name of what is played and what to search the encyclopedia for, or None if this is not about a season.
fn query(w: &str, now: Date) -> Option<(String, String)> {
    let words: Vec<String> = w.split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).map(str::to_lowercase).collect();
    if !words.iter().any(|x| ABOUT.contains(&&x[..])) {
        return None;
    }
    // Another year is another article, and what is told here is only right for the one that runs.
    let years: Vec<i32> = words.iter().filter(|x| x.len() == 4).filter_map(|x| x.parse().ok()).filter(|y| (1900..2100).contains(y)).collect();
    if !years.is_empty() && !years.iter().any(|y| *y == now.y || now.m < 3 && *y == now.y - 1) {
        return None;
    }
    let number = |x: &str| x.bytes().all(|b| b.is_ascii_digit());
    let time = |x: &str| crate::sources::names_time(x);
    let words = words.join(" ").replace("formula 1", "f1").replace("formula one", "f1");
    let all: Vec<&str> = words.split(' ').collect();
    // "Ligue 1" is a name, "6 December" is not.
    let named = |i: usize| i > 0 && ["ligue", "formula", "league"].contains(&all[i - 1]) && all[i].len() == 1;
    let left = all.iter().enumerate().filter(|(i, x)| **x != "s" && !RESULT.contains(x) && !lookup::FILLER.contains(x) && (!number(x) || named(*i)) && !time(x));
    let left: Vec<&str> = left.map(|x| *x.1).collect();
    if left.iter().all(|x| *x == "league") {
        return None;
    }
    let name = left.iter().map(|x| match *x {
        "f1" => "Formula One",
        "epl" => "Premier League",
        x => x,
    });
    let name = name.collect::<Vec<_>>().join(" ");
    Some((name.clone(), format!("{name} {} season", now.y)))
}
/// Whether the title has all of the name. Rather none than the table of another league.
fn about(title: &str, name: &str) -> bool {
    let title = title.to_lowercase();
    name.to_lowercase().split(' ').all(|w| {
        let n = w.chars().count();
        title.contains(&w.chars().take(if n > 6 { n - 2 } else { n }).collect::<String>())
    })
}
/// Whether an article is about this year's season, such as `2026 X` or `2026–27 X`.
fn current(title: &str, now: Date) -> bool {
    let Some(y) = title.get(..4).and_then(|y| y.parse::<i32>().ok()) else { return false };
    match title[4..].strip_prefix(['–', '-']) {
        // Such a season goes from summer to summer.
        Some(_) => y == now.y - (now.m < 8) as i32,
        None => y == now.y,
    }
}

pub fn find(w: &Want, a: &Around) -> Option<Find> {
    let now = Date::of(a.now);
    let (name, q) = query(&w.query, now)?;
    // In winter the last race was in the year before.
    let fits = |h: &lookup::Hit| about(&h.title, &name) && (current(&h.title, now) || now.m < 3 && current(&h.title, Date::new(now.y - 1, 12, 1)));
    let mut hits: Vec<_> = lookup::wiki(&q).into_iter().filter(fits).collect();
    // The one that is called just that, before its second division and its cousins abroad.
    hits.sort_by_key(|h| !h.title.to_lowercase().ends_with(&format!(" {}", name.to_lowercase())));
    let hit = hits.into_iter().next()?;
    let html = web::fetch(&hit.link, 4 << 20, |_| {}).ok()?;
    let text = told(&String::from_utf8_lossy(&html));
    (!text.is_empty()).then(|| Find { text: format!("From the encyclopedia's article \"{}\", which is kept up to date:\n{text}", hit.title), links: vec![(hit.title, hit.link)] })
}

/// The newest winners and the head of the table, if the page has them.
fn told(html: &str) -> String {
    let all: Vec<Vec<Vec<String>>> = tables(html).map(rows).collect();
    let mut out = String::new();
    let has = |c: &str, w: &[&str]| w.iter().any(|w| c.to_lowercase().starts_with(w));
    let winners = all.iter().find_map(|t| {
        let head = t.first()?;
        let who = head.iter().position(|c| has(c, &["winning", "winner"]))?;
        let what = head.iter().position(|c| has(c, &["grand prix", "race", "event", "rally"]))?;
        let done: Vec<_> = t[1..].iter().filter(|r| r.len() == head.len() && r[who].chars().filter(|c| c.is_alphabetic()).count() > 3).collect();
        (done.len() > 1).then_some((head, who, what, done))
    });
    if let Some((head, who, what, done)) = winners {
        out += "The newest results, the last line is the most recent one:\n";
        for r in &done[done.len().saturating_sub(NEWEST)..] {
            // The day is in another table, with the calendar.
            let day = all.iter().flatten().filter(|x| x.contains(&r[what]) && x != r).flat_map(|x| x.iter()).find(|c| c.len() < 30 && c.bytes().any(|b| b.is_ascii_digit()) && c.split(' ').any(crate::sources::names_time));
            let cells = (what..head.len()).filter(|i| *i == what || has(&head[*i], &["winning", "winner"])).map(|i| format!("{}: {}", head[i], r[i]));
            out += &format!("- {}{}\n", cells.collect::<Vec<_>>().join(", "), day.map_or(String::new(), |d| format!(", on {d}")));
        }
        if all.iter().filter(|t| t.first() == Some(head)).flatten().any(|r| r.len() == head.len() && r[who].is_empty()) {
            out += "Others are still to come.\n";
        }
    }
    let table = all.iter().find(|t| {
        let Some(h) = t.first() else { return false };
        has(&h[0], &["pos"]) && h.iter().any(|c| has(c, &["pts", "points"])) && t.len() > FIRST
    });
    if let Some(t) = table {
        // Of a race there is a column for each: only the name and the points matter then.
        let head = &t[0];
        let wide = head.len() > 12;
        let some: Vec<usize> = (0..head.len()).filter(|i| if wide { *i < 2 || has(&head[*i], &["pts", "points"]) } else { !has(&head[*i], &["qual"]) }).collect();
        let one = |r: &Vec<String>| some.iter().filter_map(|i| r.get(*i)).cloned().collect::<Vec<_>>().join(" | ");
        out += &format!("{}The table, the first {FIRST}:\n{}\n", if out.is_empty() { "" } else { "\n" }, one(head));
        for r in t[1..].iter().filter(|r| r.len() + 1 >= head.len()).take(FIRST) {
            out += &format!("{}\n", one(r));
        }
        // The model is bad at sums.
        let at = head.iter().position(|c| has(c, &["pts", "points"])).unwrap_or(0);
        let points = |i: usize| t.get(i)?.get(at)?.split(' ').next()?.parse::<i32>().ok();
        if let (Some(a), Some(b)) = (points(1), points(2)) {
            out += &format!("The first is {} points ahead of the second.\n", a - b);
        }
    }
    out
}
/// Tables, without those that stand in others.
fn tables(html: &str) -> impl Iterator<Item = &str> {
    html.split("<table").skip(1).map(|t| t.split("</table>").next().unwrap_or(""))
}
fn rows(table: &str) -> Vec<Vec<String>> {
    let cells = |r: &str| {
        let mut all = vec![];
        let mut rest = r;
        while let Some(i) = [rest.find("<td"), rest.find("<th")].into_iter().flatten().min() {
            let after = &rest[i + 3..];
            // `<thead` is none.
            if !after.starts_with([' ', '>', '\n']) {
                rest = after;
                continue;
            }
            let body = &after[end(after)..];
            let to = [body.find("</td"), body.find("</th")].into_iter().flatten().min().unwrap_or(body.len());
            all.push(bare(&body[..to]));
            rest = &body[to..];
        }
        all
    };
    table.split("<tr").skip(1).map(cells).filter(|r| !r.is_empty()).collect()
}
/// Where a tag ends. There may be a `>` in what it says about itself.
fn end(s: &str) -> usize {
    let mut quote = None;
    for (i, b) in s.bytes().enumerate() {
        match (quote, b) {
            (None, b'>') => return i + 1,
            (None, b'"' | b'\'') => quote = Some(b),
            (Some(q), _) if q == b => quote = None,
            _ => {}
        }
    }
    s.len()
}
/// The words of a cell, without footnotes.
fn bare(html: &str) -> String {
    let (mut out, mut rest) = (String::new(), html);
    while let Some(i) = rest.find('<') {
        out += &rest[..i];
        let tag = &rest[i + 1..];
        let after = &tag[end(tag)..];
        let hidden = ["sup", "style"].into_iter().find(|t| tag.starts_with(t));
        rest = match hidden.and_then(|t| after.split_once(&format!("</{t}>")[..])) {
            Some((_, r)) => r,
            None => after,
        };
        if tag.starts_with("br") || tag.starts_with("li") {
            out.push(' ');
        }
    }
    out += rest;
    lookup::letters(&out).split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_article_is_called() {
        let q = |t: &str| query(t, Date::new(2026, 12, 27)).map(|x| x.1);
        assert!(about("2026–27 Premier League", "premier league") && !about("2026 NFL season", "nfc north") && about("2026–27 Ekstraklasa", "ekstraklasy"));
        assert_eq!(q("Ligue 1 table"), Some("ligue 1 2026 season".into()));
        assert_eq!(q("Formula 1 last race winner 2026"), Some("Formula One 2026 season".into()));
        assert_eq!(q("who won the F1 race on 6 December 2026"), Some("Formula One 2026 season".into()));
        assert_eq!(q("Premier League standings December 2026"), Some("premier league 2026 season".into()));
        assert_eq!(q("La Liga table"), Some("la liga 2026 season".into()));
        assert_eq!(q("MotoGP scores"), Some("motogp 2026 season".into()));
        assert_eq!(q("Formula One standings"), Some("Formula One 2026 season".into()));
        assert_eq!((q("did the Lakers win last night"), q("who won the F1 season 2019"), q("league table")), (None, None, None));
        let (dec, mar) = (Date::new(2026, 12, 27), Date::new(2027, 3, 1));
        assert!(current("2026 Formula One World Championship", dec) && !current("2025 Abu Dhabi Grand Prix", dec) && !current("List of races", dec));
        assert!(current("2026–27 Premier League", dec) && current("2026–27 Premier League", mar) && !current("2025–26 Premier League", dec));
    }
    #[test]
    fn a_page_of_a_season() {
        let race = "<table class='a'><tr><th>Round</th><th data-x='{\"a\":\"<b>x</b>\"}'>Grand Prix<sup>[a]</sup></th><th>Winning driver</th></tr>\
            <tr><td>1</td><td><a href=x>One GP</a></td><td>Ann &amp; Co</td></tr><tr><td>2</td><td>Two GP</td><td>Bobby</td></tr><tr><td>3</td><td>Three GP</td><td></td></tr></table>\
            <table><tr><td>Two GP</td><td>Track</td><td>6 December</td></tr></table>";
        assert_eq!(told(race), "The newest results, the last line is the most recent one:\n- Grand Prix: One GP, Winning driver: Ann & Co\n- Grand Prix: Two GP, Winning driver: Bobby, on 6 December\nOthers are still to come.\n");
        let team = |i| format!("<tr><th>{i}</th><td>Team {i}</td><td>{}</td></tr>", 40 - i);
        let table = format!("<table><tr><th>Pos</th><th>Team</th><th>Pts</th></tr>{}</table>", (1..9).map(team).collect::<String>());
        let t = told(&table);
        assert!(t.starts_with("The table, the first 6:\nPos | Team | Pts\n1 | Team 1 | 39\n") && t.ends_with("6 | Team 6 | 34\nThe first is 1 points ahead of the second.\n"), "{t}");
        assert_eq!((told("<table><tr><td"), told("")), (String::new(), String::new()));
    }
    /// A page that was saved before, by its path.
    #[test]
    #[ignore]
    fn a_saved_page() {
        for f in std::env::var("SEASON").unwrap().split('|') {
            println!("== {f}\n{}", told(&std::fs::read_to_string(f).unwrap()));
        }
    }
}
