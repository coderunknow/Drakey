//! C ABI v1 for the Drakey engine.
//!
//! Contract (see `docs/planning/05-architecture.md` §7):
//! - every entry point is `extern "C"`, never panics, and is safe to call with
//!   null pointers;
//! - a session is thread-affine: create, use and free it on one thread;
//! - returned strings are owned by the engine and valid until the next call on
//!   that engine;
//! - `drakey_abi_version()` returns 1; adapters must reject other majors.
//!
//! This is the only crate allowed to use `unsafe`; each block has a SAFETY
//! comment stating the pointer contract it relies on.

use std::ffi::{c_char, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

use drakey_core::{Action, Engine, Method, Options, ToneStyle};

/// ABI major version.
pub const ABI_VERSION: u32 = 1;

/// Method selector values used by [`drakey_engine_new`].
pub mod method_id {
    /// Telex.
    pub const TELEX: u32 = 0;
    /// Simple Telex.
    pub const SIMPLE_TELEX: u32 = 1;
    /// VNI.
    pub const VNI: u32 = 2;
    /// VIQR.
    pub const VIQR: u32 = 3;
}

/// Tone style selector values used by [`drakey_engine_new`].
pub mod tone_style_id {
    /// Old style (`hòa`).
    pub const OLD: u32 = 0;
    /// New style (`hoà`).
    pub const NEW: u32 = 1;
}

/// Result kinds returned by the engine entry points.
pub mod action_kind {
    /// The host should handle the key itself.
    pub const PASS_THROUGH: i32 = 0;
    /// The host should replace `drakey_engine_before` characters with
    /// `drakey_engine_text`.
    pub const REPLACE: i32 = 1;
}

/// Opaque engine handle.
#[derive(Debug)]
pub struct DrakeyEngine {
    inner: Engine,
    kind: i32,
    before: u32,
    replacement: CString,
    /// Full pending word, for adapters that want to display or restore it.
    preview: CString,
}

fn to_cstring(text: String) -> CString {
    // Interior NULs cannot occur in Vietnamese text; if one ever appeared we
    // fall back to an empty string instead of panicking.
    CString::new(text).unwrap_or_default()
}

impl DrakeyEngine {
    fn record(&mut self, action: Action) -> i32 {
        match action {
            Action::PassThrough => {
                self.kind = action_kind::PASS_THROUGH;
                self.before = 0;
                self.replacement = CString::default();
                self.preview = to_cstring(self.inner.text());
                self.kind
            }
            Action::Replace { before, text } => {
                self.kind = action_kind::REPLACE;
                self.before = u32::try_from(before).unwrap_or(u32::MAX);
                self.replacement = to_cstring(text);
                self.preview = to_cstring(self.inner.text());
                self.kind
            }
        }
    }

    fn fail_closed(&mut self) -> i32 {
        self.inner.reset();
        self.kind = action_kind::PASS_THROUGH;
        self.before = 0;
        self.replacement = CString::default();
        self.preview = CString::default();
        self.kind
    }
}

/// Returns the ABI major version.
#[no_mangle]
pub extern "C" fn drakey_abi_version() -> u32 {
    ABI_VERSION
}

/// Creates an engine. Returns null for unknown method/style ids, allocation failure, or panic.
#[no_mangle]
pub extern "C" fn drakey_engine_new(method: u32, tone_style: u32) -> *mut DrakeyEngine {
    let created = catch_unwind(|| {
        let method = match method {
            method_id::TELEX => Method::Telex,
            method_id::SIMPLE_TELEX => Method::SimpleTelex,
            method_id::VNI => Method::Vni,
            method_id::VIQR => Method::Viqr,
            _ => return ptr::null_mut(),
        };
        let tone_style = match tone_style {
            tone_style_id::OLD => ToneStyle::Old,
            tone_style_id::NEW => ToneStyle::New,
            _ => return ptr::null_mut(),
        };
        Box::into_raw(Box::new(DrakeyEngine {
            inner: Engine::new(Options {
                method,
                tone_style,
                enabled: true,
            }),
            kind: action_kind::PASS_THROUGH,
            before: 0,
            replacement: CString::default(),
            preview: CString::default(),
        }))
    });
    created.unwrap_or(ptr::null_mut())
}

/// Frees an engine. Passing null is a no-op.
///
/// # Safety
/// `engine` must be null or a pointer returned by [`drakey_engine_new`] that
/// has not been freed, on the thread that created it.
#[no_mangle]
pub unsafe extern "C" fn drakey_engine_free(engine: *mut DrakeyEngine) {
    if engine.is_null() {
        return;
    }
    // SAFETY: the pointer came from `Box::into_raw` in `drakey_engine_new` and
    // ownership is transferred back to the `Box` exactly once here.
    drop(unsafe { Box::from_raw(engine) });
}

/// Feeds one key (a Unicode scalar value).
///
/// # Safety
/// `engine` must be null or a live pointer from [`drakey_engine_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_engine_key(engine: *mut DrakeyEngine, ch: u32) -> i32 {
    if engine.is_null() {
        return action_kind::PASS_THROUGH;
    }
    // SAFETY: non-null and, by contract, a live engine handle.
    let handle = unsafe { &mut *engine };
    let ch = char::from_u32(ch).unwrap_or('\u{FFFD}');
    match catch_unwind(AssertUnwindSafe(|| handle.inner.key(ch))) {
        Ok(action) => handle.record(action),
        Err(_) => handle.fail_closed(),
    }
}

