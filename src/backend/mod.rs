//! Storage backends (Stage 3a: `local` and `fake`). Later stages add SMB, FTP, SFTP, WebDAV, S3,
//! DLNA and the cloud drives behind the same trait, so the browser screen never changes.
//!
//! Backends are synchronous and `Send + Sync`; the UI runs every call on a worker thread
//! (`spawn_list`) and polls the result, so a slow USB stick or network share never freezes it.

pub mod fake;
pub mod local;
pub mod util;

use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;

pub use util::{format_date, format_size, kind_of, natural_cmp, sort_entries, SortKey};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    Image,
    Video,
    Audio,
    Text,
    Subtitle,
    Archive,
    Document,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    /// Seconds since the Unix epoch (UTC), if the backend knows it.
    pub modified: Option<i64>,
    pub kind: Kind,
}

impl Entry {
    pub fn new(name: &str, is_dir: bool, size: u64, modified: Option<i64>) -> Entry {
        Entry { name: name.to_string(), is_dir, size, modified, kind: kind_of(name, is_dir) }
    }
}

pub trait Backend: Send + Sync {
    /// Short stable identifier (`local`, `fake`, later `smb:<server>` ...).
    fn id(&self) -> String;
    /// Human readable name for headers.
    fn title(&self) -> String;
    /// Path of the top level.
    fn root(&self) -> String {
        "/".to_string()
    }
    /// Path of the entry `name` inside the folder `parent`.
    fn child(&self, parent: &str, name: &str) -> String {
        util::join(parent, name)
    }
    /// Path of the folder above `path`; `None` at the top level.
    fn parent(&self, path: &str) -> Option<String> {
        util::parent_of(path)
    }
    /// Lists a folder (unsorted).
    fn list(&self, path: &str) -> Result<Vec<Entry>, String>;
    /// Reads up to `len` bytes starting at `offset` (for the viewers of a later checkpoint).
    fn read(&self, path: &str, offset: u64, len: usize) -> Result<Vec<u8>, String>;
}

/// The outcome of a background listing.
pub struct ListResult {
    pub id: u64,
    pub path: String,
    pub result: Result<Vec<Entry>, String>,
}

/// Lists `path` on a worker thread. The result arrives on the returned channel.
pub fn spawn_list(backend: Arc<dyn Backend>, id: u64, path: String) -> Receiver<ListResult> {
    let (tx, rx) = mpsc::channel();
    let tx2 = tx.clone();
    let b2 = backend.clone();
    let p2 = path.clone();
    let spawned = thread::Builder::new().name("list".to_string()).spawn(move || {
        let result = backend.list(&path);
        let _ = tx.send(ListResult { id, path, result });
    });
    if spawned.is_err() {
        // Could not start a thread: list inline rather than never answering.
        let result = b2.list(&p2);
        let _ = tx2.send(ListResult { id, path: p2, result });
    }
    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn spawn_list_delivers_a_result() {
        let b: Arc<dyn Backend> = Arc::new(fake::FakeBackend::instant());
        let rx = spawn_list(b, 7, "/".to_string());
        let r = rx.recv_timeout(Duration::from_secs(5)).expect("result");
        assert_eq!(r.id, 7);
        assert_eq!(r.path, "/");
        assert!(r.result.unwrap().len() > 5);
    }

    #[test]
    fn spawn_list_delivers_errors() {
        let b: Arc<dyn Backend> = Arc::new(fake::FakeBackend::instant());
        let rx = spawn_list(b, 1, "/Broken folder (error)".to_string());
        let r = rx.recv_timeout(Duration::from_secs(5)).expect("result");
        assert!(r.result.is_err());
    }
}
