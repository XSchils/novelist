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
    let tmp = path.with_added_extension("tmp");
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

/// Writes each job; failed ones are retried every second, and once more when
/// the app closes. A newer job for the same file replaces a failed one.
fn run(rx: Receiver<Job>) {
    let mut jobs: Vec<Job> = Vec::new();
    loop {
        let next = match jobs.is_empty() {
            true => rx.recv().map_err(RecvTimeoutError::from),
            false => rx.recv_timeout(RETRY),
        };
        let closed = next == Err(RecvTimeoutError::Disconnected);
        if let Ok(job) = next {
            jobs.retain(|j| j.0 != job.0);
            jobs.push(job);
        }
        jobs.retain(|(path, text)| write_atomic(path, text).is_err());
        if closed {
            return;
        }
    }
}
