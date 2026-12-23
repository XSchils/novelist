//! The editor model: a chapter is a list of paragraphs, each a `String` plus
//! bold/italic runs and a kind. Positions are byte offsets on char boundaries.

use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Bold,
    Italic,
}

impl Format {
    pub fn of(self, s: &mut Style) -> &mut bool {
        match self {
            Format::Bold => &mut s.bold,
            Format::Italic => &mut s.italic,
        }
    }
}

/// `len` bytes of text in one style. A paragraph's runs cover its text exactly,
/// with no empty runs and no two neighbours in the same style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub len: usize,
    pub style: Style,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Normal,
    /// `* * *`. Holds no text; typing into it turns it back into a normal paragraph.
    SceneBreak,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Paragraph {
    text: String,
    runs: Vec<Run>,
    kind: Kind,
}

impl Paragraph {
    pub fn new(text: &str) -> Self {
        let mut p = Self::default();
        p.push(text, Style::default());
        p
    }

    pub fn scene_break() -> Self {
        Self { kind: Kind::SceneBreak, ..Self::default() }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The style typing at `offset` takes: that of the text before it, or
    /// after it at the paragraph's start.
    pub fn style_at(&self, offset: usize) -> Style {
        self.spans().find(|(r, _)| r.end >= offset).map_or(Style::default(), |(_, s)| s)
    }

    /// Each run's byte range in the text, with its style.
    pub fn spans(&self) -> impl Iterator<Item = (Range<usize>, Style)> + '_ {
        spans(&self.runs)
    }

    /// Appends styled text; how a loader builds a paragraph.
    pub fn push(&mut self, s: &str, style: Style) {
        self.insert(self.text.len(), s, style);
    }

    fn insert(&mut self, at: usize, s: &str, style: Style) {
        if s.is_empty() {
            return;
        }
        self.kind = Kind::Normal;
        self.text.insert_str(at, s);
        let tail = split_runs(&mut self.runs, at);
        self.runs.push(Run { len: s.len(), style });
        self.runs.extend(tail);
        normalize(&mut self.runs);
    }

    /// Cuts off the text from `at` into a new normal paragraph.
    fn split_off(&mut self, at: usize) -> Paragraph {
        Paragraph {
            text: self.text.split_off(at),
            runs: split_runs(&mut self.runs, at),
            kind: Kind::Normal,
        }
    }

    fn append(&mut self, other: Paragraph) {
        self.text.push_str(&other.text);
        self.runs.extend(other.runs);
        normalize(&mut self.runs);
    }

    fn remove(&mut self, range: Range<usize>) {
        let tail = self.split_off(range.end);
        self.split_off(range.start);
        self.append(tail);
    }

    fn all_have(&self, range: Range<usize>, f: Format) -> bool {
        self.spans().all(|(r, mut s)| r.end <= range.start || r.start >= range.end || *f.of(&mut s))
    }

    fn set_format(&mut self, range: Range<usize>, f: Format, on: bool) {
        let tail = split_runs(&mut self.runs, range.end);
        let mut mid = split_runs(&mut self.runs, range.start);
        mid.iter_mut().for_each(|r| *f.of(&mut r.style) = on);
        self.runs.extend(mid);
        self.runs.extend(tail);
        normalize(&mut self.runs);
    }
}

/// Splits `runs` at byte `at`, leaving the head in `runs` and returning the tail.
fn split_runs(runs: &mut Vec<Run>, at: usize) -> Vec<Run> {
    let Some((i, (r, _))) = spans(runs).enumerate().find(|(_, (r, _))| at < r.end) else {
        return Vec::new();
    };
    let mut tail = runs.split_off(i);
    if at > r.start {
        runs.push(Run { len: at - r.start, style: tail[0].style });
        tail[0].len -= at - r.start;
    }
    tail
}

fn spans(runs: &[Run]) -> impl Iterator<Item = (Range<usize>, Style)> + '_ {
    runs.iter().scan(0, |end, r| {
        *end += r.len;
        Some((*end - r.len..*end, r.style))
    })
}

