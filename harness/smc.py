"""Self-modifying code under unicorn: drop a translation when its code is
written.

XnGine patches its own instructions while it draws (loop bounds, the
drawers' immediates, the per-texture drawers 15C274 copies into the DPMI
arena). Unicorn runs translated blocks, and with the guest memory mapped
from a host buffer it doesn't notice those writes: a patched instruction
can run with its old bytes. Measured on the scene's first frame
(harness/scene.py): run plainly, the screen digests 6b8a2245; with every
write to code dropping its translation it digests f5371181, and stepping
the arena's generated code one instruction per emu_start (no translation
can be stale) gives the same f5371181 - so dropping on write is exact.

    smc.install(e)        # or SMC=1 in the environment (Emu does it)

Code lives in XnGine's object (C0000..170000, its data is interleaved
with it) and in the arena (the generated drawers). A write anywhere there
drops the translations covering the written bytes. It costs a Python
callback per write: the scene's frame goes from ~2.5 s to ~17 s."""
from unicorn import UC_HOOK_MEM_WRITE

RANGES = ((0xC0000, 0x170000), (0x1000000, 0x2000000))


def install(e):
    if getattr(e, '_smc', None) is not None:
        return

    def wr(uc, acc, addr, size, val, _):
        for lo, hi in RANGES:
            if lo <= addr < hi:
                uc.ctl_remove_cache(addr, addr + size)
                return

    e._smc = e.uc.hook_add(UC_HOOK_MEM_WRITE, wr, None, 1, 0)
    e.uc.ctl_flush_tb()
