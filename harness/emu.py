"""Run FALL.EXE routines under unicorn in flat 32-bit mode.

The LE objects sit at their preferred bases (code 10000h, data C0000h,
DGROUP 170000h), exactly where the port's Machine puts them, so addresses in
vectors mean the same thing on both sides.

Calls use Watcom's register convention: arguments in EAX, EDX, EBX, ECX,
the rest pushed right to left; the callee pops stack arguments."""
import os
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_HOOK_MEM_INVALID
from unicorn.x86_const import (UC_X86_REG_GDTR, UC_X86_REG_CS, UC_X86_REG_DS, UC_X86_REG_ES,
                               UC_X86_REG_SS, UC_X86_REG_FS, UC_X86_REG_GS, UC_X86_REG_FPCW, UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX,
                               UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP,
                               UC_X86_REG_EIP, UC_X86_REG_EFLAGS)

sys.path.insert(0, os.path.dirname(__file__))
import le  # noqa: E402

MEM_TOP = 0x2000000         # mapped below: image, stack, DPMI arena (= Machine's MEM_TOP)
STACK_TOP = 0x3F0000
RET_MAGIC = 0x3FF000        # a call returns here; we stop on reaching it
REGS = {'eax': UC_X86_REG_EAX, 'ebx': UC_X86_REG_EBX, 'ecx': UC_X86_REG_ECX, 'edx': UC_X86_REG_EDX,
        'esi': UC_X86_REG_ESI, 'edi': UC_X86_REG_EDI, 'ebp': UC_X86_REG_EBP, 'esp': UC_X86_REG_ESP}

# A GDT so segment loads behave (the C library reloads ES from DS, for
# one): 08 flat code, 10 flat data (DS, and the selector fixups hold),
# 18 PSP, 20 environment (dos.py fills those two blocks).
GDT = 0x3F8000
PSP = 0x3F9000
ENV = 0x3F9200
SEL_CODE, SEL_DATA, SEL_PSP, SEL_ENV = 0x08, 0x10, 0x18, 0x20


def descriptor(base, limit, code):
    """32-bit, page-granular, present, DPL 0."""
    lim = limit >> 12
    access = 0x9A if code else 0x92
    return struct.pack('<HHBBBB', lim & 0xFFFF, base & 0xFFFF, (base >> 16) & 0xFF, access,
                       0xC0 | ((lim >> 16) & 0xF), (base >> 24) & 0xFF)


RAND = 0x9dc25
SRAND = 0x9dc49
RAND_SEED = 0x1889f0


# a stub's answer meaning "run the real routine this time"
PASS = object()


class Hang(Exception):
    pass


class Fault(Exception):
    pass


