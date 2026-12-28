//! The words in Word, Excel and PowerPoint files. Those are ZIP archives with XML in them, and of both only as much
//! is understood here as they need.
use crate::date::Date;

/// What a part of a file may grow to. Nobody writes that much; an archive made to fill the memory does.
const LARGEST: usize = 64 << 20;
/// Rows of a sheet that are read, and columns.
const ROWS: usize = 20_000;
const COLUMNS: usize = 200;
/// So many kinds in a column at most, and each gets a sum of its own.
const GROUPS: usize = 30;

/// The text of a file, going by its ending; None if it is none of those, damaged, or locked with a password.
pub fn text(ext: &str, b: &[u8]) -> Option<String> {
    let z = Zip::open(b)?;
    let t = match ext {
        "docx" | "docm" | "dotx" => word(&z)?,
        "xlsx" | "xlsm" | "xltx" => excel(&z)?,
        "pptx" | "pptm" | "ppsx" => slides(&z)?,
        _ => return None,
    };
    Some(t)
}

// ---- ZIP

struct Zip<'a> {
    b: &'a [u8],
    /// Name, how it is packed, where its header is, its size there.
    all: Vec<(String, u16, usize, usize)>,
}
fn u16_at(b: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(i..i.checked_add(2)?)?.try_into().ok()?) as usize)
}
fn u32_at(b: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(i..i.checked_add(4)?)?.try_into().ok()?) as usize)
}
impl Zip<'_> {
    fn open(b: &[u8]) -> Option<Zip<'_>> {
        // The list of what is in it is at the end, before a remark that is hardly ever there.
        let from = b.len().saturating_sub(65_557);
        let end = b[from..].windows(4).rposition(|w| w == b"PK\x05\x06")? + from;
        let (n, mut at) = (u16_at(b, end + 10)?, u32_at(b, end + 16)?);
        let mut all = vec![];
        for _ in 0..n {
            if b.get(at..at + 4)? != b"PK\x01\x02" {
                return None;
            }
            let (name, extra, note) = (u16_at(b, at + 28)?, u16_at(b, at + 30)?, u16_at(b, at + 32)?);
            let called = String::from_utf8_lossy(b.get(at + 46..at + 46 + name)?).replace('\\', "/");
            all.push((called, u16_at(b, at + 10)? as u16, u32_at(b, at + 42)?, u32_at(b, at + 20)?));
            at += 46 + name + extra + note;
        }
        Some(Zip { b, all })
    }
    fn get(&self, name: &str) -> Option<String> {
        let (_, how, at, size) = self.all.iter().find(|x| x.0.eq_ignore_ascii_case(name))?;
        if self.b.get(*at..at + 4)? != b"PK\x03\x04" {
            return None;
        }
        let from = at + 30 + u16_at(self.b, at + 26)? + u16_at(self.b, at + 28)?;
        let raw = self.b.get(from..from.checked_add(*size)?)?;
        let out = match how {
            0 => raw.to_vec(),
            8 => inflate(raw, LARGEST)?,
            _ => return None,
        };
        Some(String::from_utf8_lossy(&out).into_owned())
    }
}