/// Handles backspace inside the pending word.
///
/// # Safety
/// `engine` must be null or a live pointer from [`drakey_engine_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_engine_backspace(engine: *mut DrakeyEngine) -> i32 {
    if engine.is_null() {
        return action_kind::PASS_THROUGH;
    }
    // SAFETY: non-null and, by contract, a live engine handle.
    let handle = unsafe { &mut *engine };
    match catch_unwind(AssertUnwindSafe(|| handle.inner.backspace())) {
        Ok(action) => handle.record(action),
        Err(_) => handle.fail_closed(),
    }
}

/// Abandons composition and restores the typed keys.
///
/// # Safety
/// `engine` must be null or a live pointer from [`drakey_engine_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_engine_escape(engine: *mut DrakeyEngine) -> i32 {
    if engine.is_null() {
        return action_kind::PASS_THROUGH;
    }
    // SAFETY: non-null and, by contract, a live engine handle.
    let handle = unsafe { &mut *engine };
    match catch_unwind(AssertUnwindSafe(|| handle.inner.escape())) {
        Ok(action) => handle.record(action),
        Err(_) => handle.fail_closed(),
    }
}

/// Forgets the pending word (focus change).
///
/// # Safety
/// `engine` must be null or a live pointer from [`drakey_engine_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_engine_reset(engine: *mut DrakeyEngine) {
    if engine.is_null() {
        return;
    }
    // SAFETY: non-null and, by contract, a live engine handle.
    let handle = unsafe { &mut *engine };
    handle.inner.reset();
    handle.kind = action_kind::PASS_THROUGH;
    handle.before = 0;
    handle.replacement = CString::default();
    handle.preview = CString::default();
}

/// Enables or disables composition on an engine. Zero disables; any nonzero
/// value enables. Null is a no-op. When disabled, the next key passes through
/// and closes any pending composition without changing already displayed text.
///
/// # Safety
/// `engine` must be null or a live pointer from [`drakey_engine_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_engine_set_enabled(engine: *mut DrakeyEngine, enabled: u8) {
    if engine.is_null() {
        return;
    }
    // SAFETY: non-null and, by contract, a live engine handle.
    let handle = unsafe { &mut *engine };
    handle.inner.set_enabled(enabled != 0);
}

/// Number of characters to delete before the caret (0 when pass-through).
///
/// # Safety
/// `engine` must be null or a live pointer from [`drakey_engine_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_engine_before(engine: *const DrakeyEngine) -> u32 {
    if engine.is_null() {
        return 0;
    }
    // SAFETY: non-null and, by contract, a live engine handle.
    unsafe { (*engine).before }
}

/// NUL-terminated UTF-8 **replacement** text, engine-owned.
///
/// This is the text to write after deleting `drakey_engine_before` characters;
/// it is usually a delta, not the whole word. The pointer stays valid until the
/// next engine call on the same handle.
///
/// # Safety
/// `engine` must be null or a live pointer from [`drakey_engine_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_engine_text(engine: *const DrakeyEngine) -> *const c_char {
    if engine.is_null() {
        return ptr::null();
    }
    // SAFETY: non-null and, by contract, a live engine handle; the CString
    // lives inside the engine and outlives this borrow.
    unsafe { (*engine).replacement.as_ptr() }
}

