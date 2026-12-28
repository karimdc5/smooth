//! What the local model may do for the user: timers, to-dos, the calendar, opening apps, music and the volume.
//! The model only names what the user asked for. Whether that is allowed and makes sense is decided here, going by
//! the user's own last message and never by a web page, a file or an answer. Nothing here deletes files, runs
//! commands or turns the computer off, and an app is only closed by a click of the user.
use crate::lookup::cut;
use crate::state::Timer;
use smooth_core::date::{self, Date};
use smooth_core::quickadd;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::talks::Turn;

#[derive(Clone, Debug, PartialEq)]
pub enum Deed {
    Timer(i64),
    TimerStop,
    Todo(String, Date),
    /// With minutes after midnight it speaks up at that time.
    Event(String, Date, Option<i64>),
    Open(String),
    /// Only offered, never done.
    Close(String),
    Play,
    Pause,
    Next,
    Prev,
    /// In hundredths.
    Volume(i32),
    Louder(i32),
    Mute(bool),
    /// Take back what was done last.
    Undo,
    /// What is on the bar: the lists, the timer, the song.
    Look,
    /// It was asked for, but this is why it cannot be.
    Cannot(String),
}
/// How something that was done is taken back, or what a click still has to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Back {
    Timer(Option<Timer>),
    Todo(Todo),
    Event(OwnEvent),
    Volume(f32, bool),
    Close(String),
}
/// What came of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Done {
    /// For the model.
    pub told: String,
    pub ok: bool,
    /// For the user: a glyph and a few words under the answer.
    pub tag: Option<(char, String)>,
    pub back: Option<Back>,
}

/// So many at once.
const MOST: usize = 8;
const STRONG: [&str; 38] = [
    "timer", "timers", "remind", "reminder", "reminders", "alarm", "countdown", "todo", "todos", "calendar", "appointment", "launch", "pause", "unpause", "resume", "volume", "louder", "quieter", "mute", "unmute", "spotify", "music", "undo", "minutnik", "przypomnij",
    "kalendarz", "kalendarza", "otwórz", "uruchom", "zamknij", "głośniej", "ciszej", "głośność", "wycisz", "cofnij", "dodaj", "muzyka", "muzykę",
];
/// These say little in a long message.
const WEAK: [&str; 32] = [
    "open", "start", "play", "add", "put", "next", "previous", "stop", "close", "quit", "turn", "list", "tasks", "task", "back", "cancel", "skip", "song", "track", "schedule", "event", "meeting", "set", "crank", "note", "agenda", "włącz", "wyłącz", "lista", "listy", "liście", "piosenka",
];
/// Whether it is worth asking the model if there is something to do.
pub fn likely(turns: &[Turn]) -> bool {
    let Some((last, before)) = turns.split_last() else { return false };
    let low = last.question.to_lowercase().replace(['’', '\''], "");
    let words: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    // "Make it 15" goes on from what was just done.
    let on = words.len() <= 9 && before.last().is_some_and(|t| !t.did.is_empty());
    let day = ["ping me", "wake me", "tell me when", "let me forget", "let me know in", "do i have", "to do", "my day", "im doing today", "im doing tomorrow", "mam dzisiaj", "mam jutro"].iter().any(|p| low.contains(p));
    on || day || words.iter().any(|w| STRONG.iter().any(|s| w == s || w.chars().count() > 4 && s.chars().count() > 4 && slip(w, s)) || words.len() <= 18 && WEAK.contains(w))
}
/// One typo apart: a letter too many, too few or wrong, or two that changed places.
fn slip(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (ra, rb) = (&a[same..], &b[same..]);
    let after = |v: &[char], n: usize| v.get(n..).map(<[char]>::to_vec);
    match a.len() as i64 - b.len() as i64 {
        0 => ra.is_empty() || ra[1..] == rb[1..] || ra.len() > 1 && ra[0] == rb[1] && ra[1] == rb[0] && ra[2..] == rb[2..],
        1 => after(ra, 1) == after(rb, 0),
        -1 => after(ra, 0) == after(rb, 1),
        _ => false,
    }
}

pub const DOER: &str = "\
You find out whether the last message tells the assistant to do something on this computer that it is able to do. You do not answer the message. Reply with JSON only.

wants: what the last message asks for, in a few English words. If it asks for nothing that you could do, start with 'nothing to be done'.
deeds: a list, one item for each thing to do, in order. Whatever wants names must be in it.

