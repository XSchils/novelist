use novelist::caret::{Caret, Selection};
use novelist::document::{Document, Paragraph, Pos};
use novelist::ime::Composition;
use novelist::layout::Layouts;

fn setup() -> (Document, Layouts) {
    let doc =
        Document::from_paragraphs(vec![Paragraph::new("日本 text"), Paragraph::scene_break()]);
    let mut l = Layouts::new().unwrap();
    l.set_width(300.0);
    (doc, l)
}

#[test]
fn shows_the_composition_inline_and_puts_the_paragraph_back() {
    let (mut doc, mut l) = setup();
    let at = Pos::new(0, "日本".len());
    let c = Composition::new(&doc, at);
    // Typing かな: the cursor at its end.
    let sel = c.show(&mut doc, &mut l, "かな", &[0, 0], 2);
    assert_eq!(doc.paragraphs()[0].text(), "日本かな text");
    assert_eq!(sel, Selection::at(Caret::at(Pos::new(0, at.offset + 6))));
    // Each update replaces the last; the clause being converted is selected.
    let sel = c.show(&mut doc, &mut l, "仮名𠀋で", &[2, 2, 1, 1, 0], 0);
    assert_eq!(doc.paragraphs()[0].text(), "日本仮名𠀋で text");
    let start = at.offset + "仮名".len();
    assert_eq!(sel.range(), (Pos::new(0, start), Pos::new(0, start + 4)));
    assert_eq!(c.restore(&mut doc, &mut l), Selection::at(Caret::at(at)));
    assert_eq!(doc.paragraphs()[0], Paragraph::new("日本 text"));
}

#[test]
fn a_scene_break_comes_back_after_a_cancelled_composition() {
    let (mut doc, mut l) = setup();
    let c = Composition::new(&doc, Pos::new(1, 0));
    c.show(&mut doc, &mut l, "あ", &[0], 1);
    assert_eq!(doc.paragraphs()[1].text(), "あ");
    c.restore(&mut doc, &mut l);
    assert_eq!(doc.paragraphs()[1], Paragraph::scene_break());
}
