//! Cancellable, streaming, background file search.
//!
//! A search runs on its own thread and streams batches of matches through a
//! channel. Dropping the [`SearchHandle`] (or calling [`SearchHandle::cancel`])
//! stops the walk, so each keystroke can cancel the previous query.
//!
//! The thread body runs inside `catch_unwind`: a bug in the walker reports a
//! [`SearchEvent::Failed`] instead of crashing the application.

use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

use vexlore_core::{Entry, Query, TagIndex};
use walkdir::WalkDir;

/// Number of matches sent per batch.
const BATCH_SIZE: usize = 128;

/// What to search for.
#[derive(Debug, Clone)]
pub struct SearchRequest {
    pub root: PathBuf,
    pub query: Query,
    pub include_hidden: bool,
    /// Tags and colour labels used by `tag:` and `color:` queries.
    pub tags: Arc<TagIndex>,
    /// Stop after this many matches and mark the result as truncated.
    pub limit: usize,
}

/// Messages produced by a running search.
#[derive(Debug)]
pub enum SearchEvent {
    /// Newly found matches.
    Batch(Vec<Entry>),
    /// The walk ended, either completely or because the limit was reached.
    Finished { scanned: u64, truncated: bool, cancelled: bool },
    /// The search stopped because of an internal failure.
    Failed(String),
}

/// Owns a running search. Dropping it cancels the search.
#[derive(Debug)]
pub struct SearchHandle {
    cancel: Arc<AtomicBool>,
    pub events: Receiver<SearchEvent>,
}

impl SearchHandle {
    /// Asks the worker thread to stop at its next check.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Drop for SearchHandle {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// Starts a search on a background thread and returns immediately.
#[must_use]
pub fn start(request: SearchRequest) -> SearchHandle {
    let cancel = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel();
    let worker_cancel = Arc::clone(&cancel);
    let spawn = std::thread::Builder::new().name("vexlore-search".to_owned()).spawn(move || {
        let outcome = panic::catch_unwind(AssertUnwindSafe(|| {
            run(&request, &worker_cancel, &tx);
        }));
        if outcome.is_err() {
            tracing::error!("search worker panicked; results are incomplete");
            let _ = tx.send(SearchEvent::Failed(
                "The search stopped unexpectedly. Partial results are shown.".to_owned(),
            ));
        }
    });
    if let Err(err) = spawn {
        tracing::error!(error = %err, "could not start search thread");
    }
    SearchHandle { cancel, events: rx }
}

fn run(request: &SearchRequest, cancel: &AtomicBool, tx: &Sender<SearchEvent>) {
    let mut batch = Vec::with_capacity(BATCH_SIZE);
    let mut found = 0usize;
    let mut scanned = 0u64;
    let mut truncated = false;
    let include_hidden = request.include_hidden;

    let walker =
        WalkDir::new(&request.root).min_depth(1).follow_links(false).into_iter().filter_entry(
            move |e| include_hidden || !is_hidden_name(e.file_name().to_string_lossy().as_ref()),
        );

    for item in walker {
        if cancel.load(Ordering::Relaxed) {
            let _ = tx.send(SearchEvent::Finished { scanned, truncated: false, cancelled: true });
            return;
        }
        let dir_entry = match item {
            Ok(dir_entry) => dir_entry,
            Err(err) => {
                // Access-denied folders are normal on Windows; log at debug level only.
                tracing::debug!(error = %err, "skipped during search");
                continue;
            }
        };
        scanned += 1;
        let name = dir_entry.file_name().to_string_lossy().into_owned();
        let Ok(metadata) = dir_entry.metadata() else {
            continue;
        };
        let entry = vexlore_fs::build_entry(dir_entry.path().to_path_buf(), name, &metadata);
        if !request.query.matches_in(&entry, &request.tags) {
            continue;
        }
        batch.push(entry);
        found += 1;
        if batch.len() >= BATCH_SIZE
            && tx.send(SearchEvent::Batch(std::mem::take(&mut batch))).is_err()
        {
            return;
        }
        if found >= request.limit {
            truncated = true;
            break;
        }
    }

    if !batch.is_empty() {
        let _ = tx.send(SearchEvent::Batch(batch));
    }
    let _ = tx.send(SearchEvent::Finished { scanned, truncated, cancelled: false });
}

fn is_hidden_name(name: &str) -> bool {
    name.starts_with('.')
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::Duration;

    fn collect(handle: &SearchHandle) -> (Vec<Entry>, Option<bool>) {
        let mut found = Vec::new();
        let mut truncated = None;
        while let Ok(event) = handle.events.recv_timeout(Duration::from_secs(5)) {
            match event {
                SearchEvent::Batch(mut batch) => found.append(&mut batch),
                SearchEvent::Finished { truncated: t, .. } => {
                    truncated = Some(t);
                    break;
                }
                SearchEvent::Failed(msg) => panic!("search failed: {msg}"),
            }
        }
        (found, truncated)
    }

    #[test]
    fn finds_matches_recursively() {
        let dir = tempfile::tempdir().expect("temp dir");
        fs::create_dir_all(dir.path().join("a/b")).expect("mkdir");
        fs::write(dir.path().join("a/b/report.txt"), b"x").expect("write");
        fs::write(dir.path().join("other.txt"), b"x").expect("write");

        let handle = start(SearchRequest {
            root: dir.path().to_path_buf(),
            query: Query::parse("report"),
            include_hidden: false,
            tags: Arc::new(TagIndex::default()),
            limit: 100,
        });
        let (found, truncated) = collect(&handle);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "report.txt");
        assert_eq!(truncated, Some(false));
    }

    #[test]
    fn respects_limit() {
        let dir = tempfile::tempdir().expect("temp dir");
        for i in 0..10 {
            fs::write(dir.path().join(format!("log{i}.txt")), b"x").expect("write");
        }
        let handle = start(SearchRequest {
            root: dir.path().to_path_buf(),
            query: Query::parse("log"),
            include_hidden: false,
            tags: Arc::new(TagIndex::default()),
            limit: 3,
        });
        let (found, truncated) = collect(&handle);
        assert_eq!(found.len(), 3);
        assert_eq!(truncated, Some(true));
    }

    #[test]
    fn skips_hidden_when_not_requested() {
        let dir = tempfile::tempdir().expect("temp dir");
        fs::create_dir(dir.path().join(".git")).expect("mkdir");
        fs::write(dir.path().join(".git/config.txt"), b"x").expect("write");
        let handle = start(SearchRequest {
            root: dir.path().to_path_buf(),
            query: Query::parse("config"),
            include_hidden: false,
            tags: Arc::new(TagIndex::default()),
            limit: 100,
        });
        let (found, _) = collect(&handle);
        assert_eq!(found.len(), 0);
    }
}
