//! Rolling daily backups: on the first launch each day the library is copied
//! to `backups\YYYY-MM-DD\`, and only the newest [`KEEP`] are kept.

use std::io;
use std::path::Path;

pub const KEEP: usize = 10;

/// Backs up `root\library` to `root\backups\<today>` unless that already
/// exists, then prunes old backups. The copy goes to a `.tmp` folder that is
/// renamed when complete, so a crash mid-copy is redone on the next launch.
pub fn daily(root: &Path, today: &str) -> io::Result<()> {
    let (library, backups) = (root.join("library"), root.join("backups"));
    let dest = backups.join(today);
    if dest.exists() || !library.is_dir() {
        return Ok(());
    }
    let tmp = backups.join(format!("{today}.tmp"));
    let _ = std::fs::remove_dir_all(&tmp);
    copy_dir(&library, &tmp)?;
    std::fs::rename(&tmp, &dest)?;
    prune(&backups)
}

fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let to = to.join(e.file_name());
        match e.file_type()?.is_dir() {
            true => copy_dir(&e.path(), &to)?,
            false => std::fs::copy(e.path(), &to).map(drop)?,
        }
    }
    Ok(())
}

/// Deletes all but the newest [`KEEP`] dated backups; other folders are left alone.
fn prune(backups: &Path) -> io::Result<()> {
    let mut dated: Vec<_> = std::fs::read_dir(backups)?
        .filter_map(|e| e.ok().map(|e| e.file_name()))
        .filter(|n| {
            n.len() == 10 && n.as_encoded_bytes().iter().all(|b| b.is_ascii_digit() || *b == b'-')
        })
        .collect();
    dated.sort_unstable();
    dated.iter().rev().skip(KEEP).try_for_each(|n| std::fs::remove_dir_all(backups.join(n)))
}
