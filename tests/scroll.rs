use novelist::scroll::{GAP, Scroll};

const HEIGHTS: [f32; 4] = [100.0, 50.0, 200.0, 80.0];
const VIEW: f32 = 300.0;

fn by(s: &mut Scroll, delta: f32) -> f32 {
    s.scroll_by(delta, VIEW, HEIGHTS.len(), |i| HEIGHTS[i])
}

/// Distance from the document's start to the anchor.
fn abs(s: Scroll) -> f32 {
    HEIGHTS[..s.para].iter().map(|h| h + GAP).sum::<f32>() + s.offset
}

#[test]
fn moves_across_paragraphs() {
    let mut s = Scroll::default();
    assert_eq!(by(&mut s, 120.0), 120.0);
    assert_eq!(s.para, 1);
    assert_eq!(s.offset, 120.0 - (100.0 + GAP));
    assert_eq!(by(&mut s, -20.0), -20.0);
    assert_eq!(s.para, 0);
    assert_eq!(abs(s), 100.0);
}

#[test]
fn stops_at_the_top() {
    let mut s = Scroll::default();
    by(&mut s, 30.0);
    assert_eq!(by(&mut s, -100.0), -30.0);
    assert_eq!(s, Scroll::default());
}

#[test]
fn stops_when_the_end_reaches_the_middle_of_the_view() {
    let mut s = Scroll::default();
    let total: f32 = HEIGHTS.iter().map(|h| h + GAP).sum();
    let moved = by(&mut s, 10_000.0);
    assert_eq!(moved, total - VIEW / 2.0);
    assert_eq!(abs(s), total - VIEW / 2.0);
    assert_eq!(by(&mut s, 50.0), 0.0);
}

#[test]
fn short_document_does_not_scroll() {
    let mut s = Scroll::default();
    assert_eq!(s.scroll_by(40.0, 10_000.0, 2, |_| 20.0), 0.0);
    assert_eq!(s, Scroll::default());
}

#[test]
fn zero_delta_normalises_after_paragraphs_shrink() {
    // Offset past paragraph 0, as after a resize made it shorter.
    let mut s = Scroll {
        para: 0,
        offset: 150.0,
    };
    assert_eq!(by(&mut s, 0.0), 0.0);
    assert_eq!(s.para, 1);
    assert_eq!(abs(s), 150.0);
}
