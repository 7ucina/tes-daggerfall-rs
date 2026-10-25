"""DPMI descriptor services for the audio generators only.

HMI's SOS library loads its drivers (HMIMDRV.386, HMIDRV.386) into memory
it addresses through selectors of its own: int 31h 0000h (allocate
descriptors), 0007h/0008h/0009h (base, limit, access rights), 000Ah (code
alias), 000Bh/000Ch (get/set the whole descriptor), 0001h (free). dos.py
answers those as failures (and 0006h as base 0), which every other generator relies on staying
the same, so this module installs them on one Dos instance: install(e, d).

The descriptors go into emu's GDT after its five fixed ones (selectors
from 28h up, TI=0, RPL=0) and GDTR's limit grows to cover them. The CPU
runs at ring 0, so every descriptor is written with DPL 0 whatever the
caller asks: a far call into a DPL 3 code segment would fault.

Interrupt vectors (int 31h 0204h/0205h, int 21h 25h/35h) are kept in state['vectors'] (int ->
(selector, offset)); an unset one reads as an IRET at the GDT page's end,
so a handler chaining to the "old" vector returns. A generator raises an
interrupt with raise_irq()."""
import struct

from unicorn.x86_const import UC_X86_REG_DS, UC_X86_REG_ES, UC_X86_REG_GDTR

import emu

FIRST = 0x28                     # after null, code, data, PSP, environment
LAST = emu.PSP - emu.GDT - 0x10  # the GDT ends where the PSP block starts;
IRET = emu.PSP - 0x10            # its last 16 bytes hold an IRET for "old" vectors


