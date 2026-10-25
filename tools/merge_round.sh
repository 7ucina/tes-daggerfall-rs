#!/bin/bash
# Merge a finished fork round into master and clean up its worktree:
#   tools/merge_round.sh AGENT_ID "Merge message"
# Stops at the first failure. Only regen_check.sh's GENS line is resolved
# automatically (tools/merge_gens.py); any other conflict leaves the merge
# in progress for a person to resolve. The worktree is removed only after
# the merged master passes the full test suite and clippy.
set -euo pipefail
id=${1:?agent id}
msg=${2:?merge message}
branch="worktree-agent-$id"
wt=".claude/worktrees/agent-$id"
cd "$(dirname "$0")/.."

# When master hasn't moved since the fork branched (or last merged master
# in), the merged tree is exactly the branch's tree, which the fork has
# already run the full suite and clippy on: skip the re-run.
fresh=0
git merge-base --is-ancestor master "$branch" && fresh=1

if ! git merge --no-ff -q "$branch" -m "$msg

Co-Authored-By: Claude Opus 5.5 (1M context) <noreply@anthropic.com>"; then
    conflicts=$(git diff --name-only --diff-filter=U)
    if [ "$conflicts" != "tools/regen_check.sh" ]; then
        echo "merge stopped on conflicts (resolve, commit, then rerun the checks):" >&2
        echo "$conflicts" >&2
        exit 1
    fi
    python3 tools/merge_gens.py
    git add tools/regen_check.sh
    git commit -q --no-edit
fi

# Also fresh when the merged tree differs from the branch's tested tree
# only in docs/ (e.g. two rounds appending to ROUNDS.md).
if [ "$fresh" = 0 ] && git rev-parse -q --verify "$branch" >/dev/null &&
   [ -z "$(git diff --name-only "$branch" HEAD | grep -v '^docs/')" ]; then
    fresh=1
fi
if [ "$fresh" = 1 ]; then
    echo "merged tree = $branch's tested tree (outside docs/); tests not re-run"
else
failed=$(timeout 900 cargo test --release 2>&1 | grep -E "test result" | grep -vc " ok\. " || true)
if [ "$failed" != "0" ]; then
    echo "tests failed after the merge: $failed binaries; worktree kept" >&2
    exit 1
fi
warnings=$(timeout 600 cargo clippy --release --all-targets 2>&1 | grep -cE "^(warning|error)" || true)
if [ "$warnings" != "0" ]; then
    echo "clippy reports $warnings issues after the merge; worktree kept" >&2
    exit 1
fi
fi

if [ -d "$wt" ]; then
    for link in re .venv; do
        [ -L "$wt/$link" ] && rm "$wt/$link"
    done
    [ -d "$wt/target" ] && rm -r "$wt/target"
    git worktree unlock "$wt" 2>/dev/null || true
    git worktree remove --force "$wt"
fi
git branch -d "$branch"
echo "merged $branch"
