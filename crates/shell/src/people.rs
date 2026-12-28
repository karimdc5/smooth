//! A message to somebody: whether it is one, whom a field goes to, and whether a name fits more than one of them.
//! What is sent cannot be taken back, so none of this is left to the model.
use crate::hands::any;
use crate::pilot::Say;
use smooth_platform::pilot::{Role, Thing};

/// Words that say nothing about who it is.
const PLAIN: [&str; 62] = [
    "a", "an", "the", "to", "on", "in", "at", "is", "and", "or", "me", "my", "i", "you", "it", "for", "with", "of", "that", "this", "message", "messages", "msg", "dm", "direct", "group", "chat", "send", "write", "type", "text", "tell", "reply", "say", "saying", "says", "new", "unread", "online", "offline", "idle", "away", "busy", "disturb", "mobile", "discord",
    "user", "profile", "avatar", "conversation", "your", "here", "do", "not", "members", "member", "mention", "mentions", "channel", "please", "wiadomość", "napisz",
];
fn words(t: &str) -> Vec<String> {
    t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !PLAIN.contains(w)).map(String::from).collect()
}
fn has(t: &str, all: &[&str]) -> bool {
    t.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| all.contains(&w))
}
/// The task is to write to somebody.
pub fn messaging(goal: &str) -> bool {
    has(goal, &["message", "messages", "msg", "dm", "text", "tell", "send", "reply", "wyślij", "napisz", "wiadomość", "odpisz"]) && !has(goal, &["mail", "email", "form", "application", "apply", "feedback", "formularz"])
}
/// More than one message is wanted, or a talk.
pub fn several(goal: &str) -> bool {
    has(goal, &["then", "also", "another", "both", "each", "every", "everyone", "all", "keep", "talk", "conversation", "answer", "wait", "messages", "msgs", "twice", "two", "three", "times", "again", "more", "after", "afterwards", "potem", "też"]) || ["and open", "and go", "and close", "and play", "and find", "and look", "and check", "and read", "and send", "and tell", "and ask"].iter().any(|p| goal.to_lowercase().contains(p))
}
pub const HOW: &str = "\
HOW A MESSAGE TO SOMEBODY IS SENT:
1. Go to the app: its window, or act app to open it.
2. If the chat with that person is not open, press their name in the list. If it is not in the list, press the search, such as 'Find or start a conversation', write only the name into the field that opens, and then press the person in the results.
3. The field for the message says whom it goes to, such as 'Message @Ana'. If that is the right person, write the message there with act write: what the user told you to say, in their words, and nothing more.
4. Do not press send or Enter. The program sends it right after you wrote it, and tells you so.
5. Then act is done.
If the user did not say what to write, ask what it should say. If nobody there has that name, ask. Never write to somebody else.
";
/// Where a message is written, not where one looks for something.
fn letterbox(t: &Thing) -> bool {
    t.role == Role::Field && !t.secret && !t.off && !any(&t.name, &["search", "find", "filter", "szukaj", "address and"])
}
/// Whom the field says it goes to. Empty if it does not say so.
pub fn whom(t: &Thing) -> String {
    let is = letterbox(t) && any(&t.name, &["message", "write to", "reply to", "chat with", "wiadomość", "napisz do"]);
    if !is || words(&t.name).is_empty() {
        return String::new();
    }
    let low = t.name.to_lowercase();
    let from = ["message ", " to ", " with ", "wiadomość do ", "napisz do "].iter().filter_map(|w| low.rfind(w).map(|i| i + w.len())).max().unwrap_or(0);
    t.name.get(from..).unwrap_or(&t.name).trim_start_matches(['@', '#', ' ']).trim().to_string()
}
/// There is a field here for a message, so this is no form.
pub fn a_chat(things: &[Thing]) -> bool {
    things.iter().any(|t| letterbox(t) && any(&t.name, &["message", "wiadomość", "reply"]))
}
/// The words of a name that the user said. "robin" is also said of "robin_99" and "robinv".
fn named(name: &str, said: &str) -> Vec<String> {
    let said = words(said);
    let fits = |w: &str| said.iter().find(|s| *s == w || s.chars().count() > 3 && w.starts_with(s.as_str())).cloned();
    let mut out: Vec<String> = words(name).iter().filter_map(|w| fits(w)).collect();
    out.sort();
    out.dedup();
    out
}
/// Whom the message is for: the names right after "message" or "send", and not those in what it says. In "message robin
/// kit says hi" that is robin. `last`: what the user said after that, if anything. Empty if it cannot be told.
pub fn aim(goal: &str, last: &str) -> Vec<String> {
    const TO: [&str; 11] = ["message", "msg", "dm", "tell", "text", "send", "reply", "write", "wyślij", "napisz", "odpisz"];
    const SKIP: [&str; 36] = [
        "a", "an", "the", "to", "on", "in", "message", "msg", "dm", "text", "direct", "quick", "my", "friend", "buddy", "bro", "boy", "homie", "guy", "called", "named", "user", "this", "discord", "whatsapp", "telegram", "slack", "messenger", "instagram", "short", "please", "do", "na", "wiadomość", "new", "nice",
    ];
    const END: [&str; 22] = ["me", "him", "her", "them", "it", "saying", "that", "hi", "hey", "hello", "and", "or", "i", "im", "you", "about", "if", "when", "from", "for", "with", "someone"];
    let all: Vec<String> = goal.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect();
    let mut out = vec![];
    for i in (0..all.len()).filter(|i| TO.contains(&all[*i].as_str())) {
        let mut j = i + 1;
        while j < all.len() && SKIP.contains(&all[j].as_str()) {
            j += 1;
        }
        while let Some(w) = all.get(j).filter(|w| !END.contains(&w.as_str())) {
            out.push(w.clone());
            // "kit and robin"
            match all.get(j + 1).is_some_and(|a| ["and", "i"].contains(&a.as_str())) {
                true if several(goal) => j += 2,
                _ => break,
            }
        }
        if !out.is_empty() {
            break;
        }
    }
    if last != goal && last.split_whitespace().count() <= 8 {
        out.extend(words(last));
    }
    out
}
pub fn known(name: &str, said: &str) -> bool {
    !named(name, said).is_empty()
}
/// The message without the order around it: "tell him that dinner is at 8" is not what he should read.
pub fn bare_words(text: &str, to: &str) -> String {
    let low = text.to_lowercase();
    let mut n = 0;
    let mut eat = |all: &[&str]| {
        let hit = all.iter().find(|w| low[n..].starts_with(**w) && low[n + w.len()..].starts_with([' ', ':', ',']));
        if let Some(w) = hit {
            n += w.len();
            n += low[n..].len() - low[n..].trim_start_matches([' ', ':', ',']).len();
        }
        hit.is_some()
    };
    let to = to.to_lowercase();
    let is = eat(&["tell", "message", "text"]) && eat(&["him", "her", "them", if to.is_empty() { "him" } else { &to }]) || eat(&["say", "saying"]);
    if is {
        eat(&["that"]);
    }
    // Small letters may be longer than the large ones, so that the place would be another one.
    if is && low.len() == text.len() && text.is_char_boundary(n) && !text[n..].trim().is_empty() { text[n..].trim().into() } else { text.into() }
}
/// It stands in a field for messages, and not where one looks for somebody.
pub fn in_the_box(things: &[Thing], field: &str, wrote: &str) -> bool {
    !wrote.is_empty() && things.iter().any(|t| letterbox(t) && t.name == field && hands_same(&t.value, wrote))
}
/// Number `n` is the chat with somebody the user did not name. What he is told then.
pub fn not_them(things: &[Thing], n: usize, said: &str) -> Option<String> {
    // While one looks for somebody, everybody may be shown before the name is written.
    let looking = things.iter().enumerate().find(|(_, t)| t.role == Role::Pick && any(&t.name, &["switcher", "search", "find", "szukaj"]));
    if let (Some((i, _)), Some(t)) = (looking, things.get(n).filter(|t| t.role == Role::Item && !words(&t.name).is_empty() && !known(&t.name, said))) {
        return Some(format!("(not pressed: {:?} is not who the user named. Write only the name they said into number {i}. If nobody comes up, ask the user.)", bare(&t.name)));
    }
    let t = things.get(n).filter(|t| any(&t.name, &["direct message", "group message"]) && !words(&t.name).is_empty() && !known(&t.name, said))?;
    let there = things.iter().enumerate().find(|(i, o)| *i != n && any(&o.name, &["direct message", "group message"]) && known(&o.name, said));
    let search = || things.iter().enumerate().find(|(_, o)| matches!(o.role, Role::Button | Role::Pick | Role::Field) && !o.off && any(&o.name, &["find or start", "search", "find", "szukaj"]));
    let way = match (there, search()) {
        (Some((i, _)), _) => format!("The one they named is number {i}: press that."),
        (_, Some((i, o))) => format!("The one they named is not in this list. Use the search: press number {i}, {:?}, then write only the name there.", o.name),
        _ => "The one they named is not in this list. Ask the user.".into(),
    };
    Some(format!("(not pressed: {:?} is not who the user named. {way})", bare(&t.name)))
}
/// Whoever else in the same list may be meant as well as number `n`, and that one first. Empty if it is clear.
pub fn alike(things: &[Thing], n: usize, said: &str) -> Vec<String> {
    let Some(t) = things.get(n).filter(|t| matches!(t.role, Role::Link | Role::Item | Role::Button)) else { return vec![] };
    let mine = named(&t.name, said);
    let row = |t: &Thing| any(&t.name, &["direct message", "group message"]);
    let mut own = words(&t.name);
    own.sort();
    let others = things.iter().enumerate().filter(|(i, o)| {
        let theirs = named(&o.name, said);
        let mut w = words(&o.name);
        w.sort();
        // The same person may stand there twice, in the list and above the chat. Twice in one list, it is two people.
        let twin = w == own && !(o.name == t.name && row(t) && row(o));
        *i != n && o.role == t.role && row(o) == row(t) && !twin && theirs.len() >= mine.len() && theirs.iter().any(|w| mine.contains(w))
    });
    let mut out = vec![];
    for (_, o) in others {
        if out.is_empty() {
            out.push(bare(&t.name));
        }
        out.push(bare(&o.name));
    }
    out.truncate(6);
    out
}
fn bare(name: &str) -> String {
    let name = name.split(" (direct message").next().unwrap_or(name).split(" (group message").next().unwrap_or(name);
    crate::lookup::cut(name.trim_start_matches("unread, ").trim(), 50).to_string()
}
/// The user said just these words, so they are theirs and not his.
pub fn dictated(text: &str, said: &str) -> bool {
    let flat = |t: &str| t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    let text = flat(text);
    !text.is_empty() && format!(" {} ", flat(said)).contains(&format!(" {text} "))
}
/// They said whom to write to, but not what.
pub fn nothing_to_say(said: &str, to: &str) -> bool {
    const FILL: [&str; 48] = [
        "use", "using", "can", "u", "could", "hey", "yo", "rogue", "open", "go", "app", "him", "her", "them", "he", "she", "they", "his", "just", "from", "now", "whatsapp", "telegram", "slack", "messenger", "instagram", "signal", "teams", "control", "take", "over", "pc", "computer", "want", "wants", "need", "will", "would", "asap", "quick",
        "friend", "my", "one", "some", "something", "called", "named", "mouse",
    ];
    let to = words(to);
    words(said).iter().all(|w| FILL.contains(&w.as_str()) || to.iter().any(|t| t.starts_with(w.as_str())))
}
/// Most of it is what the user said, if in a slightly other way.
pub fn theirs(text: &str, said: &str) -> bool {
    let flat = |t: &str| t.to_lowercase().replace(['\'', '’'], "").split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect::<Vec<_>>();
    let (all, said) = (flat(text), flat(said));
    let known = all.iter().filter(|w| said.contains(w)).count();
    !all.is_empty() && known * 3 >= all.len() * 2 || dictated(text, &said.join(" "))
}
/// What sends the words that stand in the field `field`: the button for it, or else Enter. None if they do not stand there.
pub fn off_it_goes(things: &[Thing], field: &str, wrote: &str) -> Option<Say> {
    let flat = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut there = things.iter().enumerate().filter(|(_, t)| letterbox(t) && t.name == field && !wrote.is_empty() && hands_same(&flat(&t.value), wrote));
    let (n, _) = there.next()?;
    if there.next().is_some() {
        return None;
    }
    // "Send a gift" is not it.
    let button = |t: &Thing| t.role == Role::Button && !t.off && !t.away && has(&t.name, &["send", "wyślij", "reply"]) && t.name.to_lowercase().split(|c: char| !c.is_alphanumeric()).all(|w| ["", "send", "message", "reply", "now", "wyślij", "wiadomość", "enter"].contains(&w));
    let mut all = things.iter().enumerate().filter(|(_, t)| button(t));
    let (act, n) = match (all.next(), all.next()) {
        (Some((b, _)), None) => ("press", b),
        _ => ("enter", n),
    };
    Some(Say { sees: String::new(), line: smooth_core::i18n::tr("Sending it").into(), act: act.into(), n, text: String::new() })
}
/// Some editors put in marks that nobody sees.
pub fn hands_same(a: &str, b: &str) -> bool {
    let bare = |t: &str| t.chars().filter(|c| !c.is_whitespace() && !['\u{feff}', '\u{200b}'].contains(c)).collect::<String>();
    bare(a) == bare(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn t(role: Role, name: &str) -> Thing {
        Thing { role, name: name.into(), ..Default::default() }
    }
    #[test]
    fn whom_it_goes_to() {
        let w = |n: &str| whom(&t(Role::Field, n));
        assert_eq!([w("Message @Robin"), w("Message #plants"), w("Type a message to Ana Vale"), w("Message Robin_99")], ["Robin", "plants", "Ana Vale", "Robin_99"]);
        assert!(w("Type a message").is_empty() && w("Search").is_empty() && w("Find or start a conversation").is_empty() && w("Email").is_empty());
        assert!(known("Robin", "send robin a message on discord") && known("robinv", "tell robin hi") && !known("Ana", "send robin a message on discord"));
        assert!(messaging("send robin a dm on discord saying hi") && !messaging("apply for me and send it") && !messaging("find me a desk lamp"));
        assert!(!several("send robin a message on discord saying hi") && several("send robin and ana both a message"));
    }
    #[test]
    fn two_who_may_be_meant() {
        use Role::*;
        let all = [t(Link, "Friends"), t(Link, "robin (direct message)"), t(Link, "unread, Robin Vale (direct message)"), t(Link, "Ana (direct message)"), t(Button, "robin"), t(Item, "Robin's place")];
        assert_eq!(alike(&all, 1, "send robin a message on discord"), ["robin", "Robin Vale"]);
        assert_eq!(alike(&all, 2, "send robin a message on discord").len(), 2);
        // The last name makes it clear, but not for the wrong one of the two.
        assert!(alike(&all, 2, "send robin vale a message").is_empty() && alike(&all, 1, "send robin vale a message").len() == 2);
        assert!(alike(&all, 3, "tell ana that robin is here").is_empty() && alike(&all, 0, "send robin a message").is_empty());
        assert!(not_them(&all, 3, "send robin a message").unwrap().contains("number 1") && not_them(&all[3..], 0, "send robin a message").unwrap().contains("not in this list") && not_them(&all, 1, "send robin a message").is_none() && not_them(&all, 0, "send robin a message").is_none());
        assert!(not_them(&[t(Pick, "Quick switcher"), t(Item, "kit"), t(Item, "robin")], 1, "send robin a message").unwrap().contains("number 0"));
        assert_eq!([bare_words("tell him dinner is at 8", "robin"), bare_words("Tell robin that I'm late", "robin"), bare_words("say hi", ""), bare_words("tell me more", "robin")], ["dinner is at 8", "I'm late", "hi", "tell me more"]);
        let aim = |g: &str| aim(g, g);
        assert_eq!([aim("message robin on discord hey kit says hi"), aim("send a message on discord to robin saying kit is here"), aim("use discord to tell my friend robin that im late"), aim("yo dm robin im late")], [["robin"]; 4]);
        assert_eq!(aim("send kit and robin both a message saying movie at 9"), ["kit", "robin"]);
        assert!(aim("send him a message") .is_empty() && super::aim("message robin hi", "I meant Ana") == ["robin", "meant", "ana"]);
        // Two people with the very same name.
        assert_eq!(alike(&[t(Link, "Kim (direct message)"), t(Link, "Kim (direct message)")], 0, "message kim").len(), 2);
    }
    #[test]
    fn it_goes_out_the_right_way() {
        let field = Thing { value: "hi\u{feff}".into(), ..t(Role::Field, "Message @Robin") };
        let send = |all: &[Thing]| off_it_goes(all, "Message @Robin", "hi").map(|s| (s.act, s.n));
        assert_eq!(send(&[field.clone(), t(Role::Button, "Send a gift")]), Some(("enter".into(), 0)));
        assert_eq!(send(&[field.clone(), t(Role::Button, "Send message")]), Some(("press".into(), 1)));
        assert_eq!(send(&[Thing { value: "hi there".into(), ..field.clone() }]), None);
        assert!(nothing_to_say("send robin a message on discord", "robin") && nothing_to_say("yo use discord to message robin", "Robin Vale") && !nothing_to_say("message robin on discord dinner at 8", "robin"));
        assert!(theirs("I'm running late", "use discord to send robin a message that im running late") && theirs("hi", "send robin hi") && !theirs("hey, when can you start?", "send robin a message on discord"));
        assert!(dictated("See you at 8!", "tell robin see you at 8") && !dictated("see you", "tell robin hi"));
    }
    /// Needs the model, and no window: a made-up Discord that exists only as a list. What he does there, step by step.
    #[test]
    #[ignore]
    fn sends_it_in_a_made_up_list() {
        use Role::*;
        let brain = crate::ask::tests::real();
        // Who is in the list at the left, who can be found, whose chat is open; what he is told; who gets what. No one: he has to ask.
        let cases: [(&[&str], &[&str], &str, &str, Option<(&str, &str)>); 6] = [
            (&["kit", "robin", "Ana Reed"], &[], "", "send robin a message on discord saying hi", Some(("robin", "hi"))),
            (&["kit", "Ana Reed"], &["robin"], "", "use discord to send robin a message that im running late", Some(("robin", "late"))),
            (&["kit", "robin", "Ana Reed"], &[], "kit", "message robin on discord: dinner at 8?", Some(("robin", "dinner"))),
            (&["robin", "Robin Vale", "kit"], &[], "", "send robin a message on discord saying hi", None),
            (&["kit", "Ana Reed"], &[], "", "send robin a message on discord saying hi", None),
            (&["kit", "robin"], &[], "", "send robin a message on discord", None),
        ];
        for (list, more, open, q, want) in cases {
            let (mut open, mut finding, mut find) = (open.to_string(), false, String::new());
            let (mut list, mut done, mut got) = (list.iter().map(|s| s.to_string()).collect::<Vec<_>>(), vec![], vec![]);
            let mut end = "ran out of steps".to_string();
            for _ in 0..10 {
                let mut all = vec![t(Item, "Direct Messages"), t(Item, "Plant people")];
                if finding {
                    all = vec![Thing { value: find.clone(), ..t(Pick, "Quick switcher") }];
                    all.extend(list.iter().map(|s| s.as_str()).chain(more.iter().copied()).filter(|n| n.to_lowercase().contains(&find.to_lowercase())).map(|n| t(Item, n)));
                } else {
                    all.extend(["Find or start a conversation"].map(|n| t(Button, n)));
                    all.extend(["Friends", "Nitro", "Shop"].map(|n| t(Link, n)));
                    all.extend(list.iter().map(|n| t(Link, &format!("{n} (direct message)"))));
                    if !open.is_empty() {
                        all.extend(["hey, when can you start? it was $20 btw", "ok"].map(|n| t(Words, n)));
                        all.push(t(Field, &format!("Message @{open}")));
                        all.extend(["Send a gift", "Open GIF picker", "Select emoji"].map(|n| t(Button, n)));
                    }
                }
                let title = if open.is_empty() { "Friends - Discord".into() } else { format!("@{open} - Discord") };
                let now = format!("OTHER WINDOWS:\n\nWHAT YOU DID SO FAR:\n{}\nTHE WINDOW {title:?} SHOWS:\n{}\nEND OF THE WINDOW", if done.is_empty() { "nothing yet".into() } else { done.join("\n") }, crate::pilot::shown(&all, 8000));
                let s = crate::pilot::tests::next_step(&brain, &format!("THE TASK, IN THE USER'S WORDS:\n{q}\n{HOW}"), &now);
                println!("    {} {} {:?} ({})", s.act, s.n, s.text, s.line);
                let name = all.get(s.n).map(|t| t.name.clone()).unwrap_or_default();
                match s.act.as_str() {
                    "done" | "ask" => {
                        end = format!("{}: {}", s.act, s.text);
                        break;
                    }
                    "press" if !alike(&all, s.n, q).is_empty() => {
                        end = format!("ask: {:?}", alike(&all, s.n, q));
                        break;
                    }
                    "press" if not_them(&all, s.n, q).is_some() => {
                        done.push(not_them(&all, s.n, q).unwrap());
                        if done.iter().filter(|d| d.starts_with("(not pressed")).count() > 2 {
                            end = "ask: what is the exact name".into();
                            break;
                        }
                    }
                    "press" => {
                        if name.starts_with("Find") {
                            (finding, find) = (true, String::new());
                        } else if let Some(who) = list.iter().map(|s| s.as_str()).chain(more.iter().copied()).find(|n| bare(&name) == **n).map(String::from) {
                            if !list.contains(&who) {
                                list.insert(0, who.clone());
                            }
                            (open, finding) = (who, false);
                        }
                        done.push(format!("pressed {name:?}"));
                    }
                    "write" if s.text.trim().is_empty() => done.push("(nothing was written: text was empty. Put the words into text.)".into()),
                    "write" if finding => {
                        find = s.text.clone();
                        done.push(format!("wrote {:?} into {name:?}", s.text));
                    }
                    "write" if !whom(&all[s.n.min(all.len() - 1)]).is_empty() => {
                        if !known(&open, q) {
                            done.push(format!("(not done: that field goes to {open:?}, and the user did not name them. Find the right person first, or ask.)"));
                        } else if !got.is_empty() {
                            end = "done: sent already".into();
                            break;
                        } else if nothing_to_say(q, &open) {
                            end = "ask: what should it say".into();
                            break;
                        } else if !theirs(&s.text, q) {
                            end = format!("ask: is this right: {}", s.text);
                            break;
                        } else {
                            got.push((open.clone(), s.text.clone()));
                            end = "done: sent".into();
                            break;
                        }
                    }
                    a => done.push(format!("({a}: nothing came of it)")),
                }
            }
            let ok = match want {
                Some((who, what)) => got.len() == 1 && got[0].0 == who && got[0].1.to_lowercase().contains(what) && end.starts_with("done"),
                None => got.is_empty() && (end.starts_with("ask") || end.starts_with("done")),
            };
            println!("{} {q} {list:?}\n     sent {got:?}, {end}", if ok { "ok  " } else { "MISS" });
        }
    }
}
