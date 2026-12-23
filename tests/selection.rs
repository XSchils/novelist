use novelist::caret::{Caret, Move, Selection, Unit, around, highlight};
use novelist::document::{Document, Paragraph, Pos};
use novelist::layout::{LINE, Layouts};

const LONG: &str =
    "The quick brown fox jumps over the lazy dog and keeps on running far away from home.";

fn setup() -> (Document, Layouts) {
    let doc = Document::from_paragraphs(vec![
        Paragraph::new(LONG),
        Paragraph::scene_break(),
        Paragraph::new("Short one, here."),
    ]);
    let mut l = Layouts::new().unwrap();
    l.set_width(200.0);
    (doc, l)
}

#[test]
fn hit_finds_the_position_under_a_point() {
    let (doc, mut l) = setup();
    assert_eq!(Caret::hit(&doc, &mut l, 0, -5.0, -5.0).pos, Pos::new(0, 0));
    // The second line starts where a Down from the start lands.
    let mut c = Caret::default();
    c.apply(Move::Down, &doc, &mut l);
    let h = Caret::hit(&doc, &mut l, 0, 0.0, LINE * 1.5);
    assert_eq!((h.pos, h.upstream), (c.pos, false));
    // Right of a wrapped line: its end, shown on that line.
    let end = Caret::hit(&doc, &mut l, 0, 500.0, LINE * 0.5);
    assert_eq!((end.pos, end.upstream), (c.pos, true));
    // Below the last line: the paragraph's end.
    let last = Caret::hit(&doc, &mut l, 0, 500.0, 1000.0);
    assert_eq!(last.pos, Pos::new(0, LONG.len()));
    assert_eq!(Caret::hit(&doc, &mut l, 1, 100.0, 5.0).pos, Pos::new(1, 0));
}

#[test]
fn around_picks_words_spaces_punctuation_and_paragraphs() {
    let (doc, _) = setup();
    let w = |o| around(&doc, Unit::Word, Pos::new(2, o));
    // "Short one, here."
    assert_eq!(w(7), (Pos::new(2, 6), Pos::new(2, 9)));
    // Right after a word's last letter still picks the word.
    assert_eq!(w(5), (Pos::new(2, 0), Pos::new(2, 5)));
    assert_eq!(w(15), (Pos::new(2, 11), Pos::new(2, 15)));
    assert_eq!(w(16), (Pos::new(2, 15), Pos::new(2, 16)));
    assert_eq!(w(9), (Pos::new(2, 6), Pos::new(2, 9)));
    assert_eq!(w(10), (Pos::new(2, 10), Pos::new(2, 11)));
    assert_eq!(around(&doc, Unit::Word, Pos::new(1, 0)), (Pos::new(1, 0), Pos::new(1, 0)));
    assert_eq!(around(&doc, Unit::Para, Pos::new(2, 3)), (Pos::new(2, 0), Pos::new(2, 16)));
    let p = Pos::new(0, 4);
    assert_eq!(around(&doc, Unit::Char, p), (p, p));
}

#[test]
fn shift_extends_and_plain_left_right_collapse() {
    let (doc, mut l) = setup();
    let mut s = Selection::at(Caret::at(Pos::new(2, 6)));
    s.apply(Move::WordRight, true, &doc, &mut l);
    s.apply(Move::Right, true, &doc, &mut l);
    assert_eq!(s.range(), (Pos::new(2, 6), Pos::new(2, 10)));
    s.apply(Move::Up, true, &doc, &mut l);
    assert_eq!(s.anchor, Pos::new(2, 6));
    assert_eq!(s.range().1, Pos::new(2, 6));
    let start = s.range().0;
    s.apply(Move::Left, false, &doc, &mut l);
    assert_eq!(s, Selection::at(Caret::at(start)));
    // Collapsing to the end, then a plain move moves both ends.
    let mut s = Selection { anchor: Pos::new(2, 0), caret: Caret::at(Pos::new(2, 5)) };
    s.apply(Move::Right, false, &doc, &mut l);
    assert_eq!(s.range(), (Pos::new(2, 5), Pos::new(2, 5)));
    s.apply(Move::Right, false, &doc, &mut l);
    assert_eq!(s.range(), (Pos::new(2, 6), Pos::new(2, 6)));
}

