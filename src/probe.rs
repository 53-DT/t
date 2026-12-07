//! Platform probe: collects, on the TV itself, the facts that decide how stage 2 onward
//! must be built (HANDOFF/RISKS_WEBOS_4_10.md lists what each fact decides):
//! CPU/ABI, glibc version, which native libraries can be dlopen'ed and which symbols
//! they export, fonts, writable directories and device nodes.
//!
//! It reads and reports only; it changes nothing on the TV except creating the report
//! file (and a temporary zero-byte file to test whether a directory is writable).

use std::ffi::CStr;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::os::raw::c_char;
use std::path::{Path, PathBuf};

use crate::dl::Library;
use crate::elf;

/// `writeln!` into a String, ignoring the (infallible) error. Expands to a block so it
/// can be used both as a statement and as a `match` arm expression.
macro_rules! outln {
    ($out:expr) => {{
        let _ = writeln!($out);
    }};
    ($out:expr, $($arg:tt)*) => {{
        let _ = writeln!($out, $($arg)*);
    }};
}

extern "C" {
    fn gnu_get_libc_version() -> *const c_char;
}

/// A native library the later stages may depend on.
struct LibSpec {
    label: &'static str,
    /// sonames to try, in order.
    names: &'static [&'static str],
    /// symbols later stages intend to call; reported present/absent.
    symbols: &'static [&'static str],
}

const LIBS: &[LibSpec] = &[
    LibSpec {
        label: "SDL2",
        names: &["libSDL2-2.0.so.0", "libSDL2.so", "libSDL2-2.0.so"],
        symbols: &[
            "SDL_GetVersion",
            "SDL_Init",
            "SDL_CreateWindow",
            "SDL_GL_SetAttribute",
            "SDL_GL_CreateContext",
            "SDL_GL_GetProcAddress",
            "SDL_GL_SwapWindow",
            "SDL_PollEvent",
            "SDL_GetCurrentVideoDriver",
        ],
    },
    LibSpec {
        label: "EGL",
        names: &["libEGL.so.1", "libEGL.so"],
        symbols: &["eglGetDisplay", "eglInitialize", "eglChooseConfig", "eglGetProcAddress"],
    },
    LibSpec {
        label: "GLESv2",
        names: &["libGLESv2.so.2", "libGLESv2.so"],
        symbols: &["glCreateShader", "glDrawArrays", "glTexImage2D", "glGetString"],
    },
    LibSpec {
        label: "wayland-client",
        names: &["libwayland-client.so.0", "libwayland-client.so"],
        symbols: &["wl_display_connect"],
    },
    LibSpec {
        label: "wayland-egl",
        names: &["libwayland-egl.so.1", "libwayland-egl.so"],
        symbols: &["wl_egl_window_create"],
    },
    LibSpec {
        label: "luna-service2",
        names: &["libluna-service2.so.3", "libluna-service2.so"],
        symbols: &["LSRegister", "LSCall", "LSCallOneReply", "LSGmainAttach", "LSMessageGetPayload"],
    },
    LibSpec {
        label: "glib-2.0",
        names: &["libglib-2.0.so.0", "libglib-2.0.so"],
        symbols: &["g_main_loop_new", "g_main_loop_run", "g_main_context_default"],
    },
    LibSpec {
        label: "NDL_directmedia",
        names: &["libNDL_directmedia.so.1", "libNDL_directmedia.so", "libNDL_directmedia.so.2"],
        symbols: &[
            "NDL_DirectMediaInit",
            "NDL_DirectMediaLoad",
            "NDL_DirectMediaQuit",
            "NDL_DirectVideoPlay",
            "NDL_DirectAudioPlay",
        ],
    },
    LibSpec {
        label: "gstreamer",
        names: &["libgstreamer-1.0.so.0", "libgstreamer-0.10.so.0"],
        symbols: &["gst_init", "gst_element_factory_make"],
    },
    LibSpec { label: "freetype", names: &["libfreetype.so.6"], symbols: &["FT_Init_FreeType"] },
    LibSpec { label: "openssl-libssl", names: &["libssl.so.1.0.0", "libssl.so.1.1", "libssl.so.3", "libssl.so"], symbols: &["SSL_new"] },
    LibSpec { label: "openssl-libcrypto", names: &["libcrypto.so.1.0.0", "libcrypto.so.1.1", "libcrypto.so.3", "libcrypto.so"], symbols: &["EVP_EncryptInit_ex"] },
    LibSpec { label: "zlib", names: &["libz.so.1"], symbols: &["inflate"] },
    LibSpec { label: "alsa", names: &["libasound.so.2"], symbols: &["snd_pcm_open"] },
    LibSpec { label: "pulseaudio", names: &["libpulse.so.0"], symbols: &["pa_context_new"] },
    LibSpec { label: "libstdc++", names: &["libstdc++.so.6"], symbols: &[] },
    LibSpec { label: "libgcc_s", names: &["libgcc_s.so.1"], symbols: &[] },
];

