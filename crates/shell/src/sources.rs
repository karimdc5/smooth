//! Places that answer one kind of question better than a search does: the news, prices, the weather.
//! All of them are free and want neither a key nor an account.
use crate::lookup::{self, cut, Around, Find, Hit};
use smooth_core::date::{self, Date, DAY};
use smooth_core::feeds::{self, Town};
use smooth_core::i18n;
use smooth_core::search::encode;
use smooth_platform::web;

const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
/// So many headlines are told, and so many of them make a search that found something.
const HEADLINES: usize = 8;
const ENOUGH: usize = 4;
/// How many days back a search for news goes, further each time there is not enough.
const FRESH: [u32; 3] = [2, 7, 30];

/// `December` or `Sunday`.
pub fn names_time(word: &str) -> bool {
    MONTHS.iter().chain(&DAYS).any(|x| x.eq_ignore_ascii_case(word))
}
/// `Sunday, 27 December 2026`.
pub fn day(d: Date) -> String {
    format!("{}, {} {} {}", DAYS[d.weekday()], d.d, MONTHS[d.m as usize - 1], d.y)
}
/// The same, and what it is seen from today. The model is bad at counting days.
fn near(d: Date, today: Date) -> String {
    let name = day(d);
    match d.days() - today.days() {
        -1 => format!("yesterday, {name}"),
        0 => format!("today, {name}"),
        1 => format!("tomorrow, {name}"),
        _ => name,
    }
}
/// A moment in UTC, on the clock of the user.
fn moment(utc: i64, a: &Around) -> String {
    let t = a.local(utc);
    format!("{}, {}", near(Date::of(t), Date::of(a.now)), date::clock(date::minutes(t), a.h24))
}
/// `Sun, 27 Dec 2026 11:39:00 GMT` in seconds.
fn stamped(s: &str) -> Option<i64> {
    let mut p = s.split_once(", ")?.1.split(' ');
    let d: u8 = p.next()?.parse().ok()?;
    let m = p.next()?;
    let m = MONTHS.iter().position(|x| x.starts_with(m))? as u8 + 1;
    let y = p.next()?.parse().ok()?;
    let mut t = p.next()?.split(':').map(|x| x.parse::<i64>().unwrap_or(0));
    Some(Date::new(y, m, d).at(t.next()? * 60 + t.next()?))
}

