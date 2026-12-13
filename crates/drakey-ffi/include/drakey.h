/* Drakey engine C ABI, version 1.
 *
 * Thread affinity: create, use and free an engine on the same thread.
 * Returned text pointers are owned by the engine and valid until the next call
 * on that handle. All entry points tolerate NULL handles. Engine creation
 * returns NULL for unsupported method or tone-style ids.
 */
#ifndef DRAKEY_H
#define DRAKEY_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct DrakeyEngine DrakeyEngine;

enum {
  DRAKEY_METHOD_TELEX = 0,
  DRAKEY_METHOD_SIMPLE_TELEX = 1,
  DRAKEY_METHOD_VNI = 2,
  DRAKEY_METHOD_VIQR = 3
};

enum { DRAKEY_STYLE_OLD = 0, DRAKEY_STYLE_NEW = 1 };
enum { DRAKEY_PASS_THROUGH = 0, DRAKEY_REPLACE = 1 };

uint32_t drakey_abi_version(void);
DrakeyEngine *drakey_engine_new(uint32_t method, uint32_t tone_style);
void drakey_engine_free(DrakeyEngine *engine);
int32_t drakey_engine_key(DrakeyEngine *engine, uint32_t codepoint);
int32_t drakey_engine_backspace(DrakeyEngine *engine);
int32_t drakey_engine_escape(DrakeyEngine *engine);
void drakey_engine_reset(DrakeyEngine *engine);
/* Zero disables composition; nonzero enables it. */
void drakey_engine_set_enabled(DrakeyEngine *engine, uint8_t enabled);
uint32_t drakey_engine_before(const DrakeyEngine *engine);
/* Replacement text: insert after deleting `before` code points (a delta). */
const char *drakey_engine_text(const DrakeyEngine *engine);
/* Whole pending word ("" when no word is in progress). */
const char *drakey_engine_preview(const DrakeyEngine *engine);

#ifdef __cplusplus
}
#endif

#endif /* DRAKEY_H */
