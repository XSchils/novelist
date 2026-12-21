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
        Self {
            kind: Kind::SceneBreak,
            ..Self::default()
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn runs(&self) -> &[Run] {
        &self.runs
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The style typing at `offset` takes: that of the text before it, or
    /// after it at the paragraph's start.
    pub fn style_at(&self, offset: usize) -> Style {
        let mut end = 0;
        self.runs
            .iter()
            .find(|r| {
                end += r.len;
                end >= offset
            })
            .map_or(Style::default(), |r| r.style)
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
        self.runs.push(Run {
            len: s.len(),
            style,
        });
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
        let mut end = 0;
        self.runs.iter().all(|r| {
            let start = end;
            end += r.len;
            end <= range.start
                || start >= range.end
                || match f {
                    Format::Bold => r.style.bold,
                    Format::Italic => r.style.italic,
                }
        })
    }

    fn set_format(&mut self, range: Range<usize>, f: Format, on: bool) {
        let tail = split_runs(&mut self.runs, range.end);
        let mut mid = split_runs(&mut self.runs, range.start);
        mid.iter_mut().for_each(|r| match f {
            Format::Bold => r.style.bold = on,
            Format::Italic => r.style.italic = on,
        });
        self.runs.extend(mid);
        self.runs.extend(tail);
        normalize(&mut self.runs);
    }
}

/// Splits `runs` at byte `at`, leaving the head in `runs` and returning the tail.
fn split_runs(runs: &mut Vec<Run>, at: usize) -> Vec<Run> {
    let mut start = 0;
    for i in 0..runs.len() {
        let end = start + runs[i].len;
        if at < end {
            let mut tail = runs.split_off(i);
            let head = at - start;
            if head > 0 {
                runs.push(Run {
                    len: head,
                    style: tail[0].style,
                });
                tail[0].len -= head;
            }
            return tail;
        }
        start = end;
    }
    Vec::new()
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

    /// Panics on a position outside the document or inside a UTF-8 character:
    /// that is a caller bug, and silently clamping would corrupt text.
    fn check(&self, pos: Pos) {
        let ok = self
            .paras
            .get(pos.para)
            .is_some_and(|p| p.text.is_char_boundary(pos.offset));
        assert!(ok, "invalid position {pos:?}");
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

    /// Deletes `start..end`, merging the end paragraph into the start one. Returns `start`.
    pub fn delete(&mut self, start: Pos, end: Pos) -> Pos {
        self.check(start);
        self.check(end);
        assert!(start <= end, "delete range reversed: {start:?}..{end:?}");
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

    /// The plain text of `start..end` with `\n` between paragraphs; a scene
    /// break inside it copies as `* * *`.
    pub fn text(&self, start: Pos, end: Pos) -> String {
        self.check(start);
        self.check(end);
        assert!(start <= end, "text range reversed: {start:?}..{end:?}");
        let mut out = Vec::new();
        let range = start.para..=end.para;
        for (i, p) in range.clone().zip(&self.paras[range]) {
            out.push(match p.kind {
                // At the range's end only its start is in, which holds nothing.
                Kind::SceneBreak if i < end.para => "* * *",
                _ => {
                    let s = if i == start.para { start.offset } else { 0 };
                    let e = if i == end.para {
                        end.offset
                    } else {
                        p.text.len()
                    };
                    &p.text[s..e]
                }
            });
        }
        out.join("\n")
    }

    /// Turns `f` off if all of `start..end` has it, otherwise on for all of it.
    pub fn toggle_format(&mut self, start: Pos, end: Pos, f: Format) {
        self.check(start);
        self.check(end);
        assert!(start <= end, "format range reversed: {start:?}..{end:?}");
        let ranges: Vec<_> = (start.para..=end.para)
            .map(|i| {
                let s = if i == start.para { start.offset } else { 0 };
                let e = if i == end.para {
                    end.offset
                } else {
                    self.paras[i].text.len()
                };
                (i, s..e)
            })
            .collect();
        let on = !ranges
            .iter()
            .all(|(i, r)| self.paras[*i].all_have(r.clone(), f));
        for (i, r) in ranges {
            self.paras[i].set_format(r, f, on);
        }
    }
}

/// Pasted text made plain: each line becomes a paragraph, blank lines between
/// them go, and so do control characters and (when there are several lines)
/// the spaces around each. A single line keeps them, as it may go mid-sentence.
pub fn clean_paste(s: &str) -> String {
    let s = s.replace("\r\n", "\n");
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
        _ => lines
            .iter()
            .map(|l| l.trim())
            .collect::<Vec<_>>()
            .join("\n"),
    }
}
