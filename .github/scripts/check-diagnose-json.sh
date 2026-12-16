#!/usr/bin/env bash
set -euo pipefail

parse_json() {
    local assertion="$1"
    if command -v python3 >/dev/null 2>&1; then
        python3 -c "$assertion"
    elif command -v python >/dev/null 2>&1; then
        python -c "$assertion"
    else
        echo "python is required to parse the diagnostic JSON" >&2
        return 1
    fi
}

report="$(cargo run --quiet -p drakey-cli -- diagnose --json --config data/config/drakey.toml)"
printf '%s\n' "$report" | parse_json 'import json,sys; d=json.load(sys.stdin); assert d["schema"] == 1 and d["config"]["status"] == "ok" and d["problems"] == 0'
if printf '%s\n' "$report" | grep -F "$PWD" >/dev/null; then
    echo "diagnostic JSON disclosed the working directory" >&2
    exit 1
fi

# Failure cases must still emit parseable JSON so scripts can diagnose them.
tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT
printf '[broken\n' > "$tmp"
if report="$(cargo run --quiet -p drakey-cli -- diagnose --json --config "$tmp")"; then
    echo "diagnose should fail for malformed TOML" >&2
    exit 1
fi
printf '%s\n' "$report" | parse_json 'import json,sys; d=json.load(sys.stdin); assert d["schema"] == 1 and d["config"]["status"] == "invalid" and d["problems"] > 0'
if printf '%s\n' "$report" | grep -F "$PWD" >/dev/null; then
    echo "failed diagnostic JSON disclosed the working directory" >&2
    exit 1
fi
printf '%s\n' 'diagnose --json: valid/invalid schemas parse and omit full paths'
