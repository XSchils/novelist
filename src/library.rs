//! The chapter list: a book's chapters in order, then the library's other
//! books, filtered by what is typed.

use crate::chapter::parse_path;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Chapter(PathBuf),
    Book(PathBuf),
}

impl Item {
    pub fn chapter(&self) -> Option<&Path> {
        match self {
            Item::Chapter(p) => Some(p),
            Item::Book(_) => None,
        }
    }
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

/// The chapter files of `book` with their numbers, in order.
fn chapters(book: &Path) -> Vec<(usize, PathBuf)> {
    let mut c: Vec<_> = listing(book).filter_map(|p| Some((parse_path(&p)?.0, p))).collect();
    c.sort();
    c
}

/// The chapters of `book` as `7  Rain` by their number, then every other
/// folder in `library` by name.
pub fn entries(library: &Path, book: Option<&Path>) -> Vec<Entry> {
    let chapters = book.into_iter().flat_map(chapters).map(|(n, p)| Entry {
        label: format!("{n}  {}", parse_path(&p).map_or("", |c| c.1)),
        item: Item::Chapter(p),
    });
    let mut books: Vec<_> =
        listing(library).filter(|p| p.is_dir() && Some(p.as_path()) != book).collect();
    books.sort();
    chapters
        .chain(books.into_iter().map(|p| Entry { label: name(&p), item: Item::Book(p) }))
        .collect()
}

fn refuse(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, msg)
}

/// `name` trimmed, if Windows takes it as a file or folder name.
fn valid(name: &str) -> io::Result<&str> {
    let n = name.trim();
    let bad = |c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c);
    (!n.is_empty() && !n.ends_with('.') && !n.contains(bad))
        .then_some(n)
        .ok_or_else(|| refuse(r#"A name can't be empty, end in a dot or hold < > : " / \ | ? *"#))
}

/// `NNN Title.md`, after checking the title.
fn file_name(n: usize, title: &str) -> io::Result<String> {
    Ok(format!("{n:03} {}.md", valid(title)?))
}

/// Renames `from` to `to`, never over another file (a change of case only
/// is fine).
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    match to.exists() && !from.as_os_str().eq_ignore_ascii_case(to) {
        true => {
            Err(io::Error::new(io::ErrorKind::AlreadyExists, "A chapter has that name already"))
        }
        false => std::fs::rename(from, to),
    }
}

/// Makes an empty chapter titled `title` after the last one in `book`.
pub fn new_chapter(book: &Path, title: &str) -> io::Result<PathBuf> {
    let n = chapters(book).last().map_or(0, |c| c.0) + 1;
    let path = book.join(file_name(n, title)?);
    std::fs::File::create_new(&path)?;
    Ok(path)
}

/// Gives chapter `path` the title `title`, keeping its number.
pub fn rename_chapter(path: &Path, title: &str) -> io::Result<PathBuf> {
    let n = parse_path(path).ok_or_else(|| refuse("Not a chapter"))?.0;
    let to = path.with_file_name(file_name(n, title)?);
    rename(path, &to).map(|()| to)
}

/// Makes an empty book folder named `name` in `library`.
pub fn new_book(library: &Path, name: &str) -> io::Result<PathBuf> {
    let path = library.join(valid(name)?);
    std::fs::create_dir_all(library)?;
    std::fs::create_dir(&path)?;
    Ok(path)
}

/// Swaps the numbers of chapters `a` and `b`, returning their new paths.
/// It goes through a temporary name, so two chapters with one title swap too.
pub fn swap(a: &Path, b: &Path) -> io::Result<(PathBuf, PathBuf)> {
    let not = || refuse("Not a chapter");
    let ((na, ta), (nb, tb)) = (parse_path(a).ok_or_else(not)?, parse_path(b).ok_or_else(not)?);
    let (a2, b2) = (a.with_file_name(file_name(nb, ta)?), b.with_file_name(file_name(na, tb)?));
    let tmp = a.with_extension("md.move");
    rename(a, &tmp)?;
    rename(b, &b2)
        .and_then(|()| rename(&tmp, &a2).inspect_err(|_| _ = std::fs::rename(&b2, b)))
        .inspect_err(|_| _ = std::fs::rename(&tmp, a))?;
    Ok((a2, b2))
}

/// An action in the list waiting for a name typed, or for Enter.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    NewChapter,
    NewBook,
    Rename(PathBuf),
    Delete(PathBuf),
}

