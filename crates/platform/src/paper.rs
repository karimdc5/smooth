//! Words out of pictures and PDF files. Windows draws the pages and reads them, on this computer; so a scan is
//! as good as any other file.
use crate::image::Pixels;
use windows::core::*;
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Graphics::Imaging::{BitmapDecoder, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::StorageFile;
use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};
use windows::Win32::Foundation::E_FAIL;

/// How wide a page is drawn. Small print is still read well, and it takes a fraction of a second.
const WIDE: u32 = 1700;

pub struct Pdf {
    /// What was read, page after page.
    pub pages: Vec<String>,
    /// How many there are, also those that were not read.
    pub count: usize,
}

/// The first `most` pages. `so_far` hears how many are done and returns whether to go on.
pub fn pdf(path: &str, most: usize, mut so_far: impl FnMut(usize, usize) -> bool) -> Result<Pdf> {
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.replace('/', "\\")))?.join()?;
    let doc = PdfDocument::LoadFromFileAsync(&file)?.join()?;
    let count = doc.PageCount()? as usize;
    let eyes = eyes()?;
    let mut pages = vec![];
    for i in 0..count.min(most) {
        if !so_far(i, count) {
            break;
        }
        let page = doc.GetPage(i as u32)?;
        let o = PdfPageRenderOptions::new()?;
        o.SetDestinationWidth(WIDE)?;
        let s = InMemoryRandomAccessStream::new()?;
        page.RenderWithOptionsToStreamAsync(&s, &o)?.join()?;
        s.Seek(0)?;
        let b = BitmapDecoder::CreateAsync(&s)?.join()?.GetSoftwareBitmapAsync()?.join()?;
        let _ = page.Close();
        // One page that cannot be read does not spoil the others.
        pages.push(read(&eyes, &b).unwrap_or_default());
    }
    Ok(Pdf { pages, count })
}

/// What is written in a picture; empty if nothing is.
pub fn words(p: &Pixels) -> Result<String> {
    let w = DataWriter::new()?;
    w.WriteBytes(&p.bgra)?;
    let b = SoftwareBitmap::CreateCopyFromBuffer(&w.DetachBuffer()?, BitmapPixelFormat::Bgra8, p.w as i32, p.h as i32)?;
    read(&eyes()?, &b)
}

fn eyes() -> Result<OcrEngine> {
    // Without a language pack for any of the user's languages there is none.
    OcrEngine::TryCreateFromUserProfileLanguages().or_else(|_| {
        let l = OcrEngine::AvailableRecognizerLanguages()?.into_iter().next().ok_or(Error::from(E_FAIL))?;
        OcrEngine::TryCreateFromLanguage(&l)
    })
}

fn read(eyes: &OcrEngine, b: &SoftwareBitmap) -> Result<String> {
    let mut lines = vec![];
    for l in eyes.RecognizeAsync(b)?.join()?.Lines()? {
        let mut at: Option<[f32; 4]> = None;
        for w in l.Words()? {
            let r = w.BoundingRect()?;
            let (x, y) = (r.X + r.Width, r.Y + r.Height);
            at = Some(at.map_or([r.X, r.Y, x, y], |a| [a[0].min(r.X), a[1].min(r.Y), a[2].max(x), a[3].max(y)]));
        }
        if let Some(at) = at {
            lines.push(Line { at, text: l.Text()?.to_string_lossy() });
        }
    }
    Ok(order(lines, b.PixelWidth()? as f32))
}

struct Line {
    /// Left, top, right, bottom.
    at: [f32; 4],
    text: String,
}
/// The lines as one would read them. What stands side by side in a table belongs together, but the columns of
/// a page of a magazine do not.
fn order(mut lines: Vec<Line>, wide: f32) -> String {
    let long = |l: &&Line| l.at[2] - l.at[0] > wide * 0.27;
    let half = |l: &&Line| l.at[2] < wide * 0.53 || l.at[0] > wide * 0.47;
    let (all, halves) = (lines.iter().filter(long).count(), lines.iter().filter(long).filter(half).count());
    let right = lines.iter().filter(long).filter(|l| l.at[0] > wide * 0.47).count();
    let columns = all >= 12 && halves * 10 >= all * 8 && right * 4 >= all;
    if columns {
        // The left one from top to bottom, then the right one.
        lines.sort_by(|a, b| (a.at[0] > wide * 0.47).cmp(&(b.at[0] > wide * 0.47)).then(a.at[1].total_cmp(&b.at[1])));
    } else {
        lines.sort_by(|a, b| a.at[1].total_cmp(&b.at[1]));
    }
    let mut rows: Vec<Vec<Line>> = vec![];
    for l in lines {
        let same = rows.last().is_some_and(|r| {
            let f = &r[0].at;
            let mid = (l.at[1] + l.at[3]) / 2.0;
            mid > f[1] && mid < f[3] && r.iter().all(|o| l.at[0] >= o.at[2] || l.at[2] <= o.at[0])
        });
        match rows.last_mut() {
            Some(r) if same => r.push(l),
            _ => rows.push(vec![l]),
        }
    }
    let mut out = String::new();
    let mut end: Option<(f32, f32)> = None;
    for mut r in rows {
        r.sort_by(|a, b| a.at[0].total_cmp(&b.at[0]));
        let (top, bottom) = (r[0].at[1], r[0].at[3]);
        // A gap larger than a line is a new paragraph.
        if let Some((was, high)) = end {
            out += if top - was > high * 1.1 || top < was - high * 3.0 { "\n\n" } else { "\n" };
        }
        out += &r.iter().map(|l| l.text.trim()).collect::<Vec<_>>().join("   ");
        end = Some((bottom, bottom - top));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn line(x: f32, y: f32, w: f32, text: &str) -> Line {
        Line { at: [x, y, x + w, y + 20.0], text: text.into() }
    }
    #[test]
    fn a_table_is_read_row_by_row() {
        let l = vec![line(700.0, 52.0, 80.0, "$20"), line(50.0, 50.0, 100.0, "Tea"), line(50.0, 75.0, 100.0, "Milk"), line(700.0, 77.0, 80.0, "$3"), line(50.0, 160.0, 90.0, "Thanks")];
        assert_eq!(order(l, 1000.0), "Tea   $20\nMilk   $3\n\nThanks");
    }
    #[test]
    fn columns_are_read_one_after_the_other() {
        let l = (0..16).map(|i| line(if i % 2 == 0 { 50.0 } else { 520.0 }, 50.0 + 25.0 * (i / 2) as f32, 420.0, if i % 2 == 0 { "l" } else { "r" })).collect();
        assert_eq!(order(l, 1000.0).split_whitespace().collect::<String>(), "llllllllrrrrrrrr");
    }
    /// `PAPER=file.pdf`, or a picture.
    #[test]
    #[ignore]
    fn a_real_paper() {
        crate::util::thread("mta", || {});
        let p = std::env::var("PAPER").unwrap();
        let since = std::time::Instant::now();
        if p.ends_with(".pdf") {
            let d = pdf(&p, 40, |_, _| true).unwrap();
            println!("{} of {} pages in {:?}\n{}", d.pages.len(), d.count, since.elapsed(), d.pages.join("\n=====\n"));
        } else {
            println!("{}\nin {:?}", words(&crate::image::load(&p, 2000).unwrap()).unwrap(), since.elapsed());
        }
    }
}