def install(e, d):
    state = {'next': FIRST, 'free': [], 'vectors': {}}
    orig = d._int31
    e.write(IRET, b'\xcf')

    def desc_addr(sel):
        return emu.GDT + (sel & ~7)

    def read(sel):
        return bytearray(e.read(desc_addr(sel), 8))

    def write(sel, raw):
        raw = bytearray(raw)
        raw[5] &= ~0x60          # DPL 0
        e.write(desc_addr(sel), bytes(raw))
        top = max(state['next'], (sel & ~7) + 8)
        e.uc.reg_write(UC_X86_REG_GDTR, (0, emu.GDT, top - 1, 0))

    def alloc(n):
        if n == 1 and state['free']:
            return state['free'].pop()
        sel = state['next']
        if sel + 8 * n > LAST:
            return None
        state['next'] = sel + 8 * n
        for i in range(n):       # present, 32-bit, byte-granular data, base 0, limit 0
            write(sel + 8 * i, struct.pack('<HHBBBB', 0, 0, 0, 0x92, 0x40, 0))
        return sel

    def int31(ax):
        r = e.reg
        if ax == 0x0000:
            sel = alloc(r('ecx') & 0xFFFF)
            if sel is None:
                return d._ret(False, 0x8011)
            e.set_reg('eax', (r('eax') & 0xFFFF0000) | sel)
            return d._ret(True)
        if ax == 0x0001:
            state['free'].append(r('ebx') & 0xFFF8)
            return d._ret(True)
        if ax == 0x0204:         # get a protected-mode vector: one set here, or the IRET
            sel, off = state['vectors'].get(r('ebx') & 0xFF, (emu.SEL_CODE, IRET))
            e.set_reg('ecx', sel)
            e.set_reg('edx', off)
            return d._ret(True)
        if ax == 0x0205:         # set one: kept so a generator can raise the interrupt
            state['vectors'][r('ebx') & 0xFF] = (r('ecx') & 0xFFFF, r('edx'))
            return d._ret(True)
        sel = r('ebx') & 0xFFFF
        if ax == 0x0006 and FIRST <= (sel & ~7) < state['next']:   # base of one of ours
            raw = read(sel)
            base = raw[2] | (raw[3] << 8) | (raw[4] << 16) | (raw[7] << 24)
            e.set_reg('ecx', base >> 16)
            e.set_reg('edx', base & 0xFFFF)
            return d._ret(True)
        if ax == 0x0007:         # base CX:DX
            base = ((r('ecx') & 0xFFFF) << 16) | (r('edx') & 0xFFFF)
            raw = read(sel)
            raw[2:4] = struct.pack('<H', base & 0xFFFF)
            raw[4] = (base >> 16) & 0xFF
            raw[7] = base >> 24
            write(sel, raw)
            return d._ret(True)
        if ax == 0x0008:         # limit CX:DX (page-granular above 1 MB)
            lim = ((r('ecx') & 0xFFFF) << 16) | (r('edx') & 0xFFFF)
            raw = read(sel)
            g = lim > 0xFFFFF
            if g:
                lim >>= 12
            raw[0:2] = struct.pack('<H', lim & 0xFFFF)
            raw[6] = (raw[6] & 0x70) | (0x80 if g else 0) | ((lim >> 16) & 0xF)
            write(sel, raw)
            return d._ret(True)
        if ax == 0x0009:         # access rights CL, extended CH
            raw = read(sel)
            raw[5] = r('ecx') & 0xFF
            raw[6] = (raw[6] & 0x8F) | ((r('ecx') >> 8) & 0x70) | 0x40
            write(sel, raw)
            return d._ret(True)
        if ax == 0x000A:         # data alias of a code selector
            new = alloc(1)
            if new is None:
                return d._ret(False, 0x8011)
            raw = read(sel)
            raw[5] = (raw[5] & 0xF0) | 0x02
            write(new, raw)
            e.set_reg('eax', (r('eax') & 0xFFFF0000) | new)
            return d._ret(True)
        if ax == 0x000B:         # get descriptor into ES:EDI
            e.write(r('edi'), bytes(read(sel)))
            return d._ret(True)
        if ax == 0x000C:         # set descriptor from ES:EDI
            write(sel, e.read(r('edi'), 8))
            return d._ret(True)
        return orig(ax)

    d._int31 = int31

    # int 21h calls that take a DS:EDX buffer or name: dos.py treats EDX as
    # flat, right for DS=10h; through one of our selectors add its base
    orig21 = d._int21

    def int21(ah, al, eax):
        if ah == 0x25:           # set vector AL to DS:EDX (SOS's timer: IRQ0 = int 8)
            state['vectors'][al] = (e.uc.reg_read(UC_X86_REG_DS), e.reg('edx'))
            return d._ret(True)
        if ah == 0x35:           # get vector AL into ES:EBX: one set here, or the IRET
            sel, off = state['vectors'].get(al, (emu.SEL_CODE, IRET))
            e.uc.reg_write(UC_X86_REG_ES, sel)
            e.set_reg('ebx', off)
            return d._ret(True)
        if ah not in (0x3C, 0x3D, 0x3F, 0x40, 0x41, 0x43, 0x4E, 0x1A):
            return orig21(ah, al, eax)
        ds = e.uc.reg_read(UC_X86_REG_DS)
        if not FIRST <= (ds & ~7) < state['next']:
            return orig21(ah, al, eax)
        raw = read(ds)
        base = raw[2] | (raw[3] << 8) | (raw[4] << 16) | (raw[7] << 24)
        edx = e.reg('edx')
        e.set_reg('edx', (edx + base) & 0xFFFFFFFF)
        try:
            return orig21(ah, al, eax)
        finally:
            e.set_reg('edx', edx)

    d._int21 = int21
    return state


def raise_irq(e, state, n, budget=5_000_000):
    """Run interrupt n's handler as the CPU would: EFLAGS, CS and EIP pushed,
    the handler entered at its selector:offset, its IRET returning to
    RET_MAGIC. Returns False when no handler is set."""
    from unicorn.x86_const import UC_X86_REG_CS, UC_X86_REG_EFLAGS
    v = state['vectors'].get(n)
    if v is None:
        return False
    sel, off = v
    esp = emu.STACK_TOP - 12
    e.w32(esp, emu.RET_MAGIC)
    e.w32(esp + 4, emu.SEL_CODE)
    e.w32(esp + 8, 0x202)
    e.set_reg('esp', esp)
    e.uc.reg_write(UC_X86_REG_EFLAGS, 0x2)
    e.uc.reg_write(UC_X86_REG_CS, sel)
    e.uc.emu_start(off, emu.RET_MAGIC, count=budget)
    return True