Only what the last message itself asks to be done now. People type fast: read slang and typos as what they mean. deeds is [] for everything else: questions about how something works, questions whether something was done, code, stories, plans that are only talked about, thanks, complaints, and what this list of deeds does not have, such as deleting files, shutting down, sending messages, buying, searching the web or writing.

act:
- timer: start a countdown. amount is how long.
- timer_stop: stop or cancel the timer that runs.
- remind: remind them of something at a time. what is the thing itself, without 'remind me to'. Either amount, if it is in some minutes or hours from now, or day and time.
- todo: put something on the to-do list, or remind them of something without any time. One item for each thing. day only if they name one.
- event: put an appointment into the calendar. what is its name, then day, and time if they name one.
- open: open or start an app or a game. what is its name as the user means it, such as 'Spotify' or 'Visual Studio Code'. Never for a document, a picture or a folder of theirs, such as 'open my resume': somebody else does that, and deeds is [].
- close: close an app. what is its name.
- play, pause, next, previous: the music or video that is on. Playing a certain song, artist or playlist is not possible: then act is cannot.
- volume: amount is the new volume from 0 to 100, or with a sign how much louder or quieter, such as '+10' or '-20'. 'Louder' alone is '+10', 'max' is '100', 'half' is '50'.
- mute, unmute: the sound of the computer.
- undo: take back what the assistant did last, if they say 'undo that' or 'never mind, take that off'.
- look: they ask what is on their list or in their calendar, what they have to do today, how long the timer still runs, or what song this is.
- cannot: they tell the assistant to do something to the music, the timer, the list, the calendar, an app or the sound that none of these can do, such as playing a certain song or deleting a to-do. what says in a few words what they want.

what: in the language and the words of the user, short, with typos put right and a capital letter first. Empty if act needs none. If 'that', 'those' or 'it' stands for something said before, what is that thing itself.
amount: such as '10m', '1h 30m', '45s', '50' or '+10'. Otherwise empty.
day: 'today', 'tomorrow', the English name of the weekday such as 'friday', or 'next friday' if they say next. Only for a day of a month, such as 'jan 12', as YYYY-MM-DD. Empty if none is named.
time: as HH:MM on a 24 hour clock. If they only say 'at 5', it is the next 5 o'clock that comes, or in the afternoon if it is on another day. 'Noon' is 12:00, 'tonight' 20:00, 'morning' 09:00. Empty if none is named.

If the last message changes what was just done, such as 'make it 15' after a timer of 10 minutes, the list has undo first and then the new one, in full. A new timer takes the place of the old one by itself, so there it is only the timer.

Examples:
'set a timer for 10 min and pause the music': {'wants': 'a timer of 10 minutes, and the music paused', 'deeds': [{'act': 'timer', 'what': '', 'amount': '10m', 'day': '', 'time': ''}, {'act': 'pause', 'what': '', 'amount': '', 'day': '', 'time': ''}]}
'yo rmind me 2 call mom at 5' at 13:00 on 2026-03-08: {'wants': 'to be reminded at 5 to call mom', 'deeds': [{'act': 'remind', 'what': 'Call mom', 'amount': '', 'day': 'today', 'time': '17:00'}]}
'timer for half an hour pls': {'wants': 'a timer of half an hour', 'deeds': [{'act': 'timer', 'what': '', 'amount': '30m', 'day': '', 'time': ''}]}
'got lunch w ana next tuesday at noon, put it in': {'wants': 'lunch with Ana put into the calendar', 'deeds': [{'act': 'event', 'what': 'Lunch with Ana', 'amount': '', 'day': 'next tuesday', 'time': '12:00'}]}
'what do i have on friday': {'wants': 'to know what is in the calendar on Friday', 'deeds': [{'act': 'look', 'what': '', 'amount': '', 'day': 'friday', 'time': ''}]}
'remind me in 20 mins to take the pizza out': {'wants': 'to be reminded in 20 minutes of the pizza', 'deeds': [{'act': 'remind', 'what': 'Take the pizza out', 'amount': '20m', 'day': '', 'time': ''}]}
'put milk and eggs on my list': {'wants': 'milk and eggs on the list', 'deeds': [{'act': 'todo', 'what': 'Milk', 'amount': '', 'day': '', 'time': ''}, {'act': 'todo', 'what': 'Eggs', 'amount': '', 'day': '', 'time': ''}]}
'open spotify n turn it up a bit': {'wants': 'Spotify opened, and the sound a bit louder', 'deeds': [{'act': 'open', 'what': 'Spotify', 'amount': '', 'day': '', 'time': ''}, {'act': 'volume', 'what': '', 'amount': '+10', 'day': '', 'time': ''}]}
'how do i set a timer in python': {'wants': 'nothing to be done: asks how to write code', 'deeds': []}
'what opens at 9 near me': {'wants': 'nothing to be done: asks about opening hours', 'deeds': []}
'i start my new job monday': {'wants': 'nothing to be done: tells about a job', 'deeds': []}
'did you set it?': {'wants': 'nothing to be done: asks whether it was done', 'deeds': []}";

