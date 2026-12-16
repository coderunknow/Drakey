#include "../include/drakey.h"

int main(void) {
    if (drakey_abi_version() != DRAKEY_ABI_VERSION) {
        return 1;
    }
    if (drakey_session_key(0, (uint32_t)'a') != DRAKEY_SESSION_PASS_THROUGH) {
        return 2;
    }

    DrakeySession *session = drakey_session_new(DRAKEY_METHOD_TELEX, DRAKEY_TONE_OLD);
    if (session == 0) {
        return 3;
    }

    drakey_session_secure_input(session, 1u);
    int32_t effect = drakey_session_key(session, (uint32_t)'a');
    int failed = effect != DRAKEY_SESSION_PASS_THROUGH ||
                 drakey_session_consumed(session) != 0u ||
                 drakey_session_status(session) != DRAKEY_STATUS_SECURE;

    drakey_session_secure_input(session, 0u);
    drakey_session_reset(session);
    drakey_session_free(session);
    return failed ? 4 : 0;
}
