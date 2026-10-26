"""Run FALL.EXE routines under unicorn in flat 32-bit mode.

The LE objects sit at their preferred bases (code 10000h, data C0000h,
DGROUP 170000h), exactly where the port's Machine puts them, so addresses in
vectors mean the same thing on both sides.

Calls use Watcom's register convention: arguments in EAX, EDX, EBX, ECX,
the rest pushed right to left; the callee pops stack arguments."""
import ctypes
import os
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_HOOK_MEM_INVALID
from unicorn.unicorn_const import UC_CTL_IO_WRITE, UC_CTL_TB_REMOVE_CACHE
from unicorn.x86_const import (UC_X86_REG_GDTR, UC_X86_REG_CS, UC_X86_REG_DS, UC_X86_REG_ES,
                               UC_X86_REG_SS, UC_X86_REG_FS, UC_X86_REG_GS, UC_X86_REG_FPCW, UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX,
                               UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP,
                               UC_X86_REG_EIP, UC_X86_REG_EFLAGS)

sys.path.insert(0, os.path.dirname(__file__))
import le  # noqa: E402
import stubhook  # noqa: E402
import hangprobe  # noqa: E402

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


class Division:
    """A div/idiv instruction: its raw bytes and how to read its divisor."""

    def __init__(self, ins):
        from capstone import x86
        self.raw = bytes(ins.bytes)
        self.signed = ins.mnemonic == 'idiv'
        op = ins.operands[0]
        self.width = op.size
        self.reg = self.base = self.index = None
        self.scale, self.disp = 1, 0
        regs = {x86.X86_REG_EAX: UC_X86_REG_EAX, x86.X86_REG_EBX: UC_X86_REG_EBX,
                x86.X86_REG_ECX: UC_X86_REG_ECX, x86.X86_REG_EDX: UC_X86_REG_EDX,
                x86.X86_REG_ESI: UC_X86_REG_ESI, x86.X86_REG_EDI: UC_X86_REG_EDI,
                x86.X86_REG_EBP: UC_X86_REG_EBP, x86.X86_REG_ESP: UC_X86_REG_ESP}
        if op.type == x86.X86_OP_REG:
            from unicorn import x86_const
            self.reg = getattr(x86_const, 'UC_X86_REG_' + ins.reg_name(op.reg).upper())
        else:
            self.base = regs.get(op.mem.base) if op.mem.base else None
            self.index = regs.get(op.mem.index) if op.mem.index else None
            self.scale, self.disp = op.mem.scale, op.mem.disp


_SITES = {}


def division_sites(image):
    """Every div/idiv in the functions Ghidra found (re/decomp/functions.tsv),
    computed once per process, and cached on disk (harness/__pycache__,
    keyed by functions.tsv and the image's bytes): disassembling every
    function took about 4 s at each generator's start."""
    if not _SITES:
        import hashlib
        import pickle
        path = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 're', 'decomp', 'functions.tsv')
        h = hashlib.sha1(open(path, 'rb').read())
        h.update(b'gaps')       # the gap sweep below (a different list than before it)
        for o in image.objs:
            h.update(b'%x' % o.base)
            h.update(bytes(o.data))
        cache = os.path.join(os.path.dirname(os.path.abspath(__file__)), '__pycache__',
                             'divsites-%s.pickle' % h.hexdigest()[:16])
        try:
            with open(cache, 'rb') as f:
                for addr, fields in pickle.load(f):
                    site = Division.__new__(Division)
                    site.__dict__.update(fields)
                    _SITES[addr] = site
            return list(_SITES)
        except (OSError, EOFError, pickle.UnpicklingError):
            _SITES.clear()
        _scan_divisions(image, path)
        try:
            os.makedirs(os.path.dirname(cache), exist_ok=True)
            tmp = cache + '.%d' % os.getpid()
            with open(tmp, 'wb') as f:
                pickle.dump([(a, vars(s)) for a, s in _SITES.items()], f)
            os.replace(tmp, cache)
        except OSError:
            pass
    return list(_SITES)