/// News about `query`, or the headlines of the hour if it names no subject.
/// `read`: their pages too, not only what is told about them.
pub fn news(query: &str, a: &Around, read: bool) -> Option<Find> {
    let today = Date::of(a.now);
    let (clean, day) = (clean(query), named_day(query, today));
    // What is long gone is found by its day. The last days are what everybody writes about anyway.
    let past = day.filter(|d| today.days() - d.days() > FRESH[0] as i64);
    if past.is_none() {
        if let Some(path) = section(query) {
            return headlines(path, a);
        }
    }
    let (google, bing) = std::thread::scope(|s| {
        let google = s.spawn(|| match past {
            Some(d) => google(&format!("/search?q={}&", encode(&format!("{clean} after:{} before:{}", iso(d.add(-1)), iso(d.add(3)))))),
            None => {
                let mut all: Vec<Hit> = vec![];
                for days in FRESH {
                    let more = google(&format!("/search?q={}&", encode(&format!("{clean} when:{days}d"))));
                    all.extend(more.into_iter().filter(|h| !all.iter().any(|x| x.title == h.title)).collect::<Vec<_>>());
                    if all.len() >= ENOUGH {
                        break;
                    }
                }
                if all.is_empty() { google(&format!("/search?q={}&", encode(&clean))) } else { all }
            }
        });
        let bing = bing(&clean);
        (google.join().unwrap_or_default(), bing)
    });
    // Google knows what an article is about when its headline does not say it: a word of it is enough, and the
    // rest follows. What Bing has is often about something else.
    let (mut near, far): (Vec<Hit>, Vec<Hit>) = google.into_iter().map(|h| at_home(h, a)).partition(|h| lookup::touches(&clean, h));
    let room = HEADLINES.saturating_sub(near.len()).min(ENOUGH);
    near.extend(far.into_iter().take(room));
    near.truncate(HEADLINES);
    let mut told: Vec<Hit> = bing.into_iter().filter(|h| lookup::fits(&clean, h)).map(|h| at_home(h, a)).collect();
    if near.is_empty() && told.is_empty() {
        return None;
    }
    // Old ones next to new ones are taken for news.
    let new = |h: &Hit| past.is_some() || stamped(&h.date).is_none_or(|t| a.utc - t < FRESH[1] as i64 * DAY);
    if near.len() >= ENOUGH || told.iter().any(new) {
        told.retain(new);
    }
    // Those of Bing say more than a headline, and lead to pages that can be read.
    let mut hits: Vec<Hit> = told.into_iter().take(if read { 4 } else { 8 }).collect();
    if !read {
        // Next to pages on the web they are there for what is new.
        hits.sort_by_key(|h| std::cmp::Reverse(stamped(&h.date)));
    } else {
        tell_more(&mut near, 3);
    }
    let pages = if read { lookup::read(&hits, &clean) } else { vec![] };
    // The most important first: that is how Google has them.
    let hits = if read { near.into_iter().chain(hits).collect::<Vec<_>>() } else { hits.into_iter().chain(near).collect() };
    Some(Find::told("News, each with when it was published", &hits, &pages, a, moment_of))
}
/// The page of the news that a question is for, if it is for one: the whole of it, a country's or a field's.
fn section(query: &str) -> Option<&'static str> {
    let low: Vec<String> = about(query).iter().map(|w| w.to_lowercase()).collect();
    let low: Vec<&str> = low.iter().map(|w| &w[..]).collect();
    if low.is_empty() {
        let wide = query.to_lowercase();
        return Some(if ["world", "global", "international"].iter().any(|w| wide.split(' ').any(|x| x == *w)) { "/headlines/section/topic/WORLD?" } else { "?" });
    }
    // The edition is that of the country the user reads the news of.
    let home = !i18n::polish() && low.iter().all(|w| ["us", "usa", "u.s", "united", "states", "america", "american", "national", "country"].contains(w)) && low != ["united"];
    Some(match low[..] {
        _ if home => "/headlines/section/topic/NATION?",
        ["tech" | "technology"] => "/headlines/section/topic/TECHNOLOGY?",
        ["business" | "economy" | "finance"] => "/headlines/section/topic/BUSINESS?",
        ["sports" | "sport"] => "/headlines/section/topic/SPORTS?",
        ["entertainment" | "celebrity" | "celebrities"] => "/headlines/section/topic/ENTERTAINMENT?",
        ["science"] => "/headlines/section/topic/SCIENCE?",
        ["health"] => "/headlines/section/topic/HEALTH?",
        _ => return None,
    })
}
/// A search for news without what only says that it is one and when: headlines do not have those words. What may
/// belong to a name, such as "the" or "last", stays.
fn clean(query: &str) -> String {
    const OUT: [&str; 23] = [
        "news", "headline", "headlines", "breaking", "stories", "latest", "newest", "current", "currently", "recent", "recently", "today", "now", "tonight", "yesterday", "tomorrow", "update", "updates",
        "happening", "wiadomości", "najnowsze", "dzisiaj", "dziś",
    ];
    let mut q = format!(" {} ", query.split_whitespace().collect::<Vec<_>>().join(" "));
    for p in [" this week ", " last night ", " this month ", " right now "] {
        while let Some(i) = q.to_lowercase().find(p).filter(|i| q.is_char_boundary(*i) && q.is_char_boundary(i + p.len())) {
            q.replace_range(i..i + p.len(), " ");
        }
    }
    let dated = q.split(' ').any(|w| names_time(w.trim_matches(',')));
    let digits = |w: &str| !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit());
    let out: Vec<&str> = q
        .split_whitespace()
        .filter(|w| {
            let w = w.trim_matches([',', '.', '?', '!']);
            let year = digits(w) && w.len() == 4 && w.starts_with("20");
            !(OUT.contains(&&w.to_lowercase()[..]) || names_time(w) || year || dated && digits(w) && w.len() < 3)
        })
        .collect();
    if out.is_empty() { query.trim().into() } else { out.join(" ") }
}
/// The day a search names: `December 27 2026`, `27 December` or `3 March 2026`.
fn named_day(query: &str, today: Date) -> Option<Date> {
    let words: Vec<&str> = query.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let at = words.iter().position(|w| MONTHS.iter().any(|m| m.eq_ignore_ascii_case(w)))?;
    let m = MONTHS.iter().position(|m| m.eq_ignore_ascii_case(words[at]))? as u8 + 1;
    let day = |w: Option<&&str>| w.and_then(|w| w.parse::<u8>().ok()).filter(|d| (1..=28).contains(d) || (29..=31).contains(d) && Date::parse(&format!("2024-{m:02}-{d:02}")).is_some());
    let d = day(words.get(at + 1)).or_else(|| day(at.checked_sub(1).and_then(|i| words.get(i))))?;
    let year = words.iter().find(|w| w.len() == 4 && w.starts_with("20")).and_then(|w| w.parse().ok());
    let d = Date::new(year.unwrap_or(today.y), m, d);
    // Without a year it is the last one there was.
    Some(if year.is_none() && d > today { Date::new(today.y - 1, d.m, d.d) } else { d })
}
fn iso(d: Date) -> String {
    format!("{:04}-{:02}-{:02}", d.y, d.m, d.d)
}
/// A headline may have the day of another part of the world, where it was later: "Final Score (26 Dec, 2026)" on the 25th.
fn at_home(mut h: Hit, a: &Around) -> Hit {
    if let Some((d, t)) = day_first(&h.title).zip(stamped(&h.date)) {
        let here = d.min(Date::of(a.local(t)));
        if let Some((before, (_, after))) = h.title.split_once('(').and_then(|(b, r)| Some((b, r.split_once(')')?))) {
            h.title = format!("{before}({} {}, {}){after}", &MONTHS[here.m as usize - 1][..3], here.d, here.y);
        }
    }
    h
}
/// The day of a game in a title that puts it before the month: `Final Score (26 Dec, 2026)`.
pub fn day_first(title: &str) -> Option<Date> {
    if !["Score", "Recap"].iter().any(|w| title.contains(w)) {
        return None;
    }
    let (d, rest) = title.split_once('(')?.1.split_once(' ')?;
    let (m, rest) = rest.split_once(", ")?;
    let m = MONTHS.iter().position(|x| x.starts_with(m))? as u8 + 1;
    Some(Date::new(rest.get(..4)?.parse().ok()?, m, d.parse().ok()?))
}
/// The days with a result, going by titles such as `76ers 126-104 Lakers (Dec 25, 2026) Game Recap`, in words.
/// The model would rather move a game to the day it was asked about than notice that there was none.
pub fn played<'a>(titles: impl Iterator<Item = &'a str>, question: &str, a: &Around) -> String {
    let result = |t: &str| {
        let (before, rest) = t.split_once('(')?;
        let scored = before.split(' ').any(|w| w.split_once('-').is_some_and(|(x, y)| x.parse::<u16>().is_ok() && y.parse::<u16>().is_ok()));
        let (m, rest) = rest.split_once(' ')?;
        let (d, rest) = rest.split_once(", ")?;
        let m = MONTHS.iter().position(|x| x.starts_with(m))? as u8 + 1;
        scored.then_some(Date::new(rest.get(..4)?.parse().ok()?, m, d.parse().ok()?))
    };
    let mut days: Vec<Date> = titles.filter_map(result).collect();
    days.sort_by(|a, b| b.cmp(a));
    days.dedup();
    if days.is_empty() {
        return String::new();
    }
    let short = |d: Date| format!("{} {} {}", d.d, MONTHS[d.m as usize - 1], d.y);
    let today = Date::of(a.now);
    // From the longest name on, as "6 December" is also in "26 December".
    let meant = (0..30).map(|n| today.add(-n)).filter(|d| question.contains(&short(*d))).max_by_key(|d| short(*d).len());
    if let Some(d) = meant.filter(|d| !days.contains(d)) {
        return format!("No result was found for {}, so there was most likely no game. The newest result found is from {}.\n\n", near(d, today), near(days[0], today));
    }
    let days: Vec<String> = days.into_iter().take(4).map(|d| near(d, today)).collect();
    format!("Days a result was found for, the newest first: {}.\n\n", days.join("; "))
}
/// The headlines of the hour, with some words about the first of them. `path`: of all, or of one section.
fn headlines(path: &str, a: &Around) -> Option<Find> {
    let mut hits = google(path);
    hits.truncate(HEADLINES);
    tell_more(&mut hits, 4);
    let first = hits.first()?;
    let pages = lookup::read(&hits[..1], first.title.rsplit_once(" - ").map_or(&first.title, |x| x.0));
    Some(Find::told("The top headlines right now, the most important first", &hits, &pages, a, moment_of))
}
/// Google has nothing but headlines. For the first `n` of them, some words from a paper that has the same story.
fn tell_more(hits: &mut [Hit], n: usize) {
    let bare = |h: &Hit| h.title.rsplit_once(" - ").map_or(h.title.clone(), |x| x.0.to_string());
    let more: Vec<Vec<Hit>> = std::thread::scope(|s| {
        let all: Vec<_> = hits.iter().take(n).map(|h| s.spawn(|| bing(&bare(h)))).collect();
        all.into_iter().map(|t| t.join().unwrap_or_default()).collect()
    });
    for (h, more) in hits.iter_mut().zip(more) {
        let mut more: Vec<Hit> = more.into_iter().filter(|m| lookup::fits(&bare(h), m) && !m.about.is_empty()).collect();
        // Rather one whose page can be read.
        more.sort_by_key(|m| m.link.contains("msn.com/"));
        if let Some(m) = more.into_iter().next() {
            (h.about, h.link, h.by) = (m.about, m.link, m.by);
        }
    }
}
fn moment_of(h: &Hit, a: &Around) -> String {
    stamped(&h.date).map(|t| moment(t, a)).unwrap_or_default()
}
/// What a question for news is about, without the words that only ask for news.
fn about(query: &str) -> Vec<&str> {
    const NEWS: [&str; 17] = [
        "news", "top", "story", "stories", "headline", "headlines", "breaking", "world", "happening", "happened", "events", "event", "major", "biggest", "international", "global", "wiadomości",
    ];
    lookup::subject(query).0.into_iter().filter(|w| !NEWS.contains(&w.to_lowercase().as_str()) ).collect()
}
fn google(path: &str) -> Vec<Hit> {
    let place = if i18n::polish() { "hl=pl&gl=PL&ceid=PL:pl" } else { "hl=en-US&gl=US&ceid=US:en" };
    let page = web::get(&format!("https://news.google.com/rss{path}{place}")).unwrap_or_default();
    // Its descriptions are only the headline again.
    lookup::feed(&page).into_iter().map(|h| Hit { about: String::new(), ..h }).collect()
}
fn bing(query: &str) -> Vec<Hit> {
    lookup::feed(&web::get(&format!("https://www.bing.com/news/search?format=rss&q={}", encode(query))).unwrap_or_default())
}

