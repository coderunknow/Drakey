#!/usr/bin/env bash
set -euo pipefail

report="$(cargo run --quiet -p drakey-cli -- diagnose --json --config data/config/drakey.toml)"
printf '%s\n' "$report" | {
    if command -v python3 >/dev/null 2>&1; then
        python3 -c 'import json,sys; d=json.load(sys.stdin); assert d["schema"] == 1 and d["config"]["status"] == "ok" and d["problems"] == 0'
    elif command -v python >/dev/null 2>&1; then
        python -c 'import json,sys; d=json.load(sys.stdin); assert d["schema"] == 1 and d["config"]["status"] == "ok" and d["problems"] == 0'
    else
        echo "python is required to parse the diagnostic JSON" >&2
        exit 1
    fi
}
if printf '%s\n' "$report" | grep -F "$PWD" >/dev/null; then
    echo "diagnostic JSON disclosed the working directory" >&2
    exit 1
fi
printf '%s\n' 'diagnose --json: valid schema, passing checks, no full paths'