/// Unpack what was packed with "deflate" (RFC 1951). None if it is damaged or would be larger than `most`.
fn inflate(b: &[u8], most: usize) -> Option<Vec<u8>> {
    const LENGTH: [(u16, u8); 29] = [
        (3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2), (27, 2), (31, 2), (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4), (131, 5), (163, 5), (195, 5), (227, 5), (258, 0),
    ];
    const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
    let mut r = Bits { b, at: 0, held: 0, n: 0 };
    let mut out: Vec<u8> = vec![];
    loop {
        let last = r.take(1)? == 1;
        let (letters, far) = match r.take(2)? {
            0 => {
                // The rest of the byte is of no use, and what was read ahead goes back.
                let n = r.whole()?;
                let raw = b.get(r.at..r.at + n)?;
                if out.len() + n > most {
                    return None;
                }
                out.extend_from_slice(raw);
                r.at += n;
                if last {
                    return Some(out);
                }
                continue;
            }
            1 => {
                let l: Vec<u8> = (0..288).map(|i| match i { 0..144 => 8, 144..256 => 9, 256..280 => 7, _ => 8 }).collect();
                (Tree::new(&l), Tree::new(&[5; 30]))
            }
            2 => {
                let (nl, nd, nc) = (r.take(5)? as usize + 257, r.take(5)? as usize + 1, r.take(4)? as usize + 4);
                let mut l = [0; 19];
                for i in &ORDER[..nc] {
                    l[*i] = r.take(3)? as u8;
                }
                let code = Tree::new(&l);
                let mut l: Vec<u8> = vec![];
                while l.len() < nl + nd {
                    let (v, n) = match code.next(&mut r)? {
                        s @ 0..16 => (s as u8, 1),
                        16 => (*l.last()?, 3 + r.take(2)?),
                        17 => (0, 3 + r.take(3)?),
                        _ => (0, 11 + r.take(7)?),
                    };
                    l.extend((0..n).map(|_| v));
                }
                (Tree::new(&l[..nl]), Tree::new(l.get(nl..nl + nd)?))
            }
            _ => return None,
        };
        loop {
            match letters.next(&mut r)? {
                s @ 0..256 => out.push(s as u8),
                256 => break,
                s => {
                    let (base, more) = *LENGTH.get(s as usize - 257)?;
                    let n = base as usize + r.take(more)? as usize;
                    let d = far.next(&mut r)? as usize;
                    let more = (d / 2).saturating_sub(1) as u8;
                    if d > 29 {
                        return None;
                    }
                    let base = if d < 4 { d + 1 } else { ((2 + d % 2) << more) + 1 };
                    let from = out.len().checked_sub(base + r.take(more)? as usize)?;
                    // It may go on into what it is just writing.
                    for i in from..from + n {
                        out.push(out[i]);
                    }
                }
            }
            if out.len() > most {
                return None;
            }
        }
        if last {
            return Some(out);
        }
    }
}
struct Bits<'a> {
    b: &'a [u8],
    at: usize,
    held: u32,
    n: u8,
}
impl Bits<'_> {
    fn take(&mut self, n: u8) -> Option<u32> {
        while self.n < n {
            self.held |= (*self.b.get(self.at)? as u32) << self.n;
            self.at += 1;
            self.n += 8;
        }
        let v = self.held & ((1 << n) - 1);
        self.held >>= n;
        self.n -= n;
        Some(v)
    }
    /// The length of a piece that is not packed; it begins with a full byte.
    fn whole(&mut self) -> Option<usize> {
        (self.held, self.n) = (0, 0);
        let (n, not) = (u16_at(self.b, self.at)?, u16_at(self.b, self.at + 2)?);
        self.at += 4;
        (n == !not & 0xffff).then_some(n)
    }
}
/// How many codes there are of each length, and what they stand for in order.
struct Tree {
    count: [u16; 16],
    signs: Vec<u16>,
}
impl Tree {
    fn new(lengths: &[u8]) -> Tree {
        let mut count = [0; 16];
        lengths.iter().for_each(|l| count[*l as usize] += 1);
        count[0] = 0;
        let mut signs: Vec<u16> = (0..lengths.len() as u16).filter(|i| lengths[*i as usize] > 0).collect();
        signs.sort_by_key(|i| (lengths[*i as usize], *i));
        Tree { count, signs }
    }
    fn next(&self, r: &mut Bits) -> Option<u16> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for n in &self.count[1..] {
            code |= r.take(1)? as i32;
            let n = *n as i32;
            if code - n < first {
                return self.signs.get((index + code - first) as usize).copied();
            }
            index += n;
            first = (first + n) << 1;
            code <<= 1;
        }
        None
    }
}

// ---- XML

