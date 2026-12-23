use novelist::chapter::from_markdown;
use novelist::count::{characters, exact, rough};

#[test]
fn counts_everything_but_whitespace_and_scene_breaks() {
    let doc = from_markdown("“Hé, *you*!”\n\n* * *\n\nA\u{a0}b\u{3000}漢字 **12**.");
    assert_eq!(characters(&doc), 9 + 7);
    assert_eq!(characters(&from_markdown("")), 0);
    assert_eq!(characters(&from_markdown("* * *")), 0);
}

#[test]
fn rough_is_the_nearest_thousand_in_words() {
    for (n, text) in [
        (0, ""),
        (1, "under a thousand"),
        (999, "under a thousand"),
        (1_000, "about one thousand"),
        (1_499, "about one thousand"),
        (1_500, "about two thousand"),
        (8_412, "about eight thousand"),
        (19_000, "about nineteen thousand"),
        (20_000, "about twenty thousand"),
        (42_300, "about forty-two thousand"),
        (99_499, "about ninety-nine thousand"),
        (99_500, "about 100 thousand"),
        (120_000, "about 120 thousand"),
    ] {
        assert_eq!(rough(n), text, "{n}");
    }
}

#[test]
fn exact_groups_thousands() {
    for (n, text) in
        [(7, "7"), (999, "999"), (1_000, "1,000"), (8_412, "8,412"), (1_050_007, "1,050,007")]
    {
        assert_eq!(exact(n), text);
    }
}
