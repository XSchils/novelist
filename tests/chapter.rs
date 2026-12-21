use novelist::chapter::{file_name, from_markdown, parse_file_name, to_markdown};
use novelist::document::{Document, Paragraph, Style};

const P: Style = Style { bold: false, italic: false };
const B: Style = Style { bold: true, italic: false };
const I: Style = Style { bold: false, italic: true };
const BI: Style = Style { bold: true, italic: true };

fn para(runs: &[(&str, Style)]) -> Paragraph {
    let mut p = Paragraph::default();
    runs.iter().for_each(|(s, st)| p.push(s, *st));
    p
}

fn round_trip(doc: &Document) -> String {
    let md = to_markdown(doc);
    assert_eq!(&from_markdown(&md), doc, "markdown was:\n{md}");
    md
}

#[test]
fn every_format_round_trips() {
    let doc = Document::from_paragraphs(vec![
        para(&[("Plain ", P), ("italic", I), (" and ", P), ("bold", B), (".", P)]),
        para(&[("both", BI), (" then ", P), ("b", B), ("bi", BI), ("i", I), ("b", B)]),
        Paragraph::scene_break(),
        para(&[("Ends ", P), ("styled", I)]),
        para(&[("all bold", B)]),
    ]);
    assert_eq!(
        round_trip(&doc),
        "Plain *italic* and **bold**.\n\n***both*** then **b*bi**i***b**\n\n* * *\n\nEnds *styled*\n\n**all bold**\n"
    );
}

#[test]
fn literal_asterisks_and_backslashes_round_trip() {
    let doc = Document::from_paragraphs(vec![
        para(&[("2*3 = 6, a\\b, end\\", P)]),
        para(&[("* * *", P)]),
        para(&[("*", I), ("\\", B), ("**", BI)]),
    ]);
    assert_eq!(
        round_trip(&doc),
        "2\\*3 = 6, a\\\\b, end\\\\\n\n\\* \\* \\*\n\n*\\****\\\\*\\*\\****\n"
    );
}

#[test]
fn non_ascii_text_and_titles_round_trip() {
    let doc = Document::from_paragraphs(vec![para(&[("Ça va, ", P), ("日本語", I), (" ✨", B)])]);
    round_trip(&doc);
    for title in ["Ünïcödé", "第一章 始まり", "Rain, again"] {
        assert_eq!(parse_file_name(&file_name(7, title)), Some((7, title)));
    }
    assert_eq!(file_name(7, "Rain"), "007 Rain.md");
    assert_eq!(parse_file_name("1234 Late.md"), Some((1234, "Late")));
    for bad in ["Rain.md", "007 Rain.txt", "+7 Rain.md", " Rain.md", "x7 Rain.md"] {
        assert_eq!(parse_file_name(bad), None, "{bad}");
    }
}

#[test]
fn empty_document_round_trips() {
    round_trip(&Document::default());
}

#[test]
fn reads_hand_edited_files() {
    let md = "\u{feff}First line\r\nwrapped *on*\r\n\r\n\r\n   \r\n***\r\n\r\nC:\\temp\\x *open";
    let doc = Document::from_paragraphs(vec![
        para(&[("First line wrapped ", P), ("on", I)]),
        Paragraph::scene_break(),
        para(&[("C:\\temp\\x ", P), ("open", I)]),
    ]);
    assert_eq!(from_markdown(md), doc);
}

#[test]
fn empty_paragraphs_are_not_written() {
    let doc =
        Document::from_paragraphs(vec![para(&[("a", P)]), Paragraph::default(), para(&[("b", P)])]);
    assert_eq!(to_markdown(&doc), "a\n\nb\n");
}
