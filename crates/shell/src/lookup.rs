//! Looking something up on the web for the local model. Free public pages, no key and no account:
//! they see the words that are searched for and nothing else of the conversation.
use crate::sources;
use smooth_core::feeds::Town;
use smooth_core::search::encode;
use smooth_platform::util::{locale, thread};
use smooth_platform::web;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// How much of what was found goes to the model, in bytes.
pub const ROOM: usize = 6000;
/// So many results are named, and so many of their pages are read.
const RESULTS: usize = 6;
const PAGES: usize = 4;
/// What is told of one page, and of one paragraph on it.
const PAGE: usize = 1100;
const PARAGRAPH: usize = 450;
/// Pages that take longer than this are left out.
const PATIENCE: Duration = Duration::from_secs(5);

/// Where an answer is to be found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Web,
    News,
    /// Results are in the news before they are anywhere else, but fixtures are not.
    Sports,
    Market,
    Weather,
    /// What time it is somewhere else.
    Clock,
    /// One page, by its address.
    Page,
}
/// What to look up.
#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub source: Source,
    pub query: String,
    /// The question in full, with its dates.
    pub question: String,
    /// The one to answer in.
    pub language: String,
    /// The place for the weather or the time, the symbol for a price, the home of a program whose version is wanted, the address of a page.
    pub key: String,
}
/// What a question may be seen from: the time, on the clock of the user and in UTC, and where they live.
#[derive(Clone, Debug)]
pub struct Around {
    pub now: i64,
    pub utc: i64,
    pub h24: bool,
    pub fahrenheit: bool,
    pub town: Option<Town>,
    /// The window the user was in before the chat, and its title.
    pub front: Option<(isize, String)>,
}
impl Around {
    pub fn local(&self, utc: i64) -> i64 {
        utc + self.now - self.utc
    }
}
/// What was found, as text for the model, and the pages it is from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Find {
    pub text: String,
    pub links: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hit {
    pub title: String,
    pub link: String,
    pub about: String,
    pub date: String,
    /// Who wrote it, if that is not where it was found.
    pub by: String,
}