fn normalize(runs: &mut Vec<Run>) {
    runs.retain(|r| r.len > 0);
    runs.dedup_by(|next, prev| {
        let same = prev.style == next.style;
        if same {
            prev.len += next.len;
        }
        same
    });
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    pub para: usize,
    pub offset: usize,
}

impl Pos {
    pub fn new(para: usize, offset: usize) -> Self {
        Self { para, offset }
    }
}

/// Always holds at least one paragraph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    paras: Vec<Paragraph>,
}

impl Default for Document {
    fn default() -> Self {
        Self::from_paragraphs(Vec::new())
    }
}

impl Document {
    pub fn from_paragraphs(mut paras: Vec<Paragraph>) -> Self {
        if paras.is_empty() {
            paras.push(Paragraph::default());
        }
        Self { paras }
    }

    pub fn paragraphs(&self) -> &[Paragraph] {
        &self.paras
    }

    /// The position after the last character.
    pub fn end(&self) -> Pos {
        let last = self.paras.len() - 1;
        Pos::new(last, self.paras[last].text.len())
    }

    /// Panics on a position outside the document or inside a UTF-8 character:
    /// that is a caller bug, and silently clamping would corrupt text.
    fn check(&self, pos: Pos) {
        let ok = self.paras.get(pos.para).is_some_and(|p| p.text.is_char_boundary(pos.offset));
        assert!(ok, "invalid position {pos:?}");
    }

    fn check_range(&self, start: Pos, end: Pos) {
        self.check(start);
        self.check(end);
        assert!(start <= end, "range reversed: {start:?}..{end:?}");
    }

    /// Replaces paragraphs `range` with `paras` and returns the old ones.
    /// Keeps at least one paragraph, so `paras` can't be empty.
    pub fn splice(&mut self, range: Range<usize>, paras: Vec<Paragraph>) -> Vec<Paragraph> {
        assert!(!paras.is_empty(), "splice would leave no paragraph");
        self.paras.splice(range, paras).collect()
    }

    /// Inserts `text`, splitting paragraphs at each `\n`. Returns the position after it.
    pub fn insert(&mut self, at: Pos, text: &str, style: Style) -> Pos {
        self.check(at);
        let mut pos = at;
        for (i, line) in text.split('\n').enumerate() {
            if i > 0 {
                pos = self.split(pos);
            }
            self.paras[pos.para].insert(pos.offset, line, style);
            pos.offset += line.len();
        }
        pos
    }

    /// Splits a paragraph at `at` (Enter). Returns the start of the new paragraph.
    pub fn split(&mut self, at: Pos) -> Pos {
        self.check(at);
        let tail = self.paras[at.para].split_off(at.offset);
        self.paras.insert(at.para + 1, tail);
        Pos::new(at.para + 1, 0)
    }

    /// Joins paragraph `para + 1` onto `para`. A scene break on either side is
    /// dropped instead, since it holds no text. Returns the join point.
    pub fn merge(&mut self, para: usize) -> Pos {
        let next = self.paras.remove(para + 1);
        let cur = &mut self.paras[para];
        let offset = cur.text.len();
        match (cur.kind, next.kind) {
            (Kind::SceneBreak, _) => *cur = next,
            (_, Kind::SceneBreak) => {}
            _ => cur.append(next),
        }
        Pos::new(para, offset)
    }

    /// Puts a scene break at `at` (Ctrl+Shift+D), splitting its paragraph, and
    /// returns the start of the paragraph after it. Text before `at` stays
    /// as a paragraph of its own only when there is some.
    pub fn insert_scene_break(&mut self, at: Pos) -> Pos {
        self.check(at);
        let tail = self.paras[at.para].split_off(at.offset);
        let i = at.para + usize::from(at.offset > 0);
        self.paras.splice(i..at.para + 1, [Paragraph::scene_break(), tail]);
        Pos::new(i + 1, 0)
    }

    /// Deletes `start..end`, merging the end paragraph into the start one. Returns `start`.
    pub fn delete(&mut self, start: Pos, end: Pos) -> Pos {
        self.check_range(start, end);
        if start.para == end.para {
            self.paras[start.para].remove(start.offset..end.offset);
            return start;
        }
        self.paras[end.para].remove(0..end.offset);
        self.paras[start.para].split_off(start.offset);
        self.paras.drain(start.para + 1..end.para);
        self.merge(start.para);
        start
    }