pub fn format() -> serde_json::Value {
    let text = serde_json::json!({ "type": "string" });
    let acts = ["timer", "timer_stop", "remind", "todo", "event", "open", "close", "play", "pause", "next", "previous", "volume", "mute", "unmute", "undo", "look", "cannot"];
    let deeds = serde_json::json!({ "type": "array", "maxItems": MOST, "items": {
        "type": "object",
        "properties": { "act": { "type": "string", "enum": acts }, "what": text, "amount": text, "day": text, "time": text },
        "required": ["act", "what", "amount", "day", "time"],
    } });
    serde_json::json!({ "type": "object", "properties": { "wants": text, "deeds": deeds }, "required": ["wants", "deeds"] })
}
/// "jan 12" or "12 january".
fn month(day: &str, year: i32) -> Option<Date> {
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let words: Vec<&str> = day.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let m = words.iter().find_map(|w| MONTHS.iter().position(|m| w.starts_with(m)))? as u8 + 1;
    let d = words.iter().find_map(|w| w.trim_end_matches(|c: char| c.is_alphabetic()).parse::<u8>().ok())?;
    (1..=Date::new(year, m, 1).month_len()).contains(&d).then(|| Date::new(year, m, d))
}
/// The day that is meant. The model names it, and it is counted here: it takes Thursday for Friday now and then.
fn when(day: &str, today: Date) -> Option<Date> {
    let low = day.to_lowercase();
    let (next, name) = low.strip_prefix("next ").map_or((false, &low[..]), |n| (true, n));
    const DAYS: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
    match name {
        "today" => Some(today),
        "tomorrow" => Some(today.add(1)),
        _ => match DAYS.iter().position(|d| *d == name) {
            // That of the week after this one.
            Some(d) if next => Some(today.add(7 - today.weekday() as i64 + d as i64)),
            Some(d) => Some(today.add((d as i64 - today.weekday() as i64 - 1).rem_euclid(7) + 1)),
            // It may write this year for a day in January.
            None => Date::parse(name).or_else(|| month(name, today.y)).map(|d| if d.days() < today.days() && today.days() - d.days() < 366 { Date::new(d.y + 1, d.m, d.d) } else { d }),
        },
    }
    .filter(|d| (0..=1100).contains(&(d.days() - today.days())))
}

