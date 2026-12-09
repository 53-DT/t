//! A deterministic in-memory "server" for testing the browser without any network: many file
//! kinds, right-to-left and accented names, a very long name, a folder with thousands of items,
//! a slow folder and a folder that fails. Everything is generated on demand.

use std::thread;
use std::time::Duration;

use super::util;
use super::{Backend, Entry, Kind};

const BASE_TIME: i64 = 1_700_000_000; // 2023-11-14
const DAY: i64 = 86_400;

pub const BIG_FOLDER: &str = "Big folder (3000 items)";
pub const SLOW_FOLDER: &str = "Slow folder (2 s)";
pub const BROKEN_FOLDER: &str = "Broken folder (error)";
pub const EMPTY_FOLDER: &str = "Empty folder";
pub const RTL_FOLDER: &str = "Right-to-left names";
pub const UNICODE_FOLDER: &str = "Unicode and long names";
pub const BIG_COUNT: usize = 3000;

pub struct FakeBackend {
    slow_ms: u64,
}

impl FakeBackend {
    pub fn new() -> FakeBackend {
        FakeBackend { slow_ms: 2000 }
    }
    /// No artificial delay (unit tests).
    pub fn instant() -> FakeBackend {
        FakeBackend { slow_ms: 0 }
    }
}

impl Default for FakeBackend {
    fn default() -> Self {
        FakeBackend::new()
    }
}

