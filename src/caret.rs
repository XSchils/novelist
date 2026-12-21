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
            Move::DocEnd => Caret::at(doc_end(doc)),
        };
    }

    /// The caret's x and line top, in DIPs from its paragraph's top-left.
    pub fn point(&self, doc: &Document, layouts: &mut Layouts) -> (f32, f32) {
        let l = &layouts.get(doc, self.pos.para).0;
        let u = to_u16(doc.paragraphs()[self.pos.para].text(), self.pos.offset);
        let up = self.upstream && u > 0;
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        unsafe { l.HitTestTextPosition(u - up as u32, up, &mut x, &mut y, &mut m) }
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
            (true, _) => return Caret::at(doc_end(doc)),
            (false, p) if i > 0 => (p, i - 1),
            (false, p) if p > 0 => (p - 1, lines(&layouts.get(doc, p - 1).0).len() - 1),
            (false, _) => return Caret::default(),
        };
        let ls = lines(&layouts.get(doc, para).0);
        let y = ls[..line].iter().map(|m| m.height).sum::<f32>() + ls[line].height / 2.0;
        Caret {
            goal: Some(x),
            ..Caret::hit(doc, layouts, para, x, y)
        }
    }

    /// The caret nearest (x, y), in DIPs from paragraph `para`'s top-left.
    pub fn hit(doc: &Document, layouts: &mut Layouts, para: usize, x: f32, y: f32) -> Caret {
        let l = layouts.get(doc, para).0.clone();
        let lines = lines(&l);
        let (mut line, mut top, mut start) = (0, 0.0, 0);
        while line + 1 < lines.len() && y >= top + lines[line].height {
            top += lines[line].height;
            start += lines[line].length;
            line += 1;
        }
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
            goal: None,
        }
    }
}

/// What a click selects, and what a drag after it extends by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Char,
    Word,
    Para,
}

/// The unit around `p`. For a word that is the run of word characters,
/// spaces or punctuation there, preferring a word on either side.
pub fn around(doc: &Document, unit: Unit, p: Pos) -> (Pos, Pos) {
    let text = doc.paragraphs()[p.para].text();
    let (head, tail) = text.split_at(p.offset);
    let (after, before) = (tail.chars().next(), head.chars().next_back());
    let c = match unit {
        Unit::Char => return (p, p),
        Unit::Para => return (Pos::new(p.para, 0), Pos::new(p.para, text.len())),
        Unit::Word => [after, before]
            .into_iter()
            .flatten()
            .find(|&c| class(c) == 1)
            .or(after.or(before)),
    };
    let Some(c) = c else { return (p, p) };
    let start = class_start(head, c).unwrap_or(p.offset);
    let end = tail
        .find(|ch| class(ch) != class(c))
        .map_or(text.len(), |i| p.offset + i);
    (Pos::new(p.para, start), Pos::new(p.para, end))
}

/// The text between a fixed anchor and the caret; empty when they meet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Selection {
    pub anchor: Pos,
    pub caret: Caret,
}

impl Selection {
    pub fn at(caret: Caret) -> Self {
        Self {
            anchor: caret.pos,
            caret,
        }
    }

    /// Start and end, in document order.
    pub fn range(&self) -> (Pos, Pos) {
        let (a, c) = (self.anchor, self.caret.pos);
        (a.min(c), a.max(c))
    }

    /// A navigation key. With `extend` (Shift) the anchor stays put; without
    /// it, Left/Right on a selection go to its start or end.
    pub fn apply(&mut self, mv: Move, extend: bool, doc: &Document, layouts: &mut Layouts) {
        let (s, e) = self.range();
        if !extend && s != e && matches!(mv, Move::Left | Move::Right) {
            *self = Selection::at(Caret::at(if mv == Move::Left { s } else { e }));
            return;
        }
        self.caret.apply(mv, doc, layouts);
        if !extend {
            self.anchor = self.caret.pos;
        }
    }

    /// Typing: replaces the selection with `text` (where `\n` splits the
    /// paragraph) in the style before it, leaving the caret after it.
    pub fn replace(&mut self, text: &str, doc: &mut Document, layouts: &mut Layouts) {
        let (s, e) = self.range();
        let style = doc.paragraphs()[s.para].style_at(s.offset);
        doc.delete(s, e);
        let end = doc.insert(s, text, style);
        layouts.replace(s.para..e.para + 1, end.para - s.para + 1);
        *self = Selection::at(Caret::at(end));
    }

    /// A drag from `from` (the unit first clicked) to the unit around `to`.
    pub fn select(&mut self, doc: &Document, unit: Unit, from: (Pos, Pos), to: Caret) {
        let (s, e) = around(doc, unit, to.pos);
        let at = |p| if p == to.pos { to } else { Caret::at(p) };
        *self = if s < from.0 {
            Selection {
                anchor: from.1,
                caret: at(s),
            }
        } else {
            Selection {
                anchor: from.0,
                caret: at(e.max(from.1)),
            }
        };
    }
}

/// The selection's rectangles (left, top, right, bottom) in paragraph `para`,
/// in DIPs from its top-left. Running on past the paragraph's end shows a
/// sliver there, so selected empty paragraphs and scene breaks show too.
pub fn highlight(
    doc: &Document,
    layouts: &mut Layouts,
    para: usize,
    (s, e): (Pos, Pos),
) -> Vec<[f32; 4]> {
    if s == e || para < s.para || para > e.para {
        return Vec::new();
    }
    let l = layouts.get(doc, para).0.clone();
    let lines = lines(&l);
    let text = doc.paragraphs()[para].text();
    // A scene break's layout holds `* * *`, so take the length from the layout.
    let len: u32 = lines.iter().map(|m| m.length).sum();
    let a = if s.para == para {
        to_u16(text, s.offset)
    } else {
        0
    };
    let b = if e.para == para {
        to_u16(text, e.offset)
    } else {
        len
    };
    let mut v = Vec::new();
    if a < b {
        let mut n = 0;
        let _ = unsafe { l.HitTestTextRange(a, b - a, 0.0, 0.0, None, &mut n) };
        let mut m = vec![DWRITE_HIT_TEST_METRICS::default(); n as usize];
        unsafe { l.HitTestTextRange(a, b - a, 0.0, 0.0, Some(&mut m), &mut n) }
            .expect("DirectWrite hit test");
        v.extend(
            m.iter()
                .map(|m| [m.left, m.top, m.left + m.width, m.top + m.height]),
        );
    }
    if e.para > para {
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        unsafe { l.HitTestTextPosition(len, false, &mut x, &mut y, &mut m) }
            .expect("DirectWrite hit test");
        let top: f32 = lines[..lines.len() - 1].iter().map(|m| m.height).sum();
        let h = lines[lines.len() - 1].height;
        v.push([x, top, x + h / 4.0, top + h]);
    }
    v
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
    Pos::new(p.para, class_start(head, c).unwrap_or(head.len()))
}

/// Where the run of characters in `c`'s class that ends `head` starts.
fn class_start(head: &str, c: char) -> Option<usize> {
    head.char_indices()
        .rev()
        .take_while(|&(_, ch)| class(ch) == class(c))
        .last()
        .map(|(i, _)| i)
}

fn doc_end(doc: &Document) -> Pos {
    let n = doc.paragraphs().len();
    Pos::new(n - 1, doc.paragraphs()[n - 1].text().len())
}
