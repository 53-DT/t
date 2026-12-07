//! Minimal `dlopen`/`dlsym` wrapper with no external crates.
//!
//! Design decision D-01 (see HANDOFF/ARCHITECTURE.md): every native library of the TV
//! (SDL2, EGL, GLESv2, luna-service2, NDL_directmedia, ...) is loaded at run time instead
//! of being linked at build time. The build machine therefore needs no webOS sysroot,
//! and a library that is missing on a given TV produces a readable error instead of a
//! binary that refuses to start.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};

extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> c_int;
    fn dlerror() -> *const c_char;
}

/// `RTLD_NOW` has the value 2 on every Linux ABI (x86, ARM, AArch64).
const RTLD_NOW: c_int = 2;

/// A loaded shared library. Closed on drop.
pub struct Library {
    handle: *mut c_void,
    /// The name that was passed to `open` (for reports).
    pub name: String,
}

impl Library {
    /// Loads `name` (a soname such as `libSDL2-2.0.so.0`, or an absolute path).
    pub fn open(name: &str) -> Result<Library, String> {
        let c_name = CString::new(name).map_err(|_| "library name contains a NUL byte".to_string())?;
        // SAFETY: c_name is a valid NUL-terminated string for the duration of the call.
        let handle = unsafe {
            dlerror(); // clear any stale error
            dlopen(c_name.as_ptr(), RTLD_NOW)
        };
        if handle.is_null() {
            Err(last_error())
        } else {
            Ok(Library { handle, name: name.to_string() })
        }
    }

    /// Address of an exported symbol, or `None` if the library does not export it.
    pub fn symbol(&self, name: &str) -> Option<*mut c_void> {
        let c_name = CString::new(name).ok()?;
        // SAFETY: handle is a live handle returned by dlopen; c_name is NUL-terminated.
        let p = unsafe { dlsym(self.handle, c_name.as_ptr()) };
        if p.is_null() {
            None
        } else {
            Some(p)
        }
    }

    /// True if the library exports `name`.
    pub fn has_symbol(&self, name: &str) -> bool {
        self.symbol(name).is_some()
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        // SAFETY: handle came from dlopen and is closed exactly once.
        unsafe {
            dlclose(self.handle);
        }
    }
}

fn last_error() -> String {
    // SAFETY: dlerror returns NULL or a valid NUL-terminated string owned by libc.
    unsafe {
        let p = dlerror();
        if p.is_null() {
            "unknown dlopen error".to_string()
        } else {
            CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_libc_and_finds_symbols() {
        let lib = Library::open("libc.so.6").expect("libc.so.6 must load on a glibc host");
        assert!(lib.has_symbol("strlen"));
        assert!(!lib.has_symbol("definitely_not_a_real_symbol_xyz"));
    }

    #[test]
    fn missing_library_is_an_error() {
        assert!(Library::open("libnetfiles-does-not-exist.so.99").is_err());
    }

    #[test]
    fn nul_in_name_is_rejected() {
        assert!(Library::open("lib\0bad.so").is_err());
    }
}
