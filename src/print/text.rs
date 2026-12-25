//! What a document's pages say, as the Manager and the client are told it.

use xerox_documents::reading::Line;

/// The most characters of an answer, but for its first page.
const MOST: usize = 60_000;

/// What pages say, one after the other from the one asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Texts {
    /// Every page's width and height in points.
    pub pages: Vec<(f32, f32)>,
    pub texts: Vec<Vec<Line>>,
}

impl Texts {
    /// The pages from `page` on, counted from 1, that go in one answer;
    /// None if there is no such page.
    pub fn from(pages: Vec<(f32, f32)>, page: usize, mut text: impl FnMut(usize) -> Vec<Line>) -> Option<Texts> {
        if page == 0 || page > pages.len() {
            return None;
        }
        let (mut texts, mut long) = (Vec::new(), 0);
        for n in page..=pages.len() {
            let lines = text(n);
            long += lines.iter().map(|l| l.ends.len()).sum::<usize>();
            if long > MOST && !texts.is_empty() {
                break;
            }
            texts.push(lines);
        }
        Some(Texts { pages, texts })
    }

    pub fn json(&self) -> serde_json::Value {
        let texts: Vec<Vec<_>> = self.texts.iter().map(|page| page.iter().map(line).collect()).collect();
        serde_json::json!({"pages": self.pages, "texts": texts})
    }
}

fn line(l: &Line) -> serde_json::Value {
    // A tenth of a point is less than a dot of a screen.
    let tenth = |v: f32| (f64::from(v) * 10.0).round() / 10.0;
    let ends: Vec<f64> = l.ends.iter().map(|e| tenth(*e)).collect();
    serde_json::json!({"at": [tenth(l.at.0), tenth(l.at.1)], "toward": [l.toward.0, l.toward.1], "size": tenth(l.size), "text": l.text, "ends": ends})
}