/// The price of a share, a currency, a coin or a raw material, now and on the days before.
/// `symbol` is what the model takes it to be called at Yahoo; `query` finds it if that is wrong.
pub fn market(symbol: &str, query: &str, a: &Around) -> Option<Find> {
    let chart = |s: &str| {
        let page = web::get(&format!("https://query1.finance.yahoo.com/v8/finance/chart/{}?range=1mo&interval=1d", encode(s))).ok()?;
        prices(&page, a)
    };
    let find = || {
        let page = web::get(&format!("https://query1.finance.yahoo.com/v1/finance/search?q={}&quotesCount=1&newsCount=0", encode(query))).ok()?;
        let v: serde_json::Value = serde_json::from_str(&page).ok()?;
        Some(v["quotes"][0]["symbol"].as_str()?.to_string())
    };
    let symbol = symbol.trim();
    let known = if symbol.is_empty() { None } else { chart(symbol).map(|t| (symbol.to_string(), t)) };
    let (symbol, text) = match known {
        Some(x) => x,
        None => {
            let s = find()?;
            let t = chart(&s)?;
            (s, t)
        }
    };
    let link = format!("https://finance.yahoo.com/quote/{}", encode(&symbol));
    Some(Find { text, links: vec![(format!("Yahoo Finance: {symbol}"), link)] })
}
fn prices(json: &str, a: &Around) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let r = &v["chart"]["result"][0];
    let m = &r["meta"];
    let money = m["currency"].as_str().unwrap_or("");
    let digits = m["priceHint"].as_u64().unwrap_or(2).min(8) as usize;
    let price = m["regularMarketPrice"].as_f64()?;
    let at = m["regularMarketTime"].as_i64()?;
    let name = m["longName"].as_str().or(m["shortName"].as_str()).unwrap_or("");
    let zone = m["gmtoffset"].as_i64().unwrap_or(0);
    let still = a.utc - at > 3600;
    let mut out = format!(
        "{name} ({}) from Yahoo Finance\n{}: {} {money}, {}\n",
        m["symbol"].as_str().unwrap_or(""),
        if still { "Last price, as the market is closed" } else { "Price now" },
        number(price, digits),
        moment(at, a)
    );
    let today = Date::of(at + zone);
    let closes = &r["indicators"]["quote"][0]["close"];
    let days: Vec<(Date, f64)> = r["timestamp"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(i, t)| Some((Date::of(t.as_i64()? + zone), closes[i].as_f64()?)))
        .filter(|d| d.0 < today)
        .collect();
    if let Some((d, last)) = days.last() {
        out += &format!("Against the close before, {}: {:+.2} %\n", day(*d), (price / last - 1.0) * 100.0);
    }
    if let (Some(high), Some(low)) = (m["fiftyTwoWeekHigh"].as_f64(), m["fiftyTwoWeekLow"].as_f64()) {
        out += &format!("Highest and lowest of the last 52 weeks: {} and {}\n", number(high, digits), number(low, digits));
    }
    out += "Price at the close of the days before:\n";
    // The model would take the price of the wrong day for a day without one.
    let seen = Date::of(a.now);
    for n in 1..seen.days() - today.days() {
        out += &format!("{}: no trading, still {} from {}\n", near(seen.add(-n), seen), number(price, digits), day(today));
    }
    if today < seen {
        out += &format!("{}: {}\n", near(today, seen), number(price, digits));
    }
    for (d, p) in days.iter().rev().take(20) {
        out += &format!("{}: {}\n", near(*d, Date::of(a.now)), number(*p, digits));
    }
    Some(out)
}
/// `49,895.10`
fn number(v: f64, digits: usize) -> String {
    let s = format!("{:.digits$}", v.abs());
    let (whole, rest) = s.split_once('.').map_or((&s[..], String::new()), |(w, r)| (w, format!(".{r}")));
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{}{out}{rest}", if v < 0.0 { "-" } else { "" })
}

