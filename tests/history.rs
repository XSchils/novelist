use std::time::{Duration, Instant};

use novelist::caret::{Caret, Move, Selection};
use novelist::document::{Document, Format, Paragraph, Pos};
use novelist::history::{Group, History, PAUSE};
use novelist::layout::Layouts;

struct Ed {
    doc: Document,
    l: Layouts,
    sel: Selection,
    h: History,
    t: Instant,
}

impl Ed {
    fn new(paras: &[&str]) -> Self {
        let mut l = Layouts::new().unwrap();
        l.set_width(300.0);
        Self {
            doc: Document::from_paragraphs(paras.iter().map(|s| Paragraph::new(s)).collect()),
            l,
            sel: Selection::default(),
            h: History::default(),
            t: Instant::now(),
        }
    }

    /// Types `text` `ms` after the previous edit.
    fn ty(&mut self, text: &str, group: Option<Group>, ms: u64) {
        self.t += Duration::from_millis(ms);
        self.h.change(
            &mut self.doc,
            &mut self.l,
            &mut self.sel,
            group,
            self.t,
            |d, s| s.replace(text, d),
        );
    }

    fn backspace(&mut self) {
        self.sel.apply(Move::Left, true, &self.doc, &mut self.l);
        self.ty("", Some(Group::Deleting), 50);
    }

    fn undo(&mut self) -> Option<usize> {
        self.h
            .undo(false, &mut self.doc, &mut self.l, &mut self.sel)
    }

    fn redo(&mut self) -> Option<usize> {
        self.h.undo(true, &mut self.doc, &mut self.l, &mut self.sel)
    }

    fn texts(&self) -> Vec<&str> {
        self.doc.paragraphs().iter().map(|p| p.text()).collect()
    }

    fn at(&mut self, para: usize, offset: usize) {
        self.sel = Selection::at(Caret::at(Pos::new(para, offset)));
    }
}

#[test]
fn typing_groups_into_one_step_with_caret_restored() {
    let mut e = Ed::new(&["one", "two"]);
    e.at(1, 3);
    for c in ["s", "!", "?"] {
        e.ty(c, Some(Group::Typing), 100);
    }
    assert_eq!(e.texts(), ["one", "twos!?"]);
    assert_eq!(e.undo(), Some(1));
    assert_eq!(e.texts(), ["one", "two"]);
    assert_eq!(e.sel.caret.pos, Pos::new(1, 3));
    assert_eq!(e.undo(), None);
    assert_eq!(e.redo(), Some(1));
    assert_eq!(e.texts(), ["one", "twos!?"]);
    assert_eq!(e.sel.caret.pos, Pos::new(1, 6));
    assert_eq!(e.redo(), None);
}

#[test]
fn a_pause_a_caret_jump_or_a_newline_breaks_the_group() {
    let mut e = Ed::new(&["ab"]);
    e.at(0, 2);
    e.ty("c", Some(Group::Typing), 0);
    e.ty("d", Some(Group::Typing), PAUSE.as_millis() as u64);
    e.at(0, 0);
    e.ty("x", Some(Group::Typing), 10);
    e.ty("\n", None, 10);
    e.ty("y", Some(Group::Typing), 10);
    e.ty("z", Some(Group::Typing), 10);
    assert_eq!(e.texts(), ["x", "yzabcd"]);
    let steps = [
        vec!["x", "abcd"],
        vec!["xabcd"],
        vec!["abcd"],
        vec!["abc"],
        vec!["ab"],
    ];
    for want in steps {
        e.undo();
        assert_eq!(e.texts(), want);
    }
    assert_eq!(e.undo(), None);
}

#[test]
fn backspaces_group_apart_from_typing() {
    let mut e = Ed::new(&["hello"]);
    e.at(0, 5);
    e.backspace();
    e.backspace();
    e.ty("p", Some(Group::Typing), 50);
    assert_eq!(e.texts(), ["help"]);
    e.undo();
    assert_eq!(e.texts(), ["hel"]);
    e.undo();
    assert_eq!(e.texts(), ["hello"]);
    assert_eq!(e.sel, Selection::at(Caret::at(Pos::new(0, 5))));
}

#[test]
fn replacing_a_multi_paragraph_selection_round_trips() {
    let mut e = Ed::new(&["alpha", "beta", "gamma", "delta"]);
    let before = e.doc.clone();
    e.sel = Selection {
        anchor: Pos::new(2, 2),
        caret: Caret::at(Pos::new(0, 3)),
    };
    let sel = e.sel;
    e.ty("X\nY", Some(Group::Typing), 0);
    let after = (e.doc.clone(), e.sel);
    assert_eq!(e.texts(), ["alpX", "Ymma", "delta"]);
    assert_eq!(e.undo(), Some(0));
    assert_eq!((&e.doc, e.sel), (&before, sel));
    e.redo();
    assert_eq!((e.doc.clone(), e.sel), after);
}

#[test]
fn formatting_is_undoable_and_keeps_the_selection() {
    let mut e = Ed::new(&["plain text", "more"]);
    let before = e.doc.clone();
    e.sel = Selection {
        anchor: Pos::new(0, 6),
        caret: Caret::at(Pos::new(1, 2)),
    };
    let sel = e.sel;
    e.h.change(&mut e.doc, &mut e.l, &mut e.sel, None, e.t, |d, s| {
        let (a, b) = s.range();
        d.toggle_format(a, b, Format::Bold);
    });
    let bold = e.doc.clone();
    assert_ne!(bold, before);
    e.undo();
    assert_eq!((&e.doc, e.sel), (&before, sel));
    e.redo();
    assert_eq!((&e.doc, e.sel), (&bold, sel));
}

#[test]
fn a_new_edit_clears_redo() {
    let mut e = Ed::new(&["a"]);
    e.at(0, 1);
    e.ty("b", Some(Group::Typing), 0);
    e.undo();
    e.ty("c", Some(Group::Typing), 0);
    assert_eq!(e.redo(), None);
    assert_eq!(e.texts(), ["ac"]);
}

#[test]
fn an_edit_that_changes_nothing_adds_no_step() {
    let mut e = Ed::new(&["a"]);
    e.backspace();
    assert_eq!(e.undo(), None);
}