/// None if nothing about it could be found. What comes back with next to nothing is looked for once more, in
/// other words and elsewhere, before anybody is told that there is nothing.
pub fn find(w: &Want, a: &Around) -> Option<Find> {
    let first = once(w, a);
    if !matches!(w.source, Source::Web | Source::News | Source::Sports) || first.as_ref().is_some_and(|f| !f.thin()) {
        return first;
    }
    // The question in full has the words that the search left out.
    let again = subject(&w.question).0.join(" ");
    let again = if again.is_empty() { w.query.clone() } else { again };
    let other = if w.source == Source::News { pages(&again, a) } else { sources::news(&again, a, true) };
    match (first, other) {
        (Some(f), Some(o)) => Some(Find { text: cut(&format!("{}\n\n{}", o.text, f.text), ROOM).into(), links: [o.links, f.links].concat() }),
        (f, o) => o.or(f),
    }
}
fn once(w: &Want, a: &Around) -> Option<Find> {
    let q = &w.query[..];
    // Not only what is taken for sports is about a season: a table may be asked for as a page.
    let with_season = |other: &(dyn Fn() -> Option<Find> + Sync)| {
        let (found, season) = std::thread::scope(|s| {
            let season = s.spawn(|| crate::season::find(w, a));
            (other(), season.join().unwrap_or_default())
        });
        match (season, found) {
            // With the table there, a pile of headlines only gets mixed up with it.
            (Some(s), Some(f)) => Some(Find { text: format!("{}\n\n{}", s.text, cut(&f.text, ROOM / 3)), links: [s.links, f.links].concat() }),
            (s, f) => s.or(f),
        }
    };
    // Together they are right more often than either: shops hide their prices behind scripts and search engines
    // are slow to notice a new version, but both are written about.
    let both = |news_first: bool| {
        let (page, news) = std::thread::scope(|s| {
            let news = s.spawn(|| sources::news(q, a, false));
            (pages(q, a), news.join().unwrap_or_default())
        });
        match (news, page) {
            (Some(n), Some(p)) => {
                let (first, then) = if news_first { (n, p) } else { (p, n) };
                let text = format!("{}\n\n{}", cut(&first.text, ROOM * 3 / 5), cut(&then.text, ROOM * 2 / 5));
                Some(Find { text, links: [first.links, then.links].concat() })
            }
            (n, p) => n.or(p),
        }
    };
    match w.source {
        Source::Web if w.key.is_empty() => with_season(&|| both(false)),
        Source::Web => {
            let (page, exact) = std::thread::scope(|s| {
                let exact = s.spawn(|| sources::version(&w.key, a));
                (both(false), exact.join().unwrap_or_default())
            });
            match (exact, page) {
                (Some(e), Some(p)) => Some(Find { text: cut(&format!("{}\n{}", e.text, p.text), ROOM).into(), links: [e.links, p.links].concat() }),
                (e, p) => e.or(p),
            }
        }
        Source::Sports => with_season(&|| {
            both(true).map(|f| {
                let days = sources::played(f.links.iter().map(|l| &l.0[..]), &w.question, a);
                Find { text: format!("{days}{}", f.text), ..f }
            })
        }),
        Source::News => sources::news(q, a, true).or_else(|| pages(q, a)),
        Source::Market => sources::market(&w.key, q, a).or_else(|| both(false)),
        Source::Weather => sources::weather(&w.key, a).or_else(|| pages(q, a)),
        Source::Clock => sources::clock(&w.key, a).or_else(|| pages(q, a)),
        Source::Page => {
            let (open, more) = std::thread::scope(|s| {
                // Many a page is empty without its scripts, or does not let programs in.
                let more = s.spawn(|| pages(&format!("{} {q}", host(&w.key)), a));
                (page(&w.key, q), more.join().unwrap_or_default())
            });
            match (open, more) {
                (Some(o), _) => Some(o),
                (None, Some(m)) => Some(Find { text: format!("{} could not be read: it did not open, or it shows nothing to programs. Say so. This is what a search says instead.\n\n{}", w.key, m.text), ..m }),
                _ => None,
            }
        }
    }
}
/// One page as a whole: how it begins, and what on it has to do with `query`.
fn page(link: &str, query: &str) -> Option<Find> {
    let html = web::fetch(link, 2 << 20, |_| {}).ok()?;
    let html = String::from_utf8_lossy(&html);
    let title = between(&html, "<title", "</title>").and_then(|t| Some(line(&letters(t.split_once('>')?.1)))).unwrap_or_default();
    let mut lines: Vec<String> = vec![];
    for l in plain(&html).lines().map(line).filter(|l| l.chars().count() > 2 && !l.contains(['{', '}'])) {
        if !lines.contains(&l) {
            lines.push(l);
        }
    }
    let text = lines.join("\n");
    if text.len() < 200 {
        return None;
    }
    let begin = cut(&text, ROOM - 1500);
    let rest = if begin.len() < text.len() { excerpt(&html, query) } else { String::new() };
    let rest = if rest.is_empty() { rest } else { format!("\n\nFurther down, about the question:\n{rest}") };
    Some(Find { text: cut(&format!("The page {link}, opened just now. Its title: {title}\n{begin}{rest}"), ROOM).into(), links: vec![(title, link.into())] })
}
/// The first address of a page in what someone wrote. `bare`: also one without `https://`.
pub fn address(text: &str, bare: bool) -> Option<String> {
    const ENDS: [&str; 26] = ["com", "org", "net", "io", "dev", "gov", "edu", "co", "ai", "app", "gg", "tv", "me", "info", "uk", "de", "pl", "fr", "ca", "us", "eu", "au", "jp", "xyz", "news", "wiki"];
    text.split_whitespace().find_map(|w| {
        let w = w.trim_matches(|c: char| "\"'()<>[]{}".contains(c)).trim_end_matches(['.', ',', '?', '!', ':', ';', ')', '"', '\'']);
        let low = w.to_ascii_lowercase();
        let rest = ["https://", "http://"].iter().find_map(|p| low.starts_with(p).then(|| &w[p.len()..]));
        let site = rest.or((bare && !w.contains('@')).then_some(w))?;
        let name = site.split(['/', '?', '#']).next()?.to_ascii_lowercase();
        let end = name.rsplit_once('.')?.1;
        // Only what is out on the web; nothing in the house, such as a router.
        let public = name.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '-') && !name.starts_with('.') && end.chars().count() > 1 && end.chars().all(char::is_alphabetic) && !["local", "lan", "home", "internal", "localhost"].contains(&end);
        (public && (rest.is_some() || ENDS.contains(&end) && name != "asp.net")).then(|| format!("https://{site}"))
    })
}
/// What pages on the web say about `query`.
fn pages(query: &str, a: &Around) -> Option<Find> {
    let hits = search(query);
    if hits.is_empty() {
        return None;
    }
    let pages = read(&hits, query);
    Some(Find::told("Pages found on the web", &hits, &pages, a, |_, _| String::new()))
}
/// The parts of the first pages that have to do with `query`, as they come: with nothing for those that did not.
pub fn read(hits: &[Hit], query: &str) -> Vec<Page> {
    let (tx, rx) = mpsc::channel();
    // This one is empty without scripts.
    let worth = |h: &&Hit| !host(&h.link).ends_with("msn.com");
    let mut left = 0;
    for h in hits.iter().filter(worth).take(PAGES) {
        let (tx, link, query) = (tx.clone(), h.link.clone(), query.to_string());
        left += 1;
        thread("page", move || {
            let page = web::fetch(&link, 2 << 20, |_| {}).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
            let _ = tx.send(Page { text: excerpt(&page, &query), html: page, link });
        });
    }
    let (since, mut pages) = (Instant::now(), vec![]);
    while left > 0 {
        // Once there are a few, the slowest is not worth the wait.
        let patience = if pages.len() + 1 >= PAGES { PATIENCE / 3 } else { PATIENCE };
        let Ok(p) = rx.recv_timeout(patience.saturating_sub(since.elapsed())) else { break };
        pages.push(p);
        left -= 1;
    }
    pages
}
pub struct Page {
    link: String,
    html: String,
    text: String,
}

