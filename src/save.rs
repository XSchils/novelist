//! Saving off the UI thread. Each write goes to a temp file that is then
//! renamed over the chapter, so a crash never leaves a half-written file.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

/// Wait before retrying a failed write (say, a file a sync tool has locked).
const RETRY: Duration = Duration::from_secs(1);

/// Writes `text` to `path.tmp`, flushes it to disk, then renames it over `path`.
pub fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}

type Job = (PathBuf, String);

/// A background thread that writes saves in order. Dropping it waits for
/// the queued ones, so closing the app never loses the last save.
pub struct Saver {
    tx: Option<Sender<Job>>,
    thread: Option<JoinHandle<()>>,
}

impl Default for Saver {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self { tx: Some(tx), thread: Some(std::thread::spawn(move || run(rx))) }
    }
}

impl Saver {
    pub fn save(&self, path: PathBuf, text: String) {
        self.tx.as_ref().map(|tx| tx.send((path, text)));
    }
}

impl Drop for Saver {
    fn drop(&mut self) {
        self.tx = None;
        self.thread.take().map(JoinHandle::join);
    }
}

/// Writes each job; a failed one is retried every second until a newer job
/// arrives, or once more when the app closes.
fn run(rx: Receiver<Job>) {
    let mut failed: Option<Job> = None;
    loop {
        let job = match failed.take() {
            None => match rx.recv() {
                Ok(job) => job,
                Err(_) => return,
            },
            Some(old) => match rx.recv_timeout(RETRY) {
                Ok(job) if job.0 == old.0 => job,
                // Another chapter's save: retry this one after it.
                // ponytail: only one failed save is retried; a queue if two chapters fail at once.
                Ok(job) => {
                    let _ = write_atomic(&job.0, &job.1);
                    old
                }
                Err(RecvTimeoutError::Timeout) => old,
                Err(RecvTimeoutError::Disconnected) => return drop(write_atomic(&old.0, &old.1)),
            },
        };
        failed = write_atomic(&job.0, &job.1).is_err().then_some(job);
    }
}
