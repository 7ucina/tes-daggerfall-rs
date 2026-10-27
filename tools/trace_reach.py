"""Which routines the original actually runs: run a generator with every
emulator it makes hooked at basic-block starts, and append each routine
start (re/decomp/functions.tsv) entered for the first time to OUT, one hex
address per line (appended as found, so forked workers' finds land too).
Usage: trace_reach.py OUT harness/gen_NAME.py ARGS...
(e.g. trace_reach.py /tmp/r.txt harness/gen_turns.py re/game/FALL.EXE re/game 1 64)
The generator's own output is thrown away."""
import bisect
import os
import runpy
import sys

root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
out, gen, args = sys.argv[1], sys.argv[2], sys.argv[3:]
funcs = set()
for line in open(os.path.join(root, 're/decomp/functions.tsv')):
    funcs.add(int(line.split('\t')[0], 16))
# tools/ holds a dis.py that would shadow the standard library's
sys.path[:] = [p for p in sys.path if os.path.abspath(p or '.') != os.path.dirname(os.path.abspath(__file__))]
sys.path.insert(0, os.path.join(root, 'harness'))
import emu  # noqa: E402
from unicorn import UC_HOOK_BLOCK  # noqa: E402

seen = set()
sink = open(out, 'a', buffering=1)
starts = sorted(funcs)


def block(uc, addr, size, em):
    # every routine start inside the block: a Watcom routine is often
    # entered a few bytes early, at its register pushes (the SOS timer's
    # A07F7 falls into A07FC in one block), so its listed start is no
    # block start. A stubbed routine's first block starts before its stub
    # (a code hook at its address) takes over, so it would look run: skip
    # whatever the generator stubs. A stub that sometimes lets the routine
    # run (`record ... unless`) shows as a block past its first: the stub
    # taking over never gets there
    i = bisect.bisect_left(starts, addr)
    while i < len(starts) and starts[i] < addr + size:
        f = starts[i]
        i += 1
        if f not in seen and f not in em.hooks:
            seen.add(f)
            sink.write('%X\n' % f)
    j = bisect.bisect_right(starts, addr) - 1
    if j >= 0:
        f = starts[j]
        if f < addr and f in em.hooks and f not in seen:
            seen.add(f)
            sink.write('%X\n' % f)


init = emu.Emu.__init__


def hooked(self, *a, **k):
    init(self, *a, **k)
    self.uc.hook_add(UC_HOOK_BLOCK, block, self, begin=0x10000, end=0x170000)


emu.Emu.__init__ = hooked
sys.argv = [gen] + args
sys.stdout = open(os.devnull, 'w')
try:
    runpy.run_path(gen, run_name='__main__')
except SystemExit:
    pass