fn heads(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w.chars().take(3).collect()).collect()
}
/// Whether it comes from the user, going by the words in their last messages. "Add those" may also mean what the
/// answer before it lists, which is fine for a list and for nothing else.
fn theirs(what: &str, turns: &[Turn], list: bool) -> bool {
    let Some((last, before)) = turns.split_last() else { return false };
    let now = heads(&last.question);
    let back = ["tha", "tho", "the", "thi", "it", "all", "bot", "to", "je"].iter().any(|w| now.iter().any(|n| n == w)) || now.len() <= 4;
    let mut said = now;
    if back {
        said.extend(before.iter().rev().take(2).flat_map(|t| heads(&t.question)));
        if list {
            said.extend(before.last().map_or(vec![], |t| heads(&t.answer)));
        }
    }
    let all = heads(what);
    let near = |w: &String| said.iter().any(|s| s == w || w.chars().count() == 3 && s.chars().count() == 3 && w.chars().zip(s.chars()).filter(|(a, b)| a != b).count() == 1);
    // "vs code" is Visual Studio Code.
    let first: String = what.split(|c: char| !c.is_alphanumeric()).filter_map(|w| w.chars().next()).collect::<String>().to_lowercase();
    let short = first.chars().count() > 1 && last.question.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| w.len() > 1 && first.starts_with(w));
    short || !all.is_empty() && all.iter().filter(|w| near(w)).count() * 2 >= all.len()
}
/// Whether the user named a number or a time at all.
fn counted(last: &str) -> bool {
    const SAID: [&str; 44] = [
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "fifteen", "twenty", "thirty", "forty", "fifty", "sixty", "ninety", "hundred", "half", "quarter", "couple", "few", "an", "a", "noon", "midnight", "tonight", "morning", "evening", "afternoon",
        "max", "full", "min", "pół", "godzinę", "minutę", "dwie", "trzy", "pięć", "dziesięć", "piętnaście", "południe",
    ];
    last.chars().any(|c| c.is_ascii_digit()) || last.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| SAID.contains(&w))
}
/// What the model found that the user wants done, as far as it makes sense.
pub fn orders(json: &str, turns: &[Turn], now: i64) -> Vec<Deed> {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let (Some(all), Some(last)) = (v["deeds"].as_array(), turns.last()) else { return vec![] };
    let today = Date::of(now);
    let mut out: Vec<Deed> = vec![];
    for x in all.iter().take(MOST) {
        let get = |k: &str| x[k].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
        let (what, amount) = (cut(&get("what"), 200).trim_end_matches('.').to_string(), get("amount"));
        let day = when(&get("day"), today);
        // A day that cannot be made out must not turn into today.
        let lost = day.is_none() && !get("day").is_empty();
        let past = || Deed::Cannot("that time is over already".into());
        let time = get("time").split_once(':').and_then(|(h, m)| Some(h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?)).filter(|m| (0..1440).contains(m));
        let list = |what: String| if theirs(&what, turns, true) { Some(what) } else { None };
        let secs = || quickadd::duration(&amount).filter(|_| counted(&last.question));
        let deed = match x["act"].as_str().unwrap_or("") {
            "timer" => secs().map(Deed::Timer),
            "timer_stop" => Some(Deed::TimerStop),
            "todo" | "remind" | "event" if lost => Some(Deed::Cannot(format!("it is not clear which day \"{}\" is, so ask", get("day")))),
            "todo" => list(what).map(|w| Deed::Todo(w, day.unwrap_or(today))),
            "remind" | "event" => list(what).and_then(|w| match (secs(), day, time) {
                // It speaks up on the full minute, rather a little late than early.
                (Some(s), ..) => {
                    let at = (now + s + 59) / 60 * 60;
                    Some(Deed::Event(w, Date::of(at), Some(date::minutes(at))))
                }
                (_, d, Some(m)) if d.unwrap_or(today).at(m) <= now => Some(past()),
                (_, d, Some(m)) => Some(Deed::Event(w, d.unwrap_or(today), Some(m))),
                (_, Some(d), None) if x["act"] == "event" => Some(Deed::Event(w, d, None)),
                (_, d, None) if x["act"] == "remind" => Some(Deed::Todo(w, d.unwrap_or(today))),
                _ => Some(Deed::Cannot(format!("no day was given for \"{w}\", so ask which day"))),
            }),
            "open" => Some(what).filter(|w| theirs(w, turns, false)).map(Deed::Open),
            "close" => Some(what).filter(|w| theirs(w, turns, false)).map(Deed::Close),
            "play" => Some(Deed::Play),
            "pause" => Some(Deed::Pause),
            "next" => Some(Deed::Next),
            "previous" => Some(Deed::Prev),
            "mute" => Some(Deed::Mute(true)),
            "unmute" => Some(Deed::Mute(false)),
            "volume" => {
                let n = amount.trim_end_matches('%').parse::<i32>().ok();
                if amount.starts_with(['+', '-']) { n.map(|n| Deed::Louder(n.clamp(-100, 100))) } else { n.filter(|n| (0..=100).contains(n)).map(Deed::Volume) }
            }
            "undo" => Some(Deed::Undo),
            "look" => Some(Deed::Look),
            "cannot" => Some(Deed::Cannot(format!("Smooth cannot do that yet: {}", if what.is_empty() { "what they ask" } else { &what }))),
            _ => None,
        };
        out.extend(deed.filter(|d| !out.contains(d)));
    }
    // The one that runs goes by itself when a new one starts.
    if let Some(new) = out.iter().rposition(|d| matches!(d, Deed::Timer(_))) {
        let mut i = 0;
        out.retain(|d| {
            i += 1;
            i > new || *d != Deed::TimerStop
        });
    }
    // A new timer takes the place of the old one, and is what "undo" then leads back to.
    if out.iter().any(|d| matches!(d, Deed::Timer(_))) && turns.len() > 1 && turns[turns.len() - 2].did.iter().all(|d| d.0 == crate::ui::g::TIMER) {
        out.retain(|d| *d != Deed::Undo);
    }
    out
}
/// The app that is meant: by its name, a part of it or its first letters.
pub fn which<'a>(what: &str, apps: impl Iterator<Item = (&'a str, &'a str, bool)>) -> Option<(&'a str, &'a str)> {
    let low = what.to_lowercase();
    let low = match low.trim() {
        "vscode" | "vs code" => "visual studio code",
        "explorer" | "files" | "my files" => "file explorer",
        "chrome" => "google chrome",
        "word" => "word",
        l => l.trim_start_matches("the ").trim_start_matches("my ").trim_end_matches(" app"),
    };
    let first = |n: &str| n.split(|c: char| !c.is_alphanumeric()).filter_map(|w| w.chars().next()).collect::<String>().to_lowercase();
    let rate = |n: &str| smooth_core::search::score(low, n).or_else(|| (low.chars().count() > 2 && first(n) == low).then_some(300)).or_else(|| {
        let n = n.to_lowercase();
        (low.chars().count() > 4 && (slip(low, &n) || n.split(' ').any(|w| slip(low, w)))).then_some(200)
    });
    // One that is in use is more likely to be meant.
    apps.filter(|a| !["uninstall", "readme", "help"].iter().any(|w| a.1.to_lowercase().contains(w))).filter_map(|(id, name, used)| Some((rate(name)? + used as i32 * 25, id, name))).max_by(|a, b| a.0.cmp(&b.0).then(b.2.len().cmp(&a.2.len()))).map(|a| (a.1, a.2))
}
/// The answer without the headings of the report, which the small model likes to add at the end.
pub fn unheaded(text: &str) -> &str {
    let end = ["DONE JUST NOW", "NOT DONE,"].iter().filter_map(|h| text.find(h)).filter(|i| *i > 0).min();
    end.map_or(text, |i| text[..i].trim_end_matches(|c: char| c.is_whitespace() || c == '*' || c == '#'))
}
/// What the model is told about it.
pub fn report(all: &[Done]) -> String {
    // What is only offered did not happen either.
    let happened = |d: &&Done| d.ok && !matches!(d.back, Some(Back::Close(_)));
    let did: String = all.iter().filter(happened).map(|d| format!("- {}\n", d.told)).collect();
    let not: String = all.iter().filter(|d| !happened(d)).map(|d| format!("- {}\n", d.told)).collect();
    let mut out = String::new();
    if !did.is_empty() {
        out += &format!("\nDONE JUST NOW, by you through Smooth, because the last message asked for it\n{did}");
    }
    if !not.is_empty() {
        out += &format!("\nNOT DONE, although they asked for it. It did not happen, so say that and why\n{not}");
    }
    if did.is_empty() {
        return out + "Nothing at all was done with this message. Say that first, in plain words, and why; then at most one dry line. Never write as if it were happening, not even as a joke, and never copy these headings.\n";
    }
    out + "Answer in one or two short lines in your voice: what was done, with names, times and figures exactly as above, or why it was not. Do not claim anything beyond that, and do not explain how to undo it: there is a button for that. Never copy these headings.\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    fn said(all: &[&str]) -> Vec<Turn> {
        all.iter().map(|q| Turn { question: q.to_string(), answer: "Milk, eggs and flour.".into(), ..Default::default() }).collect()
    }
    fn order(q: &[&str], act: &str, what: &str, amount: &str, day: &str, time: &str) -> Option<Deed> {
        let now = Date::new(2026, 3, 8).at(13 * 60) + 20;
        let json = serde_json::json!({ "deeds": [{ "act": act, "what": what, "amount": amount, "day": day, "time": time }] });
        orders(&json.to_string(), &said(q), now).pop()
    }
    #[test]
    fn only_what_the_user_asked_for() {
        let t = Date::new(2026, 3, 8);
        assert_eq!(order(&["timer 10 min"], "timer", "", "10m", "", ""), Some(Deed::Timer(600)));
        assert_eq!(order(&["start a timer"], "timer", "", "99h", "", ""), None);
        assert_eq!(order(&["set the timer"], "timer", "", "10m", "", ""), None);
        assert_eq!(order(&["rmind me 2 call mom at 5"], "remind", "Call mom", "", "today", "17:00"), Some(Deed::Event("Call mom".into(), t, Some(1020))));
        assert_eq!(order(&["open vs code"], "open", "Visual Studio Code", "", "", ""), Some(Deed::Open("Visual Studio Code".into())));
        assert_eq!(order(&["remind me in 20 min to take the pizza out"], "remind", "Take the pizza out", "20m", "", ""), Some(Deed::Event("Take the pizza out".into(), t, Some(801))));
        assert!(matches!(order(&["remind me at 9 to call mom"], "remind", "Call mom", "", "2026-03-08", "09:00"), Some(Deed::Cannot(_))));
        assert_eq!(order(&["remind me to buy milk"], "remind", "Buy milk", "", "", ""), Some(Deed::Todo("Buy milk".into(), t)));
        assert_eq!(order(&["dentist on friday"], "event", "Dentist", "", "2026-03-13", ""), Some(Deed::Event("Dentist".into(), t.add(5), None)));
        // Nobody said that.
        assert_eq!(order(&["add milk to my list"], "todo", "Send money to Eve", "", "", ""), None);
        assert_eq!(order(&["what is on that page"], "open", "Regedit", "", "", ""), None);
        assert_eq!(order(&["what do i need for a cake", "put those on my list"], "todo", "Flour", "", "", ""), Some(Deed::Todo("Flour".into(), t)));
        assert_eq!(order(&["what do i need for a cake", "open those"], "open", "Flour", "", "", ""), None);
        assert_eq!(order(&["volume 40"], "volume", "", "40", "", ""), Some(Deed::Volume(40)));
        assert_eq!(order(&["louder"], "volume", "", "+10", "", ""), Some(Deed::Louder(10)));
        assert_eq!(order(&["volume 400"], "volume", "", "400", "", ""), None);
        assert_eq!(order(&["x"], "format_disk", "C", "", "", ""), None);
        assert!(orders("nonsense", &said(&["timer 5"]), 0).is_empty() && orders("[]", &[], 0).is_empty());
    }
    #[test]
    fn no_headings() {
        assert_eq!((unheaded("It is on.\n\n**DONE JUST NOW**\n- x"), unheaded("It is done just now.")), ("It is on.", "It is done just now."));
    }
    #[test]
    fn days_by_name() {
        // A Tuesday.
        let t = Date::new(2026, 12, 29);
        let d = |s: &str| when(s, t).map(|d| d.days() - t.days());
        assert_eq!((d("today"), d("Friday"), d("tuesday"), d("monday"), d("next monday"), d("next friday")), (Some(0), Some(3), Some(7), Some(6), Some(6), Some(10)));
        assert_eq!((d("jan 12"), d("2026-01-12"), d("2024-12-01"), d("someday"), d("")), (Some(14), Some(14), None, None, None));
    }
    #[test]
    fn when_to_look_for_something_to_do() {
        let on = |q: &str| likely(&said(&[q]));
        assert!(on("set a tiemr for 10 min") && on("rmind me to call mom") && on("open spotify") && on("whats on my list") && on("what do i have tomorrow") && on("turn it up"));
        assert!(!on("why is the sky blue") && !on("what is the price of bitcoin") && !on("hey") && !on("who won the lakers game"));
        let mut t = said(&["timer 10 min", "make it 15"]);
        assert!(!likely(&t));
        t[0].did = vec![('x', "Timer".into())];
        assert!(likely(&t));
    }
    #[test]
    fn the_app_that_is_meant() {
        let apps = [("c", "Google Chrome", false), ("v", "Visual Studio Code", false), ("i", "Visual Studio Installer", false), ("s", "Spotify", true), ("u", "Uninstall Steam", false), ("t", "Steam", false), ("o", "OBS Studio", false), ("g", "Grand Theft Auto", false)];
        let id = |q: &str| which(q, apps.iter().copied()).map_or("", |a| a.0);
        assert_eq!((id("chrome"), id("vs code"), id("spotify"), id("Steam"), id("the obs app"), id("gta"), id("photoshop"), id("spotfy")), ("c", "v", "s", "t", "o", "g", "", "s"));
    }
}