/// The results that are about `query`. Rather none than the front pages of newspapers.
fn search(query: &str) -> Vec<Hit> {
    // Pages for another country may be right about another day.
    let place = locale();
    let ask = |q: &str| feed(&web::get(&format!("https://www.bing.com/search?format=rss&mkt={place}&q={}", encode(q))).unwrap_or_default());
    let (mut hits, more) = std::thread::scope(|s| {
        // To Bing the first word is what it is about.
        let first = query.split(' ').next().unwrap_or("").to_lowercase();
        let other = phrasings(query).into_iter().nth(FILLER.contains(&&first[..]) as usize).unwrap_or(query.into());
        let bing = s.spawn(move || ask(&other));
        let duck = web::get(&format!("https://html.duckduckgo.com/html/?q={}", encode(query))).map(|t| duck(&t)).unwrap_or_default();
        (duck, bing.join().unwrap_or_default())
    });
    let add = |hits: &mut Vec<Hit>, more: Vec<Hit>| {
        for h in more {
            if !hits.iter().any(|x| x.link == h.link) {
                hits.push(h);
            }
        }
        hits.retain(|h| fits(query, h) && !(place == "en-US" && sources::day_first(&h.title).is_some()));
    };
    // The first ones of both, in turn: they are the best of each.
    hits.truncate(RESULTS / 2 + 1);
    add(&mut hits, more);
    for q in phrasings(query).iter().skip(1) {
        if hits.len() >= PAGES {
            break;
        }
        add(&mut hits, ask(q));
    }
    if hits.len() < PAGES {
        // Of a longer question Bing often hears only the first word. The encyclopedia hears all of it.
        add(&mut hits, wiki(query));
    }
    // Those that have all of it first, and else as they came.
    hits.sort_by_key(|h| (dated_otherwise(query, &h.title), std::cmp::Reverse(score(query, h) + !years(query).is_empty() as usize * years(&h.title).len().min(1))));
    hits.truncate(RESULTS);
    hits
}
/// What Wikipedia has about it, in its full text.
pub fn wiki(query: &str) -> Vec<Hit> {
    // The year is no subject, but there is an article for each.
    let q = [&subject(query).0[..], &years(query)].concat().join(" ");
    let url = format!("https://en.wikipedia.org/w/api.php?action=query&list=search&format=json&srlimit={PAGES}&srsearch={}", encode(&q));
    web::get(&url).map(|t| wikis(&t)).unwrap_or_default()
}
fn wikis(json: &str) -> Vec<Hit> {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let one = |h: &serde_json::Value| {
        let title = h["title"].as_str()?.to_string();
        let link = format!("https://en.wikipedia.org/wiki/{}", encode(&title.replace(' ', "_")));
        Some(Hit { about: line(&plain(h["snippet"].as_str().unwrap_or(""))), link, title, ..Default::default() })
    };
    v["query"]["search"].as_array().map_or(vec![], |a| a.iter().filter_map(one).collect())
}
/// Words that say nothing about the subject. Bing answers "latest" with news, whatever comes after it.
pub const FILLER: &[&str] = &[
    "latest", "newest", "current", "currently", "recent", "today", "now", "new", "the", "an", "of", "in", "on", "at", "to", "for", "is", "are", "was", "and", "or", "by", "what", "who", "when",
    "how", "which", "yesterday", "tonight", "tomorrow", "last", "right", "about", "did", "does", "has", "have", "much", "many", "najnowsza", "najnowszy", "najnowsze", "aktualny", "aktualna", "aktualne", "dzisiaj", "dziś", "teraz", "jest", "jaki", "jaka", "jakie", "kto", "kiedy", "na", "do", "we",
];
fn years(s: &str) -> Vec<&str> {
    s.split(|c: char| !c.is_ascii_digit()).filter(|w| w.len() == 4 && (w.starts_with("19") || w.starts_with("20"))).collect()
}
/// It is about another year than the one that is asked for.
fn dated_otherwise(query: &str, title: &str) -> bool {
    let (want, has) = (years(query), years(title));
    !want.is_empty() && !has.is_empty() && !has.iter().any(|y| want.contains(y))
}
/// The words of a query that name its subject, and those of them that are names, going by their capitals.
pub fn subject(query: &str) -> (Vec<&str>, Vec<&str>) {
    let year = |w: &str| w.len() == 4 && (w.starts_with("19") || w.starts_with("20")) && w.bytes().all(|b| b.is_ascii_digit());
    let telling = |w: &&str| w.chars().count() > 1 && !year(w) && !FILLER.contains(&w.to_lowercase().as_str());
    let mut words: Vec<&str> = query.split(|c: char| !c.is_alphanumeric()).filter(telling).collect();
    // A date is not the subject, and "December" would pass for a name.
    if words.iter().any(|w| sources::names_time(w)) {
        words.retain(|w| !sources::names_time(w) && !w.bytes().all(|b| b.is_ascii_digit()));
    }
    let mut names: Vec<&str> = words.iter().copied().filter(|w| w.chars().any(char::is_uppercase)).collect();
    // Where every word has a capital, capitals tell nothing.
    if names.len() > 1 && names.len() == words.len() {
        names.clear();
    }
    (words, names)
}
/// The query as it is, then with its subject first and without filler, then with the name insisted on.
fn phrasings(query: &str) -> Vec<String> {
    let (words, names) = subject(query);
    let mut out = vec![query.to_string()];
    let rest: Vec<&str> = words.iter().copied().filter(|w| !names.contains(w)).collect();
    let plain = [names.clone(), rest.clone()].concat().join(" ");
    if !plain.is_empty() && plain != query {
        out.push(plain);
    }
    if !names.is_empty() {
        out.push(format!("\"{}\" {}", names.join("\" \""), rest.join(" ")).trim().into());
    }
    out
}
/// Whether a result is about the query: it has half of its names, or else two of its words.
pub fn fits(query: &str, h: &Hit) -> bool {
    score(query, h) > 0
}
/// How many words of the query a result has; 0 if it is about something else.
fn score(query: &str, h: &Hit) -> usize {
    // These are written without spaces, so there are no words to compare.
    if query.chars().any(|c| matches!(c, '\u{0E00}'..='\u{0EFF}' | '\u{3040}'..='\u{9FFF}')) {
        return 1;
    }
    let text = format!("{} {} {}", h.title, h.about, h.link).to_lowercase();
    let there: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).collect();
    // From the start of a word, as "trust" is not about Rust. The end of a long word may be inflected.
    let has = |w: &&&str| {
        let w = w.to_lowercase();
        let n = w.chars().count();
        let stem: String = w.chars().take(if n > 6 { n - 2 } else { n }).collect();
        there.iter().any(|t| if n <= 3 { *t == w } else { t.starts_with(&stem) })
    };
    let (words, names) = subject(query);
    let n = words.iter().filter(has).count();
    // Two words of a long query are a coincidence: "Oregon state" is not the law on deposits there.
    let least = words.len().div_ceil(3).max(2);
    let enough = if names.is_empty() {
        n >= words.len().min(least)
    } else {
        // "Golden" alone is not the Golden State Warriors, and not all about NVIDIA is about its drivers.
        names.iter().filter(has).count() >= names.len().div_ceil(2) && (n >= least || words.len() < 3)
    };
    if enough { n.max(1) } else { 0 }
}

