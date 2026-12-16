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

use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

use drakey_core::{Action, Engine, Method, Options, ToneStyle, UnicodeForm};
use drakey_session::{
    AppPolicy, AppRule, Capabilities, Effect, InlineEdit, Outcome, Session, SessionEvent, Status,
};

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

/// Values used by the per-application rules of a session.
pub mod app_rule_id {
    /// The method value that means "the method of the session is kept".
    ///
    /// Every other value is a method of [`method_id`], so a rule can ask
    /// for Telex explicitly, even when the session uses another method.
    pub const NO_METHOD: u32 = u32::MAX;
}

/// Tone style selector values used by [`drakey_engine_new`].
pub mod tone_style_id {
    /// Old style (`hòa`).
    pub const OLD: u32 = 0;
    /// New style (`hoà`).
    pub const NEW: u32 = 1;
}

/// Unicode form values used by [`drakey_engine_set_unicode_form`].
pub mod unicode_form_id {
    /// Precomposed characters (`việt`).
    pub const NFC: u32 = 0;
    /// Base letters plus combining marks (`viet` + U+0323).
    pub const NFD: u32 = 1;
}

/// Result kinds returned by the engine entry points.
pub mod action_kind {
    /// The host should handle the key itself.
    pub const PASS_THROUGH: i32 = 0;
    /// The host should replace `drakey_engine_before` code points with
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

/// Creates an engine. Returns null on allocation failure or panic.
#[no_mangle]
pub extern "C" fn drakey_engine_new(method: u32, tone_style: u32) -> *mut DrakeyEngine {
    let created = catch_unwind(|| {
        let method = match method {
            method_id::TELEX => Method::Telex,
            method_id::SIMPLE_TELEX => Method::SimpleTelex,
            method_id::VNI => Method::Vni,
            method_id::VIQR => Method::Viqr,
            // Unknown selectors are rejected: the caller gets no engine
            // instead of a silently different method.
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
                ..Options::default()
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

/// Changes the tone-placement style and re-renders the pending word.
///
/// Returns the action kind: `DRAKEY_REPLACE` when the open word changed
/// (`hòa` → `hoà`), `DRAKEY_PASS_THROUGH` when there is nothing to redraw.
///
/// # Safety
/// `engine` must be null or a live pointer from [`drakey_engine_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_engine_set_tone_style(
    engine: *mut DrakeyEngine,
    tone_style: u32,
) -> i32 {
    if engine.is_null() {
        return action_kind::PASS_THROUGH;
    }
    // SAFETY: non-null and, by contract, a live engine handle.
    let handle = unsafe { &mut *engine };
    let style = if tone_style == tone_style_id::NEW {
        ToneStyle::New
    } else {
        ToneStyle::Old
    };
    match catch_unwind(AssertUnwindSafe(|| handle.inner.set_tone_style(style))) {
        Ok(action) => handle.record(action),
        Err(_) => handle.fail_closed(),
    }
}

/// Changes the Unicode form of the composed text and redraws the open word.
///
/// Returns the action kind: `DRAKEY_REPLACE` when the open word changed,
/// `DRAKEY_PASS_THROUGH` when there is nothing to redraw.
///
/// # Safety
/// `engine` must be null or a live pointer from [`drakey_engine_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_engine_set_unicode_form(
    engine: *mut DrakeyEngine,
    form: u32,
) -> i32 {
    if engine.is_null() {
        return action_kind::PASS_THROUGH;
    }
    // SAFETY: non-null and, by contract, a live engine handle.
    let handle = unsafe { &mut *engine };
    let form = if form == unicode_form_id::NFD {
        UnicodeForm::Nfd
    } else {
        UnicodeForm::Nfc
    };
    match catch_unwind(AssertUnwindSafe(|| handle.inner.set_unicode_form(form))) {
        Ok(action) => handle.record(action),
        Err(_) => handle.fail_closed(),
    }
}

/// Number of code points to delete before the caret (0 when pass-through).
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
/// This is the text to write after deleting `drakey_engine_before` code points;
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

// ---------------------------------------------------------------------------
// Session ABI
// ---------------------------------------------------------------------------
//
// The engine above is the low-level view. The session is what an adapter
// wants: it owns the engine and the policy (what the host can do, whether the
// field is secure, whether the text is edited inline or in a preedit window).
// The session emits at most one effect per key, so the C ABI exposes one.

/// Effect kinds returned by the session entry points.
pub mod session_effect {
    /// The host should handle the key itself.
    pub const PASS_THROUGH: i32 = 0;
    /// The host should replace `drakey_session_before` code points with
    /// `drakey_session_text`.
    pub const REPLACE: i32 = 1;
    /// The host should show `drakey_session_text` as the preedit string; it is
    /// not in the document yet.
    pub const PREEDIT: i32 = 2;
    /// The host should insert `drakey_session_text` into the document.
    pub const COMMIT_PREEDIT: i32 = 3;
}

/// Status values returned by [`drakey_session_status`].
pub mod session_status {
    /// Everything is fine.
    pub const OK: u32 = 0;
    /// The field is secure: nothing is composed.
    pub const SECURE: u32 = 1;
    /// The host changed the text around the caret; the token was abandoned.
    pub const SURROUNDING_MISMATCH: u32 = 2;
    /// The host cannot do what the policy asks for.
    pub const UNSUPPORTED: u32 = 3;
    /// The session failed and was reset; the host must not trust its state.
    pub const ERROR: u32 = 4;
}

/// Inline-edit policy values used by [`drakey_session_set_inline_edit`].
pub mod inline_edit_id {
    /// Inline when the host allows it and the application is not on the
    /// preedit list.
    pub const AUTO: u32 = 0;
    /// Always inline.
    pub const ALWAYS: u32 = 1;
    /// Never inline: always compose in a preedit window.
    pub const NEVER: u32 = 2;
}

/// Opaque session handle.
///
/// A session is thread-affine: create, use and free it on one thread.
#[derive(Debug)]
pub struct DrakeySession {
    inner: Session,
    kind: i32,
    before: u32,
    consumed: bool,
    text: CString,
    preview: CString,
    /// Why the session did what it did.
    status: u32,
    /// The message of the last failed call, empty when there was none.
    error: CString,
}

/// The ABI code of a session status.
fn status_code(status: Status) -> u32 {
    match status {
        Status::Ok => session_status::OK,
        Status::Secure => session_status::SECURE,
        Status::SurroundingMismatch => session_status::SURROUNDING_MISMATCH,
        Status::Unsupported => session_status::UNSUPPORTED,
    }
}

impl DrakeySession {
    /// Records the outcome of a key or an event.
    fn record(&mut self, outcome: Outcome) -> i32 {
        // The effects reset `consumed` and `status` (see `record_effects`), so
        // the outcome's own values are written after them.
        let kind = self.record_effects(outcome.effects);
        self.consumed = outcome.consumed;
        self.status = status_code(outcome.status);
        kind
    }

    /// A rejected call exposes no effect: the last one is cleared, and the
    /// outcome of the rejected call is "nothing consumed, nothing changed".
    fn clear_effect(&mut self) {
        self.before = 0;
        self.text = CString::default();
        self.kind = session_effect::PASS_THROUGH;
        self.consumed = false;
        self.status = session_status::OK;
    }

    /// Records the effects of an operation that returns no outcome.
    ///
    /// The C ABI carries one effect per call, so the first one is kept. Every
    /// session operation emits at most one effect (the session tests check
    /// it), so nothing is dropped: a mode change, a rule change, a focus
    /// change and a reset each return the one effect they owe.
    fn record_effects(&mut self, effects: Vec<Effect>) -> i32 {
        // A call that returns no outcome consumes nothing and reports OK, so a
        // value left by an earlier call is never read as this call's.
        self.consumed = false;
        self.status = session_status::OK;
        self.before = 0;
        self.text = CString::default();
        self.kind = session_effect::PASS_THROUGH;
        if let Some(effect) = effects.into_iter().next() {
            match effect {
                Effect::Replace { before, text } => {
                    self.kind = session_effect::REPLACE;
                    self.before = u32::try_from(before).unwrap_or(u32::MAX);
                    self.text = to_cstring(text);
                }
                Effect::Preedit { text } => {
                    self.kind = session_effect::PREEDIT;
                    self.text = to_cstring(text);
                }
                Effect::CommitPreedit { text } => {
                    self.kind = session_effect::COMMIT_PREEDIT;
                    self.text = to_cstring(text);
                }
            }
        }
        self.preview = to_cstring(self.inner.snapshot().text);
        self.kind
    }

    /// A panic must not leave the host with a half-applied edit.
    fn fail_closed(&mut self) -> i32 {
        self.inner.reset();
        self.consumed = false;
        self.kind = session_effect::PASS_THROUGH;
        self.status = session_status::ERROR;
        self.before = 0;
        self.text = CString::default();
        self.preview = CString::default();
        self.kind
    }
}

/// Creates a session. Returns null on allocation failure or panic.
#[no_mangle]
pub extern "C" fn drakey_session_new(method: u32, tone_style: u32) -> *mut DrakeySession {
    let created = catch_unwind(|| {
        let method = match method {
            method_id::SIMPLE_TELEX => Method::SimpleTelex,
            method_id::VNI => Method::Vni,
            method_id::VIQR => Method::Viqr,
            _ => Method::Telex,
        };
        let tone_style = if tone_style == tone_style_id::NEW {
            ToneStyle::New
        } else {
            ToneStyle::Old
        };
        Box::into_raw(Box::new(DrakeySession {
            inner: Session::new(Options {
                method,
                tone_style,
                ..Options::default()
            }),
            kind: session_effect::PASS_THROUGH,
            before: 0,
            consumed: false,
            text: CString::default(),
            preview: CString::default(),
            status: session_status::OK,
            error: CString::default(),
        }))
    });
    created.unwrap_or(ptr::null_mut())
}

/// Frees a session. Passing null is a no-op.
///
/// # Safety
/// `session` must be null or a pointer returned by [`drakey_session_new`] that
/// has not been freed, on the thread that created it.
#[no_mangle]
pub unsafe extern "C" fn drakey_session_free(session: *mut DrakeySession) {
    if session.is_null() {
        return;
    }
    // SAFETY: the pointer came from `Box::into_raw` in `drakey_session_new` and
    // ownership is transferred back to the `Box` exactly once here.
    drop(unsafe { Box::from_raw(session) });
}

/// Feeds one key (a Unicode scalar value) to the session.
///
/// Returns the effect kind; [`drakey_session_consumed`] says whether the host
/// must still pass the key on to the application.
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_session_key(session: *mut DrakeySession, ch: u32) -> i32 {
    if session.is_null() {
        return session_effect::PASS_THROUGH;
    }
    // SAFETY: non-null and, by contract, a live session handle.
    let handle = unsafe { &mut *session };
    let ch = char::from_u32(ch).unwrap_or('\u{FFFD}');
    match catch_unwind(AssertUnwindSafe(|| handle.inner.key(ch))) {
        Ok(outcome) => handle.record(outcome),
        Err(_) => handle.fail_closed(),
    }
}

/// Handles backspace inside the pending word.
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_session_backspace(session: *mut DrakeySession) -> i32 {
    if session.is_null() {
        return session_effect::PASS_THROUGH;
    }
    // SAFETY: non-null and, by contract, a live session handle.
    let handle = unsafe { &mut *session };
    match catch_unwind(AssertUnwindSafe(|| handle.inner.backspace())) {
        Ok(outcome) => handle.record(outcome),
        Err(_) => handle.fail_closed(),
    }
}

/// Abandons the composition and restores the typed keys.
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_session_escape(session: *mut DrakeySession) -> i32 {
    if session.is_null() {
        return session_effect::PASS_THROUGH;
    }
    // SAFETY: non-null and, by contract, a live session handle.
    let handle = unsafe { &mut *session };
    match catch_unwind(AssertUnwindSafe(|| handle.inner.escape())) {
        Ok(outcome) => handle.record(outcome),
        Err(_) => handle.fail_closed(),
    }
}

/// Undoes the last word: the keys the user typed replace the word.
///
/// `around` is the text before the caret, read by the host now; NULL when the
/// host does not know it, which refuses the restore. See
/// `Session::restore_last_word`.
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`];
/// `around` must be null or a NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn drakey_session_restore_last_word(
    session: *mut DrakeySession,
    around: *const c_char,
) -> i32 {
    if session.is_null() {
        return session_effect::PASS_THROUGH;
    }
    let around = if around.is_null() {
        None
    } else {
        // SAFETY: the caller promises a NUL-terminated string.
        Some(
            unsafe { CStr::from_ptr(around) }
                .to_string_lossy()
                .into_owned(),
        )
    };
    // SAFETY: non-null and, by contract, a live session handle.
    let handle = unsafe { &mut *session };
    match catch_unwind(AssertUnwindSafe(|| {
        handle.inner.restore_last_word(around.as_deref())
    })) {
        Ok(outcome) => handle.record(outcome),
        Err(_) => handle.fail_closed(),
    }
}

/// Forgets the pending word (focus change, host reset).
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_session_reset(session: *mut DrakeySession) {
    if session.is_null() {
        return;
    }
    // SAFETY: non-null and, by contract, a live session handle.
    let handle = unsafe { &mut *session };
    let effects = handle.inner.reset();
    handle.consumed = false;
    handle.preview = CString::default();
    handle.status = session_status::OK;
    // The effect clears an open preedit window, if the reset closed one.
    handle.record_effects(effects);
}

/// Tells the session what the host can do.
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_session_set_capabilities(
    session: *mut DrakeySession,
    delete_before: u32,
    preedit: u32,
    surrounding_text: u32,
) {
    if session.is_null() {
        return;
    }
    // SAFETY: non-null and, by contract, a live session handle.
    let handle = unsafe { &mut *session };
    let effects = handle.inner.set_capabilities(Capabilities {
        delete_before: delete_before != 0,
        preedit: preedit != 0,
        surrounding_text: surrounding_text != 0,
    });
    handle.record_effects(effects);
}

/// Sets the inline-edit policy (DRAKEY_INLINE_AUTO/ALWAYS/NEVER).
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_session_set_inline_edit(session: *mut DrakeySession, policy: u32) {
    if session.is_null() {
        return;
    }
    // SAFETY: non-null and, by contract, a live session handle.
    let handle = unsafe { &mut *session };
    let policy = match policy {
        inline_edit_id::ALWAYS => InlineEdit::Always,
        inline_edit_id::NEVER => InlineEdit::Never,
        _ => InlineEdit::Auto,
    };
    let effects = handle.inner.set_inline_edit(policy);
    handle.record_effects(effects);
}

/// Marks the field secure (a password box) or not.
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_session_secure_input(session: *mut DrakeySession, secure: u32) {
    if session.is_null() {
        return;
    }
    // SAFETY: non-null and, by contract, a live session handle.
    let handle = unsafe { &mut *session };
    let outcome = handle.inner.event(SessionEvent::SecureInput(secure != 0));
    handle.record(outcome);
}

/// Reports the text around the caret (null when the host does not know it).
///
/// The session uses it to check that the text it is about to replace is still
/// the text it wrote.
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`];
/// `text` must be null or a NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn drakey_session_surrounding_text(
    session: *mut DrakeySession,
    text: *const c_char,
) {
    if session.is_null() {
        return;
    }
    // SAFETY: non-null and, by contract, a live session handle.
    let handle = unsafe { &mut *session };
    let surrounding = if text.is_null() {
        None
    } else {
        // SAFETY: the caller promises a NUL-terminated string.
        Some(
            unsafe { CStr::from_ptr(text) }
                .to_string_lossy()
                .into_owned(),
        )
    };
    let outcome = handle
        .inner
        .event(SessionEvent::SurroundingText(surrounding));
    // The signature has no return value: the effect is kept for
    // `drakey_session_effect_kind`, as for the other void calls.
    handle.record(outcome);
}

/// Tells the session that the application changed the text around the caret.
///
/// The open token is dropped: it is not the text of the document any more.
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_session_app_text_changed(session: *mut DrakeySession) {
    if session.is_null() {
        return;
    }
    // SAFETY: non-null and, by contract, a live session handle.
    let handle = unsafe { &mut *session };
    let outcome = handle.inner.event(SessionEvent::AppTextChanged);
    handle.record(outcome);
}

/// The application that has the focus (null when the host does not know it).
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`];
/// `app` must be null or a NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn drakey_session_focus_in(session: *mut DrakeySession, app: *const c_char) {
    if session.is_null() {
        return;
    }
    // SAFETY: non-null and, by contract, a live session handle.
    let handle = unsafe { &mut *session };
    let app = if app.is_null() {
        None
    } else {
        // SAFETY: the caller promises a NUL-terminated string.
        Some(
            unsafe { CStr::from_ptr(app) }
                .to_string_lossy()
                .into_owned(),
        )
    };
    let outcome = handle.inner.event(SessionEvent::FocusIn { app });
    handle.record(outcome);
}

/// The field lost the focus. The open token is committed.
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_session_focus_out(session: *mut DrakeySession) {
    if session.is_null() {
        return;
    }
    // SAFETY: non-null and, by contract, a live session handle.
    let handle = unsafe { &mut *session };
    let outcome = handle.inner.event(SessionEvent::FocusOut);
    handle.record(outcome);
}

/// Loads the application policy (the preedit list) from TOML text.
///
/// Returns 0 when the policy was loaded and 1 when it was rejected; the
/// message is then available through [`drakey_session_error`].
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`];
/// `policy` must be null or a NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn drakey_session_set_app_policy(
    session: *mut DrakeySession,
    policy: *const c_char,
) -> i32 {
    if session.is_null() {
        return 1;
    }
    // SAFETY: non-null and, by contract, a live session handle.
    let handle = unsafe { &mut *session };
    let text = if policy.is_null() {
        String::new()
    } else {
        // SAFETY: the caller promises a NUL-terminated string.
        unsafe { CStr::from_ptr(policy) }
            .to_string_lossy()
            .into_owned()
    };
    // A newer schema is applied as the defaults. The ABI has no warning
    // channel, so the warning is dropped here; the CLI reports it.
    match AppPolicy::load(&text) {
        Ok((policy, _warnings)) => {
            let effects = handle.inner.set_app_policy(policy);
            handle.record_effects(effects);
            handle.error = CString::default();
            0
        }
        Err(error) => {
            handle.error = to_cstring(error.message);
            handle.clear_effect();
            1
        }
    }
}

