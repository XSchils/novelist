//! The caret and how each navigation key moves it. Moves within a paragraph's
//! wrapped lines hit-test its DirectWrite layout.

use crate::document::{Document, Pos};
use crate::layout::Layouts;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::BOOL;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Left,
    Right,
    WordLeft,
    WordRight,
    LineStart,
    LineEnd,
    Up,
    Down,
    DocStart,
    DocEnd,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Caret {
    pub pos: Pos,
    /// At a wrap point, sit at the end of the line above rather than the
    /// start of the next one (after End, or Up/Down landing there).
    pub upstream: bool,
    /// The x that a run of Up/Down keeps aiming for.
    pub goal: Option<f32>,
}

impl Caret {
    pub fn at(pos: Pos) -> Self {
        Self {
            pos,
            ..Self::default()
        }
    }

    pub fn apply(&mut self, mv: Move, doc: &Document, layouts: &mut Layouts) {
        let p = self.pos;
        let n = doc.paragraphs().len();
        let text = doc.paragraphs()[p.para].text();
        *self = match mv {
            Move::Left => Caret::at(left(doc, p)),
            Move::Right => Caret::at(right(doc, p)),
            Move::WordLeft => Caret::at(word_left(doc, p)),
            Move::WordRight => Caret::at(word_right(doc, p)),
            Move::LineStart => {
                let (_, _, start) = self.line(doc, layouts);
                Caret::at(Pos::new(p.para, to_byte(text, start)))
            }
            Move::LineEnd => {
                let (lines, i, start) = self.line(doc, layouts);
                Caret {
                    pos: Pos::new(p.para, to_byte(text, start + lines[i].length)),
                    upstream: i + 1 < lines.len(),
                    goal: None,
                }
            }
            Move::Up | Move::Down => self.vertical(doc, layouts, mv == Move::Down),
            Move::DocStart => Caret::default(),
            Move::DocEnd => Caret::at(Pos::new(n - 1, doc.paragraphs()[n - 1].text().len())),
        };
    }

    /// The caret's x and line top, in DIPs from its paragraph's top-left.
    pub fn point(&self, doc: &Document, layouts: &mut Layouts) -> (f32, f32) {
        let l = &layouts.get(doc, self.pos.para).0;
        let u = to_u16(doc.paragraphs()[self.pos.para].text(), self.pos.offset);
        let (at, trailing) = if self.upstream && u > 0 {
            (u - 1, true)
        } else {
            (u, false)
        };
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        unsafe { l.HitTestTextPosition(at, trailing, &mut x, &mut y, &mut m) }
            .expect("DirectWrite hit test");
        // The hit test's top is the glyphs' top, so take the line's from its metrics.
        let (lines, i, _) = self.line(doc, layouts);
        (x, lines[..i].iter().map(|m| m.height).sum())
    }

    /// The caret paragraph's lines, the caret's line and where that line starts (UTF-16).
    fn line(
        &self,
        doc: &Document,
        layouts: &mut Layouts,
    ) -> (Vec<DWRITE_LINE_METRICS>, usize, u32) {
        let lines = lines(&layouts.get(doc, self.pos.para).0);
        let u = to_u16(doc.paragraphs()[self.pos.para].text(), self.pos.offset);
        let mut start = 0;
        for (i, m) in lines.iter().enumerate() {
            let end = start + m.length;
            if u < end || (self.upstream && u == end) || i + 1 == lines.len() {
                return (lines, i, start);
            }
            start = end;
        }
        unreachable!("a layout always has a line")
    }

