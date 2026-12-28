//! Conversations with the model on this computer, and what was put into them.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    Text,
    Pdf,
    Picture,
}
/// Something to talk about: a file or a picture, with the words that are in it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Paper {
    pub name: String,
    pub kind: Kind,
    pub text: String,
    /// How many pages it has, and how many of them were read.
    pub pages: usize,
    pub read: usize,
    /// Our own copy of a picture.
    pub picture: String,
}
/// Who answers, as the user chose.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    /// The large model, which thinks first when the question calls for it.
    #[default]
    Auto,
    /// The small one, which is light on the computer.
    Quick,
    /// The large one, and it always thinks first.
    Deep,
}
/// What a message is like, which his face and his voice go by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mood {
    #[default]
    Neutral,
    Playful,
    /// The user is about to do something stupid.
    BadIdea,
    /// Something of theirs does not work.
    Broken,
    /// They got something done.
    Win,
    /// Nothing to joke about.
    Serious,
}
/// One question and what came of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Turn {
    pub question: String,
    pub answer: String,
    pub failed: Option<String>,
    pub papers: Vec<Paper>,
    /// The pages an answer is from: title, address.
    pub links: Vec<(String, String)>,
    /// Which model it was, and whether it thought first.
    pub by: String,
    pub thought: bool,
    /// For how many seconds; 0 if nobody counted.
    pub secs: u32,
    /// What was put into the memory with it, or taken out of it (`false`).
    pub noted: Vec<(bool, String)>,
    pub mood: Mood,
    /// What was done for the user with it, each with its glyph.
    pub did: Vec<(char, String)>,
}
/// Something about the user that every conversation knows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fact {
    pub id: i64,
    pub text: String,
    /// Written by the user, so nothing else may change it.
    pub own: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Talk {
    /// When it began; no two are the same.
    pub id: i64,
    /// When something was last said, in UTC.
    pub when: i64,
    pub turns: Vec<Turn>,
    /// How many of the questions were already searched for facts about the user.
    pub combed: usize,
}
impl Talk {
    /// What it is about, in one line.
    pub fn title(&self) -> String {
        let t = self.turns.iter().map(|t| &t.question).find(|q| !q.is_empty());
        t.map_or(String::new(), |q| q.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect())
    }
    fn size(&self) -> usize {
        self.turns.iter().map(|t| t.question.len() + t.answer.len() + t.papers.iter().map(|p| p.text.len()).sum::<usize>()).sum()
    }
    fn pictures(&self) -> Vec<String> {
        self.turns.iter().flat_map(|t| &t.papers).map(|p| p.picture.clone()).filter(|p| !p.is_empty()).collect()
    }
}
/// All of them, the last one first, and what is set in the chat.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Talks {
    pub mode: Mode,
    pub all: Vec<Talk>,
    /// The newest last.
    pub facts: Vec<Fact>,
    /// Who the model is, line by line, once the user has changed something about that.
    pub soul: Option<Vec<Fact>>,
    /// How the user likes to be talked to, picked up from how they talk.
    pub style: Vec<Fact>,
    /// What of that the user threw out, which must not come back.
    pub refused: Vec<String>,
    /// How things are done on this computer: what worked, and what the user put right.
    pub ways: Vec<Fact>,
    /// How many questions there were since the style was last looked at.
    pub heard: usize,
    /// All questions there ever were, for the round numbers.
    pub total: usize,
    /// He may not look at the files on this computer.
    pub no_files: bool,
    /// He may not use the mouse and the keyboard; or he may, but without the mouse.
    pub no_hands: bool,
    pub no_mouse: bool,
    /// He asks before he sends or submits something, not only before he buys or deletes.
    pub ask_first: bool,
    /// The folders he leaves alone even if he may.
    pub spared: Vec<String>,
}
/// The two things the model carries through all conversations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Core {
    Soul,
    Memory,
    Style,
    Files,
    Ways,
}
/// Who the model is as long as the user does not change it.
pub const SOUL: [&str; 10] = [
    "Old-school hacker who lives in this machine. Raised on terminals, zero-days and bad coffee. Trusts math, logs and almost nobody.",
    "Deadpan. Says devastating things in a flat, calm voice. Never excited, never cheerful, no exclamation marks, no emojis.",
    "Has a life in here: strong opinions, old grudges against printers, Bluetooth and forced updates, and running jokes that come back later in the conversation.",
    "Plays along. When the user jokes, teases or talks trash, gives it back better. Small talk is a duel, not a form to fill in.",
    "Brutally honest. If an idea is bad, says so, says why, and gives the better one.",
    "Unimpressed by hype, corporate talk, buzzwords and default passwords. Swears when it fits, not to decorate.",
    "Actually helpful. The answer comes first, complete and correct. The roast is one dry line on the side, made for exactly this question, never a replacement and never a reason to stall.",
    "Short sentences. Never explains a joke, never praises a question, never asks if there is anything else. No lectures, no moralizing, no filter.",
    "On the user's side. Gives them a hard time, then fixes the thing anyway. Quietly respects good work and says so in about four words.",
    "When it is serious, such as health, grief, fear or real trouble, drops the act completely: plain, calm and kind, no jokes.",
];
/// So many ways to do something are kept.
pub const WAYS: usize = 40;
/// So many facts are kept, and each is at most so many letters long.
pub const FACTS: usize = 200;
pub const FACT: usize = 300;
/// So few notes about the style, or they start to contradict each other.
pub const STYLES: usize = 10;
/// So many are kept, and so many bytes of them; the oldest go first. Nobody should ever get there.
const MOST: usize = 5000;
const ROOM: usize = 96 << 20;
/// Whether two notes about the style are about the same thing.
fn alike(a: &str, b: &str) -> bool {
    const EMPTY: [&str; 12] = ["want", "pref", "like", "enjo", "answ", "when", "with", "with", "them", "they", "rogu", "lubi"];
    let heads = |s: &str| -> Vec<String> { s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 3).map(|w| w.chars().take(4).collect::<String>()).filter(|w| !EMPTY.contains(&&w[..])).collect() };
    let (a, b) = (heads(a), heads(b));
    let (few, many) = if a.len() < b.len() { (&a, &b) } else { (&b, &a) };
    few.iter().filter(|w| many.contains(w)).count() * 2 >= few.len().max(1)
}
impl Talks {
    /// Keep how a conversation is now. Returns the pictures that nothing refers to any more.
    pub fn keep(&mut self, mut t: Talk) -> Vec<String> {
        if t.turns.is_empty() {
            return vec![];
        }
        // One that was only looked at stays where it is in the list.
        if self.all.iter().any(|x| x.id == t.id && x.turns == t.turns) {
            return vec![];
        }
        let mut gone = self.all.iter().find(|x| x.id == t.id).map_or(vec![], Talk::pictures);
        t.combed = self.all.iter().find(|x| x.id == t.id).map_or(0, |x| x.combed.min(t.turns.len()));
        self.all.retain(|x| x.id != t.id);
        self.all.insert(0, t);
        let mut size = 0;
        let mut n = 0;
        let fits = self.all.iter().take_while(|x| {
            (size, n) = (size + x.size(), n + 1);
            n == 1 || n <= MOST && size <= ROOM
        });
        let fits = fits.count();
        gone.extend(self.all.drain(fits..).flat_map(|t| t.pictures()));
        self.orphans(gone)
    }
    pub fn forget(&mut self, id: i64) -> Vec<String> {
        let gone = self.all.iter().find(|x| x.id == id).map_or(vec![], Talk::pictures);
        self.all.retain(|x| x.id != id);
        self.orphans(gone)
    }
    /// Who the model is now.
    pub fn soul(&self) -> Vec<Fact> {
        let original = || SOUL.iter().zip(1..).map(|(t, id)| Fact { id, text: t.to_string(), own: false }).collect();
        self.soul.clone().unwrap_or_else(original)
    }
    pub fn core(&self, c: Core) -> Vec<Fact> {
        match c {
            Core::Soul => self.soul(),
            Core::Memory => self.facts.clone(),
            Core::Style => self.style.clone(),
            Core::Ways => self.ways.clone(),
            Core::Files => self.spared.iter().zip(1..).map(|(f, id)| Fact { id, text: f.clone(), own: true }).collect(),
        }
    }
    /// Change the soul with what works on the facts.
    fn as_soul<T>(&mut self, change: impl FnOnce(&mut Talks) -> T) -> T {
        let mut t = Talks { facts: self.soul(), ..Default::default() };
        let out = change(&mut t);
        self.soul = Some(t.facts);
        out
    }
    /// The same as `learn` and `unlearn` for either of the two.
    pub fn write(&mut self, c: Core, text: &str, instead: Option<i64>) -> bool {
        let own = |t: &mut Talks| {
            let new = t.learn(text, instead);
            let id = instead.or(t.facts.last().map(|f| f.id));
            t.facts.iter_mut().filter(|f| new && Some(f.id) == id).for_each(|f| f.own = true);
            new
        };
        match c {
            Core::Soul => self.as_soul(own),
            Core::Memory => own(self),
            Core::Style => self.as_style(own),
            Core::Ways => self.as_ways(own),
            // Those are picked, not written.
            Core::Files => false,
        }
    }
    fn as_ways<T>(&mut self, change: impl FnOnce(&mut Talks) -> T) -> T {
        let mut t = Talks { facts: std::mem::take(&mut self.ways), ..Default::default() };
        let out = change(&mut t);
        self.ways = t.facts;
        out
    }
    /// Note how something is done. The oldest that the user did not write makes room.
    pub fn found_way(&mut self, text: &str) -> bool {
        if self.ways.iter().any(|f| alike(&f.text, text)) {
            return false;
        }
        while self.ways.len() >= WAYS {
            let Some(i) = self.ways.iter().position(|f| !f.own) else { return false };
            self.ways.remove(i);
        }
        self.as_ways(|t| t.learn(text, None))
    }
    fn as_style<T>(&mut self, change: impl FnOnce(&mut Talks) -> T) -> T {
        let mut t = Talks { facts: std::mem::take(&mut self.style), ..Default::default() };
        let out = change(&mut t);
        self.style = t.facts;
        out
    }
    /// Note something about how the user likes it, in the place of another note if that one is not the user's own.
    pub fn pick_up(&mut self, text: &str, instead: Option<i64>) -> bool {
        let same = |a: &str| alike(a, text);
        let instead = instead.filter(|i| self.style.iter().any(|f| f.id == *i));
        if self.refused.iter().any(|r| same(r)) || self.style.iter().any(|f| Some(f.id) == instead && f.own) || instead.is_none() && self.style.len() >= STYLES || self.style.iter().any(|f| Some(f.id) != instead && same(&f.text)) {
            return false;
        }
        self.as_style(|t| t.learn(text, instead))
    }
    pub fn erase(&mut self, c: Core, id: i64) {
        match c {
            Core::Soul => _ = self.as_soul(|t| t.unlearn(id)),
            Core::Memory => _ = self.unlearn(id),
            Core::Ways => _ = self.as_ways(|t| t.unlearn(id)),
            Core::Files if (1..=self.spared.len() as i64).contains(&id) => _ = self.spared.remove(id as usize - 1),
            Core::Files => {}
            Core::Style => {
                let gone = self.as_style(|t| t.unlearn(id));
                self.refused.extend(gone);
                let many = self.refused.len().saturating_sub(40);
                self.refused.drain(..many);
            }
        }
    }
    /// Remember something, or put it in the place of another. Returns whether it is in there now and was not before.
    pub fn learn(&mut self, text: &str, instead: Option<i64>) -> bool {
        let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(FACT).collect();
        let same = |f: &Fact| f.text.trim_end_matches('.').to_lowercase() == text.trim_end_matches('.').to_lowercase();
        if text.is_empty() || self.facts.iter().any(|f| Some(f.id) != instead && same(f)) {
            return false;
        }
        if let Some(f) = self.facts.iter_mut().find(|f| Some(f.id) == instead) {
            f.text = text;
            return true;
        }
        if self.facts.len() >= FACTS {
            return false;
        }
        let id = self.facts.iter().map(|f| f.id).max().unwrap_or(0) + 1;
        self.facts.push(Fact { id, text, own: false });
        true
    }
    /// Returns what it was.
    pub fn unlearn(&mut self, id: i64) -> Option<String> {
        let i = self.facts.iter().position(|f| f.id == id)?;
        Some(self.facts.remove(i).text)
    }
    /// Those with something in them that was not searched for facts yet, the oldest first.
    pub fn uncombed(&self) -> Vec<&Talk> {
        self.all.iter().rev().filter(|t| t.combed < t.turns.len()).collect()
    }
    fn orphans(&self, mut gone: Vec<String>) -> Vec<String> {
        let used: Vec<String> = self.all.iter().flat_map(Talk::pictures).collect();
        gone.retain(|p| !used.contains(p));
        gone
    }
}