/// Files whose first bytes tell the ABI of the TV's own binaries.
const ELF_SAMPLES: &[&str] = &[
    "/bin/busybox",
    "/bin/sh",
    "/lib/libc.so.6",
    "/usr/lib/libc.so.6",
    "/lib/ld-linux.so.3",
    "/lib/ld-linux-armhf.so.3",
    "/usr/sbin/luna-send",
    "/proc/self/exe",
];

/// Text files worth quoting (first 4 KiB).
const TEXT_FILES: &[&str] = &[
    "/etc/os-release",
    "/etc/starfish-release",
    "/etc/lsb-release",
    "/var/run/nyx/os_info.json",
    "/var/run/nyx/device_info.json",
    "/proc/version",
];

const LIB_DIRS: &[&str] = &["/lib", "/usr/lib", "/usr/local/lib", "/usr/lib/gstreamer-1.0", "/usr/lib/gstreamer-0.10"];

/// Lower-case substrings of library file names that matter for the port.
const LIB_NEEDLES: &[&str] = &[
    "sdl", "egl", "gles", "wayland", "luna", "ndl", "starfish", "gst", "media", "hal", "freetype",
    "harfbuzz", "fontconfig", "ssl", "crypto", "pbnjson", "nyx", "vdec", "adec",
];

const ENV_VARS: &[&str] = &[
    "HOME", "PATH", "PWD", "LD_LIBRARY_PATH", "XDG_RUNTIME_DIR", "WAYLAND_DISPLAY", "SDL_VIDEODRIVER",
    "SDL_AUDIODRIVER", "EGL_PLATFORM", "QT_QPA_PLATFORM", "APP_ID", "WEBOS_APP_ID",
];

const WRITE_TEST_DIRS: &[&str] = &["/media/developer", "/var/palm", "/tmp", "/var/tmp", "."];

const EXISTS_TEST: &[&str] = &[
    "/usr/palm/applications",
    "/media/developer",
    "/media/developer/apps",
    "/var/luna",
    "/mnt/lg",
    "/dev/dri",
    "/dev/fb0",
    "/run/user",
    "/usr/share/fonts",
    "/usr/share/fonts/truetype",
];

const FONT_DIRS: &[&str] = &["/usr/share/fonts", "/usr/lib/fonts", "/usr/palm/fonts", "/mnt/lg/res/lglib/fonts"];

const DEV_NEEDLES: &[&str] = &["dri", "fb", "video", "vdec", "vpu", "gpu", "mali", "kgsl", "galcore", "ion", "tee", "snd", "input"];