/// Whether a result has any of the words at all.
pub fn touches(query: &str, h: &Hit) -> bool {
    let text = format!("{} {}", h.title, h.about).to_lowercase();
    subject(query).0.iter().any(|w| text.contains(&w.to_lowercase()))
}

impl Find {
    /// One or two results are more often a coincidence than an answer.
    fn thin(&self) -> bool {
        self.links.len() < 3 && self.text.len() < 1500
    }
    /// `when` says when a result is from, if it is known before its page is read.
    pub fn told(what: &str, hits: &[Hit], pages: &[Page], a: &Around, when: impl Fn(&Hit, &Around) -> String) -> Find {
        let mut out = format!("{what}:\n");
        // The short descriptions first, so that a long page never pushes them out.
        for (i, h) in hits.iter().enumerate() {
            let page = pages.iter().find(|p| p.link == h.link);
            let date = Some(when(h, a)).filter(|d| !d.is_empty()).or_else(|| page.and_then(|p| sources::dated(&p.html, a)));
            let date = date.map_or(String::new(), |d| format!(" ({d})"));
            // Google's own address says nothing, and its headlines end with who wrote them.
            let from = if h.link.contains("news.google.com/") { String::new() } else { format!(" - {}", if h.by.is_empty() { host(&h.link) } else { &h.by }) };
            out += &format!("[{}] {}{from}{date}\n", i + 1, cut(&h.title, 150));
            if !h.about.is_empty() {
                out += &format!("{}\n", cut(&h.about, 350));
            }
        }
        for (i, h) in hits.iter().enumerate() {
            if let Some(p) = pages.iter().find(|p| p.link == h.link && !p.text.is_empty()) {
                out += &format!("\nFrom page [{}], {}:\n{}\n", i + 1, host(&h.link), p.text);
            }
        }
        let links = hits.iter().map(|h| (h.title.clone(), h.link.clone())).collect();
        Find { text: cut(&out, ROOM).trim().into(), links }
    }
}
/// The name of the site.
pub fn host(link: &str) -> &str {
    link.split("://").nth(1).unwrap_or(link).split('/').next().unwrap_or("").trim_start_matches("www.")
}
/// At most `n` bytes, without breaking a letter.
pub fn cut(s: &str, n: usize) -> &str {
    let mut n = n.min(s.len());
    while !s.is_char_boundary(n) {
        n -= 1;
    }
    &s[..n]
}
/// What stands between two marks.
fn between<'a>(s: &'a str, from: &str, to: &str) -> Option<&'a str> {
    s.split_once(from)?.1.split_once(to).map(|x| x.0)
}
fn line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The results of DuckDuckGo's page for browsers without scripts.
fn duck(html: &str) -> Vec<Hit> {
    let hit = |part: &str| {
        let (tag, rest) = part.split_once('>')?;
        let href = letters(between(tag, "href=\"", "\"")?);
        // The address is wrapped into one that counts the click.
        let link = match between(&format!("{href}&"), "uddg=", "&") {
            Some(l) => decode(l),
            None => href,
        };
        let about = rest.split_once("result__snippet").and_then(|x| between(x.1, ">", "</a>")).unwrap_or("");
        let title = line(&plain(rest.split("</a>").next()?));
        // Advertisements lead to the search engine itself.
        (link.starts_with("https://") && !link.contains("duckduckgo.com/")).then(|| Hit { title, link, about: line(&plain(about)), ..Default::default() })
    };
    html.split("class=\"result__a\"").skip(1).filter_map(hit).collect()
}
/// The results of Bing as a feed.
pub fn feed(xml: &str) -> Vec<Hit> {
    let hit = |item: &str| {
        let get = |name: &str| between(item, &format!("<{name}>"), &format!("</{name}>")).map(|t| line(&plain(&letters(t)))).unwrap_or_default();
        let h = Hit { title: get("title"), link: get("link"), about: get("description"), date: get("pubDate"), by: get("News:Source") };
        // The address of news is wrapped into one that counts the click.
        let h = match between(&format!("{}&", h.link), "/news/apiclick.aspx?", "&c=").and_then(|x| x.split_once("&url=")) {
            Some((_, l)) => Hit { link: decode(l), ..h },
            None => h,
        };
        h.link.starts_with("https://").then_some(h)
    };
    xml.split("<item>").skip(1).filter_map(hit).collect()
}

