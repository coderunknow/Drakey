#include "../include/drakey.h"

#include <string.h>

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
    int result = failed ? 4 : 0;

    /* Exercise a real C-host composition/replacement round trip, not just
     * pointer validity and secure-input pass-through. */
    const char *word = "vieejt";
    char host_text[64] = "";
    int composition_failed = 0;
    for (const char *key = word; *key != '\0'; ++key) {
        if (drakey_session_key(session, (uint32_t)(unsigned char)*key) !=
            DRAKEY_SESSION_REPLACE) {
            composition_failed = 1;
            break;
        }

        /* Apply the effect as a host would: `before` counts Unicode scalar
         * values, while the text pointers contain UTF-8. */
        size_t end = strlen(host_text);
        uint32_t remove = drakey_session_before(session);
        while (remove > 0u) {
            if (end == 0u) {
                composition_failed = 1;
                break;
            }
            --end;
            while (end > 0u &&
                   (((unsigned char)host_text[end] & 0xc0u) == 0x80u)) {
                --end;
            }
            host_text[end] = '\0';
            --remove;
        }
        if (composition_failed) {
            break;
        }

        const char *replacement = drakey_session_text(session);
        if (replacement == 0) {
            composition_failed = 1;
            break;
        }
        size_t used = strlen(host_text);
        size_t replacement_len = strlen(replacement);
        if (replacement_len >= sizeof(host_text) - used) {
            composition_failed = 1;
            break;
        }
        memcpy(host_text + used, replacement, replacement_len + 1u);
    }
    if (composition_failed && result == 0) {
        result = 5;
    } else if (!composition_failed &&
               (drakey_session_consumed(session) != 1u ||
                strcmp(host_text, "vi\xe1\xbb\x87t") != 0) &&
               result == 0) {
        result = 6;
    }

    drakey_session_reset(session);
    drakey_session_free(session);
    return result;
}
