//! An IME composition shown inline. While it is typed, the composition
//! string sits in the document, outside undo; the paragraph it went into is
//! kept so it can be put back before the result is typed in as an edit.

use crate::caret::{Caret, Selection, to_byte, to_u16};
use crate::document::{Document, Paragraph, Pos};
use crate::layout::Layouts;
use windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_RANGE;

/// GCS_COMPATTR values for the clause being converted.
const TARGET: [u8; 2] = [1, 3];

pub struct Composition {
    /// Where it starts, and its paragraph as it was before.
    pub at: Pos,
    para: Paragraph,
}

impl Composition {
    pub fn new(doc: &Document, at: Pos) -> Self {
        Self {
            at,
            para: doc.paragraphs()[at.para].clone(),
        }
    }

    /// Shows `text` (underlined) in place of the last one. `attrs` holds an
    /// attribute per UTF-16 unit and `cursor` is a UTF-16 index. Returns the
    /// selection to show: the clause being converted, or else the cursor.
    pub fn show(
        &self,
        doc: &mut Document,
        layouts: &mut Layouts,
        text: &str,
        attrs: &[u8],
        cursor: usize,
    ) -> Selection {
        self.restore(doc, layouts);
        let style = self.para.style_at(self.at.offset);
        doc.insert(self.at, text, style);
        let start = to_u16(doc.paragraphs()[self.at.para].text(), self.at.offset);
        let len = text.encode_utf16().count() as u32;
        let range = DWRITE_TEXT_RANGE {
            startPosition: start,
            length: len,
        };
        unsafe { layouts.get(doc, self.at.para).0.SetUnderline(true, range) }
            .expect("DirectWrite underline");
        let at = |u: usize| Pos::new(self.at.para, self.at.offset + to_byte(text, u as u32));
        let target = attrs.iter().position(|a| TARGET.contains(a));
        match target {
            Some(s) => {
                let n = attrs[s..].iter().take_while(|a| TARGET.contains(a)).count();
                Selection {
                    anchor: at(s),
                    caret: Caret::at(at(s + n)),
                }
            }
            None => Selection::at(Caret::at(at(cursor))),
        }
    }

    /// Puts the paragraph back as it was. Returns the caret where it started.
    pub fn restore(&self, doc: &mut Document, layouts: &mut Layouts) -> Selection {
        let i = self.at.para;
        doc.splice(i..i + 1, vec![self.para.clone()]);
        layouts.replace(i..i + 1, 1);
        Selection::at(Caret::at(self.at))
    }
}
