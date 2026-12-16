#!/usr/bin/env bash
set -euo pipefail

rm -rf .tmp-cfg
mkdir -p .tmp-cfg/methods
trap 'rm -rf .tmp-cfg' EXIT

# A method file that turns the key `z` into the letter `q`: the output is
# plain ASCII, so this check does not depend on the runner's encoding.
cat > .tmp-cfg/methods/ascii.toml <<'EOF'
schema = 1
id = "ascii-check"

[[rule]]
key = "z"
kind = "insert"
text = "q"
priority = 100
EOF
cat > .tmp-cfg/drakey.toml <<'EOF'
schema = 1
method_file = "methods/ascii.toml"

[[profile]]
name = "custom"
method = "ascii-check"
EOF
out=$(cargo run --quiet -p drakey-cli -- type --config .tmp-cfg/drakey.toml z)
if [ "$out" != "q" ]; then
    echo "the method file of the configuration was not used: $out" >&2
    exit 1
fi
diagnose=$(cargo run --quiet -p drakey-cli -- diagnose --config .tmp-cfg/drakey.toml)
printf '%s\n' "$diagnose"
printf '%s\n' "$diagnose" | grep -q "method files: 1 checked, 0 failing"
cargo run --quiet -p drakey-cli -- config check .tmp-cfg/drakey.toml

# A configuration that names a method file that is not there is an error,
# never a silent default.
cat > .tmp-cfg/missing.toml <<'EOF'
schema = 1
method_file = "methods/nope.toml"
EOF
if cargo run --quiet -p drakey-cli -- type --config .tmp-cfg/missing.toml z; then
    echo "a missing method file must be an error" >&2
    exit 1
fi
if cargo run --quiet -p drakey-cli -- config check .tmp-cfg/missing.toml; then
    echo "config check must resolve referenced method files" >&2
    exit 1
fi
cat > .tmp-cfg/missing-profile-file.toml <<'EOF'
schema = 1
[[profile]]
name = "missing-file"
method_file = "methods/nope.toml"
EOF
if cargo run --quiet -p drakey-cli -- config check .tmp-cfg/missing-profile-file.toml; then
    echo "config check must resolve profile method files" >&2
    exit 1
fi
cat > .tmp-cfg/missing-profile-id.toml <<'EOF'
schema = 1
[[profile]]
name = "missing-id"
method = "not-defined"
EOF
if cargo run --quiet -p drakey-cli -- config check .tmp-cfg/missing-profile-id.toml; then
    echo "config check must resolve profile method IDs" >&2
    exit 1
fi

# A method id names a file in the implicit methods directory beside the
# configuration (spec 08 §3): no method_file line is needed.
cat > .tmp-cfg/by-id.toml <<'EOF'
schema = 1
method = "ascii-check"
EOF
out=$(cargo run --quiet -p drakey-cli -- type --config .tmp-cfg/by-id.toml z)
if [ "$out" != "q" ]; then
    echo "the method id was not found in the methods directory: $out" >&2
    exit 1
fi
cargo run --quiet -p drakey-cli -- config check .tmp-cfg/by-id.toml

# A profile may select the same custom method id, replacing the base source.
out=$(cargo run --quiet -p drakey-cli -- type --config .tmp-cfg/drakey.toml --profile custom z)
if [ "$out" != "q" ]; then
    echo "the custom method id in a profile was not resolved: $out" >&2
    exit 1
fi

# An ambiguous id must fail closed, rather than selecting the first file.
cp .tmp-cfg/methods/ascii.toml .tmp-cfg/methods/duplicate.toml
if cargo run --quiet -p drakey-cli -- type --config .tmp-cfg/drakey.toml --profile custom z; then
    echo "duplicate method ids must be an error" >&2
    exit 1
fi
if cargo run --quiet -p drakey-cli -- methods --config .tmp-cfg/by-id.toml; then
    echo "the methods command must report duplicate method ids" >&2
    exit 1
fi
if cargo run --quiet -p drakey-cli -- config check .tmp-cfg/drakey.toml; then
    echo "config check must refuse duplicate profile method ids" >&2
    exit 1
fi
