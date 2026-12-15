#!/usr/bin/env bash
# Turns the output of a failed check into a GitHub error annotation, so a red
# build shows its first error and its test summary without the runner log.
# Usage: annotate-failure.sh <title> <file-with-the-output>
set -u
title="$1"
file="$2"
summary="$(
  {
    head -12 "$file"
    echo "--- tail ---"
    tail -60 "$file"
  } | head -c 6000 | awk '{ gsub(/%/, "%25"); printf "%s%%0A", $0 }'
)"
echo "::error title=${title}::${summary}"
