//! One cached DirectWrite layout per paragraph, rebuilt only when the column
//! width changes.

use crate::document::{Document, Kind, Paragraph};
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::{Result, w};

pub const FONT_SIZE: f32 = 20.0;
/// Height of every line, in DIPs.
pub const LINE: f32 = FONT_SIZE * 1.5;
const TITLE_SIZE: f32 = FONT_SIZE * 1.6;
const NOTE_SIZE: f32 = FONT_SIZE * 0.85;

pub struct Layouts {
    dw: IDWriteFactory,
    format: IDWriteTextFormat,
    width: f32,
    cache: Vec<Option<(IDWriteTextLayout, f32)>>,
}

impl Layouts {
    pub fn new() -> Result<Self> {
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let format = dw.CreateTextFormat(
                w!("Georgia"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                FONT_SIZE,
                w!("en-us"),
            )?;
            // Uniform, so a fallback font (say for 漢字) can't make one line taller.
            format.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, LINE, LINE * 0.8)?;
            Ok(Self { dw, format, width: 0.0, cache: Vec::new() })
        }
    }

    pub fn width(&self) -> f32 {
        self.width
    }

    pub fn set_width(&mut self, width: f32) {
        if width != self.width {
            self.width = width;
            self.cache.clear();
        }
    }

    /// The chapter title at the column width: centred, larger, with its own
    /// line height. Returns it and its height.
    pub fn title(&self, text: &str) -> Result<(IDWriteTextLayout, f32)> {
        let text: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let l = self.dw.CreateTextLayout(&text, &self.format, self.width, f32::MAX)?;
            let all = DWRITE_TEXT_RANGE { startPosition: 0, length: text.len() as u32 };
            l.SetFontSize(TITLE_SIZE, all)?;
            l.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, TITLE_SIZE * 1.25, TITLE_SIZE)?;
            l.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            measured(l)
        }
    }

    /// Another chapter opened: drops every layout.
    pub fn clear(&mut self) {
        self.cache.clear();
    }

    /// One unwrapped line at the column width, italic for `italic`. Returns
    /// it and the width of its text.
    pub fn line(&self, text: &str, italic: bool) -> Result<(IDWriteTextLayout, f32)> {
        let text: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let l = self.dw.CreateTextLayout(&text, &self.format, self.width, LINE)?;
            l.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            if italic {
                let all = DWRITE_TEXT_RANGE { startPosition: 0, length: text.len() as u32 };
                l.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, all)?;
            }
            let mut m = DWRITE_TEXT_METRICS::default();
            l.GetMetrics(&mut m)?;
            Ok((l, m.widthIncludingTrailingWhitespace))
        }
    }

    /// One italic line smaller than the text, and its width.
    pub fn note(&self, text: &str) -> Result<(IDWriteTextLayout, f32)> {
        let (l, _) = self.line(text, true)?;
        let length = text.encode_utf16().count() as u32;
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe {
            l.SetFontSize(NOTE_SIZE, DWRITE_TEXT_RANGE { startPosition: 0, length })?;
            l.GetMetrics(&mut m)?;
        }
        Ok((l, m.width))
    }

    /// Paragraphs `old` were replaced by `count` others: drops their layouts.
    pub fn replace(&mut self, old: std::ops::Range<usize>, count: usize) {
        if old.start < self.cache.len() {
            let end = old.end.min(self.cache.len());
            self.cache.splice(old.start..end, std::iter::repeat_n(None, count));
        }
    }

    /// Paragraph `i`'s layout and height.
    pub fn get(&mut self, doc: &Document, i: usize) -> &(IDWriteTextLayout, f32) {
        self.cache.resize(doc.paragraphs().len(), None);
        let (dw, format, width) = (&self.dw, &self.format, self.width);
        self.cache[i].get_or_insert_with(|| {
            build(dw, format, width, &doc.paragraphs()[i]).expect("DirectWrite layout")
        })
    }
}

fn build(
    dw: &IDWriteFactory,
    format: &IDWriteTextFormat,
    width: f32,
    p: &Paragraph,
) -> Result<(IDWriteTextLayout, f32)> {
    let scene = p.kind() == Kind::SceneBreak;
    let text: Vec<u16> = if scene { "* * *" } else { p.text() }.encode_utf16().collect();
    unsafe {
        let l = dw.CreateTextLayout(&text, format, width, f32::MAX)?;
        if scene {
            l.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        }
        // Runs are in bytes; DirectWrite ranges are in UTF-16 units.
        let mut start = 0;
        for (r, style) in p.spans() {
            let length = p.text()[r].encode_utf16().count() as u32;
            let range = DWRITE_TEXT_RANGE { startPosition: start, length };
            if style.bold {
                l.SetFontWeight(DWRITE_FONT_WEIGHT_BOLD, range)?;
            }
            if style.italic {
                l.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, range)?;
            }
            start += length;
        }
        measured(l)
    }
}

/// The layout with its height.
fn measured(l: IDWriteTextLayout) -> Result<(IDWriteTextLayout, f32)> {
    let mut m = DWRITE_TEXT_METRICS::default();
    unsafe { l.GetMetrics(&mut m)? };
    Ok((l, m.height))
}
