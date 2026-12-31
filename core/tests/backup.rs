use novelist_core::backup::{KEEP, daily};
use std::fs;
use std::path::{Path, PathBuf};

fn root(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("novelist-backup-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(d.join("library").join("Book")).unwrap();
    fs::write(d.join("library").join("Book").join("001 Rain.md"), "first\n").unwrap();
    d
}

fn backups(root: &Path) -> Vec<String> {
    let mut v: Vec<_> = fs::read_dir(root.join("backups"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    v.sort();
    v
}

#[test]
fn the_first_launch_of_a_day_copies_the_library() {
    let r = root("create");
    daily(&r, "2026-12-21").unwrap();
    let copy = r.join("backups").join("2026-12-21").join("Book").join("001 Rain.md");
    assert_eq!(fs::read_to_string(&copy).unwrap(), "first\n");

    // A later launch the same day leaves that backup as it was.
    fs::write(r.join("library").join("Book").join("001 Rain.md"), "second\n").unwrap();
    daily(&r, "2026-12-21").unwrap();
    assert_eq!(fs::read_to_string(&copy).unwrap(), "first\n");
    assert_eq!(backups(&r), ["2026-12-21"]);
}

#[test]
fn a_cut_off_copy_is_redone() {
    let r = root("tmp");
    fs::create_dir_all(r.join("backups").join("2026-12-21.tmp").join("junk")).unwrap();
    daily(&r, "2026-12-21").unwrap();
    assert_eq!(backups(&r), ["2026-12-21"]);
    assert!(!r.join("backups").join("2026-12-21").join("junk").exists());
}

#[test]
fn only_the_newest_ten_are_kept() {
    let r = root("prune");
    (1..=12).for_each(|d| daily(&r, &format!("2026-12-{d:02}")).unwrap());
    fs::create_dir_all(r.join("backups").join("mine")).unwrap();
    daily(&r, "2026-12-13").unwrap();
    let want: Vec<_> = (13 - KEEP as u32 + 1..=13)
        .map(|d| format!("2026-12-{d:02}"))
        .chain(["mine".into()])
        .collect();
    assert_eq!(backups(&r), want);
}

#[test]
fn no_library_means_no_backup() {
    let r = root("none");
    fs::remove_dir_all(r.join("library")).unwrap();
    daily(&r, "2026-12-21").unwrap();
    assert!(!r.join("backups").exists());
}
