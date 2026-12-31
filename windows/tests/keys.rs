use novelist::keys::{COLUMN, GUIDE, KEYS, lines};
use novelist::layout::{FONT_SIZE, LINE, Layouts};

#[test]
fn the_guide_fits_its_columns_and_a_small_screen() {
    let layouts = Layouts::new().unwrap();
    let width = |s| layouts.line(s, FONT_SIZE, false).unwrap().1;
    for (key, does) in GUIDE.iter().copied().flatten().flat_map(|(_, keys)| *keys) {
        assert!(width(key) < KEYS - 10.0, "{key}");
        assert!(width(does) < COLUMN - KEYS - 10.0, "{does}");
    }
    // 1920x1080 at 175%, less the title and the line under it.
    let room = 1080.0 / 1.75 - 40.0 - LINE;
    assert!(GUIDE.iter().all(|c| lines(c) as f32 * LINE < room));
}