class Emu:
    def __init__(self, exe):
        self.le = le.LE(exe)
        self.uc = Uc(UC_ARCH_X86, UC_MODE_32)
        self.uc.mem_map(0, MEM_TOP)
        self.image = {}
        for o in self.le.objs:
            self.uc.mem_write(o.base, bytes(o.data))
        gdt = bytes(8) + descriptor(0, 0xFFFFFFFF, True) + descriptor(0, 0xFFFFFFFF, False) + \
            descriptor(PSP, 0xFFFFF, False) + descriptor(ENV, 0xFFFFF, False)
        self.uc.mem_write(GDT, gdt)
        self.uc.reg_write(UC_X86_REG_GDTR, (0, GDT, len(gdt) - 1, 0))
        for r in (UC_X86_REG_DS, UC_X86_REG_ES, UC_X86_REG_SS, UC_X86_REG_FS, UC_X86_REG_GS):
            self.uc.reg_write(r, SEL_DATA)
        self.uc.reg_write(UC_X86_REG_CS, SEL_CODE)
        # the runtime's x87 control word (fldcw at AA045): 53-bit precision,
        # round to nearest, exceptions masked
        self.uc.reg_write(UC_X86_REG_FPCW, 0x127F)
        self.hooks = {}       # address -> fn(emu); fn returns to caller itself
        self.uc.hook_add(UC_HOOK_CODE, self._code, begin=RET_MAGIC, end=RET_MAGIC)
        self.uc.hook_add(UC_HOOK_MEM_INVALID, self._invalid)
        self.fault = None

    # memory
    def read(self, a, n):
        return bytes(self.uc.mem_read(a, n))

    def write(self, a, b):
        self.uc.mem_write(a, bytes(b))

    def u8(self, a):
        return self.read(a, 1)[0]

    def u16(self, a):
        return struct.unpack('<H', self.read(a, 2))[0]

    def u32(self, a):
        return struct.unpack('<I', self.read(a, 4))[0]

    def w8(self, a, v):
        self.write(a, bytes([v & 0xFF]))

    def w16(self, a, v):
        self.write(a, struct.pack('<H', v & 0xFFFF))

    def w32(self, a, v):
        self.write(a, struct.pack('<I', v & 0xFFFFFFFF))

    def reg(self, r):
        return self.uc.reg_read(REGS[r])

    def set_reg(self, r, v):
        self.uc.reg_write(REGS[r], v & 0xFFFFFFFF)

    # hooks: replace a routine by Python (stubs for I/O, video, etc.)
    def stub(self, addr, fn):
        """fn(emu) runs instead of the routine at addr, then the routine returns
        (plain ret; set emu.pop_args for ret N)."""
        if addr in self.hooks:
            self.hooks[addr] = fn
            return
        self.hooks[addr] = fn
        self.uc.hook_add(UC_HOOK_CODE, self._stub, begin=addr, end=addr)

    def record(self, addr, tag, log, regs=('eax', 'edx'), ret=None, pop=0, unless=None):
        """Stub addr: append "tag r1 r2 ..." (hex) to log; ret() gives EAX
        (and is logged after the registers) when the routine returns a value.
        unless(return address) true lets the real routine run instead (for
        calls from ported code that runs the routine itself)."""
        def fn(m):
            if unless is not None and unless(m.u32(m.reg('esp'))):
                return PASS
            parts = [tag] + ['%x' % m.reg(r) for r in regs]
            if ret is not None:
                v = ret()
                parts.append('%x' % (v & 0xFFFFFFFF))
                m.set_reg('eax', v)
            m.pop_args = pop
            log.append(' '.join(parts))
        self.stub(addr, fn)

    def stack_arg(self, i):
        """i-th stack argument (0-based) inside a stub: above the return address."""
        return self.u32(self.reg('esp') + 4 + 4 * i)

    def _stub(self, uc, addr, size, _):
        fn = self.hooks.get(addr)
        if fn is None:
            return
        self.pop_args = 0
        if fn(self) is PASS:
            return
        esp = self.reg('esp')
        ret = self.u32(esp)
        self.set_reg('esp', esp + 4 + self.pop_args)
        uc.reg_write(UC_X86_REG_EIP, ret)

    def _code(self, uc, addr, size, _):
        uc.emu_stop()

    def _invalid(self, uc, access, addr, size, value, _):
        self.fault = 'invalid access %x at eip %x' % (addr, uc.reg_read(UC_X86_REG_EIP))
        return False

    def call(self, addr, eax=0, edx=0, ebx=0, ecx=0, stack=(), budget=50_000_000, **regs):
        """Call a Watcom routine; returns EAX. Callee-saved registers come back
        in self.out for checks. Raises Hang on budget exhaustion, Fault on a
        bad access."""
        esp = STACK_TOP
        for v in reversed(stack):
            esp -= 4
            self.w32(esp, v)
        esp -= 4
        self.w32(esp, RET_MAGIC)
        for r, v in dict(eax=eax, edx=edx, ebx=ebx, ecx=ecx, esi=0, edi=0, ebp=0, **regs).items():
            self.set_reg(r, v)
        self.set_reg('esp', esp)
        self.uc.reg_write(UC_X86_REG_EFLAGS, 0x202)
        self.fault = None
        try:
            self.uc.emu_start(addr, RET_MAGIC, count=budget)
        except UcError as e:
            raise Fault(self.fault or str(e))
        eip = self.uc.reg_read(UC_X86_REG_EIP)
        if eip != RET_MAGIC:
            raise Hang('stopped at %x' % eip)
        self.out = {r: self.reg(r) for r in REGS}
        return self.out['eax']
