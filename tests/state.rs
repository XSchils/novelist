use novelist::caret::Caret;
use novelist::chapter::from_markdown;
use novelist::document::Pos;
use novelist::scroll::Scroll;
use novelist::state::Spot;

fn spot(para: usize, offset: usize, top: usize) -> Spot {
    Spot {
        path: r"C:\Users\me\AppData\Roaming\Novelist\library\My Book\007 Rain on glass.md".into(),
        caret: Caret { pos: Pos::new(para, offset), upstream: true, goal: Some(3.0) },
        scroll: Scroll { para: top, offset: 12.5 },
    }
}

#[test]
fn a_spot_round_trips_through_its_text() {
    let s = spot(3, 17, 2);
    let back = Spot::parse(&s.to_text()).unwrap();
    assert_eq!(back, Spot { caret: Caret { goal: None, ..s.caret }, ..s });
}

#[test]
fn anything_else_parses_to_none() {
    for t in ["", "garbage", "1 2 3\nC:\\a.md", "1 2 0 3 x\nC:\\a.md", "1 2 0 3 4"] {
        assert_eq!(Spot::parse(t), None, "{t:?}");
    }
}

#[test]
fn fit_pulls_a_stale_spot_back_inside_the_chapter() {
    let doc = from_markdown("Café\n\nEnd\n");
    // Offset 4 is inside the two-byte é of the first paragraph.
    let s = spot(0, 4, 1).fit(&doc);
    assert_eq!((s.caret.pos, s.scroll), (Pos::new(0, 3), Scroll { para: 1, offset: 12.5 }));
    let s = spot(9, 99, 9).fit(&doc);
    assert_eq!((s.caret.pos, s.scroll), (Pos::new(1, 3), Scroll { para: 1, offset: 0.0 }));
}
