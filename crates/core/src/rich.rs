//! The little Markdown that language models write: what is a heading, a list, code or a table, and which words
//! stand out. Anything half finished is shown as it is, as answers are read while they are being written.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    Bold,
    Italic,
    Code,
}
/// Where a look applies, in UTF-16 units as Windows counts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Run {
    pub at: u32,
    pub len: u32,
    pub look: Look,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Words {
    pub text: String,
    pub runs: Vec<Run>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Text(Words),
    /// How important it is, from 1.
    Head(u8, Words),
    /// How deep it is, and its number or a dot.
    Item(u8, String, Words),
    Quote(Words),
    Code { lang: String, text: String },
    /// The first row is the heading.
    Table(Vec<Vec<Words>>),
    Rule,
}

pub fn parse(s: &str) -> Vec<Block> {
    let lines: Vec<&str> = s.lines().collect();
    let (mut out, mut i) = (vec![], 0);
    // Lines that go on with what came before.
    let mut open: Option<(Block, String)> = None;
    fn close(open: &mut Option<(Block, String)>, out: &mut Vec<Block>) {
        if let Some((b, t)) = open.take() {
            let w = words(t.trim_end());
            out.push(match b {
                Block::Item(n, m, _) => Block::Item(n, m, w),
                Block::Quote(_) => Block::Quote(w),
                _ => Block::Text(w),
            });
        }
    }
    while i < lines.len() {
        let (line, t) = (lines[i], lines[i].trim());
        i += 1;
        if let Some(mark) = ["```", "~~~"].into_iter().find(|m| t.starts_with(m)) {
            close(&mut open, &mut out);
            let deep = line.len() - line.trim_start().len();
            let lang = t.trim_start_matches(['`', '~']).trim().split_whitespace().next().unwrap_or("").to_string();
            let mut text = vec![];
            while i < lines.len() && !(lines[i].trim().starts_with(mark) && lines[i].trim().trim_matches(['`', '~']).is_empty()) {
                // Code in a list is as far in as the list.
                let l = lines[i];
                text.push(if l.len() >= deep && l.is_char_boundary(deep) && l[..deep].trim().is_empty() { &l[deep..] } else { l.trim_start() });
                i += 1;
            }
            i += 1;
            out.push(Block::Code { lang, text: text.join("\n") });
            continue;
        }
        if t.is_empty() {
            close(&mut open, &mut out);
            continue;
        }
        let hashes = t.bytes().take_while(|b| *b == b'#').count();
        if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') {
            close(&mut open, &mut out);
            out.push(Block::Head(hashes as u8, words(t[hashes..].trim().trim_end_matches('#').trim_end())));
            continue;
        }
        if t.len() >= 3 && ['-', '*', '_'].iter().any(|c| t.chars().all(|x| x == *c)) {
            close(&mut open, &mut out);
            out.push(Block::Rule);
            continue;
        }
        if t.contains('|') && lines.get(i).is_some_and(|n| ruler(n)) {
            close(&mut open, &mut out);
            let n = cells(t).len();
            let mut rows = vec![cells(t)];
            i += 1;
            while i < lines.len() && lines[i].contains('|') {
                rows.push(cells(lines[i].trim()));
                i += 1;
            }
            for r in &mut rows {
                r.resize(n, Words::default());
            }
            out.push(Block::Table(rows));
            continue;
        }
        if let Some((mark, rest)) = item(t) {
            close(&mut open, &mut out);
            let deep = line.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 } else { 1 }).sum::<usize>();
            open = Some((Block::Item((deep.div_ceil(2)).min(4) as u8, mark, Words::default()), rest.into()));
            continue;
        }
        if let Some(q) = t.strip_prefix('>') {
            match &mut open {
                Some((Block::Quote(_), t)) => *t += &format!("\n{}", q.trim()),
                _ => {
                    close(&mut open, &mut out);
                    open = Some((Block::Quote(Words::default()), q.trim().into()));
                }
            }
            continue;
        }
        match &mut open {
            Some((_, text)) => *text += &format!("\n{t}"),
            None => open = Some((Block::Text(Words::default()), t.into())),
        }
    }
    close(&mut open, &mut out);
    out
}
/// `- `, `* ` or `3. `, and what comes after it.
fn item(t: &str) -> Option<(String, &str)> {
    if let Some(rest) = ["- ", "* ", "+ ", "• "].iter().find_map(|m| t.strip_prefix(m)) {
        return Some(("•".into(), rest.trim_start()));
    }
    let n = t.bytes().take_while(u8::is_ascii_digit).count();
    let rest = t[n..].strip_prefix(". ").or_else(|| t[n..].strip_prefix(") "))?;
    (1..=3).contains(&n).then(|| (format!("{}.", &t[..n]), rest.trim_start()))
}
/// `|---|:-:|`, which makes the line above it the head of a table.
fn ruler(t: &str) -> bool {
    let t = t.trim();
    t.contains('-') && t.contains('|') && t.chars().all(|c| matches!(c, '-' | '|' | ':' | ' '))
}
fn cells(t: &str) -> Vec<Words> {
    let t = t.strip_prefix('|').unwrap_or(t);
    t.strip_suffix('|').unwrap_or(t).split('|').map(|c| words(c.trim())).collect()
}

