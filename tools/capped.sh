#!/bin/bash
# Run a command under a memory cap (a systemd user cgroup, so it limits
# resident memory, not address space: unicorn reserves ~1 GB of address
# space per emulator). A runaway is killed alone instead of taking the
# machine down - a quest-loader test once grew to 27.7 GB.
#   MEMCAP=4G tools/capped.sh cmd args...   (default 4G)
# (no systemd session to ask, as in a container or WSL: no cap)
if systemd-run --user --scope -q true >/dev/null 2>&1; then
    exec systemd-run --user --scope -q -p MemoryMax="${MEMCAP:-4G}" -p MemorySwapMax=0 "$@"
fi
exec "$@"
