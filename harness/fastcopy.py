"""A host-speed run of B2F57 strcat's copy loop (B2F6A..B2F84), opt-in.

The loop copies two bytes a pass, forward, stopping after a zero byte;
an unterminated source runs it on through memory until an access past
MEM_TOP faults - about 155M emulated instructions. A forward byte copy
is reproducible in bulk: where the destination lies past the source
within the copy's reach (0 < dst - src), copying in chunks no longer
than that gap reads exactly the bytes the loop would (earlier chunks'
writes included); otherwise (dst <= src) it is a plain memmove.

`install(e)` hooks B2F69 (dec edi, once per strcat call, after the
destination's length scan). From there the hook copies whole pairs
that hold no zero byte and lie at least MARGIN below MEM_TOP on both
sides, then hands the loop back with ESI and EDI moved past them: the
pair holding the zero, and the last pairs up to the faulting access,
are emulated, so the stop, the fault and its address are the original's.
It does nothing when the destination lies below 170000h (the copy would
run over the game's code, including this loop) or the gap is 1.

Only the emulated instruction count differs (a run that spent the step
budget only inside this loop would now finish): use it in generators
whose copies end in a zero or a fault well within their budget."""
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EDI, UC_X86_REG_ESI

import emu

ENTRY = 0xB2F69
MARGIN = 0x40


def install(e):
    ram = e.ram
    top = emu.MEM_TOP - MARGIN

    def hook(uc, address, size, user):
        dst = (uc.reg_read(UC_X86_REG_EDI) - 1) & 0xFFFFFFFF   # after 'dec edi'
        src = uc.reg_read(UC_X86_REG_ESI)
        gap = dst - src
        if dst < 0x170000 or src >= top or dst >= top or gap == 1:
            return
        s, d = src, dst
        while True:
            room = min(top - s, top - d)
            room -= room & 1
            n = room if gap <= 0 else min(room, gap - (gap & 1))
            if n < 2:
                break
            data = ram[s:s + n]
            z = data.find(b'\0')
            if z >= 0:
                k = z - (z & 1)        # the pairs before the one with the zero
                ram[d:d + k] = data[:k]
                s += k
                d += k
                break
            ram[d:d + n] = data
            s += n
            d += n
            if gap > 0 and s - src >= gap:
                # from here every read is of a byte this copy wrote: the
                # rest repeats the first `gap` bytes (none of them zero)
                room = min(top - s, top - d)
                room -= room & 1
                if room >= 2:
                    pat = ram[dst:dst + gap]
                    ram[d:d + room] = (pat * (room // gap + 2))[(d - dst) % gap:][:room]
                    s += room
                    d += room
                break
        if s != src:
            e.dropped(dst, d - dst)     # a host write: the arena can hold code
            uc.reg_write(UC_X86_REG_ESI, s)
            uc.reg_write(UC_X86_REG_EDI, d + 1)   # 'dec edi' runs next

    e.uc.hook_add(UC_HOOK_CODE, hook, begin=ENTRY, end=ENTRY)
    e.uc.ctl_flush_tb()
