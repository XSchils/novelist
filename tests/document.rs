use novelist::document::{Document, Kind, Paragraph, Pos, Style, cf_html, clean_paste};

const B: Style = Style { bold: true, italic: false };
const I: Style = Style { bold: false, italic: true };
const BI: Style = Style { bold: true, italic: true };
const P: Style = Style { bold: false, italic: false };

fn texts(d: &Document) -> Vec<&str> {
    d.paragraphs().iter().map(|p| p.text()).collect()
}

/// Runs as (text, style) so failures are readable.
fn runs(d: &Document, para: usize) -> Vec<(&str, Style)> {
    let p = &d.paragraphs()[para];
    p.spans().map(|(r, s)| (&p.text()[r], s)).collect()
}

fn doc(paras: &[&str]) -> Document {
    Document::from_paragraphs(paras.iter().map(|s| Paragraph::new(s)).collect())
}

/// Backspace at the start of paragraph `i + 1`.
fn merge(d: &mut Document, i: usize) {
    d.delete(Pos::new(i, d.paragraphs()[i].text().len()), Pos::new(i + 1, 0));
}

#[test]
fn new_document_has_one_empty_paragraph() {
    let d = Document::from_paragraphs(vec![]);
    assert_eq!(texts(&d), [""]);
    assert!(runs(&d, 0).is_empty());
}

#[test]
fn insert_multibyte_in_middle_and_edges() {
    let mut d = doc(&["héllo"]);
    // 'é' is two bytes, so offset 3 is just after it.
    let end = d.insert(Pos::new(0, 3), "ñ€", B);
    assert_eq!(end, Pos::new(0, 3 + 2 + 3));
    d.insert(Pos::new(0, 0), "«", P);
    let len = d.paragraphs()[0].text().len();
    d.insert(Pos::new(0, len), "»", I);
    assert_eq!(texts(&d), ["«hé\u{f1}€llo»"]);
    assert_eq!(runs(&d, 0), [("«hé", P), ("ñ€", B), ("llo", P), ("»", I)]);
}

#[test]
fn insert_same_style_merges_runs() {
    let mut d = doc(&["ab"]);
    d.insert(Pos::new(0, 1), "x", P);
    assert_eq!(runs(&d, 0), [("axb", P)]);
}

#[test]
fn insert_with_newlines_splits() {
    let mut d = doc(&["start end"]);
    let end = d.insert(Pos::new(0, 6), "one\n\ntwo ", B);
    assert_eq!(end, Pos::new(2, 4));
    assert_eq!(texts(&d), ["start one", "", "two end"]);
    assert_eq!(runs(&d, 2), [("two ", B), ("end", P)]);
}

#[test]
#[should_panic(expected = "is_char_boundary")]
fn insert_inside_a_character_panics() {
    doc(&["é"]).insert(Pos::new(0, 1), "x", P);
}

#[test]
#[should_panic(expected = "out of bounds")]
fn insert_past_last_paragraph_panics() {
    doc(&["a"]).insert(Pos::new(1, 0), "x", P);
}

#[test]
fn split_at_start_middle_and_end() {
    let mut d = Document::from_paragraphs(vec![]);
    d.insert(Pos::new(0, 0), "aé", P);
    d.insert(Pos::new(0, 3), "bç", B);
    // "aébç": split inside the bold run, after the plain one.
    assert_eq!(d.insert(Pos::new(0, 4), "\n", P), Pos::new(1, 0));
    assert_eq!(texts(&d), ["aéb", "ç"]);
    assert_eq!(runs(&d, 0), [("aé", P), ("b", B)]);
    assert_eq!(runs(&d, 1), [("ç", B)]);

    d.insert(Pos::new(0, 0), "\n", P);
    d.insert(Pos::new(2, 2), "\n", P);
    assert_eq!(texts(&d), ["", "aéb", "ç", ""]);
    assert!(runs(&d, 0).is_empty());
    assert!(runs(&d, 3).is_empty());
}

