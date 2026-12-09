//! Path, formatting, classification and sorting helpers shared by every backend and the browser.

use std::cmp::Ordering;

use super::{Entry, Kind};

/// `join("/a", "b") == "/a/b"`, `join("/", "b") == "/b"`, `join("", "b") == "/b"`.
pub fn join(parent: &str, name: &str) -> String {
    let p = parent.trim_end_matches('/');
    format!("{}/{}", p, name)
}

/// Parent of a `/`-separated path; `None` for the top level (`""` or `"/"`).
pub fn parent_of(path: &str) -> Option<String> {
    let p = path.trim_end_matches('/');
    if p.is_empty() {
        return None;
    }
    match p.rfind('/') {
        Some(0) => Some("/".to_string()),
        Some(i) => Some(p[..i].to_string()),
        None => Some("/".to_string()),
    }
}

/// Last component of a path (`"/a/b.txt"` -> `"b.txt"`; `"/"` -> `"/"`).
pub fn file_name(path: &str) -> String {
    let p = path.trim_end_matches('/');
    match p.rfind('/') {
        Some(i) => p[i + 1..].to_string(),
        None => {
            if p.is_empty() {
                "/".to_string()
            } else {
                p.to_string()
            }
        }
    }
}

/// Lower-case extension without the dot (`"A.TXT"` -> `"txt"`, `".bashrc"` -> `""`).
pub fn extension(name: &str) -> String {
    match name.rfind('.') {
        Some(0) | None => String::new(),
        Some(i) => name[i + 1..].to_lowercase(),
    }
}

pub fn kind_of(name: &str, is_dir: bool) -> Kind {
    if is_dir {
        return Kind::Folder;
    }
    let ext = extension(name);
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "tif" | "tiff" | "heic" | "avif" | "svg" | "ico" => Kind::Image,
        "mkv" | "mp4" | "avi" | "mov" | "wmv" | "flv" | "webm" | "m4v" | "ts" | "m2ts" | "mpg" | "mpeg" | "3gp" | "ogv" | "vob" => Kind::Video,
        "mp3" | "flac" | "wav" | "aac" | "m4a" | "ogg" | "opus" | "wma" | "aiff" | "ac3" | "dts" => Kind::Audio,
        "txt" | "md" | "log" | "nfo" | "ini" | "cfg" | "conf" | "json" | "xml" | "csv" | "yaml" | "yml" | "html" | "htm" | "js" | "css" | "rs" | "py" | "sh" => Kind::Text,
        "srt" | "ass" | "ssa" | "vtt" | "sub" | "sup" => Kind::Subtitle,
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "iso" => Kind::Archive,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "epub" => Kind::Document,
        _ => Kind::Other,
    }
}

/// `1536` -> `"1.5 KB"`, `276 * 1024 * 1024` -> `"276 MB"`.
pub fn format_size(n: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut u = 0usize;
    while v >= 1024.0 && u < units.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{} B", n)
    } else if v < 10.0 {
        format!("{:.1} {}", v, units[u])
    } else {
        format!("{:.0} {}", v, units[u])
    }
}

/// (year, month, day) for a count of days since 1970-01-01 (proleptic Gregorian).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `"2023-11-14 22:13"` (UTC; the TV gives no time-zone information to a native app).
pub fn format_date(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!("{:04}-{:02}-{:02} {:02}:{:02}", y, m, d, rem / 3600, (rem % 3600) / 60)
}

fn lc(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// Case-insensitive "natural" comparison: `file2` < `file10`.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let (mut i, mut j) = (0usize, 0usize);
    while i < ac.len() && j < bc.len() {
        if ac[i].is_ascii_digit() && bc[j].is_ascii_digit() {
            let si = i;
            while i < ac.len() && ac[i].is_ascii_digit() {
                i += 1;
            }
            let sj = j;
            while j < bc.len() && bc[j].is_ascii_digit() {
                j += 1;
            }
            let na: String = ac[si..i].iter().collect();
            let nb: String = bc[sj..j].iter().collect();
            let ta = na.trim_start_matches('0');
            let tb = nb.trim_start_matches('0');
            let o = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
            if o != Ordering::Equal {
                return o;
            }
        } else {
            let x = lc(ac[i]);
            let y = lc(bc[j]);
            if x != y {
                return x.cmp(&y);
            }
            i += 1;
            j += 1;
        }
    }
    (ac.len() - i).cmp(&(bc.len() - j))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Size,
    Date,
}

impl SortKey {
    pub fn next(self) -> SortKey {
        match self {
            SortKey::Name => SortKey::Size,
            SortKey::Size => SortKey::Date,
            SortKey::Date => SortKey::Name,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            SortKey::Name => "Name",
            SortKey::Size => "Size",
            SortKey::Date => "Date",
        }
    }
}