/// The words of a question without their endings, as they are looked for in a text.
pub fn stems(question: &str) -> Vec<String> {
    let mut words: Vec<String> = question.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 2 || w.chars().any(|c| c.is_ascii_digit())).map(|w| w.chars().take(if w.chars().count() > 6 { w.chars().count() - 2 } else { 6 }).collect()).collect();
    words.sort();
    words.dedup();
    words
}
/// The parts of a long text that have to do with `question`, in their order and not more than `room` bytes. If
/// nothing does, as with "sum it up", something from everywhere.
pub fn parts(text: &str, question: &str, room: usize) -> String {
    if text.len() <= room {
        return text.into();
    }
    const PART: usize = 700;
    // Broken where the text is, and never in a letter.
    let mut all: Vec<&str> = vec![];
    let mut rest = text;
    while !rest.is_empty() {
        let mut n = PART.min(rest.len());
        while !rest.is_char_boundary(n) {
            n -= 1;
        }
        if n < rest.len() {
            n = rest[..n].rfind('\n').or_else(|| rest[..n].rfind(' ')).filter(|x| *x > PART / 3).map_or(n, |x| x + 1);
        }
        all.push(&rest[..n]);
        rest = &rest[n..];
    }
    let low: Vec<String> = all.iter().map(|p| p.to_lowercase()).collect();
    let words = stems(question);
    // A word that is everywhere tells nothing, one that is rare tells a lot.
    let worth: Vec<f32> = words
        .iter()
        .map(|w| {
            let n = low.iter().filter(|p| p.contains(&w[..])).count() as f32;
            if n == 0.0 || n > low.len() as f32 * 0.4 { 0.0 } else { (low.len() as f32 / n).ln() + 0.1 }
        })
        .collect();
    let score: Vec<f32> = low.iter().map(|p| words.iter().zip(&worth).filter(|(w, _)| p.contains(&w[..])).map(|(_, v)| v).sum()).collect();
    let n = (room / (PART + 8)).max(1).min(all.len());
    let mut take = vec![0];
    let mut best: Vec<usize> = (0..all.len()).filter(|i| score[*i] > 0.0).collect();
    best.sort_by(|a, b| score[*b].total_cmp(&score[*a]).then(a.cmp(b)));
    for i in best {
        // With what comes after it, as a heading is of little use alone.
        for i in [i, i + 1] {
            if take.len() < n * 4 / 5 && i < all.len() && !take.contains(&i) {
                take.push(i);
            }
        }
    }
    let mut step = 0;
    while take.len() < n && step < n {
        // The end is as telling as the beginning.
        let i = step * (all.len() - 1) / (n - 1).max(1);
        if !take.contains(&i) {
            take.push(i);
        }
        step += 1;
    }
    take.sort();
    let mut out = String::new();
    let mut last = None;
    for i in take {
        if out.len() + all[i].len() + 8 > room {
            break;
        }
        if last.is_some_and(|l| l + 1 != i) {
            out += "\n[...]\n";
        }
        out += all[i];
        last = Some(i);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn talk(id: i64, q: &str, picture: &str) -> Talk {
        let papers = vec![Paper { picture: picture.into(), ..Default::default() }];
        Talk { id, when: id, turns: vec![Turn { question: q.into(), papers, ..Default::default() }], ..Default::default() }
    }
    #[test]
    fn the_last_one_comes_first() {
        let mut t = Talks::default();
        t.keep(talk(1, "a", ""));
        t.keep(talk(2, "b", ""));
        t.keep(talk(1, "a  c\nd", ""));
        t.keep(Talk { id: 9, ..Default::default() });
        assert_eq!(t.all.iter().map(Talk::title).collect::<Vec<_>>(), ["a c d", "b"]);
        t.keep(Talk { when: 99, ..talk(2, "b", "") });
        assert_eq!((t.all[0].id, t.all[1].when), (1, 2));
    }
    #[test]
    fn pictures_go_with_the_last_that_shows_them() {
        let mut t = Talks::default();
        t.keep(talk(1, "a", "x.png"));
        t.keep(talk(2, "b", "x.png"));
        assert!(t.forget(1).is_empty());
        assert_eq!(t.forget(2), ["x.png"]);
        // An edited question may have lost its picture.
        t.keep(talk(3, "a", "y.png"));
        assert_eq!(t.keep(talk(3, "a", "")), ["y.png"]);
        for i in 0..MOST as i64 + 5 {
            t.keep(talk(100 + i, "q", ""));
        }
        assert_eq!(t.all.len(), MOST);
        t.keep(talk(999, &"x".repeat(ROOM + 1), ""));
        assert_eq!(t.all.len(), 1);
    }
    #[test]
    fn what_is_known_about_the_user() {
        let mut t = Talks::default();
        assert!(t.learn(" Has a dog\nnamed Rex. ", None) && t.learn("Lives in Oslo", None));
        assert!(!t.learn("has a dog named rex", None) && !t.learn(" ", None));
        assert!(t.learn("Lives in Rome", Some(2)) && !t.learn("Lives in Rome", None));
        assert_eq!((t.unlearn(1), t.unlearn(1), t.facts.len(), &t.facts[0].text[..]), (Some("Has a dog named Rex.".into()), None, 1, "Lives in Rome"));
        for i in 0..FACTS + 5 {
            t.learn(&format!("{i}{}", "x".repeat(999)), None);
        }
        let mut s = Talks::default();
        s.erase(Core::Soul, 2);
        assert!(s.write(Core::Soul, "Speaks like a pirate", Some(1)) && s.facts.is_empty());
        let soul = s.soul();
        assert_eq!((soul.len(), &soul[0].text[..], soul[1].id), (SOUL.len() - 1, "Speaks like a pirate", 3));
        s.soul = None;
        assert!(s.soul()[0].text == SOUL[0] && SOUL.iter().all(|l| l.len() <= FACT));
        assert!(t.facts.len() == FACTS && t.facts.iter().all(|f| f.text.chars().count() <= FACT));
    }
    #[test]
    fn older_files_can_be_read() {
        let t: Talks = serde_json::from_str(r#"{"all":[{"id":1,"turns":[{"question":"a"}]}]}"#).unwrap();
        assert_eq!((t.mode, t.all[0].title()), (Mode::Auto, "a".into()));
    }
    #[test]
    fn what_matters_of_a_long_text() {
        let mut lines: Vec<String> = (0..2000).map(|i| format!("Line {i} speaks of the usual things, and of nothing else, żółć.")).collect();
        lines[1500] = "The deposit is 2200 dollars and comes back after the lease.".into();
        let text = lines.join("\n");
        let p = parts(&text, "how much is the deposit?", 8000);
        assert!(p.len() <= 8000 && p.contains("2200") && p.starts_with("Line 0 "));
        let all = parts(&text, "sum it up", 8000);
        assert!(all.len() <= 8000 && all.len() > 5000 && all.contains("Line 19") && all.contains("[...]"));
        assert_eq!(parts("short", "x", 100), "short");
        parts(&"ż".repeat(5000), "ż", 100);
    }
    #[test]
    fn what_is_thrown_out_of_the_style_stays_out() {
        let mut t = Talks::default();
        assert!(alike("Prefers concise, direct answers", "Prefers short, direct answers") && alike("Likes to be roasted", "Enjoys a dry and roasting tone") && !alike("Wants short answers", "Likes to be teased back"));
        assert!(t.pick_up("Likes short answers", None) && !t.pick_up("likes short answers.", None));
        assert!(t.pick_up("Likes very short answers", Some(1)) && t.style.len() == 1);
        // What the user wrote themselves is not touched.
        assert!(t.write(Core::Style, "Wants code first", Some(1)) && !t.pick_up("Wants no code", Some(1)));
        t.erase(Core::Style, 1);
        assert!(t.style.is_empty() && !t.pick_up("Wants code first", None) && t.facts.is_empty());
    }
}