#[test]
fn merge_joins_text_and_runs() {
    let mut d = Document::from_paragraphs(vec![Paragraph::new("über "), Paragraph::new("")]);
    d.insert(Pos::new(1, 0), "größe", B);
    merge(&mut d, 0);
    assert_eq!(texts(&d), ["über größe"]);
    assert_eq!(runs(&d, 0), [("über ", P), ("größe", B)]);
}

#[test]
fn merge_with_empty_paragraphs() {
    let mut d = doc(&["", "a", ""]);
    merge(&mut d, 1);
    merge(&mut d, 0);
    assert_eq!(texts(&d), ["a"]);
    assert_eq!(runs(&d, 0), [("a", P)]);
}

#[test]
fn merge_drops_scene_break_on_either_side() {
    let mut d = Document::from_paragraphs(vec![
        Paragraph::new("before"),
        Paragraph::scene_break(),
        Paragraph::new("after"),
    ]);
    // Backspace at the start of "after" removes the break above it.
    merge(&mut d, 1);
    assert_eq!(texts(&d), ["before", "after"]);
    assert_eq!(d.paragraphs()[1].kind(), Kind::Normal);

    let mut d = Document::from_paragraphs(vec![Paragraph::new("before"), Paragraph::scene_break()]);
    merge(&mut d, 0);
    assert_eq!(texts(&d), ["before"]);
    assert_eq!(d.paragraphs()[0].kind(), Kind::Normal);
}

#[test]
fn split_and_insert_on_scene_break() {
    let mut d = Document::from_paragraphs(vec![Paragraph::scene_break()]);
    // Enter on a break keeps it and opens a normal paragraph below.
    d.insert(Pos::new(0, 0), "\n", P);
    assert_eq!(d.paragraphs()[0].kind(), Kind::SceneBreak);
    assert_eq!(d.paragraphs()[1].kind(), Kind::Normal);
    // Typing into a break turns it into text.
    d.insert(Pos::new(0, 0), "x", P);
    assert_eq!(d.paragraphs()[0].kind(), Kind::Normal);
    assert_eq!(texts(&d), ["x", ""]);
}

#[test]
fn delete_within_paragraph_multibyte() {
    let mut d = Document::from_paragraphs(vec![]);
    d.insert(Pos::new(0, 0), "日本", P);
    d.insert(Pos::new(0, 6), "語だ", B);
    // Delete "本語": across the run boundary.
    d.delete(Pos::new(0, 3), Pos::new(0, 9));
    assert_eq!(texts(&d), ["日だ"]);
    assert_eq!(runs(&d, 0), [("日", P), ("だ", B)]);
}

#[test]
fn delete_whole_run_and_empty_range() {
    let mut d = Document::from_paragraphs(vec![]);
    d.insert(Pos::new(0, 0), "a", P);
    d.insert(Pos::new(0, 1), "b", B);
    d.insert(Pos::new(0, 2), "c", P);
    d.delete(Pos::new(0, 1), Pos::new(0, 2));
    assert_eq!(runs(&d, 0), [("ac", P)]);
    d.delete(Pos::new(0, 1), Pos::new(0, 1));
    assert_eq!(texts(&d), ["ac"]);
}

#[test]
fn delete_across_paragraphs() {
    let mut d = doc(&["first ä", "middle", "ö last"]);
    d.insert(Pos::new(2, 0), "bold ", B);
    // From after "first " to after "bold ö".
    let end = Pos::new(2, "bold ö".len());
    d.delete(Pos::new(0, 6), end);
    assert_eq!(texts(&d), ["first  last"]);
    assert_eq!(runs(&d, 0), [("first  last", P)]);
}

#[test]
fn delete_paragraph_boundary_is_merge() {
    let mut d = doc(&["ab", "cd"]);
    d.delete(Pos::new(0, 2), Pos::new(1, 0));
    assert_eq!(texts(&d), ["abcd"]);
}

#[test]
fn delete_everything_leaves_one_empty_paragraph() {
    let mut d = doc(&["ab", "", "çd"]);
    d.delete(Pos::new(0, 0), Pos::new(2, 3));
    assert_eq!(texts(&d), [""]);
    assert!(runs(&d, 0).is_empty());
}

