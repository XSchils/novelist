use novelist::library::{Ask, Picker};
use std::fs;
use std::path::PathBuf;

/// A library with books `Ashes` (chapters 2, 10 and 1, plus stray files) and `Bloom`.
fn library(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("novelist-library-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    let ashes = d.join("Ashes");
    fs::create_dir_all(&ashes).unwrap();
    fs::create_dir_all(d.join("Bloom")).unwrap();
    for f in ["010 The Fall.md", "002 Rain.md", "001 Embers.md", "notes.txt", "003 Half.md.tmp"] {
        fs::write(ashes.join(f), "").unwrap();
    }
    fs::write(d.join("Bloom").join("001 Seed.md"), "").unwrap();
    d
}

fn labels(p: &Picker) -> Vec<&str> {
    p.shown().iter().map(|e| e.label.as_str()).collect()
}

#[test]
fn chapters_come_in_number_order_then_the_other_books() {
    let lib = library("order");
    let p = Picker::new(lib.clone(), Some(lib.join("Ashes")), None);
    assert_eq!(labels(&p), ["1  Embers", "2  Rain", "10  The Fall", "Bloom"]);
    assert_eq!(p.book_name(), "Ashes");
}

#[test]
fn opens_on_the_current_chapter() {
    let lib = library("current");
    let ashes = lib.join("Ashes");
    let p = Picker::new(lib.clone(), Some(ashes.clone()), Some(&ashes.join("002 Rain.md")));
    assert_eq!(p.index, 1);
}

#[test]
fn typing_filters_by_every_word_ignoring_case() {
    let lib = library("filter");
    let mut p = Picker::new(lib.clone(), Some(lib.join("Ashes")), None);
    p.step(2);
    p.set_query("the FALL".into());
    assert_eq!((labels(&p), p.index), (vec!["10  The Fall"], 0));
    p.set_query("10".into());
    assert_eq!(labels(&p), ["10  The Fall"]);
    p.set_query("zzz".into());
    assert!(labels(&p).is_empty());
    assert_eq!(p.choose(), None);
}

#[test]
fn arrows_stop_at_either_end() {
    let lib = library("step");
    let mut p = Picker::new(lib.clone(), Some(lib.join("Ashes")), None);
    p.step(-1);
    assert_eq!(p.index, 0);
    p.step(99);
    assert_eq!(p.index, 3);
}

#[test]
fn enter_opens_a_chapter_or_switches_book() {
    let lib = library("choose");
    let mut p = Picker::new(lib.clone(), Some(lib.join("Ashes")), None);
    p.step(1);
    assert_eq!(p.choose(), Some(lib.join("Ashes").join("002 Rain.md")));

    p.set_query("bloom".into());
    assert_eq!(p.choose(), None);
    assert_eq!((p.book_name(), p.query.as_str()), ("Bloom".into(), ""));
    assert_eq!(labels(&p), ["1  Seed", "Ashes"]);
    assert_eq!((&p.shown()[1].path, p.shown()[1].book), (&lib.join("Ashes"), true));
}

#[test]
fn no_book_lists_only_books() {
    let lib = library("none");
    let p = Picker::new(lib.clone(), None, None);
    assert_eq!(labels(&p), ["Ashes", "Bloom"]);
}

#[test]
fn new_chapter_comes_after_the_last() {
    let lib = library("new-chapter");
    let ashes = lib.join("Ashes");
    let mut p = Picker::new(lib.clone(), Some(ashes.clone()), None);
    p.ask(Ask::NewChapter);
    p.name = "  Ash  ".into();
    assert_eq!(p.line(), "New chapter:   Ash  ");
    assert_eq!(p.answer().unwrap(), (vec![], Some(ashes.join("011 Ash.md"))));
    assert!(ashes.join("011 Ash.md").is_file());

    for bad in ["", "  ", "a/b", "what?", "end."] {
        p.name = bad.into();
        assert!(p.answer().is_err(), "{bad:?}");
    }
    assert_eq!(p.ask, Some(Ask::NewChapter));
    let mut none = Picker::new(lib.clone(), None, None);
    none.ask(Ask::NewChapter);
    none.name = "Ash".into();
    assert!(none.answer().is_err());
}

#[test]
fn new_book_shows_it_empty() {
    let lib = library("new-book");
    let mut p = Picker::new(lib.clone(), Some(lib.join("Ashes")), None);
    p.ask(Ask::NewBook);
    p.name = "Cinder".into();
    assert_eq!(p.line(), "New book: Cinder");
    assert_eq!(p.answer().unwrap(), (vec![], None));
    assert!(lib.join("Cinder").is_dir());
    assert_eq!(
        (p.book_name(), &p.ask, labels(&p)),
        ("Cinder".into(), &None, vec!["Ashes", "Bloom"])
    );

    p.ask(Ask::NewBook);
    p.name = "Bloom".into();
    assert!(p.answer().is_err());
    let fresh = lib.join("fresh");
    assert_eq!(novelist::library::new_book(&fresh, "A").unwrap(), fresh.join("A"));
}

#[test]
fn rename_keeps_the_number_and_refuses_a_taken_name() {
    let lib = library("rename");
    let ashes = lib.join("Ashes");
    let rain = ashes.join("002 Rain.md");
    fs::write(&rain, "wet").unwrap();
    let mut p = Picker::new(lib.clone(), Some(ashes.clone()), Some(&rain));
    p.ask(Ask::Rename(p.chapter().unwrap()));
    assert_eq!(p.line(), "Rename to: Rain");
    p.name = "Storm".into();
    let storm = ashes.join("002 Storm.md");
    assert_eq!(p.answer().unwrap(), (vec![(rain.clone(), Some(storm.clone()))], None));
    assert_eq!(fs::read_to_string(&storm).unwrap(), "wet");
    assert!(!rain.exists());
    assert_eq!((p.ask.is_none(), p.chapter()), (true, Some(storm.clone())));

    fs::write(ashes.join("002 Hail.md"), "other").unwrap();
    p.ask(Ask::Rename(storm.clone()));
    p.name = "Hail".into();
    assert!(p.answer().is_err());
    assert_eq!(fs::read_to_string(ashes.join("002 Hail.md")).unwrap(), "other");
    p.name = "storm".into();
    assert_eq!(p.answer().unwrap().0, [(storm, Some(ashes.join("002 storm.md")))]);
}

#[test]
fn shift_swaps_numbers_with_the_neighbour() {
    let lib = library("shift");
    let ashes = lib.join("Ashes");
    fs::write(ashes.join("002 Rain.md"), "rain").unwrap();
    let mut p = Picker::new(lib.clone(), Some(ashes.clone()), Some(&ashes.join("002 Rain.md")));
    let moves = p.shift(1).unwrap();
    let (rain, fall) = (ashes.join("010 Rain.md"), ashes.join("002 The Fall.md"));
    assert_eq!(
        moves,
        [
            (ashes.join("002 Rain.md"), Some(rain.clone())),
            (ashes.join("010 The Fall.md"), Some(fall))
        ]
    );
    assert_eq!(fs::read_to_string(&rain).unwrap(), "rain");
    assert_eq!((labels(&p), p.index), (vec!["1  Embers", "2  The Fall", "10  Rain", "Bloom"], 2));
    assert_eq!(p.shift(1).unwrap(), [], "a book is no neighbour");
    p.step(-9);
    assert_eq!(p.shift(-1).unwrap(), []);

    let bloom = lib.join("Bloom");
    fs::write(bloom.join("001 Seed.md"), "one").unwrap();
    fs::write(bloom.join("002 Seed.md"), "two").unwrap();
    let mut p = Picker::new(lib.clone(), Some(bloom.clone()), None);
    assert_eq!(p.shift(1).unwrap().len(), 2);
    assert_eq!(fs::read_to_string(bloom.join("001 Seed.md")).unwrap(), "two");
    assert_eq!(fs::read_to_string(bloom.join("002 Seed.md")).unwrap(), "one");
    assert_eq!(fs::read_dir(&bloom).unwrap().count(), 2);
}

#[test]
fn delete_asks_then_removes_the_file() {
    let lib = library("delete");
    let ashes = lib.join("Ashes");
    let mut p = Picker::new(lib.clone(), Some(ashes.clone()), Some(&ashes.join("002 Rain.md")));
    p.ask(Ask::Delete(p.chapter().unwrap()));
    assert_eq!(p.line(), "Delete Rain? Enter deletes it, Esc keeps it.");
    assert_eq!(p.answer().unwrap(), (vec![(ashes.join("002 Rain.md"), None)], None));
    assert!(!ashes.join("002 Rain.md").exists());
    assert_eq!((labels(&p), p.index), (vec!["1  Embers", "10  The Fall", "Bloom"], 1));
    p.ask(Ask::Delete(ashes.join("002 Rain.md")));
    assert!(p.answer().is_err());
}
