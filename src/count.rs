//! The chapter's length, as the page's corner shows it.

use crate::document::Document;

const ONES: [&str; 20] = [
    "",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 10] =
    ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

/// Characters in the chapter's text, without any whitespace. A scene break
/// holds no text, so it adds nothing.
pub fn characters(doc: &Document) -> usize {
    doc.paragraphs().iter().flat_map(|p| p.text().chars()).filter(|c| !c.is_whitespace()).count()
}

/// `n` to the nearest thousand in words, so it rarely changes while typing;
/// empty for an empty chapter.
pub fn rough(n: usize) -> String {
    let k = (n + 500) / 1000;
    let words = match k {
        _ if n == 0 => return String::new(),
        _ if n < 1000 => return "under a thousand".into(),
        0..20 => ONES[k].into(),
        20..100 if k.is_multiple_of(10) => TENS[k / 10].into(),
        20..100 => format!("{}-{}", TENS[k / 10], ONES[k % 10]),
        _ => k.to_string(),
    };
    format!("about {words} thousand")
}

/// `n` in digits, with a comma between thousands.
pub fn exact(n: usize) -> String {
    let s = n.to_string();
    let comma = |i: usize| i > 0 && (s.len() - i).is_multiple_of(3);
    s.char_indices().flat_map(|(i, c)| comma(i).then_some(',').into_iter().chain([c])).collect()
}