/// NUL-terminated UTF-8 pending word (the whole composed text so far).
///
/// Empty when no word is in progress. Same lifetime rules as
/// [`drakey_engine_text`].
///
/// # Safety
/// `engine` must be null or a live pointer from [`drakey_engine_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_engine_preview(engine: *const DrakeyEngine) -> *const c_char {
    if engine.is_null() {
        return ptr::null();
    }
    // SAFETY: non-null and, by contract, a live engine handle.
    unsafe { (*engine).preview.as_ptr() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    fn text_of(engine: *const DrakeyEngine) -> String {
        // SAFETY: engine created by `drakey_engine_new` in this test.
        let raw = unsafe { drakey_engine_text(engine) };
        assert!(!raw.is_null());
        // SAFETY: the pointer is a NUL-terminated string owned by the engine.
        unsafe { CStr::from_ptr(raw) }
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn abi_version_is_one() {
        assert_eq!(drakey_abi_version(), 1);
    }

    #[test]
    fn unknown_method_is_rejected() {
        assert!(drakey_engine_new(u32::MAX, tone_style_id::OLD).is_null());
    }

    #[test]
    fn unknown_tone_style_is_rejected() {
        assert!(drakey_engine_new(method_id::TELEX, u32::MAX).is_null());
    }

    #[test]
    fn invalid_unicode_scalar_passes_through_without_panicking() {
        let engine = drakey_engine_new(method_id::TELEX, tone_style_id::OLD);
        assert!(!engine.is_null());
        // U+D800 is a surrogate, not a valid Unicode scalar value.
        // SAFETY: live handle created above.
        assert_eq!(
            unsafe { drakey_engine_key(engine, 0xd800) },
            action_kind::PASS_THROUGH
        );
        // SAFETY: freeing the handle we created.
        unsafe { drakey_engine_free(engine) };
    }

    #[test]
    fn enabled_state_is_controlled_through_the_abi() {
        let engine = drakey_engine_new(method_id::TELEX, tone_style_id::OLD);
        assert!(!engine.is_null());
        for ch in "viee".chars() {
            // SAFETY: live handle created above.
            assert_eq!(
                unsafe { drakey_engine_key(engine, ch as u32) },
                action_kind::REPLACE
            );
        }
        // SAFETY: live handle created above.
        unsafe { drakey_engine_set_enabled(engine, 0) };
        // Disabling closes the open token on the next key and passes that key through.
        // SAFETY: live handle created above.
        assert_eq!(
            unsafe { drakey_engine_key(engine, 'j' as u32) },
            action_kind::PASS_THROUGH
        );
        // SAFETY: preview accessor accepts the live handle and returns engine-owned text.
        let preview_ptr = unsafe { drakey_engine_preview(engine) };
        assert!(!preview_ptr.is_null());
        // SAFETY: the non-null pointer is a NUL-terminated string owned by the live handle.
        let preview = unsafe { CStr::from_ptr(preview_ptr) };
        assert_eq!(preview.to_str(), Ok(""));
        // Re-enable and ensure composition transforms again.
        // SAFETY: live handle created above.
        unsafe { drakey_engine_set_enabled(engine, 1) };
        // SAFETY: live handle created above.
        assert_eq!(
            unsafe { drakey_engine_key(engine, 'a' as u32) },
            action_kind::REPLACE
        );
        // SAFETY: freeing the handle we created.
        unsafe { drakey_engine_free(engine) };
    }

    #[test]
    fn types_a_word_over_the_abi() {
        let engine = drakey_engine_new(method_id::TELEX, tone_style_id::OLD);
        assert!(!engine.is_null());
        let mut buffer = String::new();
        for ch in "vieejt".chars() {
            // SAFETY: live handle created above.
            let kind = unsafe { drakey_engine_key(engine, ch as u32) };
            assert_eq!(kind, action_kind::REPLACE);
            // SAFETY: the accessors only read the live handle.
            let before = unsafe { drakey_engine_before(engine) } as usize;
            let keep = buffer.chars().count().saturating_sub(before);
            buffer = buffer.chars().take(keep).collect();
            buffer.push_str(&text_of(engine));
        }
        assert_eq!(buffer, "việt");
        // SAFETY: preview of a live handle.
        let preview = unsafe { drakey_engine_preview(engine) };
        assert!(!preview.is_null());
        // SAFETY: preview is a NUL-terminated string owned by the engine.
        assert_eq!(unsafe { CStr::from_ptr(preview) }.to_str(), Ok("việt"));
        // SAFETY: freeing the handle we created.
        unsafe { drakey_engine_free(engine) };
    }

    #[test]
    fn null_pointers_are_safe() {
        // SAFETY: explicitly passing null is part of the contract.
        unsafe {
            assert_eq!(drakey_engine_key(ptr::null_mut(), 'a' as u32), 0);
            assert_eq!(drakey_engine_before(ptr::null()), 0);
            assert!(drakey_engine_text(ptr::null()).is_null());
            assert!(drakey_engine_preview(ptr::null()).is_null());
            drakey_engine_free(ptr::null_mut());
            drakey_engine_reset(ptr::null_mut());
            drakey_engine_set_enabled(ptr::null_mut(), 1);
        }
    }
}

#[cfg(test)]
mod header_tests {
    /// Every symbol the library exports, in the order of the header.
    const EXPORTS: &[&str] = &[
        "drakey_abi_version",
        "drakey_engine_new",
        "drakey_engine_free",
        "drakey_engine_key",
        "drakey_engine_backspace",
        "drakey_engine_escape",
        "drakey_engine_reset",
        "drakey_engine_set_enabled",
        "drakey_engine_before",
        "drakey_engine_text",
        "drakey_engine_preview",
    ];

    /// Function names the public header declares (`name(` after `drakey_`).
    fn declared(header: &str) -> Vec<String> {
        let mut names = Vec::new();
        for (index, _) in header.match_indices("drakey_") {
            let rest = header.get(index..).unwrap_or_default();
            let end = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(rest.len());
            let name = rest.get(..end).unwrap_or_default();
            let after = rest.get(end..).unwrap_or_default();
            if after.starts_with('(') && name != "drakey_" {
                names.push(name.to_string());
            }
        }
        names
    }

    #[test]
    fn header_and_library_agree() {
        let header = include_str!("../include/drakey.h");
        let mut names = declared(header);
        names.sort();
        names.dedup();
        let mut expected: Vec<String> = EXPORTS.iter().map(|name| (*name).to_string()).collect();
        expected.sort();
        assert_eq!(
            names, expected,
            "include/drakey.h and the exported ABI drifted; update both"
        );
    }
}
