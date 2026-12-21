//! The scroll position is an anchor: the paragraph at the top of the view and
//! how far into it the view starts. Only paragraphs near the view are ever
//! measured, so no total document height is needed.

/// Space below each paragraph, in DIPs.
pub const GAP: f32 = 14.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scroll {
    pub para: usize,
    /// DIPs of `para` (its height plus `GAP`) above the anchor line.
    pub offset: f32,
}

impl Scroll {
    /// Moves `delta` DIPs (positive is down) and returns how far it really
    /// moved. It stops at the top, and when the document's end reaches the
    /// middle of a `view`-tall view. `height(i)` is paragraph `i`'s height.
    pub fn scroll_by(
        &mut self,
        delta: f32,
        view: f32,
        count: usize,
        mut height: impl FnMut(usize) -> f32,
    ) -> f32 {
        let mut block = |i| height(i) + GAP;
        let mut moved = delta;
        self.offset += delta;
        while self.para + 1 < count && self.offset >= block(self.para) {
            self.offset -= block(self.para);
            self.para += 1;
        }
        let mut below = -self.offset;
        let mut i = self.para;
        while i < count && below < view / 2.0 {
            below += block(i);
            i += 1;
        }
        if below < view / 2.0 {
            self.offset -= view / 2.0 - below;
            moved -= view / 2.0 - below;
        }
        while self.offset < 0.0 && self.para > 0 {
            self.para -= 1;
            self.offset += block(self.para);
        }
        if self.offset < 0.0 {
            moved -= self.offset;
            self.offset = 0.0;
        }
        moved
    }
}
