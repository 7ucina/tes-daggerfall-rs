#!/bin/bash
# The fork's fast loop: regenerate and test only what a change touches.
#   tools/quick.sh [NAME ...]
# NAMEs are vector/test names (gen_NAME.py, tests/NAME.rs). With none
# given, they come from the files changed since master: harness/gen_X.py,
# tests/X.rs and tests/vectors/X.txt give X. A change to src/ or to a
# shared harness module doesn't name its tests: pass them.
# Regenerates those generators (regen_check's cache skips unchanged ones)
# and runs those tests with the incremental `mutate` profile, 2 build jobs.
# This is NOT the merge gate: tools/gate.sh (full regen, full suite, the
# leak check, faultcheck, clippy) runs on the merged tree at merge.
set -u
cd "$(dirname "$0")/.."
names="$*"
if [ -z "$names" ]; then
    names=$(git diff --name-only master... -- harness tests ; git diff --name-only -- harness tests)
    names=$(printf '%s\n' $names | sed -nE 's#^harness/gen_([a-z0-9]+)\.py$#\1#p; s#^tests/vectors/([a-z0-9]+)\.txt$#\1#p; s#^tests/([a-z0-9]+)\.rs$#\1#p' | sort -u | tr '\n' ' ')
fi
if [ -z "$names" ]; then
    echo "nothing to check: name the tests (tools/quick.sh NAME ...)" >&2
    exit 1
fi
echo "quick: $names"
fail=0
out=$(mktemp -d "${TMPDIR:-/tmp}/quick.XXXXXX") || exit 1
if ! ONLY="$names" JOBS=${JOBS:-2} tools/regen_check.sh "$out"; then
    fail=1
fi
rm -r "$out"
for n in $names; do
    [ -f "tests/$n.rs" ] || continue
    if CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2} timeout 1800 cargo test --profile mutate --test "$n" -q >/dev/null 2>&1; then
        echo "ok $n"
    else
        echo "FAILED $n (rerun: cargo test --profile mutate --test $n)"
        fail=1
    fi
done
exit $fail
