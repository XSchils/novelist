//! Chapter files: `NNN Title.md` holding a Markdown subset. Paragraphs are
//! separated by a blank line, with `*italic*`, `**bold**` and `* * *` for a
//! scene break. Literal `*` and `\` are escaped with a backslash.

use crate::document::{Document, Kind, Paragraph, Style};

/// `7, "Rain"` → `007 Rain.md`.
pub fn file_name(order: usize, title: &str) -> String {
    format!("{order:03} {title}.md")
}

/// `007 Rain.md` → `(7, "Rain")`; `None` for anything else.
pub fn parse_file_name(name: &str) -> Option<(usize, &str)> {
    let (order, title) = name.strip_suffix(".md")?.split_once(' ')?;
    let order = order.bytes().all(|b| b.is_ascii_digit()).then(|| order.parse().ok()).flatten()?;
    Some((order, title))
}

pub fn to_markdown(doc: &Document) -> String {
    doc.paragraphs()
        .iter()
        // Markdown has no empty paragraph, so one would read back as a gap.
        .filter(|p| p.kind() == Kind::SceneBreak || !p.text().trim().is_empty())
        .map(|p| match p.kind() {
            Kind::SceneBreak => "* * *".to_owned(),
            Kind::Normal => paragraph(p),
        })
        .collect::<Vec<_>>()
        .join("\n\n")
        + "\n"
}

/// A style change writes `**` if bold flips and `*` if italic does.
fn markers(from: Style, to: Style) -> &'static str {
    &"***"[usize::from(from.bold == to.bold) * 2 + usize::from(from.italic == to.italic)..]
}

fn paragraph(p: &Paragraph) -> String {
    let (mut out, mut at, mut style) = (String::new(), 0, Style::default());
    for r in p.runs() {
        out += markers(style, r.style);
        p.text()[at..at + r.len].chars().for_each(|c| {
            if matches!(c, '*' | '\\') {
                out.push('\\');
            }
            out.push(c);
        });
        (at, style) = (at + r.len, r.style);
    }
    out + markers(style, Style::default())
}

/// Reads a chapter. Lines of one paragraph are joined with a space, a line of
/// three or more `*` (spaces allowed) is a scene break, and an unescaped run
/// of `*` toggles italic (1), bold (2) or both (3+).
pub fn from_markdown(s: &str) -> Document {
    let mut blocks = vec![Vec::new()];
    for line in s.trim_start_matches('\u{feff}').lines() {
        match line.trim().is_empty() {
            true => blocks.push(Vec::new()),
            false => blocks.last_mut().unwrap().push(line),
        }
    }
    let paras = blocks.iter().filter(|b| !b.is_empty()).map(|b| {
        let text = b.join(" ");
        let stars = text.chars().filter(|c| !c.is_whitespace());
        match stars.clone().all(|c| c == '*') && stars.count() >= 3 {
            true => Paragraph::scene_break(),
            false => parse(&text),
        }
    });
    Document::from_paragraphs(paras.collect())
}

fn parse(s: &str) -> Paragraph {
    let (mut p, mut text, mut style) = (Paragraph::default(), String::new(), Style::default());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => text.push(chars.next_if(|&c| matches!(c, '*' | '\\')).unwrap_or(c)),
            '*' => {
                let n = 1 + std::iter::from_fn(|| chars.next_if_eq(&'*')).count();
                p.push(&std::mem::take(&mut text), style);
                style.bold ^= n >= 2;
                style.italic ^= n != 2;
            }
            c => text.push(c),
        }
    }
    p.push(&text, style);
    p
}
