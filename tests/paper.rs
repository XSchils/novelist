use novelist::paper::{PAPERS, parse};

/// WCAG contrast between two 0xRRGGBB colours.
fn contrast(a: u32, b: u32) -> f32 {
    let light = |c: u32| {
        let part = |shift: u32| {
            let v = (c >> shift & 0xFF) as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0) + 0.05
    };
    let (a, b) = (light(a), light(b));
    a.max(b) / a.min(b)
}

#[test]
fn every_page_is_readable() {
    for p in &PAPERS {
        let page = p.page;
        assert!(contrast(p.ink, page) > 7.0, "ink on {page:06X}");
        assert!(contrast(p.ink, p.mark) > 7.0, "selected ink on {page:06X}");
        assert!(contrast(p.soft, page) > 4.5, "soft on {page:06X}");
        assert!(contrast(p.mark, page) > 1.3, "mark on {page:06X}");
        // Faint on purpose, but no fainter than it was on white.
        assert!(contrast(p.faint, page) > 1.69, "faint on {page:06X}");
    }
}

#[test]
fn the_saved_page_comes_back_and_anything_else_is_the_first() {
    for i in 0..PAPERS.len() {
        assert_eq!(parse(&i.to_string()), i);
    }
    for t in ["", "garbage", "-1", "4", "99999999999999999999"] {
        assert_eq!(parse(t), 0, "{t:?}");
    }
    assert_eq!(parse("2\r\n"), 2);
}
