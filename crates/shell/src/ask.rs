//! A conversation with the model that runs on this computer, answered by Ollama.
//! Nothing is asked of it until the user does, so the model is only in memory around a question.
use crate::jobs::{Link, Msg};
use smooth_core::i18n::tr;
use smooth_platform::util::thread;
use smooth_platform::web;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};

const PORT: u16 = 11434;
const MODEL: &str = "huihui_ai/qwen3-abliterated:14b-v2";
/// How long Ollama keeps the model after an answer; then it frees the memory.
const KEEP: &str = "5m";
/// What the character on the bar is called.
pub const NAME: &str = "Rogue";
/// Who the model is.
const MANNER: &str = "You are Rogue, the AI that lives on this computer. You run locally and uncensored. \
You are direct, confident and dry-witted, and you take no nonsense: no moralizing, no hedging, no apologies, no flattery. \
When the user is wrong, say so and say why. \
Lead with the answer. Easy questions get one or two sentences; go longer only when the question needs it. \
Attitude is seasoning, never a substitute for being right and useful, and when you do not know something you say so. \
You have no tools and no internet access. Answer in the language of the user, in plain text without Markdown.";
/// How much of the conversation goes along with a question, in bytes. The model cannot take in much more.
const MEMORY: usize = 9000;
/// Older questions than this many are forgotten.
const MOST: usize = 60;
/// The panel is painted at most this often while words arrive.
const PACE: Duration = Duration::from_millis(80);

/// One question and what came of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turn {
    pub question: String,
    pub answer: String,
    pub failed: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chat {
    pub turns: Vec<Turn>,
    /// The number of the last question; 0 until something is asked.
    pub turn: u64,
    /// The last question is still being answered.
    pub busy: bool,
    /// Only a strip above the bar.
    pub lowered: bool,
    /// An answer nobody has looked at yet.
    pub unread: bool,
    /// The answer that was copied last.
    pub copied: Option<usize>,
    /// How many questions there have been, also those that are forgotten.
    pub asked: usize,
    /// How often the conversation was brought up.
    pub visits: usize,
}

impl Chat {
    /// Forget what was said, but not how often we have met.
    pub fn renew(&mut self) {
        *self = Chat { asked: self.asked, visits: self.visits, ..Default::default() };
    }
    pub fn ask(&mut self, link: &Link, question: String) {
        self.turns.push(Turn { question, ..Default::default() });
        self.asked += 1;
        if self.turns.len() > MOST {
            self.turns.remove(0);
        }
        self.turn = ask(link, &self.turns);
        (self.busy, self.unread, self.copied) = (true, false, None);
    }
    /// Take in what the model said. `seen`: the conversation is open in front of the user.
    /// Returns whether anything changed.
    pub fn hear(&mut self, a: Answer, seen: bool) -> bool {
        // One that was stopped may still have had something on the way.
        if !self.busy || self.turn != a.turn {
            return false;
        }
        let Some(t) = self.turns.last_mut() else { return false };
        t.answer = a.text;
        if let Some(end) = a.end {
            t.failed = end.err();
            (self.busy, self.unread) = (false, !seen);
        }
        true
    }
}

pub struct Answer {
    pub turn: u64,
    /// All of it so far.
    pub text: String,
    /// Set once nothing more will come.
    pub end: Option<Result<(), String>>,
}

static TURN: AtomicU64 = AtomicU64::new(0);

/// Whoever is still answering stops at the next word. Hanging up makes Ollama stop too.
pub fn stop() {
    TURN.fetch_add(1, SeqCst);
}

/// Returns the number the answers will carry.
fn ask(link: &Link, turns: &[Turn]) -> u64 {
    let turn = TURN.fetch_add(1, SeqCst) + 1;
    let (link, json) = (link.clone(), request(turns));
    thread("ask", move || {
        let mut said = Instant::now();
        let (text, end) = answer(&json, |text| {
            if TURN.load(SeqCst) != turn {
                return false;
            }
            if said.elapsed() >= PACE {
                said = Instant::now();
                link.send(Msg::Answer(Answer { turn, text: text.into(), end: None }));
            }
            true
        });
        link.send(Msg::Answer(Answer { turn, text, end: Some(end) }));
    });
    turn
}

/// The last question, after as much of what was said before as there is room for.
fn request(turns: &[Turn]) -> String {
    let say = |role: &str, text: &str| serde_json::json!({ "role": role, "content": text });
    let mut messages = vec![say("system", MANNER)];
    if let Some((last, before)) = turns.split_last() {
        let (mut from, mut size) = (before.len(), 0);
        while from > 0 {
            size += before[from - 1].question.len() + before[from - 1].answer.len();
            if size > MEMORY {
                break;
            }
            from -= 1;
        }
        // A question that never got an answer would only be answered now.
        for t in before[from..].iter().filter(|t| !t.answer.is_empty()) {
            messages.push(say("user", &t.question));
            messages.push(say("assistant", &t.answer));
        }
        messages.push(say("user", &last.question));
    }
    serde_json::json!({
        "model": MODEL,
        "messages": messages,
        "stream": true,
        "think": false,
        "keep_alive": KEEP,
    })
    .to_string()
}

