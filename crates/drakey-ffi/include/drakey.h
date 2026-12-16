/* Drakey C ABI v1. Keep this declaration-only header in sync with src/lib.rs.
 * Text input/output strings are UTF-8. This API does not claim UniKey parity;
 * its composition semantics are specified in docs/planning/07-spec-engine.md.
 */
#ifndef DRAKEY_H
#define DRAKEY_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct DrakeyEngine DrakeyEngine;
typedef struct DrakeySession DrakeySession;

#define DRAKEY_ABI_VERSION 1u

#define DRAKEY_METHOD_TELEX       0u
#define DRAKEY_METHOD_SIMPLE_TELEX 1u
#define DRAKEY_METHOD_VNI         2u
#define DRAKEY_METHOD_VIQR        3u
#define DRAKEY_METHOD_KEEP        UINT32_MAX

#define DRAKEY_TONE_OLD 0u
#define DRAKEY_TONE_NEW 1u
#define DRAKEY_UNICODE_NFC 0u
#define DRAKEY_UNICODE_NFD 1u

#define DRAKEY_PASS_THROUGH 0
#define DRAKEY_REPLACE 1

#define DRAKEY_SESSION_PASS_THROUGH 0
#define DRAKEY_SESSION_REPLACE 1
#define DRAKEY_SESSION_PREEDIT 2
#define DRAKEY_SESSION_COMMIT_PREEDIT 3

#define DRAKEY_STATUS_OK 0u
#define DRAKEY_STATUS_SECURE 1u
#define DRAKEY_STATUS_SURROUNDING_MISMATCH 2u
#define DRAKEY_STATUS_UNSUPPORTED 3u
#define DRAKEY_STATUS_ERROR 4u

#define DRAKEY_INLINE_AUTO 0u
#define DRAKEY_INLINE_ALWAYS 1u
#define DRAKEY_INLINE_NEVER 2u

/* ABI and low-level engine. Returned text pointers are borrowed from the
 * handle and remain valid only until its next mutating call or free. */
uint32_t drakey_abi_version(void);
DrakeyEngine *drakey_engine_new(uint32_t method, uint32_t tone_style);
void drakey_engine_free(DrakeyEngine *engine);
int32_t drakey_engine_key(DrakeyEngine *engine, uint32_t unicode_scalar);
int32_t drakey_engine_backspace(DrakeyEngine *engine);
int32_t drakey_engine_escape(DrakeyEngine *engine);
void drakey_engine_reset(DrakeyEngine *engine);
void drakey_engine_set_enabled(DrakeyEngine *engine, uint8_t enabled);
int32_t drakey_engine_set_tone_style(DrakeyEngine *engine, uint32_t tone_style);
int32_t drakey_engine_set_unicode_form(DrakeyEngine *engine, uint32_t form);
uint32_t drakey_engine_before(const DrakeyEngine *engine);
const char *drakey_engine_text(const DrakeyEngine *engine);
const char *drakey_engine_preview(const DrakeyEngine *engine);

/* Adapter-facing session. Create/use/free each session on one thread only.
 * Null handles fail open (PASS_THROUGH/no-op); methods returning strings
 * provide borrowed UTF-8 pointers valid until the next mutating call/free. */
DrakeySession *drakey_session_new(uint32_t method, uint32_t tone_style);
void drakey_session_free(DrakeySession *session);
int32_t drakey_session_key(DrakeySession *session, uint32_t unicode_scalar);
int32_t drakey_session_backspace(DrakeySession *session);
int32_t drakey_session_escape(DrakeySession *session);
int32_t drakey_session_restore_last_word(DrakeySession *session, const char *text_before_caret);
void drakey_session_reset(DrakeySession *session);
void drakey_session_set_capabilities(DrakeySession *session, uint32_t can_delete_before,
                                     uint32_t can_preedit, uint32_t can_report_surrounding_text);
void drakey_session_set_inline_edit(DrakeySession *session, uint32_t policy);
void drakey_session_secure_input(DrakeySession *session, uint32_t secure);
void drakey_session_surrounding_text(DrakeySession *session, const char *text_before_caret);
void drakey_session_app_text_changed(DrakeySession *session);
void drakey_session_focus_in(DrakeySession *session, const char *application_name);
void drakey_session_focus_out(DrakeySession *session);
int32_t drakey_session_set_app_policy(DrakeySession *session, const char *toml);
int32_t drakey_session_effect_kind(const DrakeySession *session);
void drakey_session_clear_app_rules(DrakeySession *session);
int32_t drakey_session_add_app_rule(DrakeySession *session, const char *name,
                                    uint32_t enabled, uint32_t method, uint32_t preedit,
                                    const char *reason);
int32_t drakey_session_set_unicode_form(DrakeySession *session, uint32_t form);
uint32_t drakey_session_status(const DrakeySession *session);
const char *drakey_session_error(const DrakeySession *session);
uint32_t drakey_session_consumed(const DrakeySession *session);
uint32_t drakey_session_before(const DrakeySession *session);
const char *drakey_session_text(const DrakeySession *session);
const char *drakey_session_preview(const DrakeySession *session);

#ifdef __cplusplus
} /* extern "C" */
#endif
#endif /* DRAKEY_H */
