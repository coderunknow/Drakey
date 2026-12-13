#include "drakey.h"

#include <stddef.h>
#include <string.h>

int main(void) {
  if (drakey_abi_version() != 1) {
    return 1;
  }

  DrakeyEngine *engine = drakey_engine_new(DRAKEY_METHOD_TELEX, DRAKEY_STYLE_OLD);
  if (engine == NULL) {
    return 2;
  }

  const uint32_t keys[] = {'v', 'i', 'e', 'e', 'j', 't'};
  for (size_t i = 0; i < sizeof(keys) / sizeof(keys[0]); ++i) {
    if (drakey_engine_key(engine, keys[i]) != DRAKEY_REPLACE) {
      drakey_engine_free(engine);
      return 3;
    }
  }

  const char *preview = drakey_engine_preview(engine);
  if (preview == NULL || strcmp(preview, "việt") != 0) {
    drakey_engine_free(engine);
    return 4;
  }

  drakey_engine_set_enabled(engine, 0);
  if (drakey_engine_key(engine, 'a') != DRAKEY_PASS_THROUGH) {
    drakey_engine_free(engine);
    return 5;
  }

  drakey_engine_free(engine);
  return 0;
}
