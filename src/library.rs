//! The chapter list: a book's chapters in order, then the library's other
//! books, filtered by what is typed.

use crate::chapter::parse_file_name;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Chapter(PathBuf),
    Book(PathBuf),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub label: String,
    pub item: Item,
}

fn listing(dir: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
}

fn name(p: &Path) -> String {
    p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned())
}

/// The chapters of `book` as `7  Rain` by their number, then every other
/// folder in `library` by name.
pub fn entries(library: &Path, book: Option<&Path>) -> Vec<Entry> {
    let mut chapters: Vec<_> = book
        .into_iter()
        .flat_map(listing)
        .filter_map(|p| {
            let (n, title) = parse_file_name(p.file_name()?.to_str()?)?;
            Some((n, format!("{n}  {title}"), p.clone()))
        })
        .collect();
    chapters.sort();
    let mut books: Vec<_> =
        listing(library).filter(|p| p.is_dir() && Some(p.as_path()) != book).collect();
    books.sort();
    let chapters =
        chapters.into_iter().map(|(_, label, p)| Entry { label, item: Item::Chapter(p) });
    chapters
        .chain(books.into_iter().map(|p| Entry { label: name(&p), item: Item::Book(p) }))
        .collect()
}

/// The open list: the book shown, the filter typed and the highlighted row.
pub struct Picker {
    pub library: PathBuf,
    pub book: Option<PathBuf>,
    pub entries: Vec<Entry>,
    pub query: String,
    /// Row in [`Picker::shown`].
    pub index: usize,
}

impl Picker {
    /// Lists `book`, with the chapter at `current` highlighted.
    pub fn new(library: PathBuf, book: Option<PathBuf>, current: Option<&Path>) -> Self {
        let entries = entries(&library, book.as_deref());
        let index = entries
            .iter()
            .position(|e| current.is_some_and(|c| e.item == Item::Chapter(c.to_owned())))
            .unwrap_or(0);
        Self { library, book, entries, query: String::new(), index }
    }

    pub fn book_name(&self) -> String {
        self.book.as_deref().map_or(String::new(), name)
    }

    /// The entries whose label holds every word typed, ignoring case.
    pub fn shown(&self) -> Vec<&Entry> {
        let q = self.query.to_lowercase();
        let words: Vec<_> = q.split_whitespace().collect();
        let hit = |e: &&Entry| words.iter().all(|w| e.label.to_lowercase().contains(w));
        self.entries.iter().filter(hit).collect()
    }

    pub fn set_query(&mut self, query: String) {
        self.query = query;
        self.index = 0;
    }

    /// Moves the highlight `by` rows, stopping at either end.
    pub fn step(&mut self, by: isize) {
        let last = self.shown().len().saturating_sub(1);
        self.index = self.index.saturating_add_signed(by).min(last);
    }

    /// Enter: a chapter's path to open, or for a book shows its chapters in
    /// place and returns `None`.
    pub fn choose(&mut self) -> Option<PathBuf> {
        match self.shown().get(self.index)?.item.clone() {
            Item::Chapter(p) => Some(p),
            Item::Book(b) => {
                *self = Self::new(std::mem::take(&mut self.library), Some(b), None);
                None
            }
        }
    }
}