/// Chapter files an action renamed (`Some`) or deleted (`None`).
pub type Moves = Vec<(PathBuf, Option<PathBuf>)>;

/// The open list: the book shown, the filter typed and the highlighted row.
pub struct Picker {
    pub library: PathBuf,
    pub book: Option<PathBuf>,
    pub entries: Vec<Entry>,
    pub query: String,
    /// Row in [`Picker::shown`].
    pub index: usize,
    pub ask: Option<Ask>,
    /// The name typed for [`Picker::ask`].
    pub name: String,
    /// Why the last action failed, until the next key.
    pub error: Option<String>,
}

impl Picker {
    /// Lists `book`, with the chapter at `current` highlighted.
    pub fn new(library: PathBuf, book: Option<PathBuf>, current: Option<&Path>) -> Self {
        let entries = entries(&library, book.as_deref());
        let index = entries
            .iter()
            .position(|e| current.is_some_and(|c| e.item == Item::Chapter(c.to_owned())))
            .unwrap_or(0);
        Self {
            library,
            book,
            entries,
            query: String::new(),
            index,
            ask: None,
            name: String::new(),
            error: None,
        }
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

    /// The line under the book's name: an error, the question asked with
    /// the name typed, or the filter.
    pub fn line(&self) -> String {
        match (&self.error, &self.ask) {
            (Some(e), _) => e.clone(),
            (_, Some(Ask::NewChapter)) => format!("New chapter: {}", self.name),
            (_, Some(Ask::NewBook)) => format!("New book: {}", self.name),
            (_, Some(Ask::Rename(_))) => format!("Rename to: {}", self.name),
            (_, Some(Ask::Delete(p))) => format!(
                "Delete {}? Enter deletes it, Esc keeps it.",
                parse_path(p).map_or("", |c| c.1)
            ),
            (_, None) => self.query.clone(),
        }
    }

    /// The highlighted row's chapter, if it is one.
    pub fn chapter(&self) -> Option<PathBuf> {
        self.shown().get(self.index)?.item.chapter().map(PathBuf::from)
    }

    /// Asks for a name (a chapter's own title to rename it), or for Enter
    /// to go ahead.
    pub fn ask(&mut self, ask: Ask) {
        self.name = match &ask {
            Ask::Rename(p) => parse_path(p).map_or("", |c| c.1).to_owned(),
            _ => String::new(),
        };
        self.ask = Some(ask);
    }

    /// Enter on a question: does it, then returns the chapter files that
    /// moved and a chapter to open. On an error the question stays.
    pub fn answer(&mut self) -> io::Result<(Moves, Option<PathBuf>)> {
        match self.ask.clone() {
            Some(Ask::NewChapter) => {
                let book = self.book.as_deref().ok_or_else(|| refuse("Make a book first"))?;
                Ok((Vec::new(), Some(new_chapter(book, &self.name)?)))
            }
            Some(Ask::NewBook) => {
                let book = new_book(&self.library, &self.name)?;
                *self = Self::new(std::mem::take(&mut self.library), Some(book), None);
                Ok(Default::default())
            }
            Some(Ask::Rename(from)) => {
                let to = rename_chapter(&from, &self.name)?;
                *self = Self::new(std::mem::take(&mut self.library), self.book.take(), Some(&to));
                Ok((vec![(from, Some(to))], None))
            }
            Some(Ask::Delete(p)) => {
                std::fs::remove_file(&p)?;
                let index = self.index;
                *self = Self::new(std::mem::take(&mut self.library), self.book.take(), None);
                self.index = index;
                self.step(0);
                Ok((vec![(p, None)], None))
            }
            None => Ok(Default::default()),
        }
    }

    /// Ctrl+Up/Down: swaps the highlighted chapter's number with the
    /// chapter `by` places away in the book, so the two trade places.
    pub fn shift(&mut self, by: isize) -> io::Result<Moves> {
        let Some(a) = self.chapter() else { return Ok(Vec::new()) };
        let i = self.entries.iter().position(|e| e.item.chapter() == Some(&a));
        let next = i.and_then(|i| self.entries.get(i.checked_add_signed(by)?)?.item.chapter());
        let Some(b) = next.map(PathBuf::from) else { return Ok(Vec::new()) };
        let (a2, b2) = swap(&a, &b)?;
        *self = Self::new(std::mem::take(&mut self.library), self.book.take(), Some(&a2));
        Ok(vec![(a, Some(a2)), (b, Some(b2))])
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
