/* Drakey C ABI, version 1.
 *
 * Two views of the same engine:
 *   - drakey_engine_*: the low-level engine, one per focused field;
 *   - drakey_session_*: the adapter-facing session, which adds the host
 *     capabilities, the secure-field rule and the inline/preedit decision.
 *
 * Thread affinity: create, use and free a handle on the same thread.
 * Returned text pointers are owned by the handle and valid until the next call
 * on it. All entry points tolerate NULL handles.
 */
#ifndef DRAKEY_H
#define DRAKEY_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct DrakeyEngine DrakeyEngine;
typedef struct DrakeySession DrakeySession;

enum {
  DRAKEY_METHOD_TELEX = 0,
  DRAKEY_METHOD_SIMPLE_TELEX = 1,
  DRAKEY_METHOD_VNI = 2,
  DRAKEY_METHOD_VIQR = 3
};

enum { DRAKEY_STYLE_OLD = 0, DRAKEY_STYLE_NEW = 1 };
/* The method value of a rule that keeps the method of the session. */
#define DRAKEY_APP_RULE_NO_METHOD 0xFFFFFFFFu
enum { DRAKEY_PASS_THROUGH = 0, DRAKEY_REPLACE = 1 };

/* Effect kinds returned by the session entry points. */
enum {
  DRAKEY_SESSION_PASS_THROUGH = 0,
  DRAKEY_SESSION_REPLACE = 1,
  DRAKEY_SESSION_PREEDIT = 2,
  DRAKEY_SESSION_COMMIT_PREEDIT = 3
};

/* Inline-edit policy for drakey_session_set_inline_edit. */
enum {
  DRAKEY_INLINE_AUTO = 0,
  DRAKEY_INLINE_ALWAYS = 1,
  DRAKEY_INLINE_NEVER = 2
};

/* Unicode form of the composed text. */
enum { DRAKEY_UNICODE_NFC = 0, DRAKEY_UNICODE_NFD = 1 };

/* Why the session did what it did. */
enum {
  DRAKEY_SESSION_OK = 0,
  DRAKEY_SESSION_SECURE = 1,
  DRAKEY_SESSION_SURROUNDING_MISMATCH = 2,
  DRAKEY_SESSION_UNSUPPORTED = 3,
  DRAKEY_SESSION_ERROR = 4
};

uint32_t drakey_abi_version(void);
DrakeyEngine *drakey_engine_new(uint32_t method, uint32_t tone_style);
void drakey_engine_free(DrakeyEngine *engine);
int32_t drakey_engine_key(DrakeyEngine *engine, uint32_t codepoint);
int32_t drakey_engine_backspace(DrakeyEngine *engine);
int32_t drakey_engine_escape(DrakeyEngine *engine);
void drakey_engine_reset(DrakeyEngine *engine);
/* Switch tone placement (DRAKEY_STYLE_OLD/NEW) and redraw the open word. */
int32_t drakey_engine_set_tone_style(DrakeyEngine *engine, uint32_t tone_style);
/* Switch the Unicode form (DRAKEY_UNICODE_NFC/NFD) and redraw the open word. */
int32_t drakey_engine_set_unicode_form(DrakeyEngine *engine, uint32_t form);
uint32_t drakey_engine_before(const DrakeyEngine *engine);
/* Replacement text: insert after deleting `before` code points (a delta). */
const char *drakey_engine_text(const DrakeyEngine *engine);
/* Whole pending word ("" when no word is in progress). */
const char *drakey_engine_preview(const DrakeyEngine *engine);

/* --- Session: what an adapter calls ------------------------------- */

/* Create a session for one focused field. NULL on failure. */
DrakeySession *drakey_session_new(uint32_t method, uint32_t tone_style);
void drakey_session_free(DrakeySession *session);
/* Feed one key; returns an effect kind. */
int32_t drakey_session_key(DrakeySession *session, uint32_t codepoint);
int32_t drakey_session_backspace(DrakeySession *session);
int32_t drakey_session_escape(DrakeySession *session);
/* Undo the last word: the typed keys replace it. `around` is the text before
 * the caret (NULL when the host does not know it, which refuses the restore). */
int32_t drakey_session_restore_last_word(DrakeySession *session, const char *around);
void drakey_session_reset(DrakeySession *session);
/* What the host can do: delete before the caret, show a preedit, report the
 * surrounding text. */
void drakey_session_set_capabilities(DrakeySession *session, uint32_t delete_before,
                                     uint32_t preedit, uint32_t surrounding_text);
void drakey_session_set_inline_edit(DrakeySession *session, uint32_t policy);
/* A password box: nothing is composed. */
void drakey_session_secure_input(DrakeySession *session, uint32_t secure);
/* The text around the caret (NULL when the host does not know it). */
void drakey_session_surrounding_text(DrakeySession *session, const char *text);
/* The application rewrote the text: the open token is dropped. */
void drakey_session_app_text_changed(DrakeySession *session);
void drakey_session_focus_in(DrakeySession *session, const char *app);
void drakey_session_focus_out(DrakeySession *session);
/* Load the application policy (the preedit list) from TOML text: 0 when it
 * was loaded, 1 when it was rejected. */
int32_t drakey_session_set_app_policy(DrakeySession *session, const char *policy);
/* Remove every per-application rule of the session. */
void drakey_session_clear_app_rules(DrakeySession *session);
/* Add one per-application rule: 1 when it was added, 0 when it was refused.
 * The name is matched case-insensitively. `enabled` of zero switches the
 * Vietnamese engine off in that application. `method` is one of the
 * DRAKEY_METHOD_* values; DRAKEY_APP_RULE_NO_METHOD keeps the method of the
 * session. `preedit` of one asks the session to compose in a preedit window
 * there. `reason` may be NULL. */
int32_t drakey_session_add_app_rule(DrakeySession *session, const char *name,
                                     uint32_t enabled, uint32_t method,
                                     uint32_t preedit, const char *reason);
/* Switch the Unicode form and redraw the open word. */
int32_t drakey_session_set_unicode_form(DrakeySession *session, uint32_t form);
/* Why the session did what it did (DRAKEY_SESSION_*). */
uint32_t drakey_session_status(const DrakeySession *session);
/* The message of the last failed call ("" when there was none). */
const char *drakey_session_error(const DrakeySession *session);
/* 1 when the key was consumed, 0 when the host must pass it on. */
uint32_t drakey_session_consumed(const DrakeySession *session);
/* The effect kind of the last call that returned no effect (DRAKEY_SESSION_*
 * above). Calls such as reset or focus changes can close a preedit window; this
 * tells the host which effect was produced. A rejected call reports PASS_THROUGH. */
int32_t drakey_session_effect_kind(const DrakeySession *session);
/* Code points to delete before the caret (0 unless the effect is a replace). */
uint32_t drakey_session_before(const DrakeySession *session);
/* Text of the effect: the replacement, the preedit or the committed preedit. */
const char *drakey_session_text(const DrakeySession *session);
/* Whole composed text of the open word ("" when there is none). */
const char *drakey_session_preview(const DrakeySession *session);

#ifdef __cplusplus
}
#endif

#endif /* DRAKEY_H */
