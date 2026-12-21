//! The budget benchmark (#12): a 10k-word chapter takes 1,000 edits through
//! the model, undo history and layout, as keystrokes do, and must stay inside
//! the keystroke and memory budgets in docs/design.md. Drawing is left out:
//! the spike measured it under 4 ms. Timing is only meaningful optimised, so
//! it runs with `cargo test --release --test budget`.

use std::time::{Duration, Instant};

use novelist::caret::{Caret, Move, Selection};
use novelist::document::{Document, Paragraph, Pos, Style};
use novelist::history::{Group, History};
use novelist::layout::Layouts;
use novelist::scroll::GAP;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::Threading::GetCurrentProcess;

/// One frame at 60 Hz.
const FRAME: Duration = Duration::from_micros(16_667);
const PRIVATE_MB: usize = 25;
const TOTAL_MB: usize = 40;
/// The tallest view to lay out after an edit, in DIPs.
const VIEW: f32 = 1200.0;

fn chapter() -> Document {
    const WORDS: [&str; 12] = [
        "the", "lantern", "swung", "low", "over", "Mira's", "hands", "while", "rain", "kept",
        "falling,", "quiet.",
    ];
    let bold = Style {
        bold: true,
        italic: false,
    };
    let paras = (0..100)
        .map(|i| {
            if i % 25 == 24 {
                return Paragraph::scene_break();
            }
            let mut p = Paragraph::new("");
            for w in 0..100 {
                let word = WORDS[(i * 7 + w * 5) % WORDS.len()];
                let style = if i % 5 == 0 && w < 6 {
                    bold
                } else {
                    Style::default()
                };
                p.push(&format!("{word} "), style);
            }
            p
        })
        .collect();
    Document::from_paragraphs(paras)
}

fn memory() -> (usize, usize) {
    let mut m = PROCESS_MEMORY_COUNTERS_EX2::default();
    unsafe {
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS,
            size_of_val(&m) as u32,
        )
        .unwrap();
    }
    (m.PrivateWorkingSetSize >> 20, m.PeakWorkingSetSize >> 20)
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timing needs --release")]
fn keystrokes_stay_inside_the_budgets() {
    let mut doc = chapter();
    let words: usize = doc
        .paragraphs()
        .iter()
        .map(|p| p.text().split_whitespace().count())
        .sum();
    assert!(words >= 9_000, "{words} words");
    let mut layouts = Layouts::new().unwrap();
    layouts.set_width(680.0);
    let mut sel = Selection::default();
    let mut history = History::default();
    let mut now = Instant::now();
    let mut seed = 12345u32;
    let mut times = Vec::with_capacity(1000);

    for n in 0..1000 {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        let r = (seed >> 16) as usize;
        // Every 50 edits, jump somewhere else, as a click does.
        if n % 50 == 0 {
            let para = r % doc.paragraphs().len();
            let offset = doc.paragraphs()[para].text().len() / 2;
            sel = Selection::at(Caret::at(Pos::new(para, offset)));
        }
        now += Duration::from_millis(120);
        let start = Instant::now();
        let (text, group) = match r % 10 {
            0 => ("\n", None),
            1 => {
                sel.apply(Move::Left, true, &doc, &mut layouts);
                ("", Some(Group::Deleting))
            }
            _ => ("e", Some(Group::Typing)),
        };
        history.change(&mut doc, &mut layouts, &mut sel, group, now, |d, s| {
            s.replace(text, d)
        });
        // Lay out a screenful from the caret's paragraph and place the
        // caret, as the next paint does.
        let (mut i, mut y) = (sel.caret.pos.para, 0.0);
        while i < doc.paragraphs().len() && y < VIEW {
            y += layouts.get(&doc, i).1 + GAP;
            i += 1;
        }
        sel.caret.point(&doc, &mut layouts);
        times.push(start.elapsed());
    }

    times.sort();
    let (median, p99) = (times[500], times[990]);
    let (private, total) = memory();
    println!("edit median {median:?}, p99 {p99:?}; private {private} MB, peak {total} MB");
    assert!(p99 < FRAME, "p99 edit {p99:?} is over one frame");
    assert!(private < PRIVATE_MB, "private working set {private} MB");
    assert!(total < TOTAL_MB, "peak working set {total} MB");
}