fn libc_version() -> String {
    // SAFETY: returns a pointer to a static NUL-terminated string (glibc).
    unsafe {
        let p = gnu_get_libc_version();
        if p.is_null() {
            "unknown".to_string()
        } else {
            CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }
}

fn section(out: &mut String, title: &str) {
    outln!(out);
    outln!(out, "== {} ==", title);
}

fn read_text(path: &str, max: usize) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    let cut = &bytes[..bytes.len().min(max)];
    Some(String::from_utf8_lossy(cut).into_owned())
}

fn read_head(path: &str, n: usize) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut f = fs::File::open(path).ok()?;
    let mut buf = vec![0u8; n];
    let got = f.read(&mut buf).ok()?;
    buf.truncate(got);
    Some(buf)
}

/// Selected lines of /proc/cpuinfo plus the logical CPU count.
pub fn summarize_cpuinfo(text: &str) -> Vec<String> {
    let keys = [
        "Processor",
        "model name",
        "CPU architecture",
        "CPU implementer",
        "CPU part",
        "Features",
        "Hardware",
        "Revision",
    ];
    let mut seen: Vec<&str> = Vec::new();
    let mut out: Vec<String> = Vec::new();
    let mut cpus = 0;
    for l in text.lines() {
        let (k, v) = match l.split_once(':') {
            Some((k, v)) => (k.trim(), v.trim()),
            None => continue,
        };
        if k == "processor" {
            cpus += 1;
            continue;
        }
        if keys.contains(&k) && !seen.contains(&k) {
            seen.push(k);
            out.push(format!("{}: {}", k, v));
        }
    }
    out.push(format!("logical CPUs: {}", cpus));
    out
}

/// Names in `dir` whose lower-cased name contains any of `needles` (already lower case).
pub fn list_matching(dir: &Path, needles: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let lower = name.to_ascii_lowercase();
            if needles.iter().any(|n| lower.contains(n)) {
                found.push(name);
            }
        }
    }
    found.sort();
    found
}

fn walk_for_ext(dir: &Path, depth: u32, exts: &[&str], out: &mut Vec<String>) {
    if depth == 0 || out.len() >= 300 {
        return;
    }
    let rd = match fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return,
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            walk_for_ext(&p, depth - 1, exts, out);
        } else if let Some(ext) = p.extension().and_then(|x| x.to_str()) {
            if exts.iter().any(|x| x.eq_ignore_ascii_case(ext)) {
                out.push(p.display().to_string());
            }
        }
    }
}

/// True if a file can be created (and removed again) in `dir`.
pub fn is_writable_dir(dir: &Path) -> bool {
    let p = dir.join(format!(".netfiles-probe-{}", std::process::id()));
    match fs::File::create(&p) {
        Ok(_) => {
            let _ = fs::remove_file(&p);
            true
        }
        Err(_) => false,
    }
}

fn sdl_version(lib: &Library, out: &mut String) {
    if let Some(p) = lib.symbol("SDL_GetVersion") {
        #[repr(C)]
        struct SdlVersion {
            major: u8,
            minor: u8,
            patch: u8,
        }
        let mut v = SdlVersion { major: 0, minor: 0, patch: 0 };
        // SAFETY: SDL_GetVersion(SDL_version*) only fills the struct; it needs no SDL_Init.
        unsafe {
            let f: unsafe extern "C" fn(*mut SdlVersion) = std::mem::transmute(p);
            f(&mut v);
        }
        outln!(out, "         SDL_GetVersion -> {}.{}.{}", v.major, v.minor, v.patch);
    }
}

fn probe_libraries(out: &mut String) {
    for spec in LIBS {
        let mut errors: Vec<String> = Vec::new();
        let mut opened: Option<Library> = None;
        for name in spec.names {
            match Library::open(name) {
                Ok(l) => {
                    opened = Some(l);
                    break;
                }
                Err(e) => errors.push(format!("{}: {}", name, e)),
            }
        }
        match opened {
            Some(lib) => {
                outln!(out, "[ok]   {:<18} loaded as {}", spec.label, lib.name);
                for s in spec.symbols {
                    let state = if lib.has_symbol(s) { "yes" } else { "NO" };
                    outln!(out, "         symbol {:<30} {}", s, state);
                }
                if spec.label == "SDL2" {
                    sdl_version(&lib, out);
                }
            }
            None => {
                outln!(out, "[MISS] {:<18} not loadable", spec.label);
                for e in errors {
                    outln!(out, "         {}", e);
                }
            }
        }
    }
}

