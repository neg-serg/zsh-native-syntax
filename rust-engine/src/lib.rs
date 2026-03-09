pub mod classifier;
pub mod engine;
pub mod parser;
pub mod scanner;
pub mod style;
pub mod theme;
pub mod tokens;

use std::cell::RefCell;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};
use std::panic::{self, AssertUnwindSafe};

use classifier::{CommandClassifierFn, PathCheckerFn};
use engine::Engine;

// ── FFI data types ──

/// A single highlight region passed across the FFI boundary.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct HighlightRegion {
    pub start: u32,
    pub end: u32,
    pub style: u8,
}

// ── Error codes ──

pub const ZNSYN_OK: c_int = 0;
pub const ZNSYN_ERR_NULL_PTR: c_int = -1;
pub const ZNSYN_ERR_BUFFER_TOO_SMALL: c_int = -2;
pub const ZNSYN_ERR_INVALID_UTF8: c_int = -3;
pub const ZNSYN_ERR_PARSE_DEPTH: c_int = -4;
pub const ZNSYN_ERR_PANIC: c_int = -99;

// ── Thread-local last error ──

thread_local! {
    static LAST_ERROR: RefCell<Option<CString>> = const { RefCell::new(None) };
}

fn set_last_error(msg: &str) {
    LAST_ERROR.with(|cell| {
        let c = CString::new(msg).unwrap_or_else(|_| {
            CString::new("(error message contained null byte)").unwrap()
        });
        *cell.borrow_mut() = Some(c);
    });
}

fn clear_last_error() {
    LAST_ERROR.with(|cell| {
        *cell.borrow_mut() = None;
    });
}

// ── Panic guard macro ──

macro_rules! ffi_guard {
    ($err_val:expr, $body:expr) => {{
        match panic::catch_unwind(AssertUnwindSafe(|| $body)) {
            Ok(val) => val,
            Err(_) => {
                set_last_error("internal panic caught at FFI boundary");
                $err_val
            }
        }
    }};
}

// ── FFI exports ──

/// Create a new highlighting engine.
#[no_mangle]
pub unsafe extern "C" fn znsyn_engine_new(
    classifier: CommandClassifierFn,
    path_check: PathCheckerFn,
) -> *mut Engine {
    ffi_guard!(std::ptr::null_mut(), {
        let engine = Box::new(Engine::new(classifier, path_check));
        Box::into_raw(engine)
    })
}

/// Destroy an engine and free all associated memory.
#[no_mangle]
pub unsafe extern "C" fn znsyn_engine_free(engine: *mut Engine) {
    if !engine.is_null() {
        ffi_guard!((), {
            drop(Box::from_raw(engine));
        });
    }
}

/// Highlight a command line buffer.
/// `cursor_pos` is the byte offset of the cursor for paired-bracket matching.
/// Pass UINT32_MAX (0xFFFFFFFF) to disable paired-bracket highlighting.
#[no_mangle]
pub unsafe extern "C" fn znsyn_engine_highlight(
    engine: *mut Engine,
    buffer: *const u8,
    buffer_len: usize,
    out: *mut HighlightRegion,
    out_cap: usize,
    out_len: *mut usize,
    cursor_pos: u32,
) -> c_int {
    clear_last_error();

    ffi_guard!(ZNSYN_ERR_PANIC, {
        if engine.is_null() || out.is_null() || out_len.is_null() {
            set_last_error("null pointer argument");
            return ZNSYN_ERR_NULL_PTR;
        }

        let engine = &mut *engine;

        // Handle empty buffer
        let input = if buffer.is_null() || buffer_len == 0 {
            &[]
        } else {
            std::slice::from_raw_parts(buffer, buffer_len)
        };

        let output = std::slice::from_raw_parts_mut(out, out_cap);

        match engine.highlight(input, output, cursor_pos) {
            Ok(n) => {
                *out_len = n;
                ZNSYN_OK
            }
            Err(needed) => {
                *out_len = needed;
                set_last_error("output buffer too small");
                ZNSYN_ERR_BUFFER_TOO_SMALL
            }
        }
    })
}