def _scan_divisions(image, path):
    """The functions' divisions, and those in the gaps between listed
    functions: Ghidra missed some code (XnGine's clipper plane routines
    158864/1588F0, matrix helpers 1376FB..137804, renderer pieces), and a
    division there with no hook stalls unicorn on #DE. A gap holding data
    can decode to a stray "div", but its hook only acts if execution
    reaches that very address - and code that really starts there decodes
    the same way."""
    import capstone
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
    md.detail = True
    fns = []
    for line in open(path):
        a, n, _ = line.split('\t')
        fns.append((int(a, 16), int(n)))
    fns.sort()
    spans = list(fns)
    for (a, n), (b, _) in zip(fns, fns[1:]):
        if a + n < b:
            spans.append((a + n, b - a - n))
    for f, n in spans:
        o = [o for o in image.objs if o.base <= f < o.base + len(o.data)]
        if not o:
            continue
        o = o[0]
        n = min(n, o.base + len(o.data) - f)
        for ins in md.disasm(bytes(o.data[f - o.base:f - o.base + n]), f):
            if ins.mnemonic in ('div', 'idiv'):
                _SITES.setdefault(ins.address, Division(ins))


RAND = 0x9dc25
SRAND = 0x9dc49
RAND_SEED = 0x1889f0


# a stub's answer meaning "run the real routine this time"
PASS = object()


class Hang(Exception):
    pass


class Bound(Exception):
    """The run stopped where the port bounds an endless loop (bound.py)."""


class Fault(Exception):
    pass


class GameExit(Exception):
    """The game ended (the fatal error box 50069 exits with code 10)."""
    pass