#[test]
fn drags_extend_by_the_unit_first_clicked() {
    let (doc, _) = setup();
    let mut s = Selection::default();
    let from = around(&doc, Unit::Word, Pos::new(2, 7));
    s.select(&doc, Unit::Word, from, Caret::at(Pos::new(2, 12)));
    assert_eq!((s.anchor, s.caret.pos), (Pos::new(2, 6), Pos::new(2, 15)));
    s.select(&doc, Unit::Word, from, Caret::at(Pos::new(2, 2)));
    assert_eq!((s.anchor, s.caret.pos), (Pos::new(2, 9), Pos::new(2, 0)));
    // Inside the first word: just that word.
    s.select(&doc, Unit::Word, from, Caret::at(Pos::new(2, 8)));
    assert_eq!(s.range(), from);
    let from = around(&doc, Unit::Para, Pos::new(2, 3));
    s.select(&doc, Unit::Para, from, Caret::at(Pos::new(0, 10)));
    assert_eq!((s.anchor, s.caret.pos), (Pos::new(2, 16), Pos::new(0, 0)));
    // By character, the caret keeps where the pointer put it.
    let to = Caret { pos: Pos::new(0, 20), upstream: true, goal: None };
    let a = Pos::new(2, 3);
    s.select(&doc, Unit::Char, (a, a), to);
    assert_eq!(s, Selection { anchor: a, caret: to });
}

#[test]
fn highlight_covers_selected_lines_and_marks_paragraph_ends() {
    let (doc, mut l) = setup();
    let all = (Pos::new(0, 0), Pos::new(2, 16));
    assert!(highlight(&doc, &mut l, 0, (Pos::new(0, 3), Pos::new(0, 3))).is_empty());
    // A wrapped paragraph: one rectangle per line, plus the end sliver.
    let wrapped = highlight(&doc, &mut l, 0, all);
    let lines = wrapped.len() - 1;
    assert!(lines > 1);
    assert_eq!(wrapped[lines][1], lines as f32 * LINE - LINE);
    // The scene break's stars and the last paragraph without a sliver.
    assert_eq!(highlight(&doc, &mut l, 1, all).len(), 2);
    assert_eq!(highlight(&doc, &mut l, 2, all).len(), 1);
    // A selection ending at a scene break's start leaves it unmarked.
    let to_break = (Pos::new(0, 0), Pos::new(1, 0));
    assert!(highlight(&doc, &mut l, 1, to_break).is_empty());
}

fn texts(doc: &Document) -> Vec<&str> {
    doc.paragraphs().iter().map(|p| p.text()).collect()
}

#[test]
fn typing_replaces_the_selection_and_refreshes_layouts() {
    let (mut doc, mut l) = setup();
    // Lay out every paragraph first, so stale cache entries would show.
    for i in 0..3 {
        l.get(&doc, i);
    }
    let mut s = Selection { anchor: Pos::new(0, 4), caret: Caret::at(Pos::new(2, 6)) };
    let now = std::time::Instant::now();
    let mut h = novelist::history::History::default();
    h.change(&mut doc, &mut l, &mut s, None, now, |d, s| s.replace("slow\nfast ", d));
    assert_eq!(texts(&doc), ["The slow", "fast one, here."]);
    assert_eq!(s, Selection::at(Caret::at(Pos::new(1, 5))));
    let mut fresh = Layouts::new().unwrap();
    fresh.set_width(200.0);
    for i in 0..2 {
        assert_eq!(l.get(&doc, i).1, fresh.get(&doc, i).1);
    }
    assert_eq!(l.get(&doc, 0).1, LINE);
    // An empty selection just inserts; empty text with a selection deletes.
    s.replace("!", &mut doc);
    s.anchor = Pos::new(0, 0);
    s.replace("", &mut doc);
    assert_eq!(texts(&doc), ["one, here."]);
}

#[test]
fn typing_takes_the_style_before_it() {
    use novelist::document::Style;
    let bold = Style { bold: true, italic: false };
    let mut p = Paragraph::default();
    p.push("ab", bold);
    p.push("cd", Style::default());
    let mut doc = Document::from_paragraphs(vec![p]);
    let mut s = Selection::at(Caret::at(Pos::new(0, 2)));
    s.replace("X", &mut doc);
    s = Selection::at(Caret::at(Pos::new(0, 0)));
    s.replace("Y", &mut doc);
    let p = &doc.paragraphs()[0];
    assert_eq!(p.text(), "YabXcd");
    assert_eq!(p.style_at(4), bold);
    assert_eq!(p.style_at(5), Style::default());
    assert_eq!(p.spans().next(), Some((0..4, bold)));
}

#[test]
fn replace_as_types_in_the_given_style() {
    use novelist::document::Style;
    let bold = Style { bold: true, italic: false };
    let mut doc = Document::from_paragraphs(vec![Paragraph::new("ab")]);
    let mut s = Selection::at(Caret::at(Pos::new(0, 1)));
    assert_eq!(s.style(&doc), Style::default());
    s.replace_as("X", bold, &mut doc);
    assert_eq!(s.style(&doc), bold);
    s.replace("Y", &mut doc);
    assert_eq!(doc.paragraphs()[0].text(), "aXYb");
    assert_eq!(doc.paragraphs()[0].style_at(3), bold);
}
