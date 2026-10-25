#!/bin/bash
# The full test suite with the test binaries run in parallel: cargo test
# runs them one after another, and each holds one test on one core (the
# suite took 494 s wall for 390 s of tests; no binary takes over ~15 s).
#   tools/test_all.sh [cargo build args...]     JOBS=4 by default
# Builds with `cargo test --release --no-run`, then runs every test binary
# under tools/capped.sh (as cargo's runner would). Prints one line per
# failing binary and a summary; exit status 1 if any failed.
set -u
cd "$(dirname "$0")/.."
JOBS=${JOBS:-4}
# a mutation sweep edits sources in place: a build now could compile a
# mutant (tools/mutate.py holds this lock while it sweeps)
if [ -e target/mutate.lock ] && ! flock -n target/mutate.lock true; then
    echo "a mutate.py sweep is running in this checkout; run the suite after it" >&2
    exit 1
fi
LOG=$(mktemp -d "${TMPDIR:-/tmp}/test_all.XXXXXX") || exit 1
bins=$(cargo test --release --no-run --message-format=json "$@" 2>"$LOG/build.err" |
    python3 -c '
import json, sys
for line in sys.stdin:
    try:
        m = json.loads(line)
    except ValueError:
        continue
    if m.get("reason") == "compiler-artifact" and m.get("profile", {}).get("test") and m.get("executable"):
        print(m["executable"])')
# TESTS="name name ...": only those test binaries (the gate's leak check)
if [ -n "${TESTS:-}" ]; then
    sel=""
    while IFS= read -r b; do
        n=$(basename "$b" | sed 's/-[0-9a-f]*$//')
        for t in $TESTS; do [ "$n" = "$t" ] && sel="$sel$b"$'\n'; done
    done <<< "$bins"
    bins=$(printf '%s' "$sel" | sed '/^$/d')
    [ -n "$bins" ] || { echo "0 binaries selected"; exit 0; }
fi
if [ -z "$bins" ]; then
    tail -20 "$LOG/build.err" >&2
    echo "build failed" >&2
    exit 1
fi
run_one() {
    b=$1
    name=$(basename "$b" | sed 's/-[0-9a-f]*$//')
    if timeout 1800 tools/capped.sh "$b" > "$LOG/$name.out" 2>&1; then
        echo "ok $name"
    else
        echo "FAILED $name: $LOG/$name.out"
    fi
}
export -f run_one
export LOG
start=$(date +%s)
# one path per line: the checkout's path has spaces in it
printf '%s\n' "$bins" | xargs -d '\n' -P "$JOBS" -I{} bash -c 'run_one "$@"' _ {} > "$LOG/summary"
n=$(wc -l < "$LOG/summary")
failed=$(grep -c '^FAILED' "$LOG/summary")
grep '^FAILED' "$LOG/summary"
echo "$n binaries, $failed failed ($(( $(date +%s) - start )) s)"
if [ "$failed" = 0 ]; then
    rm -r "$LOG"
    exit 0
fi
exit 1