/// xorshift: deterministic pseudo random numbers for sizes/dates.
fn rng(seed: u64) -> u64 {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    x.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

fn file(name: &str, size: u64, day: i64) -> Entry {
    Entry::new(name, false, size, Some(BASE_TIME + day * DAY + (size as i64 % 3600)))
}

fn dir(name: &str, day: i64) -> Entry {
    Entry::new(name, true, 0, Some(BASE_TIME + day * DAY))
}

const MB: u64 = 1024 * 1024;

fn root() -> Vec<Entry> {
    vec![
        dir("Movies", 1),
        dir("Photos", 2),
        dir("Documents", 3),
        dir("Music", 4),
        dir(RTL_FOLDER, 5),
        dir(UNICODE_FOLDER, 6),
        dir(BIG_FOLDER, 7),
        dir(SLOW_FOLDER, 8),
        dir(BROKEN_FOLDER, 9),
        dir(EMPTY_FOLDER, 10),
        file("readme.txt", 1_200, 11),
        file("notes.md", 4_500, 12),
        file("archive-2024.zip", 85 * MB, 13),
        file(".hidden-file", 12, 14),
    ]
}

fn movies() -> Vec<Entry> {
    vec![
        dir("Subtitles", 20),
        file("Big Buck Bunny (2008).mkv", 276 * MB, 21),
        file("Sintel (2010).mp4", 129 * MB, 22),
        file("Tears of Steel.mkv", 540 * MB, 23),
        file("Episode S01E01.mkv", 1_400 * MB, 24),
        file("Episode S01E02.mkv", 1_380 * MB, 25),
        file("Episode S01E10.mkv", 1_410 * MB, 26),
        file("Documentary.avi", 700 * MB, 27),
        file("Sintel (2010).srt", 96_000, 28),
    ]
}

fn photos() -> Vec<Entry> {
    let mut v = vec![dir("Holiday 2024", 30), file("panorama.png", 18 * MB, 31)];
    for i in 1..=40u64 {
        v.push(file(&format!("IMG_{:04}.jpg", i), 2 * MB + rng(i) % (4 * MB), 32 + i as i64));
    }
    v
}

fn holiday() -> Vec<Entry> {
    (1..=12u64).map(|i| file(&format!("DSC{:05}.JPG", 1000 + i), 3 * MB + rng(100 + i) % MB, 80 + i as i64)).collect()
}

fn documents() -> Vec<Entry> {
    vec![
        file("Report 2026.pdf", 2 * MB, 40),
        file("Budget.xlsx", 340_000, 41),
        file("Letter.docx", 56_000, 42),
        file("todo.txt", 800, 43),
        file("config.json", 2_048, 44),
        file("server.log", 3 * MB, 45),
    ]
}

fn music() -> Vec<Entry> {
    vec![
        dir("Albums", 50),
        file("01 - Intro.mp3", 4 * MB, 51),
        file("02 - Song.flac", 31 * MB, 52),
        file("03 - Outro.m4a", 6 * MB, 53),
        file("Tiếng Việt - Bài hát.mp3", 5 * MB, 54),
    ]
}

fn rtl() -> Vec<Entry> {
    vec![
        dir("\u{067E}\u{0648}\u{0634}\u{0647} \u{0646}\u{0645}\u{0648}\u{0646}\u{0647}", 60), // پوشه نمونه
        file("\u{0641}\u{06CC}\u{0644}\u{0645}.mkv", 700 * MB, 61),                              // فیلم.mkv
        file("\u{0645}\u{0631}\u{062D}\u{0628}\u{0627} \u{0628}\u{0627}\u{0644}\u{0639}\u{0627}\u{0644}\u{0645}.txt", 900, 62), // مرحبا بالعالم.txt
        file("\u{06AF}\u{0632}\u{0627}\u{0631}\u{0634} \u{06F1}\u{06F4}\u{06F0}\u{06F4}.pdf", 2 * MB, 63), // گزارش ۱۴۰۴.pdf
        file("Report - \u{06AF}\u{0632}\u{0627}\u{0631}\u{0634}.pdf", 3 * MB, 64),
        file("\u{0635}\u{0648}\u{0631}\u{0629} (1).jpg", 3 * MB, 65), // صورة (1).jpg
        file("\u{0644}\u{0627} \u{0644}\u{0627}.txt", 100, 66),      // lam-alef test
    ]
}

fn unicode() -> Vec<Entry> {
    let long = "A very long file name that keeps going and going to test truncation with an ellipsis in every view mode of the browser 2026-12-08 final FINAL v2.mkv";
    vec![
        file("\u{00DC}n\u{00EF}c\u{00F6}d\u{00E9} f\u{00EF}le.txt", 700, 70),
        file("\u{041F}\u{0440}\u{0438}\u{0432}\u{0435}\u{0442} \u{043C}\u{0438}\u{0440}.txt", 700, 71), // Привет мир
        file("\u{0395}\u{03BB}\u{03BB}\u{03B7}\u{03BD}\u{03B9}\u{03BA}\u{03AC}.txt", 700, 72),        // Ελληνικά
        file("Ti\u{1EBF}ng Vi\u{1EC7}t.txt", 700, 73),
        file(long, 3_000 * MB, 74),
        // CJK is NOT in the Stage 3a font: it shows the replacement glyph until a later stage
        file("\u{65E5}\u{672C}\u{8A9E}.txt", 500, 75),
        file("Caf\u{00E9} \u{2013} na\u{00EF}ve \u{2022} \u{20AC}5.txt", 321, 76),
    ]
}

fn big() -> Vec<Entry> {
    let mut v = Vec::with_capacity(BIG_COUNT);
    for i in 0..BIG_COUNT as u64 {
        let r = rng(1_000 + i);
        let name = match i % 4 {
            0 => format!("file_{:04}.jpg", i),
            1 => format!("file_{:04}.mkv", i),
            2 => format!("file_{:04}.txt", i),
            _ => format!("file_{:04}.mp3", i),
        };
        v.push(file(&name, 1_000 + r % (900 * MB), (r % 900) as i64));
    }
    v
}

impl Backend for FakeBackend {
    fn id(&self) -> String {
        "fake".to_string()
    }

    fn title(&self) -> String {
        "Demo server (fake)".to_string()
    }

    fn list(&self, path: &str) -> Result<Vec<Entry>, String> {
        let p = path.trim_end_matches('/');
        let p = if p.is_empty() { "/" } else { p };
        let slow = format!("/{}", SLOW_FOLDER);
        match p {
            "/" => Ok(root()),
            "/Movies" => Ok(movies()),
            "/Movies/Subtitles" => Ok(vec![file("English.srt", 90_000, 20), file("Persian.srt", 88_000, 21)]),
            "/Photos" => Ok(photos()),
            "/Photos/Holiday 2024" => Ok(holiday()),
            "/Documents" => Ok(documents()),
            "/Music" => Ok(music()),
            "/Music/Albums" => Ok(vec![dir("Album One", 50), dir("Album Two", 51)]),
            "/Music/Albums/Album One" | "/Music/Albums/Album Two" => {
                Ok((1..=9u64).map(|i| file(&format!("Track {:02}.mp3", i), 4 * MB + rng(i) % MB, 60 + i as i64)).collect())
            }
            _ if p == format!("/{}", RTL_FOLDER) => Ok(rtl()),
            _ if p == format!("/{}", UNICODE_FOLDER) => Ok(unicode()),
            _ if p == format!("/{}", BIG_FOLDER) => Ok(big()),
            _ if p == format!("/{}", EMPTY_FOLDER) => Ok(Vec::new()),
            _ if p == format!("/{}", BROKEN_FOLDER) => Err("Simulated error: connection reset by peer".to_string()),
            _ if p == slow => {
                if self.slow_ms > 0 {
                    thread::sleep(Duration::from_millis(self.slow_ms));
                }
                Ok((1..=20u64).map(|i| file(&format!("slow_{:02}.txt", i), 1_000 * i, i as i64)).collect())
            }
            // the sub folder of the RTL folder (first entry of rtl())
            _ if p.starts_with(&format!("/{}/", RTL_FOLDER)) => Ok(vec![file("inner.txt", 10, 1)]),
            _ => Err(format!("Not found: {}", path)),
        }
    }

    fn read(&self, path: &str, offset: u64, len: usize) -> Result<Vec<u8>, String> {
        let name = util::file_name(path);
        let kind = util::kind_of(&name, false);
        let total: u64 = 64 * 1024;
        if offset >= total {
            return Ok(Vec::new());
        }
        let n = (len as u64).min(total - offset) as usize;
        let mut out = Vec::with_capacity(n);
        if kind == Kind::Text {
            // repeating, human-readable text
            let line = format!("Fake file {} - line of demo text.\n", name);
            let bytes = line.as_bytes();
            for i in 0..n {
                out.push(bytes[((offset as usize) + i) % bytes.len()]);
            }
        } else {
            for i in 0..n {
                out.push(((offset as usize + i).wrapping_mul(31).wrapping_add(7)) as u8);
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b() -> FakeBackend {
        FakeBackend::instant()
    }

    #[test]
    fn root_has_the_demo_folders() {
        let v = b().list("/").unwrap();
        for name in ["Movies", "Photos", "Documents", "Music", RTL_FOLDER, UNICODE_FOLDER, BIG_FOLDER, SLOW_FOLDER, BROKEN_FOLDER, EMPTY_FOLDER] {
            assert!(v.iter().any(|e| e.name == name && e.is_dir), "missing {}", name);
        }
        assert_eq!(b().list("").unwrap().len(), v.len());
    }

    #[test]
    fn every_folder_of_the_tree_lists() {
        let fb = b();
        let mut stack = vec!["/".to_string()];
        let mut folders = 0;
        let mut files = 0;
        while let Some(p) = stack.pop() {
            if p.contains("Broken") {
                assert!(fb.list(&p).is_err());
                continue;
            }
            let v = fb.list(&p).unwrap_or_else(|e| panic!("{} failed: {}", p, e));
            folders += 1;
            for e in v {
                if e.is_dir {
                    // the RTL folder's first sub folder only exists as a name; do not descend
                    if !p.contains(RTL_FOLDER) {
                        stack.push(fb.child(&p, &e.name));
                    }
                } else {
                    files += 1;
                }
            }
        }
        assert!(folders >= 12 && files > 3000, "folders {} files {}", folders, files);
    }

    #[test]
    fn big_folder_is_big_and_deterministic() {
        let a = b().list(&format!("/{}", BIG_FOLDER)).unwrap();
        let c = b().list(&format!("/{}", BIG_FOLDER)).unwrap();
        assert_eq!(a.len(), BIG_COUNT);
        assert_eq!(a, c);
    }

    #[test]
    fn broken_and_missing_folders_fail() {
        assert!(b().list(&format!("/{}", BROKEN_FOLDER)).unwrap_err().contains("Simulated"));
        assert!(b().list("/nope").unwrap_err().contains("Not found"));
        assert!(b().list(&format!("/{}", EMPTY_FOLDER)).unwrap().is_empty());
    }

    #[test]
    fn rtl_names_are_really_rtl() {
        let v = b().list(&format!("/{}", RTL_FOLDER)).unwrap();
        assert!(v.iter().any(|e| crate::text::is_rtl(&e.name)));
        assert!(v.iter().any(|e| !crate::text::is_rtl(&e.name)));
    }

    #[test]
    fn child_paths_and_parents() {
        let fb = b();
        assert_eq!(fb.root(), "/");
        assert_eq!(fb.child("/", "Movies"), "/Movies");
        assert_eq!(fb.child("/Movies", "Subtitles"), "/Movies/Subtitles");
        assert_eq!(fb.parent("/Movies/Subtitles"), Some("/Movies".to_string()));
        assert_eq!(fb.parent("/Movies"), Some("/".to_string()));
        assert_eq!(fb.parent("/"), None);
    }

    #[test]
    fn reads_are_deterministic_and_bounded() {
        let fb = b();
        let a = fb.read("/readme.txt", 0, 50).unwrap();
        assert_eq!(a.len(), 50);
        assert!(String::from_utf8(a.clone()).unwrap().starts_with("Fake file readme.txt"));
        assert_eq!(fb.read("/readme.txt", 0, 50).unwrap(), a);
        assert_eq!(fb.read("/x.bin", 65_530, 100).unwrap().len(), 6);
        assert!(fb.read("/x.bin", 70_000, 10).unwrap().is_empty());
    }
}