enum Xml<'a> {
    /// The name without what stands before the colon, and all that is in the tag.
    Open(&'a str, &'a str),
    Close(&'a str),
    Text(&'a str),
}
fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}
/// Go through it from the beginning to the end. A tag that is empty is opened and closed.
fn walk<'a>(x: &'a str, mut each: impl FnMut(Xml<'a>)) {
    let mut rest = x;
    while let Some(i) = rest.find('<') {
        if i > 0 {
            each(Xml::Text(&rest[..i]));
        }
        rest = &rest[i..];
        if let Some(r) = rest.strip_prefix("<!--") {
            rest = r.find("-->").map_or("", |e| &r[e + 3..]);
            continue;
        }
        let Some(e) = rest.find('>') else { return };
        let tag = &rest[1..e];
        rest = &rest[e + 1..];
        if tag.starts_with(['?', '!']) {
            continue;
        }
        if let Some(n) = tag.strip_prefix('/') {
            each(Xml::Close(local(n.trim())));
            continue;
        }
        let (body, empty) = tag.strip_suffix('/').map_or((tag, false), |t| (t, true));
        let name = local(body.split_whitespace().next().unwrap_or(""));
        each(Xml::Open(name, body));
        if empty {
            each(Xml::Close(name));
        }
    }
}
/// The value of an attribute, named as it stands there.
fn attr(tag: &str, name: &str) -> Option<String> {
    let mut from = 0;
    while let Some(i) = tag[from..].find(name) {
        let (at, end) = (from + i, from + i + name.len());
        let before = tag[..at].ends_with(char::is_whitespace);
        if let Some(r) = tag[end..].strip_prefix('=').filter(|_| before) {
            let q = r.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            return Some(plain(r[1..].split(q).next()?));
        }
        from = end;
    }
    None
}
/// Put the signs back that stand for others in XML.
fn plain(s: &str) -> String {
    if !s.contains('&') {
        return s.into();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out += &rest[..i];
        rest = &rest[i..];
        let end = rest.char_indices().take(12).find(|c| c.1 == ';').map(|c| c.0);
        let sign = end.and_then(|e| match &rest[1..e] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            n => {
                let n = n.strip_prefix('#')?;
                let n = n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())?;
                char::from_u32(n)
            }
        });
        match (sign, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

// ---- Word and PowerPoint

/// Paragraphs as lines, and the cells of a table side by side.
fn paragraphs(x: &str) -> String {
    let mut out = String::new();
    // Old programs get a second copy of some things, which would be there twice.
    let (mut twice, mut said, mut cell) = (0, false, 0);
    walk(x, |x| match x {
        Xml::Open("Fallback", _) => twice += 1,
        Xml::Close("Fallback") => twice -= 1,
        _ if twice > 0 => {}
        Xml::Open("t", _) => said = true,
        Xml::Close("t") => said = false,
        Xml::Text(t) if said => out += &plain(t),
        // Where tabs stop is told with the same name, but inside the properties of a paragraph.
        Xml::Open("tab", tag) if !tag.contains("pos=") => out.push('\t'),
        Xml::Open("br" | "cr", _) => out.push('\n'),
        Xml::Open("tc", _) => cell += 1,
        Xml::Close("tc") => {
            cell -= 1;
            while out.ends_with([' ', '\n']) {
                out.pop();
            }
            out += " | ";
        }
        Xml::Close("tr") => {
            while out.ends_with([' ', '|']) {
                out.pop();
            }
            out.push('\n');
        }
        Xml::Close("p") => out.push(if cell > 0 { ' ' } else { '\n' }),
        _ => {}
    });
    out
}
fn word(z: &Zip) -> Option<String> {
    let mut out = paragraphs(&z.get("word/document.xml")?);
    for (part, name) in [("word/footnotes.xml", "footnotes"), ("word/endnotes.xml", "endnotes"), ("word/comments.xml", "comments")] {
        if let Some(t) = z.get(part).map(|x| paragraphs(&x)).filter(|t| !t.trim().is_empty()) {
            out += &format!("\n[{name}]\n{}\n", t.trim());
        }
    }
    Some(out)
}
fn slides(z: &Zip) -> Option<String> {
    let number = |n: &str, dir: &str| n.strip_prefix(dir)?.strip_suffix(".xml")?.parse::<u32>().ok();
    let mut all: Vec<u32> = z.all.iter().filter_map(|x| number(&x.0, "ppt/slides/slide")).collect();
    all.sort();
    // They are shown in the order of a list, and not in that of their numbers.
    let (list, links) = (z.get("ppt/presentation.xml")?, links(z, "ppt/_rels/presentation.xml.rels"));
    let mut order = vec![];
    walk(&list, |x| {
        if let Xml::Open("sldId", tag) = x {
            order.extend(attr(tag, "r:id").and_then(|id| links.iter().find(|l| l.0 == id)).and_then(|l| number(&format!("ppt/{}", l.1), "ppt/slides/slide")));
        }
    });
    if order.len() != all.len() {
        order = all;
    }
    let mut out = String::new();
    for (i, n) in order.iter().zip(1..) .map(|(n, i)| (i, n)) {
        out += &format!("[slide {i}]\n{}\n", paragraphs(&z.get(&format!("ppt/slides/slide{n}.xml"))?).trim());
    }
    Some(out)
}
/// Which name stands for which part.
fn links(z: &Zip, of: &str) -> Vec<(String, String)> {
    let x = z.get(of).unwrap_or_default();
    let mut out = vec![];
    walk(&x, |x| {
        if let Xml::Open("Relationship", tag) = x {
            out.extend(attr(tag, "Id").zip(attr(tag, "Target")));
        }
    });
    out
}

// ---- Excel

#[derive(Clone, Copy, PartialEq)]
enum Looks {
    Plain,
    Day,
    DayTime,
    Time,
    Percent,
}
/// What a number with this format is.
fn looks(id: u32, custom: &[(u32, String)]) -> Looks {
    match id {
        9 | 10 => return Looks::Percent,
        14..=17 => return Looks::Day,
        18..=21 | 45..=47 => return Looks::Time,
        22 => return Looks::DayTime,
        _ => {}
    }
    let Some(f) = custom.iter().find(|c| c.0 == id).map(|c| c.1.to_lowercase()) else { return Looks::Plain };
    // Words in quotes, what is in brackets, such as a colour, and signs after a backslash are no part of it.
    let (mut code, mut until, mut skip) = (String::new(), None, false);
    for c in f.split(';').next().unwrap_or("").chars() {
        match (c, until) {
            _ if skip => skip = false,
            (c, Some(u)) => {
                if c == u {
                    until = None;
                }
            }
            ('\\' | '_' | '*', _) => skip = true,
            ('"', _) => until = Some('"'),
            ('[', _) => until = Some(']'),
            _ => code.push(c),
        }
    }
    let (day, time) = (code.contains(['y', 'd']) || code.contains("mmm"), code.contains(['h', 's']));
    match (day, time) {
        _ if code.contains("general") => Looks::Plain,
        (true, true) => Looks::DayTime,
        (true, false) => Looks::Day,
        (false, true) => Looks::Time,
        _ if code.contains('%') => Looks::Percent,
        _ => Looks::Plain,
    }
}
/// A number without what a computer adds to it: 0.30000000000000004 is 0.3.
fn number(v: f64) -> String {
    let r = (v * 1e9).round() / 1e9;
    if r.is_finite() && v.abs() < 1e12 { format!("{r}") } else { format!("{v}") }
}
fn shown(v: f64, how: Looks, from_1904: bool) -> String {
    let day = || {
        // It counts from the last day of 1899, for a mistake that is older than Excel.
        let d = Date::new(1899, 12, 30).add(v.floor() as i64 + if from_1904 { 1462 } else { 0 });
        format!("{:04}-{:02}-{:02}", d.y, d.m, d.d)
    };
    let time = || {
        let m = ((v - v.floor()) * 1440.0).round() as i64 % 1440;
        format!("{:02}:{:02}", m / 60, m % 60)
    };
    match how {
        Looks::Percent => number(v * 100.0) + "%",
        Looks::Day if (0.0..2_900_000.0).contains(&v) => day(),
        Looks::DayTime if (0.0..2_900_000.0).contains(&v) => format!("{} {}", day(), time()),
        Looks::Time if (0.0..1.0).contains(&v) => time(),
        // More than a day of hours, as in a sheet for working time.
        Looks::Time if (1.0..100_000.0).contains(&v) => format!("{} h", number((v * 2400.0).round() / 100.0)),
        _ => number(v),
    }
}
fn excel(z: &Zip) -> Option<String> {
    let book = z.get("xl/workbook.xml")?;
    let links = links(z, "xl/_rels/workbook.xml.rels");
    let words = shared(&z.get("xl/sharedStrings.xml").unwrap_or_default());
    let styles = styles(&z.get("xl/styles.xml").unwrap_or_default());
    let mut sheets = vec![];
    let mut old = false;
    walk(&book, |x| match x {
        Xml::Open("sheet", tag) => sheets.extend(attr(tag, "name").zip(attr(tag, "r:id"))),
        Xml::Open("workbookPr", tag) => old = matches!(attr(tag, "date1904").as_deref(), Some("1" | "true")),
        _ => {}
    });
    let mut out = String::new();
    for (name, id) in sheets {
        let Some(to) = links.iter().find(|l| l.0 == id).map(|l| l.1.trim_start_matches('/')) else { continue };
        let path = if to.starts_with("xl/") { to.to_string() } else { format!("xl/{to}") };
        // One that only holds a chart has no cells.
        let Some(x) = z.get(&path) else { continue };
        let rows = cells(&x, &words, &styles, old);
        out += &format!("[sheet \"{name}\"]\n");
        // What the columns add up to stands before the rows, as a long sheet is only shown in parts.
        out += &sums(&rows);
        for r in &rows {
            out += &r.iter().map(|c| &c.0[..]).collect::<Vec<_>>().join(" | ");
            out.push('\n');
        }
        out.push('\n');
    }
    Some(out)
}
/// The texts that cells refer to by their number.
fn shared(x: &str) -> Vec<String> {
    let (mut out, mut said, mut sound) = (vec![], false, false);
    walk(x, |x| match x {
        Xml::Open("si", _) => out.push(String::new()),
        // How Japanese is read aloud is not part of the text.
        Xml::Open("rPh", _) => sound = true,
        Xml::Close("rPh") => sound = false,
        Xml::Open("t", _) => said = !sound,
        Xml::Close("t") => said = false,
        Xml::Text(t) if said => _ = out.last_mut().map(|o: &mut String| *o += &plain(t)),
        _ => {}
    });
    out
}
fn styles(x: &str) -> Vec<Looks> {
    let (mut custom, mut out, mut on) = (vec![], vec![], false);
    walk(x, |x| match x {
        Xml::Open("numFmt", tag) => custom.extend(attr(tag, "numFmtId").and_then(|i| i.parse::<u32>().ok()).zip(attr(tag, "formatCode"))),
        Xml::Open("cellXfs", _) => on = true,
        Xml::Close("cellXfs") => on = false,
        Xml::Open("xf", tag) if on => out.push(attr(tag, "numFmtId").and_then(|i| i.parse().ok()).unwrap_or(0)),
        _ => {}
    });
    out.into_iter().map(|id| looks(id, &custom)).collect()
}
/// What stands in a cell, and its number if it is one that can be added up.
type Cell = (String, Option<f64>);
fn cells(x: &str, words: &[String], styles: &[Looks], old: bool) -> Vec<Vec<Cell>> {
    let mut rows: Vec<Vec<Cell>> = vec![];
    let (mut kind, mut style, mut col, mut text, mut on) = (String::new(), 0, 0, String::new(), false);
    walk(x, |x| match x {
        Xml::Open("row", _) if rows.len() < ROWS => rows.push(vec![]),
        Xml::Open("c", tag) => {
            (kind, text) = (attr(tag, "t").unwrap_or_default(), String::new());
            style = attr(tag, "s").and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
            // Empty cells are left out, but each says where it is.
            let letters = attr(tag, "r").unwrap_or_default().bytes().take_while(u8::is_ascii_uppercase).take(3).fold(0, |n, b| n * 26 + (b - b'A') as usize + 1);
            col = if letters > 0 { letters - 1 } else { rows.last().map_or(0, Vec::len) };
        }
        Xml::Open("v" | "t", _) => on = true,
        Xml::Close("v" | "t") => on = false,
        Xml::Text(t) if on => text += &plain(t),
        Xml::Close("c") => {
            let Some(row) = rows.last_mut().filter(|_| col < COLUMNS && !text.is_empty()) else { return };
            let how = styles.get(style).copied().unwrap_or(Looks::Plain);
            let cell = match &kind[..] {
                "s" => (text.trim().parse::<usize>().ok().and_then(|i| words.get(i)).cloned().unwrap_or_default(), None),
                "b" => (if text == "1" { "yes" } else { "no" }.into(), None),
                "str" | "inlineStr" | "e" | "d" => (std::mem::take(&mut text), None),
                _ => match text.trim().parse::<f64>() {
                    Ok(v) => (shown(v, how, old), Some(v).filter(|_| how == Looks::Plain)),
                    _ => (std::mem::take(&mut text), None),
                },
            };
            if row.len() <= col {
                row.resize(col + 1, Default::default());
            }
            row[col] = (cell.0.split_whitespace().collect::<Vec<_>>().join(" "), cell.1);
        }
        _ => {}
    });
    rows.retain(|r| r.iter().any(|c| !c.0.is_empty()));
    rows
}
/// What the columns of a table add up to. A model gets such a sum wrong as soon as it is a long one.
fn sums(rows: &[Vec<Cell>]) -> String {
    // The names of the columns: the first row that is all words.
    let Some(h) = rows.iter().take(10).position(|r| r.iter().filter(|c| !c.0.is_empty()).count() > 1 && r.iter().all(|c| c.1.is_none())) else { return String::new() };
    // Totals that stand in the sheet itself would count twice.
    let total = |r: &Vec<Cell>| {
        let first = r.iter().find(|c| !c.0.is_empty()).map_or(String::new(), |c| c.0.to_lowercase());
        ["total", "sum", "subtotal", "grand total", "average", "avg", "razem", "suma", "średnia"].iter().any(|w| first.starts_with(w))
    };
    let body: Vec<&Vec<Cell>> = rows[h + 1..].iter().filter(|r| !total(r)).collect();
    let mut out = String::new();
    for (i, name) in rows[h].iter().enumerate().filter(|c| !c.1 .0.is_empty()) {
        let all: Vec<f64> = body.iter().filter_map(|r| r.get(i)?.1).collect();
        let words = body.iter().filter(|r| r.get(i).is_some_and(|c| c.1.is_none() && !c.0.is_empty())).count();
        // Years, numbers of rows and the like are not there to be added up.
        let low = name.0.to_lowercase();
        let no_sum = ["id", "no", "no.", "nr", "#", "year", "zip", "phone", "rok"].contains(&&low[..]);
        if all.len() < 3 || words * 5 > all.len() || no_sum {
            continue;
        }
        let (low, high) = all.iter().fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
        let sum: f64 = all.iter().sum();
        out += &format!("- {}: {} numbers, sum {}, average {}, lowest {}, highest {}\n", name.0, all.len(), number(sum), number((sum / all.len() as f64 * 100.0).round() / 100.0), number(low), number(high));
        // And for each kind, each shop, or each month.
        for (k, by) in rows[h].iter().enumerate().filter(|c| c.0 != i && !c.1 .0.is_empty()) {
            let mut groups: Vec<(String, f64, usize)> = vec![];
            for r in &body {
                let (Some((key, None)), Some((_, Some(v)))) = (r.get(k), r.get(i)) else { continue };
                let day = key.len() >= 10 && key.as_bytes()[4] == b'-' && key.as_bytes()[7] == b'-' && key[..4].bytes().all(|b| b.is_ascii_digit());
                let key = if day { &key[..7] } else { &key[..] };
                match groups.iter_mut().find(|g| g.0 == key) {
                    Some(g) => (g.1, g.2) = (g.1 + v, g.2 + 1),
                    _ if key.is_empty() => {}
                    _ => groups.push((key.into(), *v, 1)),
                }
                if groups.len() > GROUPS {
                    break;
                }
            }
            if (2..=GROUPS).contains(&groups.len()) && groups.len() * 2 <= all.len() {
                groups.sort_by(|a, b| a.0.cmp(&b.0));
                out += &format!("  {} by {}: {}\n", name.0, by.0, groups.iter().map(|g| format!("{} {} ({}x)", g.0, number(g.1), g.2)).collect::<Vec<_>>().join("; "));
            }
        }
    }
    if out.is_empty() { out } else { format!("(Worked out from all rows by the computer, without rows that are totals themselves:\n{out})\n") }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// An archive in which nothing is packed.
    fn zip(files: &[(&str, &str)]) -> Vec<u8> {
        let (mut b, mut list) = (vec![], vec![]);
        for (name, text) in files {
            let at = b.len() as u32;
            let sizes = [(text.len() as u32).to_le_bytes(), (text.len() as u32).to_le_bytes()].concat();
            let n = (name.len() as u16).to_le_bytes();
            b.extend([&b"PK\x03\x04"[..], &[0; 14], &sizes, &n, &[0; 2], name.as_bytes(), text.as_bytes()].concat());
            list.extend([&b"PK\x01\x02"[..], &[0; 16], &sizes, &n, &[0; 12], &at.to_le_bytes(), name.as_bytes()].concat());
        }
        let (n, at, size) = ((files.len() as u16).to_le_bytes(), (b.len() as u32).to_le_bytes(), (list.len() as u32).to_le_bytes());
        [b, list, [&b"PK\x05\x06"[..], &[0; 4], &n, &n, &size, &at, &[0; 2]].concat()].concat()
    }
    #[test]
    fn unpacks() {
        // Made with zlib: as it is, with the usual codes, and with codes of its own.
        assert_eq!(inflate(&[1, 3, 0, 0xfc, 0xff, b'a', b'b', b'c'], 99), Some(b"abc".to_vec()));
        assert_eq!(inflate(&[0x4b, 0x4c, 0x4a, 0x4e, 0x4c, 0x4a, 0x4e, 0x4c, 0x4a, 0x06, 0x00], 99), Some(b"abcabcabc".to_vec()));
        assert_eq!(inflate(&[0x4b, 0x4c, 0x4a, 0x4e, 0x4c, 0x4a, 0x4e, 0x4c, 0x4a, 0x06, 0x00], 5), None);
        assert_eq!((inflate(&[], 9), inflate(&[7, 1, 2], 9), inflate(&[0x4b, 0x4c], 9)), (None, None, None));
    }
    #[test]
    fn a_letter() {
        let x = "<?xml version=\"1.0\"?><w:document><w:body><w:p><w:pPr><w:tabs><w:tab w:val=\"left\" w:pos=\"720\"/></w:tabs></w:pPr><w:r><w:t>Tom &amp; J</w:t></w:r><w:r><w:t xml:space=\"preserve\">erry </w:t><w:tab/><w:t>&#x17c;</w:t></w:r></w:p>\
            <w:del><w:r><w:delText>gone</w:delText></w:r></w:del><mc:Choice><w:p><w:r><w:t>Box</w:t></w:r></w:p></mc:Choice><mc:Fallback><w:p><w:r><w:t>Box</w:t></w:r></w:p></mc:Fallback>\
            <w:tbl><w:tr><w:tc><w:p><w:r><w:t>Rent</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>900</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p/></w:body></w:document>";
        assert_eq!(text("docx", &zip(&[("word/document.xml", x)])).unwrap(), "Tom & Jerry \tż\nBox\nRent | 900\n\n");
        assert_eq!((text("docx", b"\xd0\xcf\x11\xe0 locked"), text("docx", &zip(&[("a", "b")])), text("txt", &zip(&[]))), (None, None, None));
    }
    #[test]
    fn a_sheet() {
        let book = "<workbook><sheets><sheet name=\"Costs &amp; more\" sheetId=\"1\" r:id=\"rId7\"/></sheets></workbook>";
        let rels = "<Relationships><Relationship Id=\"rId7\" Type=\"x\" Target=\"worksheets/sheet1.xml\"/></Relationships>";
        let words = "<sst><si><t>Day</t></si><si><r><t>Am</t></r><r><t>ount</t></r></si><si><t>Total</t></si></sst>";
        let styles = "<styleSheet><numFmts><numFmt numFmtId=\"164\" formatCode=\"[$-409]d\\ mmm\\ yyyy;@\"/></numFmts><cellStyleXfs><xf numFmtId=\"9\"/></cellStyleXfs><cellXfs><xf numFmtId=\"0\"/><xf numFmtId=\"164\"/><xf numFmtId=\"10\"/></cellXfs></styleSheet>";
        let sheet = "<worksheet><sheetData><row r=\"1\"><c r=\"A1\" t=\"s\"><v>0</v></c><c r=\"C1\" t=\"s\"><v>1</v></c></row>\
            <row r=\"2\"><c r=\"A2\" s=\"1\"><v>46000</v></c><c r=\"C2\"><f>1+1</f><v>0.30000000000000004</v></c><c r=\"D2\" s=\"2\"><v>0.125</v></c></row>\
            <row r=\"3\"><c r=\"C3\"><v>2</v></c></row><row r=\"4\"/><row r=\"5\"><c r=\"C5\"><v>3</v></c></row><row r=\"6\"><c r=\"A6\" t=\"s\"><v>2</v></c><c r=\"C6\"><v>5.3</v></c></row></sheetData></worksheet>";
        let b = zip(&[("xl/workbook.xml", book), ("xl/_rels/workbook.xml.rels", rels), ("xl/sharedStrings.xml", words), ("xl/styles.xml", styles), ("xl/worksheets/sheet1.xml", sheet)]);
        assert_eq!(
            text("xlsx", &b).unwrap(),
            "[sheet \"Costs & more\"]\n(Worked out from all rows by the computer, without rows that are totals themselves:\n- Amount: 3 numbers, sum 5.3, average 1.77, lowest 0.3, highest 3\n)\n\
             Day |  | Amount\n2025-12-09 |  | 0.3 | 12.5%\n |  | 2\n |  | 3\nTotal |  | 5.3\n\n"
        );
    }
    #[test]
    fn numbers_as_they_look() {
        let own = |s: &str| looks(200, &[(200, s.into())]);
        assert!(own("yyyy\\-mm\\-dd") == Looks::Day && own("d/m/yy h:mm") == Looks::DayTime && own("[h]:mm:ss") == Looks::Time && own("0.0%") == Looks::Percent);
        assert!(own("#,##0.00 \"days\"") == Looks::Plain && own("[Red]#,##0") == Looks::Plain && own("General") == Looks::Plain);
        assert_eq!((shown(46000.75, Looks::DayTime, false), shown(1.5, Looks::Time, false), shown(0.5, Looks::Time, false)), ("2025-12-09 18:00".into(), "36 h".into(), "12:00".into()));
    }
    #[test]
    fn a_show() {
        let list = "<p:presentation><p:sldIdLst><p:sldId id=\"256\" r:id=\"rId3\"/><p:sldId id=\"257\" r:id=\"rId2\"/></p:sldIdLst></p:presentation>";
        let rels = "<Relationships><Relationship Id=\"rId2\" Target=\"slides/slide1.xml\"/><Relationship Id=\"rId3\" Target=\"slides/slide2.xml\"/></Relationships>";
        let slide = |t: &str| format!("<p:sld><a:p><a:r><a:t>{t}</a:t></a:r></a:p></p:sld>");
        let b = zip(&[("ppt/presentation.xml", list), ("ppt/_rels/presentation.xml.rels", rels), ("ppt/slides/slide1.xml", &slide("End")), ("ppt/slides/slide2.xml", &slide("Begin"))]);
        assert_eq!(text("pptx", &b).unwrap(), "[slide 1]\nBegin\n[slide 2]\nEnd\n");
    }
    /// `OFFICE=file.docx`
    #[test]
    #[ignore]
    fn a_real_one() {
        let p = std::env::var("OFFICE").unwrap();
        println!("{}", text(p.rsplit('.').next().unwrap(), &std::fs::read(&p).unwrap()).unwrap_or("nothing".into()));
    }
}
