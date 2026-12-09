//! The TV's own storage (internal flash, USB sticks) through `std::fs`.
//!
//! The top level (`""`) is a virtual list of "locations": the filesystem root plus the usual
//! webOS mount points that exist (`/media/developer`, `/tmp/usb`, ...). Paths below that are
//! real absolute paths.

use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::UNIX_EPOCH;

use super::util;
use super::{Backend, Entry};

/// Candidate mount points offered at the top level (only those that exist are shown).
/// RECALLED from webOS conventions, not verified on this TV: use the probe/`Filesystem root`
/// entry to find the real ones.
pub const LOCATION_CANDIDATES: [&str; 8] = [
    "/media/developer",
    "/media/internal",
    "/tmp/usb",
    "/media/usb",
    "/mnt",
    "/home",
    "/tmp",
    "/usr/palm/applications",
];

const MAX_READ: usize = 8 * 1024 * 1024;

pub struct LocalBackend {
    candidates: Vec<String>,
}

impl LocalBackend {
    pub fn new() -> LocalBackend {
        LocalBackend { candidates: LOCATION_CANDIDATES.iter().map(|s| s.to_string()).collect() }
    }

    /// For tests: choose the candidate locations.
    pub fn with_candidates(candidates: Vec<String>) -> LocalBackend {
        LocalBackend { candidates }
    }

    fn locations(&self) -> Vec<Entry> {
        let mut v = vec![Entry::new("/", true, 0, None)];
        for c in &self.candidates {
            if Path::new(c).is_dir() {
                v.push(Entry::new(c, true, 0, None));
            }
        }
        v
    }
}

impl Default for LocalBackend {
    fn default() -> Self {
        LocalBackend::new()
    }
}

fn mtime(meta: &fs::Metadata) -> Option<i64> {
    meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64)
}

impl Backend for LocalBackend {
    fn id(&self) -> String {
        "local".to_string()
    }

    fn title(&self) -> String {
        "TV / USB storage".to_string()
    }

    fn root(&self) -> String {
        String::new()
    }

    fn child(&self, parent: &str, name: &str) -> String {
        if parent.is_empty() {
            // top level entries are already absolute paths
            name.to_string()
        } else {
            util::join(parent, name)
        }
    }

    fn parent(&self, path: &str) -> Option<String> {
        if path.is_empty() {
            None
        } else if path.trim_end_matches('/').is_empty() {
            Some(String::new()) // "/" -> the locations list
        } else if self.candidates.iter().any(|c| c == path) {
            Some(String::new()) // a mount point -> the locations list
        } else {
            util::parent_of(path)
        }
    }

    fn list(&self, path: &str) -> Result<Vec<Entry>, String> {
        if path.is_empty() {
            return Ok(self.locations());
        }
        let rd = fs::read_dir(path).map_err(|e| format!("{}: {}", path, e))?;
        let mut out = Vec::new();
        for item in rd {
            let item = match item {
                Ok(i) => i,
                Err(_) => continue,
            };
            let name = item.file_name().to_string_lossy().into_owned();
            let full = item.path();
            // follow symlinks for the type/size; fall back to the link itself when dangling
            let meta = match fs::metadata(&full) {
                Ok(m) => m,
                Err(_) => match item.metadata() {
                    Ok(m) => m,
                    Err(_) => continue,
                },
            };
            let is_dir = meta.is_dir();
            out.push(Entry::new(&name, is_dir, if is_dir { 0 } else { meta.len() }, mtime(&meta)));
        }
        Ok(out)
    }

    fn read(&self, path: &str, offset: u64, len: usize) -> Result<Vec<u8>, String> {
        let mut f = fs::File::open(path).map_err(|e| format!("{}: {}", path, e))?;
        f.seek(SeekFrom::Start(offset)).map_err(|e| format!("{}: {}", path, e))?;
        let want = len.min(MAX_READ);
        let mut buf = vec![0u8; want];
        let mut got = 0;
        while got < want {
            let n = f.read(&mut buf[got..]).map_err(|e| format!("{}: {}", path, e))?;
            if n == 0 {
                break;
            }
            got += n;
        }
        buf.truncate(got);
        Ok(buf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("netfiles-test-{}-{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn lists_files_and_folders_with_metadata() {
        let d = temp_dir("list");
        fs::create_dir(d.join("sub")).unwrap();
        let mut f = File::create(d.join("hello.txt")).unwrap();
        f.write_all(b"hello world").unwrap();
        drop(f);
        File::create(d.join("clip.MKV")).unwrap();
        let b = LocalBackend::new();
        let mut v = b.list(d.to_str().unwrap()).unwrap();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(v.len(), 3);
        let hello = v.iter().find(|e| e.name == "hello.txt").unwrap();
        assert!(!hello.is_dir && hello.size == 11 && hello.modified.is_some());
        assert_eq!(hello.kind, crate::backend::Kind::Text);
        let sub = v.iter().find(|e| e.name == "sub").unwrap();
        assert!(sub.is_dir && sub.size == 0);
        let clip = v.iter().find(|e| e.name == "clip.MKV").unwrap();
        assert_eq!(clip.kind, crate::backend::Kind::Video);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn missing_folder_is_an_error_with_the_path() {
        let b = LocalBackend::new();
        let e = b.list("/definitely/not/here/netfiles").unwrap_err();
        assert!(e.contains("/definitely/not/here/netfiles"));
    }

    #[test]
    fn top_level_lists_locations() {
        let d = temp_dir("loc");
        let existing = d.to_str().unwrap().to_string();
        let b = LocalBackend::with_candidates(vec![existing.clone(), "/no/such/mount".to_string()]);
        let v = b.list("").unwrap();
        let names: Vec<&str> = v.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["/", existing.as_str()]);
        assert!(v.iter().all(|e| e.is_dir));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn child_and_parent_paths() {
        let b = LocalBackend::with_candidates(vec!["/media/developer".to_string()]);
        assert_eq!(b.root(), "");
        assert_eq!(b.child("", "/media/developer"), "/media/developer");
        assert_eq!(b.child("/media/developer", "apps"), "/media/developer/apps");
        assert_eq!(b.parent(""), None);
        assert_eq!(b.parent("/"), Some(String::new()));
        assert_eq!(b.parent("/media/developer"), Some(String::new()));
        assert_eq!(b.parent("/media/developer/apps"), Some("/media/developer".to_string()));
        assert_eq!(b.parent("/etc"), Some("/".to_string()));
    }

    #[test]
    fn reads_ranges() {
        let d = temp_dir("read");
        let p = d.join("data.bin");
        fs::write(&p, b"0123456789").unwrap();
        let b = LocalBackend::new();
        assert_eq!(b.read(p.to_str().unwrap(), 2, 4).unwrap(), b"2345".to_vec());
        assert_eq!(b.read(p.to_str().unwrap(), 8, 100).unwrap(), b"89".to_vec());
        assert_eq!(b.read(p.to_str().unwrap(), 50, 10).unwrap(), Vec::<u8>::new());
        assert!(b.read("/no/such/file", 0, 1).is_err());
        let _ = fs::remove_dir_all(&d);
    }
}