/// Builds the complete text report.
pub fn build_report() -> String {
    let mut out = String::new();
    outln!(out, "NetFiles Native platform probe (stage 1)");
    outln!(out, "version {}", env!("CARGO_PKG_VERSION"));

    section(&mut out, "this binary");
    outln!(
        out,
        "compiled for: arch={} os={} endian={} pointer_width={}",
        std::env::consts::ARCH,
        std::env::consts::OS,
        if cfg!(target_endian = "little") { "little" } else { "big" },
        usize::BITS
    );
    match std::env::current_exe() {
        Ok(p) => outln!(out, "current_exe: {}", p.display()),
        Err(e) => outln!(out, "current_exe: error {}", e),
    }
    match std::env::current_dir() {
        Ok(p) => outln!(out, "current_dir: {}", p.display()),
        Err(e) => outln!(out, "current_dir: error {}", e),
    }
    outln!(out, "glibc (runtime): {}", libc_version());

    section(&mut out, "environment");
    for var in ENV_VARS {
        match std::env::var(var) {
            Ok(v) => outln!(out, "{}={}", var, v),
            Err(_) => outln!(out, "{} (unset)", var),
        }
    }

    section(&mut out, "cpu");
    match read_text("/proc/cpuinfo", 65536) {
        Some(t) => {
            for l in summarize_cpuinfo(&t) {
                outln!(out, "{}", l);
            }
        }
        None => outln!(out, "/proc/cpuinfo not readable"),
    }
    if let Some(t) = read_text("/proc/meminfo", 512) {
        for l in t.lines().take(2) {
            outln!(out, "{}", l);
        }
    }

    section(&mut out, "ELF headers of system files (ABI evidence)");
    for path in ELF_SAMPLES {
        match read_head(path, 64) {
            Some(bytes) => match elf::parse_header(&bytes) {
                Ok(info) => outln!(out, "{} -> {}", path, info.describe()),
                Err(e) => outln!(out, "{} -> {}", path, e),
            },
            None => outln!(out, "{} (absent or unreadable)", path),
        }
    }

    section(&mut out, "system text files");
    for path in TEXT_FILES {
        match read_text(path, 4096) {
            Some(t) => {
                outln!(out, "--- {} ---", path);
                outln!(out, "{}", t.trim_end());
            }
            None => outln!(out, "--- {} (absent or unreadable) ---", path),
        }
    }

    section(&mut out, "native libraries (dlopen + symbol check)");
    probe_libraries(&mut out);

    section(&mut out, "library files of interest");
    for dir in LIB_DIRS {
        let hits = list_matching(Path::new(dir), LIB_NEEDLES);
        if hits.is_empty() {
            outln!(out, "{}: (no matches or not readable)", dir);
        } else {
            outln!(out, "{}:", dir);
            for h in hits {
                outln!(out, "    {}", h);
            }
        }
    }

    section(&mut out, "paths");
    for p in EXISTS_TEST {
        outln!(out, "{:<28} {}", p, if Path::new(p).exists() { "exists" } else { "absent" });
    }
    for d in WRITE_TEST_DIRS {
        let state = if is_writable_dir(Path::new(d)) { "WRITABLE" } else { "not writable" };
        outln!(out, "{:<28} {}", d, state);
    }

    section(&mut out, "device nodes");
    let devs = list_matching(Path::new("/dev"), DEV_NEEDLES);
    outln!(out, "/dev entries matching {:?}: {}", DEV_NEEDLES, devs.len());
    for d in devs.iter().take(80) {
        outln!(out, "    /dev/{}", d);
    }

    section(&mut out, "fonts");
    let mut fonts: Vec<String> = Vec::new();
    for dir in FONT_DIRS {
        walk_for_ext(Path::new(dir), 4, &["ttf", "otf", "ttc", "woff", "woff2"], &mut fonts);
    }
    fonts.sort();
    outln!(out, "{} font files found", fonts.len());
    for f in fonts.iter().take(200) {
        outln!(out, "    {}", f);
    }

    outln!(out);
    outln!(out, "== end of report ==");
    out
}

