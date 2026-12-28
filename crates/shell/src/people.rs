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
    has(goal, &["then", "also", "another", "both", "each", "every", "everyone", "all", "keep", "talk", "conversation", "answer", "wait", "messages", "msgs", "twice", "two", "three", "times", "again", "more", "potem", "też"])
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
pub fn known(name: &str, said: &str) -> bool {
    !named(name, said).is_empty()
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
        assert!(dictated("See you at 8!", "tell robin see you at 8") && !dictated("see you", "tell robin hi"));
    }
}
