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

# Forks run only the fast loop (tools/quick.sh); the full gate runs here,
# on the merged tree, before the worktree goes. HEAD^1 is master before
# the merge (faultcheck's base). A failure leaves the merge commit and the
# worktree in place for a fix.
pre=$(git rev-parse HEAD^1)
if ! tools/gate.sh "$pre"; then
    echo "gate failed after the merge; worktree kept" >&2
    exit 1
fi

if [ -d "$wt" ]; then
    # a fork's hung test or sweep can outlive it (two ran for over a day
    # from removed worktrees); stop anything still running from this one
    abs=$(cd "$wt" && pwd -P)
    # the path goes in through the environment so awk's own command line
    # doesn't contain it (and so doesn't match itself)
    pids=$(ps -eo pid=,args= | W="$abs/" awk 'index($0, ENVIRON["W"]) {print $1}')
    if [ -n "$pids" ]; then
        echo "stopping processes still running from $wt: $pids" >&2
        kill $pids 2>/dev/null || true
    fi
    for link in re .venv; do
        [ -L "$wt/$link" ] && rm "$wt/$link"
    done
    [ -d "$wt/target" ] && rm -r "$wt/target"
    git worktree unlock "$wt" 2>/dev/null || true
    git worktree remove --force "$wt"
fi
git branch -d "$branch"
echo "merged $branch"
