use novelist::caret::{Caret, Move, Selection, Unit, around, highlight};
use novelist::document::{Document, Paragraph, Pos, Style};
use novelist::layout::{LINE, Layouts};

const BOLD: Style = Style { bold: true, italic: false };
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

fn go(c: &mut Caret, mv: Move, doc: &Document, l: &mut Layouts) -> Pos {
    c.apply(mv, doc, l);
    c.pos
}

#[test]
fn left_and_right_cross_paragraphs_and_stop_at_the_ends() {
    let (doc, mut l) = setup();
    let mut c = Caret::at(Pos::new(0, LONG.len()));
    assert_eq!(go(&mut c, Move::Right, &doc, &mut l), Pos::new(1, 0));
    assert_eq!(go(&mut c, Move::Right, &doc, &mut l), Pos::new(2, 0));
    assert_eq!(go(&mut c, Move::Left, &doc, &mut l), Pos::new(1, 0));
    assert_eq!(go(&mut c, Move::Left, &doc, &mut l), Pos::new(0, LONG.len()));
    let mut c = Caret::default();
    assert_eq!(go(&mut c, Move::Left, &doc, &mut l), Pos::new(0, 0));
    let end = go(&mut c, Move::DocEnd, &doc, &mut l);
    assert_eq!(end, Pos::new(2, "Short one, here.".len()));
    assert_eq!(go(&mut c, Move::Right, &doc, &mut l), end);
    assert_eq!(go(&mut c, Move::DocStart, &doc, &mut l), Pos::new(0, 0));
}

#[test]
fn left_and_right_step_whole_characters() {
    let doc = Document::from_paragraphs(vec![Paragraph::new("é漢😀")]);
    let mut l = Layouts::new().unwrap();
    l.set_width(200.0);
    let mut c = Caret::default();
    let offsets: Vec<_> = (0..3).map(|_| go(&mut c, Move::Right, &doc, &mut l).offset).collect();
    assert_eq!(offsets, [2, 5, 9]);
    assert_eq!(go(&mut c, Move::Left, &doc, &mut l).offset, 5);
}

#[test]
fn word_moves_stop_at_word_starts_and_cross_paragraphs() {
    let text = "Hello, world  don't stop.";
    let doc = Document::from_paragraphs(vec![Paragraph::new(text), Paragraph::new("Next")]);
    let mut l = Layouts::new().unwrap();
    l.set_width(400.0);
    let mut c = Caret::default();
    let rights: Vec<_> = (0..7).map(|_| go(&mut c, Move::WordRight, &doc, &mut l)).collect();
    let p = |o| Pos::new(0, o);
    assert_eq!(rights, [p(5), p(7), p(14), p(20), p(24), p(25), Pos::new(1, 0)]);
    let lefts: Vec<_> = (0..7).map(|_| go(&mut c, Move::WordLeft, &doc, &mut l)).collect();
    assert_eq!(lefts, [p(25), p(24), p(20), p(14), p(7), p(5), p(0)]);
}

#[test]
fn home_and_end_use_the_visual_line() {
    let (doc, mut l) = setup();
    let mut c = Caret::default();
    let end = go(&mut c, Move::LineEnd, &doc, &mut l);
    // Wrapped after a space, and the caret stays on the first line.
    assert!(end.offset < LONG.len() && LONG[..end.offset].ends_with(' '));
    assert!(c.upstream);
    assert_eq!(c.point(&doc, &mut l).1, 0.0);
    assert_eq!(go(&mut c, Move::LineStart, &doc, &mut l), Pos::new(0, 0));
    // On the second line, Home goes to the wrap point, now drawn below.
    c.apply(Move::Down, &doc, &mut l);
    assert_eq!(go(&mut c, Move::LineStart, &doc, &mut l), end);
    assert!(!c.upstream);
    assert_eq!(c.point(&doc, &mut l), (0.0, LINE));
}

#[test]
fn up_and_down_keep_the_column_across_wraps_and_paragraphs() {
    let (doc, mut l) = setup();
    let start = Pos::new(0, 4);
    let mut c = Caret::at(start);
    let x0 = c.point(&doc, &mut l).0;
    let mut wrapped = 0;
    while go(&mut c, Move::Down, &doc, &mut l).para == 0 {
        wrapped += 1;
        let (x, y) = c.point(&doc, &mut l);
        assert_eq!(y, wrapped as f32 * LINE);
        assert!((x - x0).abs() < 12.0, "x {x} drifted from {x0}");
    }
    assert!(wrapped >= 2, "the paragraph should wrap");
    assert_eq!(c.pos, Pos::new(1, 0), "into the scene break");
    let p = go(&mut c, Move::Down, &doc, &mut l);
    assert_eq!(p.para, 2);
    assert!((c.point(&doc, &mut l).0 - x0).abs() < 12.0);
    // Back up the same way lands where it started.
    for _ in 0..wrapped + 2 {
        c.apply(Move::Up, &doc, &mut l);
    }
    assert_eq!(c.pos, start);
}

#[test]
fn up_and_down_past_the_edges_go_to_the_start_and_end() {
    let (doc, mut l) = setup();
    let mut c = Caret::at(Pos::new(2, 3));
    assert_eq!(go(&mut c, Move::Down, &doc, &mut l), Pos::new(2, 16));
    let mut c = Caret::at(Pos::new(0, 3));
    assert_eq!(go(&mut c, Move::Up, &doc, &mut l), Pos::new(0, 0));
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
    h.change(&mut doc, &mut l, &mut s, None, now, |d, s| s.replace("slow\nfast ", None, d));
    assert_eq!(texts(&doc), ["The slow", "fast one, here."]);
    assert_eq!(s, Selection::at(Caret::at(Pos::new(1, 5))));
    let mut fresh = Layouts::new().unwrap();
    fresh.set_width(200.0);
    for i in 0..2 {
        assert_eq!(l.get(&doc, i).1, fresh.get(&doc, i).1);
    }
    assert_eq!(l.get(&doc, 0).1, LINE);
    // An empty selection just inserts; empty text with a selection deletes.
    s.replace("!", None, &mut doc);
    s.anchor = Pos::new(0, 0);
    s.replace("", None, &mut doc);
    assert_eq!(texts(&doc), ["one, here."]);
}

#[test]
fn typing_takes_the_style_before_it() {
    let mut p = Paragraph::default();
    p.push("ab", BOLD);
    p.push("cd", Style::default());
    let mut doc = Document::from_paragraphs(vec![p]);
    let mut s = Selection::at(Caret::at(Pos::new(0, 2)));
    s.replace("X", None, &mut doc);
    s = Selection::at(Caret::at(Pos::new(0, 0)));
    s.replace("Y", None, &mut doc);
    let p = &doc.paragraphs()[0];
    assert_eq!(p.text(), "YabXcd");
    assert_eq!(p.style_at(4), BOLD);
    assert_eq!(p.style_at(5), Style::default());
    assert_eq!(p.spans().next(), Some((0..4, BOLD)));
}

#[test]
fn replace_types_in_the_given_style() {
    let mut doc = Document::from_paragraphs(vec![Paragraph::new("ab")]);
    let mut s = Selection::at(Caret::at(Pos::new(0, 1)));
    assert_eq!(s.style(&doc), Style::default());
    s.replace("X", Some(BOLD), &mut doc);
    assert_eq!(s.style(&doc), BOLD);
    s.replace("Y", None, &mut doc);
    assert_eq!(doc.paragraphs()[0].text(), "aXYb");
    assert_eq!(doc.paragraphs()[0].style_at(3), BOLD);
}
