"""Ground truth for self-modifying code: a generator run with every
emu_start after the boot replaced by single-stepping, one instruction per
emu_start, each written byte's translations dropped as it is written. No
translation can then run stale bytes, whoever wrote them (docs/HARNESS.md,
"Self-modifying code"). Compare its output with the plain run's.

    harness/steprun.py harness/gen_X.py ARGS...    # vectors on stdout
    FROM=N ...      # run cases 0..N-1 plainly, step from case N (counted
                    # by snapshot restores)
    FLUSH=1 ...     # drop every translation before every instruction
                    # instead (slower; gave the same rendertex.txt)

Inside a script: `import steprun` before making the Emu, then
`steprun.ACTIVE[0] = True` where stepping should start.

One quirk handled: when a store hits the page of the block it runs in,
QEMU restarts the instruction in a fresh block; with count=1 the run then
ends without progress. Such an instruction is rerun from a copy at
SCRATCH (outside every block) and EIP moved past it.

Cost: ~50k instructions/s (the scene's 23M-instruction frame: 8 min)."""
import os
import runpy
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import capstone  # noqa: E402
import emu  # noqa: E402
from unicorn import UC_HOOK_MEM_WRITE  # noqa: E402
from unicorn.x86_const import UC_X86_REG_EIP  # noqa: E402

SCRATCH = 0x3FE000              # unused: between the environment and RET_MAGIC
MD = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
ACTIVE = [False]
FLUSH = bool(os.environ.get('FLUSH'))
STATS = {'steps': 0, 'restarts': 0}
_init = emu.Emu.__init__


def _rep(ins):
    # capstone drops F2 on movsd (f2 a5 reads as movsd): look at the bytes
    return any(c in (0xF2, 0xF3) for c in ins.bytes[:ins.size - 1])


def __init__(self, *a, **kw):
    _init(self, *a, **kw)
    uc = self.uc
    start = uc.emu_start
    wrote = [0]
    hooked = []

    def wr(uc_, acc, addr, size, val, _):
        wrote[0] += 1
        if not FLUSH:
            # only this instruction runs (count=1): dropping its own block
            # can't leave the rest of the block running stale bytes
            uc_.ctl_remove_cache(addr, addr + size)

    def step(begin, until, timeout=0, count=0):
        if not ACTIVE[0]:
            return start(begin, until, timeout=timeout, count=count)
        if not hooked:
            hooked.append(uc.hook_add(UC_HOOK_MEM_WRITE, wr, None, 1, 0))
        eip, n = begin, 0
        uc.ctl_flush_tb()
        while eip != until and (not count or n < count):
            if FLUSH:
                uc.ctl_flush_tb()
            w0 = wrote[0]
            start(eip, until, count=1)
            n += 1
            nxt = uc.reg_read(UC_X86_REG_EIP)
            if nxt == eip and wrote[0] != w0:
                ins = next(MD.disasm(self.read(eip, 16), eip))
                if not (_rep(ins) or ins.group(capstone.CS_GRP_JUMP) or ins.group(capstone.CS_GRP_CALL)):
                    keep = self.read(SCRATCH, 16)
                    self.write(SCRATCH, bytes(ins.bytes))
                    uc.ctl_flush_tb()
                    start(SCRATCH, until, count=1)
                    got = uc.reg_read(UC_X86_REG_EIP)
                    self.write(SCRATCH, keep)
                    assert got == SCRATCH + ins.size, (hex(eip), ins.mnemonic, hex(got))
                    nxt = eip + ins.size
                    uc.reg_write(UC_X86_REG_EIP, nxt)
                    STATS['restarts'] += 1
            # a hook ended the run (an exit, a bound): end it here too
            if getattr(self, 'exited', None) is not None or getattr(self, 'bounded', None) is not None:
                break
            eip = nxt
        STATS['steps'] += n

    uc.emu_start = step


emu.Emu.__init__ = __init__


def main():
    import dos
    boot, restore = dos.boot, dos.Snapshot.restore
    start_at = int(os.environ.get('FROM', '0'))
    restores = [0]

    def booted(*a, **kw):
        out = boot(*a, **kw)
        ACTIVE[0] = not start_at    # the boot itself runs plainly
        return out

    def restored(self, *a, **kw):
        restores[0] += 1
        if start_at and restores[0] > start_at:
            ACTIVE[0] = True
        return restore(self, *a, **kw)

    dos.boot, dos.Snapshot.restore = booted, restored
    script = sys.argv[1]
    sys.argv = sys.argv[1:]
    try:
        runpy.run_path(script, run_name='__main__')
    finally:
        sys.stderr.write('steprun: %(steps)d steps, %(restarts)d restarts\n' % STATS)


if __name__ == '__main__':
    main()
