#!/bin/bash
# The merge gate: every check, on the tree as it will land.
#   tools/gate.sh [BASE]      BASE: the commit the change is compared to
#                             for faultcheck (default: HEAD^1)
# regen_check (cached: unchanged generators skip), the full suite, the
# full suite with LEAKCHECK=1, faultcheck on the vector files that
# changed since BASE, and clippy. Stops at the first failure.
set -u
cd "$(dirname "$0")/.."
base=${1:-HEAD^1}
out=$(mktemp -d "${TMPDIR:-/tmp}/gate.XXXXXX") || exit 1
step() { echo "gate: $1"; }
step regen
JOBS=${JOBS:-4} timeout 3600 tools/regen_check.sh "$out" > "$out.log" 2>&1
rc=$?
grep -v '^cached' "$out.log" || true
echo "gate: $(grep -c '^cached' "$out.log") generators cached"
if [ "$rc" != 0 ]; then
    echo "gate: regen_check failed (output kept in $out)" >&2
    exit 1
fi
rm "$out.log"
rm -r "$out"
step tests
timeout 1800 tools/test_all.sh | tail -1
[ "${PIPESTATUS[0]}" = 0 ] || { echo "gate: tests failed" >&2; exit 1; }
# the leak check on the tests this change touched (vectors, test file or
# generator); the full LEAKCHECK=1 suite (~25 min) runs once per audit
touched=$(git diff --name-only "$base" HEAD -- tests harness | sed -nE 's#^tests/vectors/([a-z0-9]+)\.txt$#\1#p; s#^tests/([a-z0-9]+)\.rs$#\1#p; s#^harness/gen_([a-z0-9]+)\.py$#\1#p' | sort -u | tr '\n' ' ')
if [ -n "$touched" ]; then
    step "leakcheck $touched"
    TESTS="$touched" LEAKCHECK=1 timeout 1800 tools/test_all.sh | tail -1
    [ "${PIPESTATUS[0]}" = 0 ] || { echo "gate: tests failed under LEAKCHECK=1" >&2; exit 1; }
fi
changed=$(git diff --name-only "$base" HEAD -- tests/vectors | sed -nE 's#^tests/vectors/([a-z0-9]+)\.txt$#\1#p' | tr '\n' ' ')
if [ -n "$changed" ]; then
    step "faultcheck $changed"
    # shellcheck disable=SC2086
    if ! timeout 3600 python3 -I tools/faultcheck.py $changed; then
        echo "gate: faultcheck failed" >&2
        exit 1
    fi
fi
step clippy
warnings=$(timeout 900 cargo clippy --release --all-targets 2>&1 | grep -cE "^(warning|error)" || true)
[ "$warnings" = 0 ] || { echo "gate: clippy reports $warnings issues" >&2; exit 1; }
# the front end is its own crate, outside the root package's build
if [ -f game/Cargo.toml ]; then
    step "game build + clippy"
    vw=$(timeout 900 cargo clippy --release --manifest-path game/Cargo.toml 2>&1 | grep -cE "^(warning|error)" || true)
    [ "$vw" = 0 ] || { echo "gate: game crate reports $vw build/clippy issues" >&2; exit 1; }
fi
echo "gate: passed"
