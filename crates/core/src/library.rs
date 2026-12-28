//! The words of files, and finding the right ones among them.
use crate::talks::stems;
use serde::{Deserialize, Serialize};

/// A file that was read.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Doc {
    pub path: String,
    /// When it was last changed, in UTC, and how large it was then: if either is another, it is read anew.
    pub time: i64,
    pub size: u64,
    pub text: String,
    /// As in `Paper`: how much there is of it, and how much was read.
    pub pages: usize,
    pub read: usize,
    /// Nothing could be read in it.
    pub bad: bool,
}
impl Doc {
    pub fn name(&self) -> &str {
        self.path.rsplit(['\\', '/']).next().unwrap_or(&self.path)
    }
    pub fn ending(&self) -> String {
        self.name().rsplit_once('.').map_or(String::new(), |e| e.1.to_lowercase())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub docs: Vec<Doc>,
}

/// How often a word begins with `stem`, up to a point. "Art" is not in "part".
fn count(text: &str, stem: &str) -> usize {
    text.match_indices(stem).filter(|(i, _)| !text[..*i].ends_with(char::is_alphanumeric)).take(30).count()
}
impl Library {
    /// The files that `words` point to, the best one first; with `newest`, those among them that were changed last.
    /// `endings`: only these kinds of files, if there are any in it.
    pub fn search(&self, words: &str, endings: &[&str], newest: bool) -> Vec<&Doc> {
        let docs: Vec<&Doc> = self.docs.iter().filter(|d| endings.is_empty() || endings.contains(&&d.ending()[..])).collect();
        let stems = stems(words);
        if stems.is_empty() {
            let mut all = docs;
            all.sort_by_key(|d| std::cmp::Reverse(d.time));
            return if newest || !endings.is_empty() { all } else { vec![] };
        }
        let average = docs.iter().map(|d| d.text.len()).sum::<usize>() as f32 / docs.len().max(1) as f32;
        // For each file, how often each word is in it, and whether it is in its name.
        let found: Vec<(Vec<usize>, Vec<bool>, f32)> = docs
            .iter()
            .map(|d| {
                let (text, name) = (d.text.to_lowercase(), d.name().to_lowercase());
                (stems.iter().map(|s| count(&text, s)).collect(), stems.iter().map(|s| count(&name, s) > 0).collect(), 0.4 + 0.6 * d.text.len() as f32 / average.max(1.0))
            })
            .collect();
        // A word that is in every file tells nothing, one that is rare tells a lot.
        let worth: Vec<f32> = (0..stems.len())
            .map(|i| {
                let n = found.iter().filter(|f| f.0[i] > 0 || f.1[i]).count() as f32;
                (1.0 + (docs.len() as f32 - n + 0.5) / (n + 0.5)).ln()
            })
            .collect();
        let score = |(text, name, long): &(Vec<usize>, Vec<bool>, f32)| -> f32 {
            (0..stems.len()).map(|i| worth[i] * (text[i] as f32 * 2.2 / (text[i] as f32 + 1.2 * long) + if name[i] { 2.0 } else { 0.0 })).sum()
        };
        let mut all: Vec<(f32, &Doc)> = found.iter().map(score).zip(docs).filter(|x| x.0 > 0.0).collect();
        let best = all.iter().map(|x| x.0).fold(0.0, f32::max);
        all.retain(|x| x.0 >= best * if newest { 0.5 } else { 0.3 });
        match newest {
            true => all.sort_by_key(|x| std::cmp::Reverse(x.1.time)),
            false => all.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.time.cmp(&a.1.time))),
        }
        all.into_iter().map(|x| x.1).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn library() -> Library {
        let doc = |path: &str, time, text: &str| Doc { path: format!(r"C:\x\{path}"), time, text: text.into(), ..Default::default() };
        Library {
            docs: vec![
                doc("lease.pdf", 5, "The deposit is 2,200 dollars. The rent is due on the first."),
                doc("party.txt", 9, "Things to buy for the party: chips, soda, a cake. Ask Mia about the rent of the hall."),
                doc("old party.txt", 2, "Party of last year. Cake, candles."),
                doc("costs.xlsx", 7, "Rent | 900\nPower | 80"),
            ],
        }
    }
    fn names(l: &Library, words: &str, endings: &[&str], newest: bool) -> Vec<String> {
        l.search(words, endings, newest).iter().map(|d| d.name().to_string()).collect()
    }
    #[test]
    fn finds_the_right_one() {
        let l = library();
        assert_eq!(names(&l, "deposit lease rent", &[], false)[0], "lease.pdf");
        assert_eq!(names(&l, "party cake", &[], false), ["old party.txt", "party.txt"]);
        assert_eq!(names(&l, "party", &[], true), ["party.txt", "old party.txt"]);
        assert_eq!(names(&l, "rent", &["xlsx"], false), ["costs.xlsx"]);
        assert_eq!(names(&l, "", &[], true)[0], "party.txt");
        assert_eq!((names(&l, "", &[], false).len(), names(&l, "submarine", &[], false).len(), names(&l, "arty", &[], false).len()), (0, 0, 0));
    }
}