#[test]
fn delete_over_scene_break() {
    let mut d = Document::from_paragraphs(vec![
        Paragraph::new("ab"),
        Paragraph::scene_break(),
        Paragraph::new("cd"),
    ]);
    d.delete(Pos::new(0, 1), Pos::new(2, 1));
    assert_eq!(texts(&d), ["ad"]);
    assert_eq!(d.paragraphs()[0].kind(), Kind::Normal);
}

#[test]
#[should_panic(expected = "invalid range")]
fn delete_reversed_range_panics() {
    doc(&["ab"]).delete(Pos::new(0, 2), Pos::new(0, 0));
}

#[test]
fn toggle_bold_on_part_then_off() {
    let mut d = doc(&["héllo wörld"]);
    let (s, e) = (Pos::new(0, 1), Pos::new(0, "héllo".len()));
    d.toggle_format(s, e, |s| &mut s.bold);
    assert_eq!(runs(&d, 0), [("h", P), ("éllo", B), (" wörld", P)]);
    d.toggle_format(s, e, |s| &mut s.bold);
    assert_eq!(runs(&d, 0), [("héllo wörld", P)]);
}

#[test]
fn toggle_mixed_range_turns_on_and_keeps_other_format() {
    let mut d = doc(&["abcd"]);
    d.toggle_format(Pos::new(0, 1), Pos::new(0, 2), |s| &mut s.bold);
    d.toggle_format(Pos::new(0, 0), Pos::new(0, 2), |s| &mut s.italic);
    assert_eq!(runs(&d, 0), [("a", I), ("b", BI), ("cd", P)]);
    // "abc" is only partly bold, so the toggle makes all of it bold.
    d.toggle_format(Pos::new(0, 0), Pos::new(0, 3), |s| &mut s.bold);
    assert_eq!(runs(&d, 0), [("ab", BI), ("c", B), ("d", P)]);
}

#[test]
fn toggle_across_paragraphs_at_edges() {
    let mut d = Document::from_paragraphs(vec![
        Paragraph::new("one"),
        Paragraph::new(""),
        Paragraph::scene_break(),
        Paragraph::new("twö"),
    ]);
    // From the end of "one" to the start of "twö": nothing to format, no change.
    let before = d.clone();
    d.toggle_format(Pos::new(0, 3), Pos::new(3, 0), |s| &mut s.italic);
    assert_eq!(d, before);

    d.toggle_format(Pos::new(0, 1), Pos::new(3, 2), |s| &mut s.italic);
    assert_eq!(runs(&d, 0), [("o", P), ("ne", I)]);
    assert_eq!(runs(&d, 3), [("tw", I), ("ö", P)]);
    assert_eq!(d.paragraphs()[2].kind(), Kind::SceneBreak);

    d.toggle_format(Pos::new(0, 1), Pos::new(3, 2), |s| &mut s.italic);
    assert_eq!(runs(&d, 0), [("one", P)]);
    assert_eq!(runs(&d, 3), [("twö", P)]);
}

#[test]
fn empty_toggle_changes_nothing() {
    let mut d = doc(&["ab"]);
    d.toggle_format(Pos::new(0, 1), Pos::new(0, 1), |s| &mut s.bold);
    assert_eq!(runs(&d, 0), [("ab", P)]);
}

#[test]
fn text_copies_across_paragraphs_with_scene_breaks() {
    let d = Document::from_paragraphs(vec![
        Paragraph::new("one two"),
        Paragraph::scene_break(),
        Paragraph::new("three"),
        Paragraph::scene_break(),
    ]);
    assert_eq!(d.text(Pos::new(0, 4), Pos::new(2, 3)), "two\n* * *\nthr");
    assert_eq!(d.text(Pos::new(0, 0), Pos::new(0, 3)), "one");
    // A scene break at the end is only reached, not selected.
    assert_eq!(d.text(Pos::new(2, 0), Pos::new(3, 0)), "three\n");
    assert_eq!(d.text(Pos::new(1, 0), Pos::new(2, 0)), "* * *\n");
}

