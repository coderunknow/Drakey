#include "../include/drakey.h"

/* Compile-only API contract check. Keep a call to every exported symbol so
 * spelling or signature drift in the public C header is caught by CI. */
static void check_header(void) {
    DrakeyEngine *engine = drakey_engine_new(DRAKEY_METHOD_TELEX, DRAKEY_TONE_OLD);
    DrakeySession *session = drakey_session_new(DRAKEY_METHOD_TELEX, DRAKEY_TONE_OLD);
    (void)drakey_abi_version();
    (void)drakey_engine_key(engine, (uint32_t)'a');
    (void)drakey_engine_backspace(engine);
    (void)drakey_engine_escape(engine);
    drakey_engine_reset(engine);
    (void)drakey_engine_set_tone_style(engine, DRAKEY_TONE_NEW);
    (void)drakey_engine_set_unicode_form(engine, DRAKEY_UNICODE_NFC);
    (void)drakey_engine_before(engine);
    (void)drakey_engine_text(engine);
    (void)drakey_engine_preview(engine);
    (void)drakey_session_key(session, (uint32_t)'a');
    (void)drakey_session_backspace(session);
    (void)drakey_session_escape(session);
    (void)drakey_session_restore_last_word(session, "a");
    drakey_session_reset(session);
    drakey_session_set_capabilities(session, 1u, 1u, 1u);
    drakey_session_set_inline_edit(session, DRAKEY_INLINE_AUTO);
    drakey_session_secure_input(session, 0u);
    drakey_session_surrounding_text(session, "a");
    drakey_session_app_text_changed(session);
    drakey_session_focus_in(session, "test");
    drakey_session_focus_out(session);
    (void)drakey_session_set_app_policy(session, "");
    (void)drakey_session_effect_kind(session);
    drakey_session_clear_app_rules(session);
    (void)drakey_session_add_app_rule(session, "test", 1u, DRAKEY_METHOD_KEEP, 0u, 0);
    (void)drakey_session_set_unicode_form(session, DRAKEY_UNICODE_NFC);
    (void)drakey_session_status(session);
    (void)drakey_session_error(session);
    (void)drakey_session_consumed(session);
    (void)drakey_session_before(session);
    (void)drakey_session_text(session);
    (void)drakey_session_preview(session);
    drakey_engine_free(engine);
    drakey_session_free(session);
}

int main(void) {
    (void)check_header;
    return DRAKEY_ABI_VERSION == 1u ? 0 : 1;
}
