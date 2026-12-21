//! Undo and redo. A step keeps only the paragraphs an edit touched, before
//! and after, so history stays small on a long chapter.

use std::time::{Duration, Instant};

use crate::caret::{Caret, Selection};
use crate::document::{Document, Paragraph};
use crate::layout::Layouts;

/// A pause this long between keystrokes starts a new undo step.
pub const PAUSE: Duration = Duration::from_secs(1);

/// Edits that run together into one undo step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Typing,
    /// Backspace or Delete from a caret: the selection is the caret plus
    /// what they remove, and undo puts the caret back where it was.
    Deleting,
}

struct Step {
    /// The first paragraph it touched.
    at: usize,
    /// The paragraphs `at..` held before it, and hold after it.
    before: Vec<Paragraph>,
    after: Vec<Paragraph>,
    sel_before: Selection,
    sel_after: Selection,
}

impl Step {
    /// Puts `before` back in the document and swaps the two sides, so the
    /// same call undoes and redoes. Returns the selection to restore.
    fn flip(&mut self, doc: &mut Document, layouts: &mut Layouts) -> Selection {
        let old = self.at..self.at + self.after.len();
        layouts.replace(old.clone(), self.before.len());
        let gone = doc.splice(old, self.before.clone());
        self.after = std::mem::replace(&mut self.before, gone);
        std::mem::swap(&mut self.sel_before, &mut self.sel_after);
        self.sel_after
    }

    /// Folds `next` into this step if it only touched paragraphs this one produced.
    fn absorb(&mut self, next: Step) -> Option<Step> {
        let (Some(i), mine) = (next.at.checked_sub(self.at), self.after.len()) else {
            return Some(next);
        };
        if i + next.before.len() > mine {
            return Some(next);
        }
        self.after.splice(i..i + next.before.len(), next.after);
        self.sel_after = next.sel_after;
        None
    }
}

// ponytail: unbounded; cap the undo stack if a long session strains the memory budget.
#[derive(Default)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// The group the last step may still grow, and when it last grew.
    open: Option<(Group, Instant)>,
}

impl History {
    /// Runs `edit` as one undo step. It may change only the paragraphs from
    /// the selection's start to its end, leaving the selection's end in the
    /// last paragraph it changed (as `Selection::replace` does). The step
    /// joins the previous one when both are in `group`, less than `PAUSE`
    /// apart, and the caret hasn't moved in between.
    pub fn change(
        &mut self,
        doc: &mut Document,
        layouts: &mut Layouts,
        sel: &mut Selection,
        group: Option<Group>,
        now: Instant,
        edit: impl FnOnce(&mut Document, &mut Layouts, &mut Selection),
    ) {
        let sel_before = match group {
            Some(Group::Deleting) => Selection::at(Caret::at(sel.anchor)),
            _ => *sel,
        };
        let (s, e) = sel.range();
        let before = doc.paragraphs()[s.para..=e.para].to_vec();
        edit(doc, layouts, sel);
        let after = doc.paragraphs()[s.para..=sel.range().1.para].to_vec();
        // Say Backspace at the document's start: nothing to undo.
        if after == before {
            return;
        }
        layouts.replace(s.para..e.para + 1, after.len());
        let step = Step {
            at: s.para,
            before,
            after,
            sel_before,
            sel_after: *sel,
        };
        let joins = |(g, t): (Group, Instant)| Some(g) == group && now - t < PAUSE;
        let step = match self.undo.last_mut() {
            Some(last) if self.open.is_some_and(joins) && last.sel_after == sel_before => {
                last.absorb(step)
            }
            _ => Some(step),
        };
        self.undo.extend(step);
        self.redo.clear();
        self.open = group.map(|g| (g, now));
    }

    /// Undoes the last step. Returns the first paragraph it changed.
    pub fn undo(
        &mut self,
        doc: &mut Document,
        layouts: &mut Layouts,
        sel: &mut Selection,
    ) -> Option<usize> {
        move_step(
            &mut self.undo,
            &mut self.redo,
            doc,
            layouts,
            sel,
            &mut self.open,
        )
    }

    /// Redoes the last undone step. Returns the first paragraph it changed.
    pub fn redo(
        &mut self,
        doc: &mut Document,
        layouts: &mut Layouts,
        sel: &mut Selection,
    ) -> Option<usize> {
        move_step(
            &mut self.redo,
            &mut self.undo,
            doc,
            layouts,
            sel,
            &mut self.open,
        )
    }
}

fn move_step(
    from: &mut Vec<Step>,
    to: &mut Vec<Step>,
    doc: &mut Document,
    layouts: &mut Layouts,
    sel: &mut Selection,
    open: &mut Option<(Group, Instant)>,
) -> Option<usize> {
    let mut step = from.pop()?;
    *sel = step.flip(doc, layouts);
    *open = None;
    let at = step.at;
    to.push(step);
    Some(at)
}