/// The kind of the effect of the last call that returned none (one of the
/// `DRAKEY_SESSION_*` effect kinds). A rejected call leaves PASS_THROUGH.
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_session_effect_kind(session: *const DrakeySession) -> i32 {
    if session.is_null() {
        return session_effect::PASS_THROUGH;
    }
    // SAFETY: non-null and, by contract, a live session handle.
    unsafe { (*session).kind }
}

/// Removes every per-application rule of the session.
///
/// The session goes back to the method and the state it was created with.
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_session_clear_app_rules(session: *mut DrakeySession) {
    if session.is_null() {
        return;
    }
    // SAFETY: non-null and, by contract, a live session handle.
    let handle = unsafe { &mut *session };
    let outcome = catch_unwind(AssertUnwindSafe(|| handle.inner.clear_app_rules()));
    match outcome {
        Ok(effects) => {
            // The open preedit (if any) was committed by the rule change; the
            // host must receive that commit, so it is recorded like a key.
            handle.record_effects(effects);
            handle.error = CString::default();
        }
        Err(_) => {
            handle.status = session_status::ERROR;
            handle.error = to_cstring("the rules could not be cleared".to_string());
        }
    }
}

/// Adds one per-application rule to the session.
///
/// The rule is applied at once and again whenever the focus changes:
///
/// * `enabled` of zero switches the Vietnamese engine off in that
///   application, so the keys are passed through;
/// * `method` is one of the [`method_id`] values;
///   [`app_rule_id::NO_METHOD`] means "the method of the session is kept";
/// * `preedit` of one asks the session to compose in a preedit window in
///   that application;
/// * `reason` is a NUL-terminated UTF-8 string that says why the rule
///   exists; it may be null.
///
/// Returns 1 on success and 0 on failure; the message is then available
/// through [`drakey_session_error`].
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`];
/// `name` and `reason` must be null or NUL-terminated UTF-8 strings.
#[no_mangle]
pub unsafe extern "C" fn drakey_session_add_app_rule(
    session: *mut DrakeySession,
    name: *const c_char,
    enabled: u32,
    method: u32,
    preedit: u32,
    reason: *const c_char,
) -> i32 {
    if session.is_null() {
        return 0;
    }
    // SAFETY: non-null and, by contract, a live session handle.
    let handle = unsafe { &mut *session };
    let name = if name.is_null() {
        String::new()
    } else {
        // SAFETY: the caller promises a NUL-terminated string.
        unsafe { CStr::from_ptr(name) }
            .to_string_lossy()
            .into_owned()
    };
    if name.trim().is_empty() {
        handle.error = to_cstring("the rule needs a name".to_string());
        handle.clear_effect();
        return 0;
    }
    let reason = if reason.is_null() {
        None
    } else {
        // SAFETY: the caller promises a NUL-terminated string.
        let text = unsafe { CStr::from_ptr(reason) }
            .to_string_lossy()
            .into_owned();
        if text.trim().is_empty() {
            None
        } else {
            Some(text)
        }
    };
    let method = match method {
        method_id::SIMPLE_TELEX => Some(Method::SimpleTelex),
        method_id::VNI => Some(Method::Vni),
        method_id::VIQR => Some(Method::Viqr),
        method_id::TELEX => Some(Method::Telex),
        app_rule_id::NO_METHOD => None,
        other => {
            handle.error = to_cstring(format!("unknown method {other}"));
            handle.clear_effect();
            return 0;
        }
    };
    let rule = AppRule {
        name,
        enabled: enabled != 0,
        method,
        preedit: preedit != 0,
        reason,
    };
    match catch_unwind(AssertUnwindSafe(|| handle.inner.add_app_rule(rule))) {
        Ok(effects) => {
            handle.record_effects(effects);
            handle.error = CString::default();
            1
        }
        Err(_) => {
            // A panic must not leave the host with a half-applied rule.
            handle.status = session_status::ERROR;
            handle.error = to_cstring("the rule could not be added".to_string());
            0
        }
    }
}

/// Changes the Unicode form of the composed text and redraws the open word.
///
/// Returns the effect kind, exactly like [`drakey_session_key`].
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_session_set_unicode_form(
    session: *mut DrakeySession,
    form: u32,
) -> i32 {
    if session.is_null() {
        return session_effect::PASS_THROUGH;
    }
    // SAFETY: non-null and, by contract, a live session handle.
    let handle = unsafe { &mut *session };
    let form = if form == unicode_form_id::NFD {
        UnicodeForm::Nfd
    } else {
        UnicodeForm::Nfc
    };
    match catch_unwind(AssertUnwindSafe(|| handle.inner.set_unicode_form(form))) {
        Ok(outcome) => handle.record(outcome),
        Err(_) => handle.fail_closed(),
    }
}

/// Why the session did what it did (see [`session_status`]).
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_session_status(session: *const DrakeySession) -> u32 {
    if session.is_null() {
        return session_status::ERROR;
    }
    // SAFETY: non-null and, by contract, a live session handle.
    unsafe { (*session).status }
}

/// The message of the last failed call, empty when there was none.
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_session_error(session: *const DrakeySession) -> *const c_char {
    if session.is_null() {
        return ptr::null();
    }
    // SAFETY: non-null and, by contract, a live session handle; the CString
    // lives inside the session and outlives this borrow.
    unsafe { (*session).error.as_ptr() }
}

/// Whether the host must still pass the key on (0 = no, 1 = yes).
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_session_consumed(session: *const DrakeySession) -> u32 {
    if session.is_null() {
        return 0;
    }
    // SAFETY: non-null and, by contract, a live session handle.
    u32::from(unsafe { (*session).consumed })
}

/// Number of code points to delete before the caret (0 unless the effect is a
/// replacement).
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_session_before(session: *const DrakeySession) -> u32 {
    if session.is_null() {
        return 0;
    }
    // SAFETY: non-null and, by contract, a live session handle.
    unsafe { (*session).before }
}

/// NUL-terminated UTF-8 text of the effect, session-owned.
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_session_text(session: *const DrakeySession) -> *const c_char {
    if session.is_null() {
        return ptr::null();
    }
    // SAFETY: non-null and, by contract, a live session handle; the CString
    // lives inside the session and outlives this borrow.
    unsafe { (*session).text.as_ptr() }
}

/// NUL-terminated UTF-8 composed text of the open word, session-owned.
///
/// # Safety
/// `session` must be null or a live pointer from [`drakey_session_new`].
#[no_mangle]
pub unsafe extern "C" fn drakey_session_preview(session: *const DrakeySession) -> *const c_char {
    if session.is_null() {
        return ptr::null();
    }
    // SAFETY: non-null and, by contract, a live session handle; the CString
    // lives inside the session and outlives this borrow.
    unsafe { (*session).preview.as_ptr() }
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

    fn session_text_of(session: *const DrakeySession) -> String {
        // SAFETY: session created by `drakey_session_new` in this test.
        let raw = unsafe { drakey_session_text(session) };
        assert!(!raw.is_null());
        // SAFETY: the pointer is a NUL-terminated string owned by the session.
        unsafe { CStr::from_ptr(raw) }
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn a_session_types_a_word_over_the_abi() {
        let session = drakey_session_new(method_id::TELEX, tone_style_id::OLD);
        assert!(!session.is_null());
        let mut buffer = String::new();
        for ch in "vieejt".chars() {
            // SAFETY: live handle created above.
            let kind = unsafe { drakey_session_key(session, ch as u32) };
            assert_eq!(kind, session_effect::REPLACE);
            // SAFETY: the accessors only read the live handle.
            let before = unsafe { drakey_session_before(session) } as usize;
            let keep = buffer.chars().count().saturating_sub(before);
            buffer = buffer.chars().take(keep).collect();
            buffer.push_str(&session_text_of(session));
        }
        assert_eq!(buffer, "việt");
        // SAFETY: the accessors only read the live handle.
        assert_eq!(unsafe { drakey_session_consumed(session) }, 1);
        // SAFETY: freeing the handle we created.
        unsafe { drakey_session_free(session) };
    }

    #[test]
    fn a_word_is_restored_over_the_abi() {
        let session = drakey_session_new(method_id::TELEX, tone_style_id::OLD);
        assert!(!session.is_null());
        for ch in ['a', 'a', ' '] {
            // SAFETY: live handle created above.
            unsafe { drakey_session_key(session, ch as u32) };
        }
        let around = CString::new("xin â ").expect("no NUL");
        // SAFETY: live handle; `around` is a NUL-terminated string.
        let kind = unsafe { drakey_session_restore_last_word(session, around.as_ptr()) };
        assert_eq!(kind, session_effect::REPLACE);
        // SAFETY: the accessors only read the live handle.
        assert_eq!(unsafe { drakey_session_before(session) }, 2);
        assert_eq!(session_text_of(session), "aa ");
        // SAFETY: freeing the handle we created.
        unsafe { drakey_session_free(session) };
    }

    #[test]
    fn a_secure_session_composes_nothing() {
        let session = drakey_session_new(method_id::TELEX, tone_style_id::OLD);
        // SAFETY: live handle created above.
        unsafe { drakey_session_secure_input(session, 1) };
        // SAFETY: live handle created above.
        let kind = unsafe { drakey_session_key(session, 'a' as u32) };
        assert_eq!(kind, session_effect::PASS_THROUGH);
        // SAFETY: the accessors only read the live handle.
        assert_eq!(unsafe { drakey_session_consumed(session) }, 0);
        // SAFETY: the accessors only read the live handle.
        assert_eq!(session_text_of(session), "");
        // SAFETY: freeing the handle we created.
        unsafe { drakey_session_free(session) };
    }

    #[test]
    fn a_session_in_preedit_mode_commits_the_word() {
        let session = drakey_session_new(method_id::TELEX, tone_style_id::OLD);
        // SAFETY: live handle created above.
        unsafe {
            drakey_session_set_capabilities(session, 1, 1, 0);
            drakey_session_set_inline_edit(session, inline_edit_id::NEVER);
        }
        for ch in "vieejt".chars() {
            // SAFETY: live handle created above.
            let kind = unsafe { drakey_session_key(session, ch as u32) };
            assert_eq!(kind, session_effect::PREEDIT);
        }
        // SAFETY: live handle created above.
        let kind = unsafe { drakey_session_key(session, ' ' as u32) };
        assert_eq!(kind, session_effect::COMMIT_PREEDIT);
        assert_eq!(session_text_of(session), "việt");
        // SAFETY: freeing the handle we created.
        unsafe { drakey_session_free(session) };
    }

    /// The whole composed word of a session.
    fn session_preview_of(session: *const DrakeySession) -> String {
        // SAFETY: session created by `drakey_session_new` in this test.
        let raw = unsafe { drakey_session_preview(session) };
        assert!(!raw.is_null());
        // SAFETY: the pointer is a NUL-terminated string owned by the session.
        unsafe { CStr::from_ptr(raw) }
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn a_session_reports_its_status() {
        let session = drakey_session_new(method_id::TELEX, tone_style_id::OLD);
        // SAFETY: live handle created above.
        unsafe { drakey_session_secure_input(session, 1) };
        // SAFETY: live handle created above.
        let kind = unsafe { drakey_session_key(session, 'a' as u32) };
        assert_eq!(kind, session_effect::PASS_THROUGH);
        // SAFETY: the accessors only read the live handle.
        assert_eq!(
            unsafe { drakey_session_status(session) },
            session_status::SECURE
        );
        // SAFETY: freeing the handle we created.
        unsafe { drakey_session_free(session) };
    }

    #[test]
    fn a_session_reports_a_surrounding_mismatch() {
        let session = drakey_session_new(method_id::TELEX, tone_style_id::OLD);
        let text = CString::new("XY").unwrap();
        // SAFETY: live handle created above.
        unsafe {
            drakey_session_set_capabilities(session, 1, 0, 1);
            drakey_session_surrounding_text(session, text.as_ptr());
            drakey_session_key(session, 'a' as u32);
        }
        // The host rewrote the text around the caret.
        let rewritten = CString::new("ZZ").unwrap();
        // SAFETY: live handle created above.
        unsafe { drakey_session_surrounding_text(session, rewritten.as_ptr()) };
        // SAFETY: live handle created above.
        let kind = unsafe { drakey_session_key(session, 's' as u32) };
        assert_eq!(kind, session_effect::PASS_THROUGH);
        // SAFETY: the accessors only read the live handle.
        assert_eq!(
            unsafe { drakey_session_status(session) },
            session_status::SURROUNDING_MISMATCH
        );
        // SAFETY: freeing the handle we created.
        unsafe { drakey_session_free(session) };
    }

    #[test]
    fn a_session_loads_an_application_policy() {
        let session = drakey_session_new(method_id::TELEX, tone_style_id::OLD);
        let policy = CString::new("schema = 1\n\n[[app]]\nname = \"Editor\"\n").unwrap();
        // SAFETY: live handle created above.
        let code = unsafe { drakey_session_set_app_policy(session, policy.as_ptr()) };
        assert_eq!(code, 0);
        // The application on the list composes in a preedit window.
        let app = CString::new("editor").unwrap();
        // SAFETY: live handle created above.
        unsafe {
            drakey_session_set_capabilities(session, 1, 1, 0);
            drakey_session_focus_in(session, app.as_ptr());
        }
        // SAFETY: live handle created above.
        let kind = unsafe { drakey_session_key(session, 'a' as u32) };
        assert_eq!(kind, session_effect::PREEDIT);
        // SAFETY: freeing the handle we created.
        unsafe { drakey_session_free(session) };
    }

    #[test]
    fn a_session_reports_a_rejected_policy() {
        let session = drakey_session_new(method_id::TELEX, tone_style_id::OLD);
        let policy = CString::new("schema = 0").unwrap();
        // SAFETY: live handle created above.
        let code = unsafe { drakey_session_set_app_policy(session, policy.as_ptr()) };
        assert_eq!(code, 1);
        // SAFETY: the accessors only read the live handle.
        let raw = unsafe { drakey_session_error(session) };
        assert!(!raw.is_null());
        // SAFETY: the pointer is a NUL-terminated string owned by the session.
        let message = unsafe { CStr::from_ptr(raw) }
            .to_string_lossy()
            .into_owned();
        assert!(message.contains("schema"), "message was {message:?}");
        // SAFETY: freeing the handle we created.
        unsafe { drakey_session_free(session) };
    }

    #[test]
    fn the_effect_kind_of_a_call_without_an_effect_is_readable() {
        let session = drakey_session_new(method_id::TELEX, tone_style_id::OLD);
        // SAFETY: live handle created above; every call takes it as its first argument.
        unsafe {
            drakey_session_set_capabilities(session, 0, 1, 0);
            drakey_session_key(session, u32::from('v'));
            // The host can delete now: the open preedit is committed by this call.
            drakey_session_set_capabilities(session, 1, 1, 0);
            assert_eq!(
                drakey_session_effect_kind(session),
                session_effect::COMMIT_PREEDIT
            );
            // A rejected rule leaves no earlier effect behind.
            let policy = CString::new("schema = 0").unwrap();
            assert_eq!(drakey_session_set_app_policy(session, policy.as_ptr()), 1);
            assert_eq!(
                drakey_session_effect_kind(session),
                session_effect::PASS_THROUGH
            );
            drakey_session_free(session);
        }
    }

    #[test]
    fn a_session_reads_a_newer_policy_as_the_defaults() {
        let session = drakey_session_new(method_id::TELEX, tone_style_id::OLD);
        let policy = CString::new("schema = 99").unwrap();
        // SAFETY: live handle created above.
        let code = unsafe { drakey_session_set_app_policy(session, policy.as_ptr()) };
        assert_eq!(code, 0);
        // SAFETY: freeing the handle we created.
        unsafe { drakey_session_free(session) };
    }

    #[test]
    fn a_session_applies_an_application_rule() {
        let session = drakey_session_new(method_id::TELEX, tone_style_id::OLD);
        let name = CString::new("Editor").unwrap();
        // SAFETY: live handle created above.
        let code = unsafe {
            drakey_session_add_app_rule(session, name.as_ptr(), 1, method_id::VNI, 1, ptr::null())
        };
        assert_eq!(code, 1);
        let app = CString::new("editor").unwrap();
        // SAFETY: live handle created above.
        unsafe {
            drakey_session_set_capabilities(session, 1, 1, 0);
            drakey_session_focus_in(session, app.as_ptr());
        }
        // The rule asks for a preedit window.
        // SAFETY: live handle created above.
        let kind = unsafe { drakey_session_key(session, 'a' as u32) };
        assert_eq!(kind, session_effect::PREEDIT);
        // SAFETY: freeing the handle we created.
        unsafe { drakey_session_free(session) };
    }

    #[test]
    fn a_session_rule_can_switch_the_engine_off() {
        let session = drakey_session_new(method_id::TELEX, tone_style_id::OLD);
        let name = CString::new("Game").unwrap();
        // SAFETY: live handle created above.
        let code = unsafe {
            drakey_session_add_app_rule(session, name.as_ptr(), 0, method_id::TELEX, 0, ptr::null())
        };
        assert_eq!(code, 1);
        let app = CString::new("game").unwrap();
        // SAFETY: live handle created above.
        unsafe {
            drakey_session_set_capabilities(session, 1, 0, 0);
            drakey_session_focus_in(session, app.as_ptr());
        }
        // The key is passed through: the engine stays out of that application.
        // SAFETY: live handle created above.
        let kind = unsafe { drakey_session_key(session, 'a' as u32) };
        assert_eq!(kind, session_effect::PASS_THROUGH);
        // SAFETY: freeing the handle we created.
        unsafe { drakey_session_free(session) };
    }

    #[test]
    fn a_session_rule_can_keep_the_method_of_the_session() {
        // The session uses VNI, so the `s` key is an ordinary letter.
        let session = drakey_session_new(method_id::VNI, tone_style_id::OLD);
        let name = CString::new("Editor").unwrap();
        // SAFETY: live handle created above.
        let code = unsafe {
            drakey_session_add_app_rule(
                session,
                name.as_ptr(),
                1,
                app_rule_id::NO_METHOD,
                0,
                ptr::null(),
            )
        };
        assert_eq!(code, 1);
        let app = CString::new("editor").unwrap();
        // SAFETY: live handle created above.
        unsafe {
            drakey_session_focus_in(session, app.as_ptr());
            drakey_session_key(session, 'e' as u32);
            drakey_session_key(session, 's' as u32);
        }
        // SAFETY: the accessors only read the live handle.
        assert_eq!(session_preview_of(session), "es");
        // SAFETY: freeing the handle we created.
        unsafe { drakey_session_free(session) };
    }

    #[test]
    fn a_session_rule_can_ask_for_telex() {
        // The session uses VNI, but the rule asks for Telex, where the `s`
        // key is the acute tone.
        let session = drakey_session_new(method_id::VNI, tone_style_id::OLD);
        let name = CString::new("Editor").unwrap();
        // SAFETY: live handle created above.
        let code = unsafe {
            drakey_session_add_app_rule(session, name.as_ptr(), 1, method_id::TELEX, 0, ptr::null())
        };
        assert_eq!(code, 1);
        let app = CString::new("editor").unwrap();
        // SAFETY: live handle created above.
        unsafe {
            drakey_session_focus_in(session, app.as_ptr());
            drakey_session_key(session, 'e' as u32);
            drakey_session_key(session, 's' as u32);
        }
        // SAFETY: the accessors only read the live handle.
        assert_eq!(session_preview_of(session), "é");
        // SAFETY: freeing the handle we created.
        unsafe { drakey_session_free(session) };
    }

    #[test]
    fn a_session_refuses_a_rule_without_a_name() {
        let session = drakey_session_new(method_id::TELEX, tone_style_id::OLD);
        // SAFETY: live handle created above.
        let code = unsafe {
            drakey_session_add_app_rule(session, ptr::null(), 1, method_id::TELEX, 0, ptr::null())
        };
        assert_eq!(code, 0);
        // SAFETY: the accessors only read the live handle.
        let raw = unsafe { drakey_session_error(session) };
        assert!(!raw.is_null());
        // SAFETY: freeing the handle we created.
        unsafe { drakey_session_free(session) };
    }

    #[test]
    fn a_session_can_write_decomposed_text() {
        let session = drakey_session_new(method_id::TELEX, tone_style_id::OLD);
        for ch in "vieej".chars() {
            // SAFETY: live handle created above.
            unsafe { drakey_session_key(session, ch as u32) };
        }
        // SAFETY: live handle created above.
        let kind = unsafe { drakey_session_set_unicode_form(session, unicode_form_id::NFD) };
        assert_eq!(kind, session_effect::REPLACE);
        // SAFETY: the accessors only read the live handle.
        assert_eq!(session_text_of(session), "e\u{0323}\u{0302}");
        // SAFETY: the accessors only read the live handle.
        assert_eq!(session_preview_of(session), "vie\u{0323}\u{0302}");
        // SAFETY: freeing the handle we created.
        unsafe { drakey_session_free(session) };
    }

    #[test]
    fn null_session_pointers_are_safe() {
        // SAFETY: explicitly passing null is part of the contract.
        unsafe {
            assert_eq!(drakey_session_key(ptr::null_mut(), 'a' as u32), 0);
            assert_eq!(drakey_session_backspace(ptr::null_mut()), 0);
            assert_eq!(drakey_session_escape(ptr::null_mut()), 0);
            assert_eq!(drakey_session_consumed(ptr::null()), 0);
            assert_eq!(drakey_session_before(ptr::null()), 0);
            assert!(drakey_session_text(ptr::null()).is_null());
            assert!(drakey_session_preview(ptr::null()).is_null());
            drakey_session_free(ptr::null_mut());
            drakey_session_reset(ptr::null_mut());
            drakey_session_set_capabilities(ptr::null_mut(), 1, 1, 1);
            drakey_session_set_inline_edit(ptr::null_mut(), inline_edit_id::AUTO);
            drakey_session_secure_input(ptr::null_mut(), 1);
            drakey_session_surrounding_text(ptr::null_mut(), ptr::null());
            drakey_session_app_text_changed(ptr::null_mut());
            drakey_session_focus_in(ptr::null_mut(), ptr::null());
            drakey_session_focus_out(ptr::null_mut());
            assert_eq!(
                drakey_session_set_app_policy(ptr::null_mut(), ptr::null()),
                1
            );
            assert_eq!(
                drakey_session_set_unicode_form(ptr::null_mut(), unicode_form_id::NFC),
                session_effect::PASS_THROUGH
            );
            assert_eq!(drakey_session_status(ptr::null()), session_status::ERROR);
            assert!(drakey_session_error(ptr::null()).is_null());
        }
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
    fn null_pointers_are_safe() {
        // SAFETY: explicitly passing null is part of the contract.
        unsafe {
            assert_eq!(drakey_engine_key(ptr::null_mut(), 'a' as u32), 0);
            assert_eq!(drakey_engine_before(ptr::null()), 0);
            assert!(drakey_engine_text(ptr::null()).is_null());
            assert!(drakey_engine_preview(ptr::null()).is_null());
            drakey_engine_free(ptr::null_mut());
            drakey_engine_reset(ptr::null_mut());
            assert_eq!(
                drakey_engine_set_unicode_form(ptr::null_mut(), unicode_form_id::NFC),
                action_kind::PASS_THROUGH
            );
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
        "drakey_engine_set_tone_style",
        "drakey_engine_set_unicode_form",
        "drakey_engine_before",
        "drakey_engine_text",
        "drakey_engine_preview",
        "drakey_session_new",
        "drakey_session_free",
        "drakey_session_key",
        "drakey_session_backspace",
        "drakey_session_escape",
        "drakey_session_restore_last_word",
        "drakey_session_reset",
        "drakey_session_set_capabilities",
        "drakey_session_set_inline_edit",
        "drakey_session_secure_input",
        "drakey_session_surrounding_text",
        "drakey_session_app_text_changed",
        "drakey_session_focus_in",
        "drakey_session_focus_out",
        "drakey_session_set_app_policy",
        "drakey_session_clear_app_rules",
        "drakey_session_add_app_rule",
        "drakey_session_set_unicode_form",
        "drakey_session_status",
        "drakey_session_error",
        "drakey_session_consumed",
        "drakey_session_effect_kind",
        "drakey_session_before",
        "drakey_session_text",
        "drakey_session_preview",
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