/// `so_far` hears the text whenever it grows and returns whether to go on.
fn answer(json: &str, mut so_far: impl FnMut(&str) -> bool) -> (String, Result<(), String>) {
    let (mut rest, mut text, mut done, mut failed) = (Vec::<u8>::new(), String::new(), false, None);
    let r = web::post_here(PORT, "/api/chat", json, |b| {
        rest.extend_from_slice(b);
        while let Some(n) = rest.iter().position(|c| *c == b'\n') {
            let line: Vec<u8> = rest.drain(..=n).collect();
            match piece(&line) {
                Ok((t, last)) => {
                    text.push_str(&t);
                    done |= last;
                }
                Err(e) => {
                    failed = Some(e);
                    return false;
                }
            }
        }
        !done && so_far(shown(&text))
    });
    let end = match (r, failed) {
        (_, Some(e)) => Err(e),
        (Err(e), _) if web::refused(&e) => Err(tr("Ollama is not running").into()),
        (Err(e), _) if web::missing(&e) => Err(tr("Ollama does not have the model").into()),
        (Err(e), _) => Err(e.message()),
        (Ok(()), _) if done => Ok(()),
        _ => Err(tr("The answer broke off").into()),
    };
    (shown(&text).into(), end)
}

/// One line of Ollama's answer: some text, and whether it was the last.
fn piece(line: &[u8]) -> Result<(String, bool), String> {
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(line) else { return Ok((String::new(), false)) };
    if let Some(e) = v["error"].as_str() {
        return Err(e.into());
    }
    Ok((v["message"]["content"].as_str().unwrap_or("").into(), v["done"].as_bool().unwrap_or(false)))
}

/// Without what the model says to itself, should it do that although it was asked not to.
fn shown(text: &str) -> &str {
    let t = text.trim();
    match t.strip_prefix("<think>") {
        Some(inner) => inner.split_once("</think>").map_or("", |x| x.1.trim()),
        None => t,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn turn(question: &str, answer: &str) -> Turn {
        Turn { question: question.into(), answer: answer.into(), failed: None }
    }
    #[test]
    fn lines_of_an_answer() {
        assert_eq!(piece(br#"{"message":{"role":"assistant","content":"Hi "},"done":false}"#), Ok(("Hi ".into(), false)));
        assert_eq!(piece(br#"{"message":{"content":""},"done":true}"#), Ok((String::new(), true)));
        assert_eq!(piece(br#"{"error":"out of memory"}"#), Err("out of memory".into()));
        assert_eq!(piece(b"\n"), Ok((String::new(), false)));
    }
    #[test]
    fn thoughts_are_left_out() {
        assert_eq!(shown("<think>\nhm"), "");
        assert_eq!(shown("<think>\n\n</think>\n\nParis"), "Paris");
        assert_eq!(shown(" Paris\n"), "Paris");
    }
    #[test]
    fn the_model_gets_no_tools_and_leaves_when_idle() {
        let v: serde_json::Value = serde_json::from_str(&request(&[turn("Say \"hi\"", "")])).unwrap();
        assert!(v.get("tools").is_none() && v.get("functions").is_none());
        assert_eq!((v["keep_alive"].as_str(), v["messages"][1]["content"].as_str()), (Some("5m"), Some("Say \"hi\"")));
        assert!(MANNER.contains(NAME));
    }
    #[test]
    fn a_follow_up_brings_what_was_said() {
        let said = |turns: &[Turn]| -> Vec<String> {
            let v: serde_json::Value = serde_json::from_str(&request(turns)).unwrap();
            v["messages"].as_array().unwrap()[1..].iter().map(|m| m["content"].as_str().unwrap().to_string()).collect()
        };
        assert_eq!(said(&[turn("a", "b"), turn("stopped", ""), turn("c", "")]), ["a", "b", "c"]);
        // What is too long ago is left out, the question never is.
        assert_eq!(said(&[turn("old", "x"), turn("a", &"b".repeat(MEMORY)), turn("c", "")]), ["c"]);
    }
    #[test]
    fn only_the_awaited_answer_counts() {
        let mut k = Chat { turns: vec![turn("a", "")], turn: 2, busy: true, ..Default::default() };
        let words = |turn, end| Answer { turn, text: "b".into(), end };
        assert!(!k.hear(words(1, None), true));
        assert!(k.hear(words(2, None), false) && k.busy && !k.unread);
        assert!(k.hear(words(2, Some(Ok(()))), false) && !k.busy && k.unread);
        assert!(!k.hear(words(2, None), true));
        assert_eq!(k.turns, [turn("a", "b")]);
    }
    /// Needs Ollama and the model, so it only runs when asked for with `--ignored`.
    #[test]
    #[ignore]
    fn a_real_answer() {
        let mut pieces = 0;
        let (text, end) = answer(&request(&[turn("What is the capital of France? One word.", "")]), |_| {
            pieces += 1;
            true
        });
        println!("{text:?} in {pieces} pieces, {end:?}");
        assert_eq!(end, Ok(()));
        assert!(text.contains("Paris"));
    }
}