/// The words of a line without their marks.
pub fn words(s: &str) -> Words {
    let c: Vec<char> = s.replace("<br>", "\n").replace("<br/>", "\n").chars().collect();
    let mut w = Words::default();
    let mut n = 0;
    spell(&c, &mut w, &mut n);
    w
}
fn spell(c: &[char], out: &mut Words, n: &mut u32) {
    let find = |from: usize, mark: &[char]| (from..c.len().saturating_sub(mark.len() - 1)).find(|i| c[*i..].starts_with(mark));
    let mut i = 0;
    while i < c.len() {
        let rest = &c[i..];
        let put = |from: usize, to: usize, look: Look, out: &mut Words, n: &mut u32| {
            let at = *n;
            let k = out.runs.len();
            if look == Look::Code {
                for x in &c[from..to] {
                    out.text.push(*x);
                    *n += x.len_utf16() as u32;
                }
            } else {
                spell(&c[from..to], out, n);
            }
            out.runs.insert(k, Run { at, len: *n - at, look });
        };
        if rest[0] == '\\' && rest.get(1).is_some_and(|x| x.is_ascii_punctuation()) {
            out.text.push(rest[1]);
            *n += 1;
            i += 2;
            continue;
        }
        if rest[0] == '`' {
            let k = rest.iter().take_while(|x| **x == '`').count();
            if let Some(e) = find(i + k, &vec!['`'; k]).filter(|e| *e > i + k) {
                put(i + k, e, Look::Code, out, n);
                i = e + k;
                continue;
            }
        }
        if rest.starts_with(&['*', '*']) || rest.starts_with(&['_', '_']) {
            let m = [rest[0]; 2];
            if let Some(e) = find(i + 2, &m).filter(|e| *e > i + 2 && !c[i + 2].is_whitespace() && !c[*e - 1].is_whitespace()) {
                // `***both***`: the last mark belongs to what is inside.
                let e = if c.get(e + 2) == Some(&m[0]) { e + 1 } else { e };
                put(i + 2, e, Look::Bold, out, n);
                i = e + 2;
                continue;
            }
        } else if matches!(rest[0], '*' | '_') {
            // In `a_name` and `2 * 3` it is only a character.
            let word = |i: Option<&char>| i.is_some_and(|x| x.is_alphanumeric());
            let free = !word(i.checked_sub(1).and_then(|p| c.get(p))) && rest.get(1).is_some_and(|x| !x.is_whitespace());
            let e = (i + 2..c.len()).find(|e| c[*e] == rest[0] && !c[*e - 1].is_whitespace() && !word(c.get(*e + 1)));
            if let (true, Some(e)) = (free, e) {
                put(i + 1, e, Look::Italic, out, n);
                i = e + 1;
                continue;
            }
        }
        if rest[0] == '[' {
            // Of a link the words are enough.
            let to = find(i + 1, &[']', '(']).filter(|m| !c[i + 1..*m].contains(&'['));
            if let Some((m, e)) = to.and_then(|m| Some((m, find(m + 2, &[')'])?))) {
                spell(&c[i + 1..m], out, n);
                i = e + 1;
                continue;
            }
        }
        out.text.push(rest[0]);
        *n += rest[0].len_utf16() as u32;
        i += 1;
    }
}
/// The same without anything that stands out, on one line.
pub fn plain(s: &str) -> String {
    let mut out: Vec<String> = vec![];
    for b in parse(s) {
        out.push(match b {
            Block::Text(w) | Block::Head(_, w) | Block::Item(_, _, w) | Block::Quote(w) => w.text,
            Block::Code { text, .. } => text,
            Block::Table(rows) => rows.iter().flatten().map(|w| &w.text[..]).collect::<Vec<_>>().join(" "),
            Block::Rule => continue,
        });
    }
    out.join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn text(s: &str) -> Block {
        Block::Text(words(s))
    }
    #[test]
    fn words_that_stand_out() {
        let w = words("a **bold** and *it* `x*y*z` ż **ó**");
        assert_eq!(w.text, "a bold and it x*y*z ż ó");
        let run = |at, len, look| Run { at, len, look };
        assert_eq!(w.runs, [run(2, 4, Look::Bold), run(11, 2, Look::Italic), run(14, 5, Look::Code), run(22, 1, Look::Bold)]);
        let both = words("***x***");
        assert_eq!((&both.text[..], both.runs), ("x", vec![run(0, 1, Look::Bold), run(0, 1, Look::Italic)]));
        assert_eq!(words("see [the docs](https://a.b/c) now").text, "see the docs now");
    }
    #[test]
    fn what_only_looks_like_a_mark() {
        for s in ["2 * 3 * 4", "a_b_c", "**half", "`half", "[1] and (2)", "x[0](", "5 ** 2 ** 3", "*", "**", "****", "`", "``", "_", "\\"] {
            assert_eq!(words(s), Words { text: s.into(), runs: vec![] }, "{s}");
        }
        assert_eq!(words(r"\*no\*").text, "*no*");
    }
    #[test]
    fn the_parts_of_an_answer() {
        let s = "Intro\nmore\n\n## Head\n- one\n  goes on\n  - two\n3. three\n> said\n> so\n\n---\n```py\na\n\n  b\n```\nend";
        let item = |n, m: &str, t: &str| Block::Item(n, m.into(), words(t));
        assert_eq!(
            parse(s),
            [text("Intro\nmore"), Block::Head(2, words("Head")), item(0, "•", "one\ngoes on"), item(1, "•", "two"), item(0, "3.", "three"), Block::Quote(words("said\nso")), Block::Rule, Block::Code { lang: "py".into(), text: "a\n\n  b".into() }, text("end")]
        );
    }
    #[test]
    fn a_table() {
        let Block::Table(rows) = &parse("| a | **b** |\n|---|:-:|\n| 1 | 2 | 3 |\n| 4 |\nafter")[0] else { panic!() };
        assert_eq!(rows.iter().map(|r| r.iter().map(|w| &w.text[..]).collect::<Vec<_>>()).collect::<Vec<_>>(), [["a", "b"], ["1", "2"], ["4", ""]]);
        assert_eq!(parse("a | b"), [text("a | b")]);
    }
    #[test]
    fn an_answer_that_is_still_being_written() {
        let whole = "# A\n\n**b** `c`\n\n```rs\nfn ż() {}\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n1. *x*\n   ```\n   y\n   ```\n";
        for (i, _) in whole.char_indices() {
            parse(&whole[..i]);
        }
        assert_eq!(parse("```rs\nfn a"), [Block::Code { lang: "rs".into(), text: "fn a".into() }]);
        assert_eq!(plain("# A\n- **b**\n\n```\nc\n```"), "A b c");
        assert!(parse("").is_empty());
    }
}
