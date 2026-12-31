//! Where the writer left off: the chapter, caret and scroll position, kept
//! in a small text file so the next launch opens on the same spot.

use crate::caret::Caret;
use crate::document::{Document, Pos};
use crate::scroll::Scroll;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub path: PathBuf,
    pub caret: Caret,
    pub scroll: Scroll,
}

impl Spot {
    /// `para offset upstream top-para top-offset`, then the chapter's path
    /// on a line of its own.
    pub fn to_text(&self) -> String {
        let (c, s) = (&self.caret, &self.scroll);
        let up = c.upstream as u8;
        let line = format!("{} {} {up} {} {}", c.pos.para, c.pos.offset, s.para, s.offset);
        format!("{line}\n{}\n", self.path.display())
    }

    /// Reads [`Spot::to_text`]; `None` for anything else.
    pub fn parse(text: &str) -> Option<Self> {
        let (line, path) = text.trim_end().split_once('\n')?;
        let n: Vec<&str> = line.split(' ').collect();
        let [para, offset, up, top, into] = n[..] else { return None };
        let pos = Pos::new(para.parse().ok()?, offset.parse().ok()?);
        Some(Self {
            path: path.into(),
            caret: Caret { pos, upstream: up == "1", goal: None },
            scroll: Scroll { para: top.parse().ok()?, offset: into.parse().ok()? },
        })
    }

    /// Moves the spot inside `doc`, which may have been edited elsewhere
    /// since: past the end goes to the last paragraph, inside a character
    /// to its start.
    pub fn fit(mut self, doc: &Document) -> Self {
        let last = doc.paragraphs().len() - 1;
        let pos = &mut self.caret.pos;
        pos.para = pos.para.min(last);
        pos.offset = doc.paragraphs()[pos.para].text().floor_char_boundary(pos.offset);
        if self.scroll.para > last || !self.scroll.offset.is_finite() {
            self.scroll = Scroll { para: last, offset: 0.0 };
        }
        self
    }
}