#[test]
fn paste_from_word_and_browsers_becomes_clean_paragraphs() {
    // Word: CRLF per paragraph, \v for a manual line break, tabs.
    assert_eq!(clean_paste("\tFirst para.\r\nSecond\u{b}line.\r\n"), "First para.\nSecond\nline.");
    // Browser: blank lines between paragraphs, indents and trailing spaces.
    assert_eq!(clean_paste("One.  \n\n   Two.\n \n\nThree."), "One.\nTwo.\nThree.");
    // Mid-sentence spaces at the edges stay; control characters go.
    assert_eq!(clean_paste(" word\u{7} "), " word ");
    assert_eq!(clean_paste("a\rb\u{2029}c"), "a\nb\nc");
    assert_eq!(clean_paste("\r\n \r\n"), "");
}

#[test]
fn copied_text_pastes_back_as_the_same_paragraphs() {
    let mut d = Document::from_paragraphs(vec![Paragraph::new("ab"), Paragraph::new("cd")]);
    let copied = d.text(Pos::new(0, 1), Pos::new(1, 1)).replace('\n', "\r\n");
    d.insert(Pos::new(1, 2), &clean_paste(&copied), Style::default());
    assert_eq!(texts(&d), ["ab", "cdb", "c"]);
}

#[test]
fn scene_break_splits_and_keeps_only_text_before_it() {
    let kinds = |d: &Document| d.paragraphs().iter().map(|p| p.kind()).collect::<Vec<_>>();
    // Mid-paragraph: text, break, the rest; the caret starts the rest.
    let mut d = doc(&["onetwo"]);
    d.toggle_format(Pos::new(0, 3), Pos::new(0, 6), |s| &mut s.bold);
    assert_eq!(d.insert_scene_break(Pos::new(0, 3)), Pos::new(2, 0));
    assert_eq!(texts(&d), ["one", "", "two"]);
    assert_eq!(kinds(&d)[1], Kind::SceneBreak);
    assert_eq!(runs(&d, 2), [("two", B)]);
    // At a paragraph's start: no empty paragraph before the break.
    let mut d = doc(&["a", "b"]);
    assert_eq!(d.insert_scene_break(Pos::new(1, 0)), Pos::new(2, 0));
    assert_eq!(texts(&d), ["a", "", "b"]);
    // At the end: an empty paragraph after it to type into.
    let mut d = doc(&["a"]);
    assert_eq!(d.insert_scene_break(Pos::new(0, 1)), Pos::new(2, 0));
    assert_eq!(kinds(&d), [Kind::Normal, Kind::SceneBreak, Kind::Normal]);
    assert_eq!(texts(&d), ["a", "", ""]);
}

#[test]
fn html_tags_styles_escapes_and_writes_scene_breaks_as_text() {
    let mut p = Paragraph::new("a<b ");
    p.push("bold ", Style { bold: true, italic: false });
    p.push("both", Style { bold: true, italic: true });
    p.push(" & i", Style { bold: false, italic: true });
    let d = Document::from_paragraphs(vec![
        p,
        Paragraph::default(),
        Paragraph::scene_break(),
        Paragraph::new("end"),
    ]);
    assert_eq!(
        d.html(),
        "<p>a&lt;b <b>bold </b><b><i>both</i></b><i> &amp; i</i></p><p>* * *</p><p>end</p>"
    );
}

#[test]
fn cf_html_offsets_point_at_the_html_and_the_fragment() {
    let frag = "<p>é</p>";
    let s = cf_html(frag);
    let num = |key: &str| -> usize {
        let at = s.find(key).unwrap() + key.len();
        s[at..at + 10].parse().unwrap()
    };
    assert_eq!(&s[num("StartFragment:")..num("EndFragment:")], frag);
    assert!(s[num("StartHTML:")..].starts_with("<html>"));
    assert_eq!(num("EndHTML:"), s.len());
}