    /// Each paragraph of `start..end` with the byte range of it inside.
    fn spans(&self, start: Pos, end: Pos) -> impl Iterator<Item = (usize, Range<usize>)> {
        (start.para..=end.para).map(move |i| {
            let s = if i == start.para { start.offset } else { 0 };
            let e = if i == end.para { end.offset } else { self.paras[i].text.len() };
            (i, s..e)
        })
    }

    /// The plain text of `start..end` with `\n` between paragraphs; a scene
    /// break inside it copies as `* * *`.
    pub fn text(&self, start: Pos, end: Pos) -> String {
        self.check_range(start, end);
        self.spans(start, end)
            .map(|(i, r)| match self.paras[i].kind {
                // At the range's end only its start is in, which holds nothing.
                Kind::SceneBreak if i < end.para => "* * *",
                _ => &self.paras[i].text[r],
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Turns `f` off if all of `start..end` has it, otherwise on for all of it.
    pub fn toggle_format(&mut self, start: Pos, end: Pos, f: Format) {
        self.check_range(start, end);
        let ranges: Vec<_> = self.spans(start, end).collect();
        let on = !ranges.iter().all(|(i, r)| self.paras[*i].all_have(r.clone(), f));
        for (i, r) in ranges {
            self.paras[i].set_format(r, f, on);
        }
    }
}

/// Pasted text made plain: each line becomes a paragraph, blank lines between
/// them go, and so do control characters and (when there are several lines)
/// the spaces around each. A single line keeps them, as it may go mid-sentence.
pub fn clean_paste(s: &str) -> String {
    let s: String = s
        .chars()
        .filter_map(|c| match c {
            // Word's line break (\v), form feed and the Unicode separators.
            '\r' | '\u{b}' | '\u{c}' | '\u{2028}' | '\u{2029}' => Some('\n'),
            '\t' => Some(' '),
            '\n' => Some(c),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect();
    let lines: Vec<&str> = s.split('\n').filter(|l| !l.trim().is_empty()).collect();
    match lines[..] {
        [one] => one.to_string(),
        _ => lines.iter().map(|l| l.trim()).collect::<Vec<_>>().join("\n"),
    }
}

impl Document {
    /// The chapter as HTML paragraphs for Inkstone, with `<b>`/`<i>` around
    /// each styled run and a scene break as the text `* * *` (Inkstone drops
    /// alignment). Empty paragraphs are left out, as Markdown leaves them.
    pub fn html(&self) -> String {
        let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let para = |p: &Paragraph| match p.kind {
            Kind::SceneBreak => "* * *".to_string(),
            Kind::Normal => p
                .spans()
                .map(|(r, s)| {
                    let tag = |on: bool, t| on.then_some(t).unwrap_or(["", ""]);
                    let (b, i) = (tag(s.bold, ["<b>", "</b>"]), tag(s.italic, ["<i>", "</i>"]));
                    format!("{}{}{}{}{}", b[0], i[0], esc(&p.text[r]), i[1], b[1])
                })
                .collect(),
        };
        self.paras
            .iter()
            .map(para)
            .filter(|s| !s.is_empty())
            .map(|s| format!("<p>{s}</p>"))
            .collect()
    }
}

/// Wraps an HTML fragment in the CF_HTML header Windows expects: byte offsets
/// of the document and the fragment in the UTF-8 that follows.
pub fn cf_html(fragment: &str) -> String {
    const HEAD: usize = 105; // The header below with 10-digit offsets.
    let start = HEAD + "<html><body><!--StartFragment-->".len();
    let end = start + fragment.len();
    let total = end + "<!--EndFragment--></body></html>".len();
    format!(
        "Version:0.9\r\nStartHTML:{HEAD:010}\r\nEndHTML:{total:010}\r\nStartFragment:{start:010}\r\nEndFragment:{end:010}\r\n<html><body><!--StartFragment-->{fragment}<!--EndFragment--></body></html>"
    )
}
