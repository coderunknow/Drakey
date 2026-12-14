#!/usr/bin/env bash
# Runs one `cargo deny check <category>` and, on failure, publishes the tail of its
# output as an error annotation. The job log is not always retrievable, but the
# annotation is.
set -uo pipefail
category="$1"
out="$(cargo deny check "$category" 2>&1)"
rc=$?
printf '%s\n' "$out"
if [ "$rc" -ne 0 ]; then
  msg="$(printf '%s' "$out" | tail -c 3000 | sed -e 's/\r//g' -e ':a;N;$!ba;s/\n/%0A/g')"
  echo "::error title=cargo deny $category (exit $rc)::$msg"
fi
exit "$rc"
