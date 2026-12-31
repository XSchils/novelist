use novelist_core::save::{Saver, write_atomic};

fn dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("novelist-save-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn write_atomic_replaces_the_file_and_leaves_no_temp() {
    let d = dir("atomic");
    let p = d.join("001 Rain.md");
    write_atomic(&p, "first\n").unwrap();
    write_atomic(&p, "second\n").unwrap();
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "second\n");
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
}

#[test]
fn dropping_the_saver_writes_every_queued_save() {
    let d = dir("saver");
    let (a, b) = (d.join("001 A.md"), d.join("002 B.md"));
    let saver = Saver::default();
    (0..100).for_each(|i| saver.save(a.clone(), format!("{i}\n")));
    saver.save(b.clone(), "b\n".into());
    drop(saver);
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "99\n");
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "b\n");
}

#[test]
fn a_save_that_keeps_failing_does_not_hang_close() {
    let saver = Saver::default();
    saver.save(dir("fail").join("missing").join("001 A.md"), "x\n".into());
    drop(saver);
}

#[test]
fn every_failed_save_is_retried() {
    let d = dir("retry").join("missing");
    let (a, b) = (d.join("001 A.md"), d.join("002 B.md"));
    let saver = Saver::default();
    saver.save(a.clone(), "a\n".into());
    saver.save(b.clone(), "b\n".into());
    // Long enough for both to fail before their folder exists.
    std::thread::sleep(std::time::Duration::from_millis(200));
    std::fs::create_dir(&d).unwrap();
    drop(saver);
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "a\n");
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "b\n");
}