/// The newest version of a program, `home` being where it is at GitHub: `rust-lang/rust`.
/// Search engines are weeks behind with these.
pub fn version(home: &str, a: &Around) -> Option<Find> {
    let (owner, name) = home.trim().split_once('/')?;
    let get = |url: String| serde_json::from_str::<serde_json::Value>(&web::get(&url).ok()?).ok();
    let on = |v: &serde_json::Value| v.as_str().and_then(Date::parse).map_or(String::new(), |d| format!(", released on {}", near(d, Date::of(a.now))));
    let (github, listed) = std::thread::scope(|s| {
        let github = s.spawn(|| get(format!("https://api.github.com/repos/{}/{}/releases/latest", encode(owner), encode(name))));
        // Not everything is released there. This one knows most of the rest by its plain name.
        let listed = [name, owner].iter().find_map(|n| get(format!("https://endoflife.date/api/v1/products/{}", encode(&n.to_lowercase()))));
        (github.join().unwrap_or_default(), listed)
    });
    let (mut text, mut links) = (String::new(), vec![]);
    if let Some((v, tag)) = github.as_ref().and_then(|v| Some((v, v["tag_name"].as_str()?))) {
        text += &format!("The latest release of {owner}/{name} at GitHub: {tag}{}\n", on(&v["published_at"]));
        links.push((format!("{owner}/{name} {tag}"), v["html_url"].as_str().unwrap_or("").to_string()));
    }
    if let Some((v, r)) = listed.as_ref().map(|v| (&v["result"], &v["result"]["releases"][0])).filter(|x| x.1["name"].is_string()) {
        let word = |v: &serde_json::Value| v.as_str().unwrap_or("?").to_string();
        text += &format!(
            "The newest release line of {} at endoflife.date: {}{}; its latest version: {}{}\n",
            word(&v["label"]), word(&r["name"]), on(&r["releaseDate"]), word(&r["latest"]["name"]), on(&r["latest"]["date"])
        );
        links.push((format!("{} at endoflife.date", word(&v["label"])), word(&v["links"]["html"])));
    }
    if text.is_empty() {
        return None;
    }
    text += "If versions differ, the one released last is the latest.\n";
    links.retain(|l| l.1.starts_with("https://"));
    Some(Find { text, links })
}
/// What time it is in `place`.
pub fn clock(place: &str, a: &Around) -> Option<Find> {
    let town = town(place)?;
    let url = format!("https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=weather_code&timezone=auto", town.lat, town.lon);
    let v: serde_json::Value = serde_json::from_str(&web::get(&url).ok()?).ok()?;
    let t = a.utc + v["utc_offset_seconds"].as_i64()?;
    let text = format!("In {}, {}, it is now {}, {}.", town.name, town.region, day(Date::of(t)), date::clock(date::minutes(t), a.h24));
    Some(Find { text, links: vec![] })
}
/// The weather in `place`, or where the user lives.
pub fn weather(place: &str, a: &Around) -> Option<Find> {
    let place = place.trim();
    let town = if place.is_empty() { a.town.clone()? } else { town(place)? };
    let units = if a.fahrenheit { "&temperature_unit=fahrenheit&wind_speed_unit=mph&precipitation_unit=inch" } else { "" };
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code&hourly=temperature_2m,weather_code,precipitation_probability&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,precipitation_sum&timezone=auto&forecast_days=8&past_days=2&forecast_hours=24{units}",
        town.lat, town.lon
    );
    let text = forecast(&web::get(&url).ok()?, &town, a.h24)?;
    Some(Find { text, links: vec![("Open-Meteo".into(), "https://open-meteo.com/".into())] })
}
/// `Paris, Texas` is not the first one that comes to mind.
fn town(place: &str) -> Option<Town> {
    if place.trim().is_empty() {
        return None;
    }
    let (name, region) = place.split_once(',').unwrap_or((place, ""));
    let all = feeds::towns(&web::get(&format!("https://geocoding-api.open-meteo.com/v1/search?count=10&language=en&name={}", encode(name.trim()))).ok()?);
    let region = region.trim().to_lowercase();
    let at = all.iter().position(|t| !region.is_empty() && t.region.to_lowercase().contains(&region)).unwrap_or(0);
    all.into_iter().nth(at)
}
fn forecast(json: &str, town: &Town, h24: bool) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let unit = |of: &str, k: &str| v[of][k].as_str().unwrap_or("").to_string();
    let (c, d, h) = (&v["current"], &v["daily"], &v["hourly"]);
    let warm = unit("current_units", "temperature_2m");
    let now = c["time"].as_str()?;
    let today = Date::parse(now)?;
    let f = |x: &serde_json::Value| x.as_f64().map_or("?".into(), |x| format!("{x:.0}"));
    let clock = |t: &str| t.get(11..13).and_then(|h| h.parse::<i64>().ok()).map(|h| date::clock(h * 60, h24)).unwrap_or_default();
    let mut out = format!(
        "Weather in {}, {}, from Open-Meteo\nNow: {}, {}{warm}, feels like {}{warm}, wind {} {}, humidity {} %\nDay by day:\n",
        town.name,
        town.region,
        sky(c["weather_code"].as_i64()?),
        f(&c["temperature_2m"]),
        f(&c["apparent_temperature"]),
        f(&c["wind_speed_10m"]),
        unit("current_units", "wind_speed_10m").replace("mp/h", "mph"),
        f(&c["relative_humidity_2m"]),
    );
    for (i, t) in d["time"].as_array()?.iter().enumerate() {
        let Some(date) = t.as_str().and_then(Date::parse) else { continue };
        let fell = d["precipitation_sum"][i].as_f64().unwrap_or(0.0);
        out += &format!(
            "{}: {}, high {}{warm}, low {}{warm}, chance of rain or snow {} %, amount {fell:.2} {}\n",
            near(date, today),
            sky(d["weather_code"][i].as_i64().unwrap_or(-1)),
            f(&d["temperature_2m_max"][i]),
            f(&d["temperature_2m_min"][i]),
            f(&d["precipitation_probability_max"][i]),
            unit("daily_units", "precipitation_sum"),
        );
    }
    out += "The next hours:\n";
    for (i, t) in h["time"].as_array()?.iter().enumerate().step_by(3) {
        let t = t.as_str().unwrap_or("");
        let when = if Date::parse(t) == Some(today) { "today" } else { "tomorrow" };
        out += &format!(
            "{when} {}: {}, {}{warm}, chance of rain or snow {} %\n",
            clock(t),
            sky(h["weather_code"][i].as_i64().unwrap_or(-1)),
            f(&h["temperature_2m"][i]),
            f(&h["precipitation_probability"][i])
        );
    }
    Some(out)
}
fn sky(code: i64) -> &'static str {
    match code {
        0 => "clear",
        1 => "mostly clear",
        2 => "partly cloudy",
        3 => "overcast",
        45 | 48 => "fog",
        51 | 53 | 55 => "drizzle",
        56 | 57 | 66 | 67 => "freezing rain",
        61 | 80 => "light rain",
        63 | 81 => "rain",
        65 | 82 => "heavy rain",
        71 | 77 | 85 => "light snow",
        73 => "snow",
        75 | 86 => "heavy snow",
        95.. => "thunderstorm",
        _ => "unknown",
    }
}