/// `%20` and the like.
fn decode(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        let code = (b[i] == b'%').then(|| s.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(code.unwrap_or(b[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}
/// `&amp;` and the like.
pub fn letters(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut parts = s.split('&');
    out += parts.next().unwrap_or("");
    for p in parts {
        let known = p.split_once(';').and_then(|(name, rest)| {
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" | "rsquo" | "lsquo" => '\'',
                "nbsp" => ' ',
                "ndash" | "mdash" => '-',
                "euro" => '€',
                "pound" => '£',
                "deg" => '°',
                _ => {
                    let n = name.strip_prefix('#')?;
                    let n = n.strip_prefix(['x', 'X']).map_or_else(|| n.parse::<u32>().ok(), |h| u32::from_str_radix(h, 16).ok())?;
                    char::from_u32(n)?
                }
            };
            Some((c, rest))
        });
        match known {
            Some((c, rest)) => {
                out.push(c);
                out += rest;
            }
            None => {
                out.push('&');
                out += p;
            }
        }
    }
    out
}

/// The words of a page, a line for each block.
fn plain(html: &str) -> String {
    const SKIP: [&str; 7] = ["script", "style", "noscript", "svg", "nav", "footer", "template"];
    const INLINE: [&str; 16] = ["a", "b", "i", "u", "em", "strong", "span", "sup", "sub", "small", "code", "time", "mark", "abbr", "font", "wbr"];
    // The same length, so places in one are places in the other.
    let low = html.to_ascii_lowercase();
    let (mut out, mut at) = (String::new(), 0);
    while let Some(n) = html[at..].find('<') {
        out += &html[at..at + n];
        let from = at + n + 1;
        let rest = &low[from..];
        let shut = rest.starts_with('/');
        let name = rest[shut as usize..].split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("");
        let end = if rest.starts_with("!--") {
            rest.find("-->").map(|e| e + 3)
        } else if !shut && SKIP.contains(&name) {
            rest.find(&format!("</{name}")).and_then(|e| rest[e..].find('>').map(|x| e + x + 1))
        } else {
            rest.find('>').map(|e| e + 1)
        };
        match name {
            "td" | "th" => out.push(' '),
            n if INLINE.contains(&n) => {}
            _ => out.push('\n'),
        }
        at = end.map_or(html.len(), |e| from + e);
    }
    out += &html[at..];
    letters(&out)
}
/// The paragraphs of a page that have the most to do with the question, in their order.
fn excerpt(html: &str, query: &str) -> String {
    let words: Vec<String> = subject(query).0.iter().map(|w| w.to_lowercase()).collect();
    let text = plain(html);
    let mut all: Vec<(usize, usize, String)> = vec![];
    for (i, l) in text.lines().map(line).filter(|l| !l.contains(['{', '}']) && l.len() >= if l.contains(|c: char| c.is_ascii_digit()) { 20 } else { 40 }).enumerate() {
        let low = l.to_lowercase();
        let hits = words.iter().filter(|w| low.contains(&w[..])).count();
        if hits > 0 && !all.iter().any(|a| a.2 == l) {
            // Between equals the one with a figure in it says more.
            all.push((hits * 2 + l.contains(|c: char| c.is_ascii_digit()) as usize, i, l));
        }
    }
    all.sort_by_key(|a| (std::cmp::Reverse(a.0), a.1));
    let mut size = 0;
    all.retain(|a| {
        let n = a.2.len().min(PARAGRAPH);
        let fits = size + n <= PAGE;
        size += if fits { n } else { 0 };
        fits
    });
    all.sort_by_key(|a| a.1);
    let price = price(html).map(|p| format!("Price given on the page: {p}"));
    price.into_iter().chain(all.iter().map(|a| cut(&a.2, PARAGRAPH).to_string())).collect::<Vec<_>>().join("\n")
}
/// What a shop tells search engines that its product costs.
fn price(html: &str) -> Option<String> {
    let after = |mark: &str| {
        let rest = html.split_once(mark)?.1.trim_start_matches([' ', ':', '"']);
        Some(rest.split(['"', ',', '}']).next()?.trim()).filter(|v| !v.is_empty() && v.len() < 12)
    };
    let (sum, unit) = (after("\"price\"")?, after("\"priceCurrency\"")?);
    (sum.starts_with(|c: char| c.is_ascii_digit()) && unit.len() == 3).then(|| format!("{sum} {unit}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn around() -> Around {
        Around { now: 0, utc: 0, h24: true, fahrenheit: false, town: None, front: None }
    }
    #[test]
    fn results_of_a_page() {
        let html = r#"<h2><a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fblog.rust%2Dlang.org%2F&amp;rut=ab">Rust &amp; <b>news</b></a></h2>
            <a class="result__snippet" href="x">Version <b>1.90</b> is&#x27;s out</a>
            <a class="result__a" href="https://duckduckgo.com/y.js?ad=1">Buy</a>"#;
        let hit = Hit { title: "Rust & news".into(), link: "https://blog.rust-lang.org/".into(), about: "Version 1.90 is's out".into(), ..Default::default() };
        assert_eq!(duck(html), [hit]);
        assert!(duck("<html>Are you a robot?</html>").is_empty());
    }
    #[test]
    fn results_of_a_feed() {
        let xml = "<rss><title>Bing</title><item><title>A &amp; B</title><link>https://a.b/?x=1&amp;y=2</link><description>Said &lt;b&gt;so&lt;/b&gt;</description><pubDate>Sun</pubDate></item><item><link>http://c</link></item></rss>";
        assert_eq!(feed(xml), [Hit { title: "A & B".into(), link: "https://a.b/?x=1&y=2".into(), about: "Said so".into(), date: "Sun".into(), ..Default::default() }]);
    }
    #[test]
    fn only_what_matters_of_a_page() {
        let html = "<nav>The rust release in a menu that nobody wants to read</nav><script>if (a < b) { rust release rust release rust release }</script>\
            <p>Something about cookies, and that we value your privacy a lot.</p><!-- <p> --><p>The <b>Rust</b> release of this month is 1.93, żółty.</p>";
        assert_eq!(excerpt(html, "latest Rust release"), "The Rust release of this month is 1.93, żółty.");
        let shop = r#"<script>{"@type":"Offer","priceCurrency":"USD","price": 749.99, "x":1}</script>"#;
        assert_eq!((excerpt(shop, "PS5 price"), price("\"price\":\"\"")), ("Price given on the page: 749.99 USD".into(), None));
        // Broken pages do no harm.
        for bad in ["<", "<script", "a<!--", "</", "&#xffffffff;&", "<ż>ż"] {
            excerpt(bad, "a");
        }
        assert_eq!((cut("żółty", 3), decode("%C5%BC%zz%"), host("https://www.a.b/c")), ("ż", "ż%zz%".into(), "a.b"));
    }
    #[test]
    fn the_address_of_a_page() {
        let a = |t: &str| address(t, true);
        assert_eq!(a("what's on (https://A.org/x?y=1)?"), Some("https://A.org/x?y=1".into()));
        assert_eq!(a("check rtings.com, please"), Some("https://rtings.com".into()));
        assert_eq!(a("http://bbc.co.uk/news."), Some("https://bbc.co.uk/news".into()));
        for none in ["fix main.rs and node.js", "3.14 is pi. ok...", "me@a.com", "https://192.168.1.1/admin", "https://router.local", "http://localhost:80", "asp.net", "https://"] {
            assert_eq!(a(none), None, "{none}");
        }
        assert_eq!(address("rtings.com", false), None);
    }
    #[test]
    fn there_is_a_limit() {
        let h = Hit { title: "t".repeat(900), link: "https://a.b".into(), about: "ż".repeat(900), ..Default::default() };
        let page = |_| Page { link: "https://a.b".into(), html: String::new(), text: "p".repeat(PAGE) };
        let pages: Vec<Page> = (0..PAGES).map(page).collect();
        assert!(Find::told("x", &vec![h; RESULTS], &pages, &around(), |_, _| String::new()).text.len() <= ROOM);
    }
    #[test]
    fn only_results_about_the_query() {
        let hit = |title: &str, link: &str, about: &str| Hit { title: title.into(), link: link.into(), about: about.into(), ..Default::default() };
        let cnn = hit("Breaking News, Latest News and Videos | CNN", "https://www.cnn.com/", "View the latest news you can trust today, 2026.");
        let rust = hit("Rust Versions", "https://releases.rs/", "The stable version is out.");
        for q in ["latest stable Rust version", "latest stable rust version 2026", "Latest Stable Rust Version"] {
            assert!(fits(q, &rust) && !fits(q, &cnn), "{q}");
        }
        let golden = hit("Golden 1 Credit Union", "https://golden1.com/", "Savings add up in December");
        assert!(!fits("Golden State Warriors game December 26 2026", &golden));
        assert!(fits("Golden State Warriors game December 26 2026", &hit("Warriors at State Farm Arena", "https://a.b", "")));
        assert!(!fits("latest NVIDIA driver version", &hit("NVIDIA stock price", "https://a.b", "")));
        assert!(fits("pogoda w Warszawie", &hit("Pogoda Warszawa", "https://a.b", "")));
        assert!(fits("東京の天気", &cnn));
        let law = "Oregon state security deposit limit landlord tenant law";
        assert!(!fits(law, &hit("Visit Oregon State", "https://a.b", "Plan your visit")));
        assert!(fits(law, &hit("Security deposit", "https://a.b", "What a landlord in Oregon may keep")));
        let w = wikis(r#"{"query":{"search":[{"title":"Security deposit","snippet":"a <span class=\"x\">landlord</span> &amp; more"}]}}"#);
        assert_eq!((&w[0].link[..], &w[0].about[..]), ("https://en.wikipedia.org/wiki/Security_deposit", "a landlord & more"));
        assert!(wikis("busy").is_empty());
    }
    #[test]
    fn another_year_is_another_race() {
        assert!(dated_otherwise("F1 2026 winner", "2021 Abu Dhabi Grand Prix") && !dated_otherwise("F1 2026 winner", "Abu Dhabi Grand Prix"));
        assert!(!dated_otherwise("F1 2026 winner", "2026 season") && !dated_otherwise("F1 winner", "2021 Abu Dhabi Grand Prix"));
    }
    #[test]
    fn other_words_for_a_query() {
        assert_eq!(phrasings("latest stable Rust version"), ["latest stable Rust version", "Rust stable version", "\"Rust\" stable version"]);
        assert_eq!(phrasings("kurs euro dzisiaj"), ["kurs euro dzisiaj", "kurs euro"]);
        assert_eq!(phrasings("euro"), ["euro"]);
    }
    #[test]
    fn news_lead_to_their_own_page() {
        let xml = "<item><title>T</title><link>http://www.bing.com/news/apiclick.aspx?ref=FexRss&amp;aid=&amp;url=https%3a%2f%2fwww.a.com%2fb%3fc%3d1&amp;c=55&amp;mkt=en-us</link></item>";
        assert_eq!(feed(xml)[0].link, "https://www.a.com/b?c=1");
    }
    /// Needs the web, so it only runs when asked for with `--ignored`.
    #[test]
    #[ignore]
    fn a_real_search() {
        let want = |source, query: &str, key: &str| Want { source, query: query.into(), key: key.into(), question: String::new(), language: String::new() };
        let a = Around { now: smooth_platform::util::local_now(), utc: smooth_platform::util::now(), ..around() };
        for (w, part) in [
            (want(Source::Web, "latest stable Rust version", ""), "Rust"),
            (want(Source::News, "top news today", ""), "[5]"),
            (want(Source::News, "earthquake", ""), "arthquake"),
            (want(Source::Market, "Nvidia stock", "NVDA"), "NVIDIA"),
            // The symbol is wrong, so it has to be searched for.
            (want(Source::Market, "Nvidia", "NVIDIA"), "NVDA"),
            (want(Source::Web, "latest stable version of Rust", "rust-lang/rust"), "rust-lang/rust"),
            (want(Source::Web, "latest version of Python", "python/cpython"), "The newest release line"),
            (want(Source::Clock, "time in Tokyo", "Tokyo"), "Japan"),
            (want(Source::Weather, "weather in Paris, Texas", "Paris, Texas"), "Texas"),
        ] {
            let found = find(&w, &a).unwrap_or_default();
            println!("{w:?}\n{}\n{:?}\n", found.text, found.links);
            assert!(found.text.contains(part), "{w:?}");
        }
    }
}