    /// One visual line up or down, aiming for the same x. Past the first or
    /// last line it goes to the document's start or end.
    fn vertical(&self, doc: &Document, layouts: &mut Layouts, down: bool) -> Caret {
        let x = self.goal.unwrap_or_else(|| self.point(doc, layouts).0);
        let (lines_here, i, _) = self.line(doc, layouts);
        let n = doc.paragraphs().len();
        let (para, line) = match (down, self.pos.para) {
            (true, p) if i + 1 < lines_here.len() => (p, i + 1),
            (true, p) if p + 1 < n => (p + 1, 0),
            (true, _) => return Caret::at(Pos::new(n - 1, doc.paragraphs()[n - 1].text().len())),
            (false, p) if i > 0 => (p, i - 1),
            (false, p) if p > 0 => (p - 1, lines(&layouts.get(doc, p - 1).0).len() - 1),
            (false, _) => return Caret::default(),
        };
        let l = layouts.get(doc, para).0.clone();
        let lines = lines(&l);
        let top: f32 = lines[..line].iter().map(|m| m.height).sum();
        let start: u32 = lines[..line].iter().map(|m| m.length).sum();
        let (mut trailing, mut inside) = (BOOL::default(), BOOL::default());
        let mut m = DWRITE_HIT_TEST_METRICS::default();
        unsafe {
            l.HitTestPoint(
                x,
                top + lines[line].height / 2.0,
                &mut trailing,
                &mut inside,
                &mut m,
            )
        }
        .expect("DirectWrite hit test");
        let u = m.textPosition + if trailing.as_bool() { m.length } else { 0 };
        Caret {
            pos: Pos::new(para, to_byte(doc.paragraphs()[para].text(), u)),
            upstream: u == start + lines[line].length && line + 1 < lines.len(),
            goal: Some(x),
        }
    }
}

fn lines(l: &IDWriteTextLayout) -> Vec<DWRITE_LINE_METRICS> {
    let mut n = 0;
    // Fails with "buffer too small" but reports the count.
    let _ = unsafe { l.GetLineMetrics(None, &mut n) };
    let mut v = vec![DWRITE_LINE_METRICS::default(); n as usize];
    unsafe { l.GetLineMetrics(Some(&mut v), &mut n) }.expect("DirectWrite line metrics");
    v
}

fn to_u16(text: &str, byte: usize) -> u32 {
    text[..byte].encode_utf16().count() as u32
}

/// The byte offset of UTF-16 position `u`. A scene break's layout shows
/// `* * *` but its text is empty, so every position there maps to 0.
fn to_byte(text: &str, u: u32) -> usize {
    let mut n = 0;
    for (i, c) in text.char_indices() {
        if n >= u {
            return i;
        }
        n += c.len_utf16() as u32;
    }
    text.len()
}

// ponytail: steps by char, so a combining mark or emoji sequence takes several
// presses; step by DirectWrite clusters (GetClusterMetrics) if that bites.
fn left(doc: &Document, p: Pos) -> Pos {
    match doc.paragraphs()[p.para].text()[..p.offset]
        .char_indices()
        .next_back()
    {
        Some((i, _)) => Pos::new(p.para, i),
        None if p.para > 0 => Pos::new(p.para - 1, doc.paragraphs()[p.para - 1].text().len()),
        None => p,
    }
}

fn right(doc: &Document, p: Pos) -> Pos {
    match doc.paragraphs()[p.para].text()[p.offset..].chars().next() {
        Some(c) => Pos::new(p.para, p.offset + c.len_utf8()),
        None if p.para + 1 < doc.paragraphs().len() => Pos::new(p.para + 1, 0),
        None => p,
    }
}

/// Whitespace, word characters (with apostrophes, so "don't" is one word) or punctuation.
fn class(c: char) -> u8 {
    if c.is_whitespace() {
        0
    } else if c.is_alphanumeric() || c == '\'' || c == '’' {
        1
    } else {
        2
    }
}

/// To the start of the next word, or the paragraph's end.
fn word_right(doc: &Document, p: Pos) -> Pos {
    let text = doc.paragraphs()[p.para].text();
    let Some(c) = text[p.offset..].chars().next() else {
        return right(doc, p);
    };
    let skip = |from: usize, f: &dyn Fn(char) -> bool| {
        text[from..]
            .find(|ch| !f(ch))
            .map_or(text.len(), |k| from + k)
    };
    let word_end = skip(p.offset, &|ch| class(ch) == class(c));
    Pos::new(p.para, skip(word_end, &char::is_whitespace))
}

/// To the start of this or the previous word, or the paragraph's start.
fn word_left(doc: &Document, p: Pos) -> Pos {
    let head = doc.paragraphs()[p.para].text()[..p.offset].trim_end();
    if p.offset == 0 {
        return left(doc, p);
    }
    let Some(c) = head.chars().next_back() else {
        return Pos::new(p.para, 0);
    };
    let start = head
        .char_indices()
        .rev()
        .take_while(|&(_, ch)| class(ch) == class(c))
        .last()
        .map_or(head.len(), |(i, _)| i);
    Pos::new(p.para, start)
}