/// Sorts folders first, then by `key`; `ascending == false` reverses the order inside each group.
pub fn sort_entries(entries: &mut [Entry], key: SortKey, ascending: bool) {
    entries.sort_by(|a, b| {
        if a.is_dir != b.is_dir {
            return if a.is_dir { Ordering::Less } else { Ordering::Greater };
        }
        let by_name = natural_cmp(&a.name, &b.name).then_with(|| a.name.cmp(&b.name));
        let o = match key {
            SortKey::Name => by_name,
            SortKey::Size => a.size.cmp(&b.size).then(by_name),
            SortKey::Date => a.modified.unwrap_or(0).cmp(&b.modified.unwrap_or(0)).then(by_name),
        };
        if ascending {
            o
        } else {
            o.reverse()
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(name: &str, dir: bool, size: u64, modified: i64) -> Entry {
        Entry::new(name, dir, size, Some(modified))
    }

    #[test]
    fn join_and_parent() {
        assert_eq!(join("/", "a"), "/a");
        assert_eq!(join("", "a"), "/a");
        assert_eq!(join("/x/y", "a"), "/x/y/a");
        assert_eq!(join("/x/y/", "a"), "/x/y/a");
        assert_eq!(parent_of("/x/y"), Some("/x".to_string()));
        assert_eq!(parent_of("/x"), Some("/".to_string()));
        assert_eq!(parent_of("/"), None);
        assert_eq!(parent_of(""), None);
        assert_eq!(file_name("/x/y/z.txt"), "z.txt");
        assert_eq!(file_name("/"), "/");
    }

    #[test]
    fn extensions_and_kinds() {
        assert_eq!(extension("A.TXT"), "txt");
        assert_eq!(extension(".bashrc"), "");
        assert_eq!(extension("noext"), "");
        assert_eq!(kind_of("movie.MKV", false), Kind::Video);
        assert_eq!(kind_of("a.jpg", false), Kind::Image);
        assert_eq!(kind_of("a.flac", false), Kind::Audio);
        assert_eq!(kind_of("a.srt", false), Kind::Subtitle);
        assert_eq!(kind_of("a.zip", false), Kind::Archive);
        assert_eq!(kind_of("a.pdf", false), Kind::Document);
        assert_eq!(kind_of("readme", false), Kind::Other);
        assert_eq!(kind_of("anything.mkv", true), Kind::Folder);
    }

    #[test]
    fn sizes() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1023), "1023 B");
        assert_eq!(format_size(1536), "1.5 KB");
        assert_eq!(format_size(276 * 1024 * 1024), "276 MB");
        assert_eq!(format_size(5 * 1024 * 1024 * 1024), "5.0 GB");
    }

    #[test]
    fn dates() {
        assert_eq!(format_date(0), "1970-01-01 00:00");
        assert_eq!(format_date(1_700_000_000), "2023-11-14 22:13");
        assert_eq!(format_date(951_782_400), "2000-02-29 00:00"); // leap day
        assert_eq!(format_date(-86_400), "1969-12-31 00:00");
    }

    #[test]
    fn natural_ordering() {
        assert_eq!(natural_cmp("file2", "file10"), Ordering::Less);
        assert_eq!(natural_cmp("File2", "file2"), Ordering::Equal);
        assert_eq!(natural_cmp("a", "B"), Ordering::Less);
        assert_eq!(natural_cmp("img007", "img7"), Ordering::Equal);
        assert_eq!(natural_cmp("abc", "abcd"), Ordering::Less);
        assert_eq!(natural_cmp("", "a"), Ordering::Less);
    }

    #[test]
    fn folders_first_then_key() {
        let mut v = vec![
            e("b.txt", false, 5, 100),
            e("zdir", true, 0, 50),
            e("a.txt", false, 9, 300),
            e("adir", true, 0, 10),
            e("c10.txt", false, 1, 200),
            e("c2.txt", false, 1, 250),
        ];
        sort_entries(&mut v, SortKey::Name, true);
        let names: Vec<&str> = v.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, vec!["adir", "zdir", "a.txt", "b.txt", "c2.txt", "c10.txt"]);
        sort_entries(&mut v, SortKey::Size, false);
        assert_eq!(v[0].name, "zdir"); // folders still first (reversed inside the group)
        assert_eq!(v[2].name, "a.txt"); // largest file first
        sort_entries(&mut v, SortKey::Date, true);
        assert_eq!(v[2].name, "b.txt"); // oldest file first
    }

    #[test]
    fn sort_keys_cycle() {
        assert_eq!(SortKey::Name.next(), SortKey::Size);
        assert_eq!(SortKey::Size.next(), SortKey::Date);
        assert_eq!(SortKey::Date.next(), SortKey::Name);
    }
}
