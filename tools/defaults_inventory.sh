#!/bin/bash
# The Engine's defaults inventory: every address answered by default (or
# passed over on purpose, `noop`) in tests/turns.rs and every engine_*
# test, with ENGINE_DEFAULTS. Usage: tools/defaults_inventory.sh OUT
# (OUT.raw keeps the lines; OUT gets address, kind, first test, first
# frames, one per address).
set -u
out=${1:?usage: tools/defaults_inventory.sh OUT}
raw="$out.raw"
: > "$raw"
tests="--test turns"
for t in tests/engine_*.rs; do
    tests="$tests --test $(basename "$t" .rs)"
done
ENGINE_DEFAULTS="$(realpath "$raw")" cargo test --release --no-fail-fast $tests > "$out.log" 2>&1
rc=$?
grep -E "^test result|FAILED|panicked" "$out.log" | sort | uniq -c > "$out.results"
# address, kind (default, noop, or default+noop where both), first test,
# first frames
awk -F'\t' '{
    k = ($4 == "noop") ? "noop" : "default"
    if (!($1 in first)) { first[$1] = $2 "\t" $3; kind[$1] = k }
    else if (index(kind[$1], k) == 0) kind[$1] = "default+noop"
} END { for (a in first) print a "\t" kind[a] "\t" first[a] }' "$raw" | sort > "$out"
echo "cargo test rc=$rc; $(grep -c . "$out") addresses ($(grep -c "	noop	" "$out") noop only)"
exit $rc