/// The day a page says it is from.
pub fn dated(html: &str, a: &Around) -> Option<String> {
    let of = |mark: &str| {
        let rest = html.split_once(mark)?.1;
        // The date is the next thing in quotes.
        let rest = cut(rest, 60);
        let at = rest.find("20")?;
        Date::parse(rest.get(at..at + 10)?)
    };
    let d = ["\"dateModified\"", "article:modified_time", "\"datePublished\"", "article:published_time"].iter().find_map(|m| of(m))?;
    // Some pages are from the future.
    (d.days() * DAY <= a.now).then(|| near(d, Date::of(a.now)))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn around() -> Around {
        // Half past seven in the morning, eight hours behind UTC.
        let now = Date::new(2026, 12, 27).at(7 * 60 + 30);
        Around { now, utc: now + 8 * 3600, h24: false, fahrenheit: true, town: None, front: None }
    }
    #[test]
    fn when_it_was() {
        let a = around();
        assert_eq!(stamped("Sun, 27 Dec 2026 15:00:00 GMT").map(|t| moment(t, &a)), Some("today, Sunday, 27 December 2026, 7:00 AM".into()));
        // Still the day before where the user is.
        assert_eq!(stamped("Sun, 27 Dec 2026 02:23:45 GMT").map(|t| moment(t, &a)), Some("yesterday, Saturday, 26 December 2026, 6:23 PM".into()));
        assert_eq!((stamped(""), stamped("Sun, x"), stamped("Sun, 1 Foo 2026 1:1:1")), (None, None, None));
        assert_eq!(dated(r#"{"datePublished":"2026-12-24T10:00"}"#, &a), Some("Thursday, 24 December 2026".into()));
        assert_eq!((dated(r#"{"datePublished":"2031-01-01"}"#, &a), dated("\"datePublished\"ż", &a)), (None, None));
    }
    #[test]
    fn the_day_of_another_country() {
        let h = |title: &str| at_home(Hit { title: title.into(), date: "Sat, 26 Dec 2026 03:53:00 GMT".into(), ..Default::default() }, &around()).title;
        assert_eq!(h("Nuggets 116-108 Warriors (26 Dec, 2026) Final Score - ESPN"), "Nuggets 116-108 Warriors (Dec 25, 2026) Final Score - ESPN");
        for same in ["Nuggets 116-108 Warriors (Dec 25, 2026) Final Score", "Score (ż", "Score (1 Dec, 2026"] {
            assert_eq!(h(same), same);
        }
    }
    #[test]
    fn days_with_a_result() {
        let titles = ["Cavaliers 107-100 Knicks (Dec 21, 2026) Game Recap - ESPN", "Knicks vs Nets (Dec 27, 2026)", "Spurs 93-91 Knicks (Dec 25, 2026) Game Recap", "(ż", "1-2 ("];
        let s = played(titles.into_iter(), "Did they win?", &around());
        assert!(s.contains("first: Friday, 25 December 2026; Monday, 21 December 2026."), "{s}");
        let s = played(titles.into_iter(), "Who won on Saturday, 26 December 2026?", &around());
        assert!(s.starts_with("No result was found for yesterday, Saturday, 26 December 2026") && s.contains("newest result found is from Friday, 25"), "{s}");
        assert!(!played(titles.into_iter(), "Who won on 25 December 2026?", &around()).starts_with("No"));
        assert_eq!(played(["News"].into_iter(), "", &around()), "");
    }
    #[test]
    fn what_news_are_about() {
        assert!(about("top news story in the world right now").is_empty());
        assert!(about("top world news December 27 2026").is_empty());
        assert_eq!(about("latest news about Cuba"), ["Cuba"]);
    }
    #[test]
    fn a_search_for_news() {
        assert_eq!((clean("United States news December 27 2026"), clean("latest Elon Musk news this week")), ("United States".into(), "Elon Musk".into()));
        assert_eq!((clean("The Last of Us season 3 news"), clean("news")), ("The Last of Us season 3".into(), "news".into()));
        assert_eq!(section("United States news December 27 2026"), Some("/headlines/section/topic/NATION?"));
        assert_eq!((section("top news"), section("what is happening in the world"), section("US economy"), section("United Airlines")), (Some("?"), Some("/headlines/section/topic/WORLD?"), None, None));
        let today = Date::new(2026, 12, 27);
        assert_eq!((named_day("a 3 March 2026", today), named_day("a December 25", today), named_day("a December 30", today), named_day("a 2026", today)), (Some(Date::new(2026, 3, 3)), Some(Date::new(2026, 12, 25)), Some(Date::new(2025, 12, 30)), None));
        assert_eq!(iso(Date::new(2026, 3, 3)), "2026-03-03");
    }
    #[test]
    fn a_price_and_the_days_before() {
        let json = r#"{"chart":{"result":[{"meta":{"currency":"USD","symbol":"BTC-USD","regularMarketTime":1798385576,"gmtoffset":0,"regularMarketPrice":49895.1,"longName":"Bitcoin USD","priceHint":2},
            "timestamp":[1798156800,1798243200,1798329600],"indicators":{"quote":[{"close":[null,49297.64,49895.1]}]}}]}}"#;
        let s = prices(json, &around()).unwrap();
        assert!(s.contains("Price now: 49,895.10 USD, today") && s.contains("yesterday, Saturday, 26 December 2026: 49,297.64") && s.contains("+1.21 %"), "{s}");
        assert!(!s.contains("Friday") && !s.contains("no trading"));
        // On a Sunday, after a Thursday.
        let s = prices(&json.replace("1798385576", "1798137897"), &around()).unwrap();
        assert!(s.contains("yesterday, Saturday, 26 December 2026: no trading, still 49,895.10 from Thursday") && s.contains("\nThursday, 24 December 2026: 49,895.10"), "{s}");
        assert!(!s.contains("today, Sunday"), "{s}");
        assert_eq!(prices(r#"{"chart":{"result":null}}"#, &around()), None);
        assert_eq!((number(1.0704, 4), number(-1234567.0, 0), number(999.5, 1)), ("1.0704".into(), "-1,234,567".into(), "999.5".into()));
    }
    #[test]
    fn a_forecast_in_words() {
        let json = r#"{"current_units":{"temperature_2m":"°F","wind_speed_10m":"mp/h"},"current":{"time":"2026-12-27T07:30","temperature_2m":42.3,"apparent_temperature":36.2,"weather_code":3,"wind_speed_10m":6.9,"relative_humidity_2m":78},
            "daily_units":{"precipitation_sum":"inch"},"daily":{"time":["2026-12-26","2026-12-27"],"weather_code":[55,51],"temperature_2m_max":[47.9,49.7],"temperature_2m_min":[38,40.7],"precipitation_probability_max":[74,43],"precipitation_sum":[0.08,0.4]},
            "hourly":{"time":["2026-12-27T21:00","x","x","2026-12-28T00:00"],"weather_code":[61],"temperature_2m":[41],"precipitation_probability":[30]}}"#;
        let s = forecast(json, &Town { name: "Portland".into(), region: "Oregon".into(), lat: 0.0, lon: 0.0 }, false).unwrap();
        for part in ["Now: overcast, 42°F, feels like 36°F, wind 7 mph", "yesterday, Saturday, 26 December 2026: drizzle, high 48°F", "today 9:00 PM: light rain, 41°F", "tomorrow 12:00 AM: unknown, ?"] {
            assert!(s.contains(part), "{part}\n{s}");
        }
    }
}