class Emu:
    def __init__(self, exe):
        self.le = le.LE(exe)
        self.uc = Uc(UC_ARCH_X86, UC_MODE_32)
        # the guest memory is a host mapping we own (zeroed, page-aligned),
        # so native helpers (fastobj.py) can read and write it directly;
        # unicorn runs on it exactly as on its own allocation
        import mmap
        self.ram = mmap.mmap(-1, MEM_TOP)
        self.ram_base = ctypes.addressof(ctypes.c_char.from_buffer(self.ram))
        self.uc.mem_map_ptr(0, MEM_TOP, 7, self.ram_base)
        # the libunicorn calls behind read/write/reg/set_reg, made directly:
        # the binding's per-call register class lookup and buffer copies
        # were most of a stub's cost
        from unicorn.unicorn_py3.unicorn import uclib
        self._lib, self._uch, self._r32 = uclib, self.uc._uch, ctypes.c_uint32()
        # uc_ctl(UC_CTL_TB_REMOVE_CACHE, lo, hi) for write(): see there
        self._drop = UC_CTL_IO_WRITE << 30 | 2 << 26 | UC_CTL_TB_REMOVE_CACHE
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
        # stubs and RET_MAGIC through one native hook (stubhook.py: a code
        # hook per stub made every instruction check them all)
        self._stubhook = stubhook.install(self, self._stub, RET_MAGIC)
        if self._stubhook is None:
            self.uc.hook_add(UC_HOOK_CODE, self._code, begin=RET_MAGIC, end=RET_MAGIC)
        else:
            # native logging stubs' lines reach their logs when any run ends
            # (generators call uc.emu_start themselves too)
            start, flush = self.uc.emu_start, self._stubhook.flush

            def emu_start(*args, **kw):
                try:
                    return start(*args, **kw)
                finally:
                    flush()
            self.uc.emu_start = emu_start
        self.uc.hook_add(UC_HOOK_MEM_INVALID, self._invalid)
        self.fault = None
        self.exited = None
        self.bounded = None
        self.bound_resets = []
        self._divide_errors = 0
        division_sites(self.le)
        import divhook
        if not divhook.install(self, _SITES):  # no C compiler: slow per-site hooks
            for a in _SITES:
                self.uc.hook_add(UC_HOOK_CODE, self._division, begin=a, end=a)

    def close(self):
        """Free the unicorn instance now (its memory and translation cache,
        about 1 GB of address space) rather than whenever the garbage
        collector gets to the Emu's reference cycles (its hooks refer back
        to it): gen_boot, booting a machine per case, held hundreds of MB.
        The Emu is unusable afterwards."""
        import gc
        uc = self.__dict__.pop('uc', None)
        if uc is not None:
            uc._Uc__finalizer()
        self.hooks = {}
        self._stubhook = None
        self.__dict__.pop('_divhook', None)
        # the hook callbacks' closures refer back to the Uc and this Emu
        # (and the Dos): collect those cycles now
        del uc
        gc.collect()
        # the guest memory, once unicorn no longer runs on it
        ram = self.__dict__.pop('ram', None)
        if ram is not None:
            ram.close()

    @property
    def divide_errors(self):
        """Divisions the divide-error handler has stepped over."""
        native = getattr(self, '_divhook', None)
        return native[0].count if native else self._divide_errors

    def _division(self, uc, addr, size, _):
        """The game's divide-error handler (XnGine 149FC8, installed by
        149F4C during main's init), applied before a div/idiv that would
        raise #DE (zero divisor, or a quotient too big): it skips the
        instruction by the byte after its opcode, as the handler decodes
        it - 6 bytes for 35h, 3Dh and B0h..BFh but B4h/BCh, 3 bytes for
        70h..7Fh but 74h/7Ch, else 2 (so SIB forms and prefixed divisions
        resume mid-instruction, as in the game) - with EAX = EDX = 0.
        (Unicorn cannot take the exception itself: its interrupt hook sees
        the next EIP, and a second #DE becomes a double fault, then a
        triple fault that stops the emulator.)"""
        site = _SITES[addr]
        if not self._would_fault(site):
            return
        modrm = site.raw[1]
        if modrm in (0x35, 0x3D) or (0xB0 <= modrm <= 0xBF and modrm not in (0xB4, 0xBC)):
            skip = 6
        elif 0x70 <= modrm <= 0x7F and modrm not in (0x74, 0x7C):
            skip = 3
        else:
            skip = 2
        uc.reg_write(UC_X86_REG_EAX, 0)
        uc.reg_write(UC_X86_REG_EDX, 0)
        uc.reg_write(UC_X86_REG_EIP, addr + skip)
        self._divide_errors += 1

    def _operand(self, site):
        if site.reg is not None:
            v = self.uc.reg_read(site.reg)
        else:
            a = site.disp
            if site.base is not None:
                a += self.uc.reg_read(site.base)
            if site.index is not None:
                a += self.uc.reg_read(site.index) * site.scale
            v = int.from_bytes(self.read(a & 0xFFFFFFFF, site.width), 'little')
        return v & ((1 << (8 * site.width)) - 1)

    def _would_fault(self, site):
        d = self._operand(site)
        if d == 0:
            return True
        w = site.width
        eax, edx = self.reg('eax'), self.reg('edx')
        if w == 4:
            n = (edx << 32) | eax
        elif w == 2:
            n = ((edx & 0xFFFF) << 16) | (eax & 0xFFFF)
        else:
            n = eax & 0xFFFF
        bits = 8 * w
        if site.signed:
            if n >> (2 * bits - 1):
                n -= 1 << (2 * bits)
            if d >> (bits - 1):
                d -= 1 << bits
            q = abs(n) // abs(d) * (1 if (n < 0) == (d < 0) else -1)
            return not -(1 << (bits - 1)) <= q < (1 << (bits - 1))
        return n // d >= (1 << bits)

    # memory
    def read(self, a, n):
        buf = ctypes.create_string_buffer(n)
        status = self._lib.uc_mem_read(self._uch, a, buf, n)
        if status:
            raise UcError(status, a, n)
        return buf.raw

    def write(self, a, b):
        if not isinstance(b, bytes):
            b = bytes(b)
        status = self._lib.uc_mem_write(self._uch, a, b, len(b))
        if status:
            raise UcError(status, a, len(b))
        self.dropped(a, len(b))

    def dropped(self, a, n):
        """Drop the translations covering a..a+n, after a host write there
        (write() does it; a write straight into self.ram must call it). A
        guest store to translated code drops them itself (QEMU's precise
        self-modifying-code handling); a host write doesn't, and the next
        run would execute the old bytes (docs/HARNESS.md, "Self-modifying
        code")."""
        self._lib.uc_ctl(self._uch, self._drop, ctypes.c_uint64(a), ctypes.c_uint64(a + n))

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
        status = self._lib.uc_reg_read(self._uch, REGS[r], ctypes.byref(self._r32))
        if status:
            raise UcError(status, REGS[r])
        return self._r32.value

    def set_reg(self, r, v):
        self._set(REGS[r], v)

    def _set(self, regid, v):
        status = self._lib.uc_reg_write(self._uch, regid, ctypes.byref(ctypes.c_uint32(v & 0xFFFFFFFF)))
        if status:
            raise UcError(status, regid)

    def flush_logs(self):
        """Put native logging stubs' buffered lines on their logs: a raw
        code hook that appends to a log itself must call this first, or its
        line lands before calls that came earlier."""
        if self._stubhook is not None:
            self._stubhook.flush()

    def begin_bound(self):
        """A run starts: no bound reached, no bounded loop active."""
        self.bounded = None
        for r in self.bound_resets:
            r()

    # hooks: replace a routine by Python (stubs for I/O, video, etc.)
    def stub(self, addr, fn):
        """fn(emu) runs instead of the routine at addr, then the routine returns
        (plain ret; set emu.pop_args for ret N)."""
        if addr in self.hooks:
            self.hooks[addr] = fn
            if self._stubhook is not None and 0 <= addr < stubhook.LIMIT:
                self._stubhook.python(addr)   # (a native logging stub before)
            return
        self.hooks[addr] = fn
        if self._stubhook is None or not self._stubhook.python(addr):
            self.uc.hook_add(UC_HOOK_CODE, self._stub, begin=addr, end=addr)

    def record(self, addr, tag, log, regs=('eax', 'edx'), ret=None, pop=0, unless=None, set_eax=None):
        """Stub addr: append "tag r1 r2 ..." (hex) to log; ret() gives EAX
        (and is logged after the registers) when the routine returns a value.
        set_eax: a constant EAX on return, not logged (native as well).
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
            elif set_eax is not None:
                m.set_reg('eax', set_eax)
            m.pop_args = pop
            log.append(' '.join(parts))
        if ret is None and unless is None and self._stubhook is not None and \
                self._stubhook.log(addr, log, tag, [REGS[r] for r in regs], pop, eax=set_eax):
            self.hooks[addr] = fn      # (looked up by some generators; runs natively)
            return
        self.stub(addr, fn)

    def log_stub(self, addr, log, regs=()):
        """Stub addr: append "addr r1 r2 ..." (hex) to log and return (the
        time stubs' form, harness/timestubs.py)."""
        self.record(addr, '%x' % addr, log, regs=regs)

    def fatal_box(self, tag, log, regs=('eax',)):
        """Stub 50069, the fatal error box: log "tag msg" like record(), clear
        [187CAD], and unless an error is already being reported ([1962AA]
        set) end the run: call() then raises GameExit (the original exits
        the game with code 10; nothing after the box runs)."""
        def fn(m):
            log.append(' '.join([tag] + ['%x' % m.reg(r) for r in regs]))
            m.w32(0x187CAD, 0)
            if m.u8(0x1962AA) == 0:
                m.exited = 10
                m.uc.emu_stop()
        self.stub(0x50069, fn)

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
        self._set(UC_X86_REG_EIP, ret)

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
        self.exited = None
        self.begin_bound()
        try:
            self.uc.emu_start(addr, RET_MAGIC, count=budget)
        except UcError as e:
            raise Fault(self.fault or str(e))
        if self.exited is not None:
            raise GameExit(self.exited)
        if self.bounded is not None:
            raise Bound(self.bounded)
        eip = self.uc.reg_read(UC_X86_REG_EIP)
        if eip != RET_MAGIC:
            if hangprobe.ON:
                hangprobe.probe(self, RET_MAGIC, 'call %x' % addr)
            raise Hang('stopped at %x' % eip)
        self.out = {r: self.reg(r) for r in REGS}
        return self.out['eax']