/// Writes the report to the first location that works and returns that path.
pub fn write_report(report: &str) -> Result<PathBuf, String> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(p) = std::env::var_os("NETFILES_PROBE_OUT") {
        candidates.push(PathBuf::from(p));
    }
    candidates.push(PathBuf::from("/media/developer/netfiles-probe.txt"));
    candidates.push(PathBuf::from("/tmp/netfiles-probe.txt"));
    candidates.push(PathBuf::from("netfiles-probe.txt"));

    let mut errors: Vec<String> = Vec::new();
    for c in candidates {
        match fs::File::create(&c) {
            Ok(mut f) => match f.write_all(report.as_bytes()) {
                Ok(()) => return Ok(c),
                Err(e) => errors.push(format!("{}: {}", c.display(), e)),
            },
            Err(e) => errors.push(format!("{}: {}", c.display(), e)),
        }
    }
    Err(errors.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpuinfo_summary_picks_first_of_each_key_and_counts_cpus() {
        let sample = "processor\t: 0\nmodel name\t: ARMv7 Processor rev 4 (v7l)\nFeatures\t: half thumb fastmult vfp neon\nprocessor\t: 1\nmodel name\t: ARMv7 Processor rev 4 (v7l)\nHardware\t: LG Test SoC\n";
        let s = summarize_cpuinfo(sample);
        assert!(s.contains(&"model name: ARMv7 Processor rev 4 (v7l)".to_string()));
        assert!(s.contains(&"Hardware: LG Test SoC".to_string()));
        assert_eq!(s.iter().filter(|l| l.starts_with("model name")).count(), 1);
        assert_eq!(s.last().unwrap(), "logical CPUs: 2");
    }

    #[test]
    fn list_matching_filters_case_insensitively_and_sorts() {
        let dir = std::env::temp_dir().join(format!("nf-probe-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for name in ["libSDL2-2.0.so.0", "libEGL.so.1", "unrelated.txt", "libZZ-gles.so"] {
            fs::File::create(dir.join(name)).unwrap();
        }
        let hits = list_matching(&dir, &["sdl", "egl", "gles"]);
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(hits, vec!["libEGL.so.1", "libSDL2-2.0.so.0", "libZZ-gles.so"]);
    }

    #[test]
    fn writable_dir_check() {
        assert!(is_writable_dir(&std::env::temp_dir()));
        assert!(!is_writable_dir(Path::new("/nonexistent-netfiles-dir")));
    }

    #[test]
    fn report_has_all_sections() {
        let r = build_report();
        for needle in [
            "== this binary ==",
            "== cpu ==",
            "== native libraries (dlopen + symbol check) ==",
            "== fonts ==",
            "== end of report ==",
        ] {
            assert!(r.contains(needle), "missing section {}", needle);
        }
    }

    #[test]
    fn write_report_honours_env_override() {
        let path = std::env::temp_dir().join(format!("nf-probe-out-{}.txt", std::process::id()));
        std::env::set_var("NETFILES_PROBE_OUT", &path);
        let written = write_report("hello").unwrap();
        std::env::remove_var("NETFILES_PROBE_OUT");
        assert_eq!(written, path);
        assert_eq!(fs::read_to_string(&path).unwrap(), "hello");
        fs::remove_file(&path).unwrap();
    }
}
