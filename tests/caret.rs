use novelist::caret::{Caret, Move};
use novelist::document::{Document, Paragraph, Pos};
use novelist::layout::{LINE, Layouts};

const LONG: &str =
    "The quick brown fox jumps over the lazy dog and keeps on running far away from home.";

fn setup() -> (Document, Layouts) {
    let doc = Document::from_paragraphs(vec![
        Paragraph::new(LONG),
        Paragraph::scene_break(),
        Paragraph::new("Short one here."),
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
    assert_eq!(
        go(&mut c, Move::Left, &doc, &mut l),
        Pos::new(0, LONG.len())
    );
    let mut c = Caret::default();
    assert_eq!(go(&mut c, Move::Left, &doc, &mut l), Pos::new(0, 0));
    let end = go(&mut c, Move::DocEnd, &doc, &mut l);
    assert_eq!(end, Pos::new(2, "Short one here.".len()));
    assert_eq!(go(&mut c, Move::Right, &doc, &mut l), end);
    assert_eq!(go(&mut c, Move::DocStart, &doc, &mut l), Pos::new(0, 0));
}

#[test]
fn left_and_right_step_whole_characters() {
    let doc = Document::from_paragraphs(vec![Paragraph::new("é漢😀")]);
    let mut l = Layouts::new().unwrap();
    l.set_width(200.0);
    let mut c = Caret::default();
    let offsets: Vec<_> = (0..3)
        .map(|_| go(&mut c, Move::Right, &doc, &mut l).offset)
        .collect();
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
    let rights: Vec<_> = (0..7)
        .map(|_| go(&mut c, Move::WordRight, &doc, &mut l))
        .collect();
    let p = |o| Pos::new(0, o);
    assert_eq!(
        rights,
        [p(5), p(7), p(14), p(20), p(24), p(25), Pos::new(1, 0)]
    );
    let lefts: Vec<_> = (0..7)
        .map(|_| go(&mut c, Move::WordLeft, &doc, &mut l))
        .collect();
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
    assert_eq!(go(&mut c, Move::Down, &doc, &mut l), Pos::new(2, 15));
    let mut c = Caret::at(Pos::new(0, 3));
    assert_eq!(go(&mut c, Move::Up, &doc, &mut l), Pos::new(0, 0));
}