/// Set a custom style for a token kind.
#[no_mangle]
pub unsafe extern "C" fn znsyn_engine_set_style(
    engine: *mut Engine,
    token_kind: u8,
    style_spec: *const c_char,
) -> c_int {
    clear_last_error();

    ffi_guard!(ZNSYN_ERR_PANIC, {
        if engine.is_null() || style_spec.is_null() {
            set_last_error("null pointer argument");
            return ZNSYN_ERR_NULL_PTR;
        }

        let engine = &mut *engine;
        let spec_str = match CStr::from_ptr(style_spec).to_str() {
            Ok(s) => s,
            Err(_) => {
                set_last_error("style_spec is not valid UTF-8");
                return ZNSYN_ERR_INVALID_UTF8;
            }
        };

        match engine.set_style(token_kind, spec_str) {
            Ok(()) => ZNSYN_OK,
            Err(()) => {
                set_last_error("invalid token kind or style spec");
                -5
            }
        }
    })
}

/// Load an INI theme file. Parses content and applies styles + extensions.
#[no_mangle]
pub unsafe extern "C" fn znsyn_engine_load_theme_ini(
    engine: *mut Engine,
    content: *const u8,
    content_len: usize,
) -> c_int {
    clear_last_error();

    ffi_guard!(ZNSYN_ERR_PANIC, {
        if engine.is_null() {
            set_last_error("null engine pointer");
            return ZNSYN_ERR_NULL_PTR;
        }

        let engine = &mut *engine;
        let data = if content.is_null() || content_len == 0 {
            &[]
        } else {
            std::slice::from_raw_parts(content, content_len)
        };

        engine.load_theme_ini(data);
        ZNSYN_OK
    })
}

/// Load LS_COLORS extension map. Call BEFORE load_theme_ini.
#[no_mangle]
pub unsafe extern "C" fn znsyn_engine_load_lscolors(
    engine: *mut Engine,
    lscolors: *const c_char,
    len: usize,
) -> c_int {
    clear_last_error();

    ffi_guard!(ZNSYN_ERR_PANIC, {
        if engine.is_null() {
            set_last_error("null engine pointer");
            return ZNSYN_ERR_NULL_PTR;
        }

        let engine = &mut *engine;
        if lscolors.is_null() || len == 0 {
            return ZNSYN_OK;
        }

        let bytes = std::slice::from_raw_parts(lscolors as *const u8, len);
        let s = match std::str::from_utf8(bytes) {
            Ok(s) => s,
            Err(_) => {
                set_last_error("LS_COLORS is not valid UTF-8");
                return ZNSYN_ERR_INVALID_UTF8;
            }
        };

        engine.load_lscolors(s);
        ZNSYN_OK
    })
}

/// Resolve extension style. Returns null-terminated style string or NULL.
/// Returned pointer is valid until next load_theme_ini or load_lscolors call.
#[no_mangle]
pub unsafe extern "C" fn znsyn_engine_resolve_ext_style(
    engine: *mut Engine,
    ext: *const u8,
    ext_len: usize,
) -> *const c_char {
    if engine.is_null() || ext.is_null() || ext_len == 0 {
        return std::ptr::null();
    }

    let engine = &*engine;
    let ext_slice = std::slice::from_raw_parts(ext, ext_len);

    match engine.resolve_ext_style(ext_slice) {
        Some(cstr) => cstr.as_ptr(),
        None => std::ptr::null(),
    }
}

/// Get the resolved style string for a token kind.
/// Returns a null-terminated string valid for the lifetime of the engine.
#[no_mangle]
pub unsafe extern "C" fn znsyn_engine_get_style_str(
    engine: *mut Engine,
    token_kind: u8,
) -> *const c_char {
    if engine.is_null() {
        return std::ptr::null();
    }

    let engine = &*engine;
    engine.get_style_cstr(token_kind).as_ptr()
}

/// Get the last error message.
#[no_mangle]
pub extern "C" fn znsyn_last_error() -> *const c_char {
    LAST_ERROR.with(|cell| match cell.borrow().as_ref() {
        Some(cstr) => cstr.as_ptr(),
        None => std::ptr::null(),
    })
}

/// Get the library version string.
#[no_mangle]
pub extern "C" fn znsyn_version() -> *const c_char {
    // This is a static string, safe to return a pointer to.
    static VERSION: &[u8] = b"0.1.0\0";
    VERSION.as_ptr() as *const c_char
}
