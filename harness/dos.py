"""DOS and DPMI for the emulator: enough of DOS/4G-style protected mode to
run FALL.EXE's Watcom start-up up to main() (10010), so routines that need
the C runtime (heap, file handles, stdio) run on an initialised machine.

Files: C:\\ (and D:\\, the CD) is the directory holding the install
(ESdagger), the current directory \\DAGGER as run.bat sets it; paths
resolve case-insensitively. Nothing is ever written there: created or
written files live in memory (self.files) for the run."""
import os
import struct
import sys

from unicorn import UC_HOOK_INTR
from unicorn.x86_const import UC_X86_REG_ES, UC_X86_REG_EFLAGS, UC_X86_REG_EIP

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import emu as emu_mod  # noqa: E402

from emu import PSP, ENV, SEL_CODE, SEL_PSP, SEL_ENV  # noqa: E402
DTA_DEFAULT = PSP + 0x80
CLOCK = (1996, 9, 1, 0, 12, 0, 0, 0)  # Sunday 1 September 1996, noon
MAIN = 0x10010
CF = 1


class DosFile:
    """An open file. Host files arrive as shared immutable bytes (see
    host_bytes) and are copied only when written: the BSAs are 20-30 MB
    and a generator opening them in hundreds of sessions, deep-copied by
    Snapshot, once used 3.9 GB."""
    def __init__(self, name, data, writable):
        self.name, self.pos, self.writable = name, 0, writable
        self.data = data if isinstance(data, bytes) else bytearray(data)

    def mutable(self):
        if isinstance(self.data, bytes):
            self.data = bytearray(self.data)
        return self.data


_HOST = {}


def host_bytes(path):
    """A host file's contents, read once per process (files under the game
    directory don't change while generators run)."""
    b = _HOST.get(path)
    if b is None:
        b = _HOST[path] = open(path, 'rb').read()
    return b


_DIRS = {}


def host_dir(path):
    """A host directory's entries, upper-case name -> (name, is a directory,
    size), the first of a name's spellings in listing order; None when it
    is no directory. Read once per process, like host_bytes (ARENA2 holds
    1400 files: listing it per search made the save round slow)."""
    if path not in _DIRS:
        try:
            names = os.listdir(path)
        except OSError:
            _DIRS[path] = None
        else:
            ent = {}
            for n in names:
                full = os.path.join(path, n)
                isdir = os.path.isdir(full)
                ent.setdefault(n.upper(), (n, isdir, 0 if isdir else os.path.getsize(full)))
            _DIRS[path] = ent
    return _DIRS[path]


CWD = 'DAGGER'
PROGRAM = 'C:\\DAGGER\\FALL.EXE'


class Dos:
    def __init__(self, e, game_dir, args=(), env=('PATH=C:\\',)):
        """game_dir: the install directory (ESdagger/DAGGER); C:\\ is its parent."""
        self.e = e
        self.root = os.path.dirname(os.path.realpath(game_dir))
        self.files = {}            # upper-case DOS path -> bytearray (written this run)
        self.deleted = set()       # keys of host files removed this run
        self.handles = {}
        self.log = []              # unhandled / notable services
        self.brk_top = emu_mod.MEM_TOP
        self.dta = DTA_DEFAULT
        self.searches = {}         # DTA address -> entries still to find
        # int 21h 2Ah/2Ch: year, month, day, weekday (0 Sunday), hour, minute,
        # second, hundredths; it stands still (src/dos.rs CLOCK)
        self.clock = list(CLOCK)
        uc = e.uc
        uc.reg_write(UC_X86_REG_ES, SEL_PSP)  # the extender's entry state
        tail = (' ' + ' '.join(args)).encode() if args else b''
        psp = bytearray(0x100)
        psp[0:2] = b'\xcd\x20'
        struct.pack_into('<H', psp, 0x2C, SEL_ENV)
        psp[0x80] = len(tail)
        psp[0x81:0x81 + len(tail)] = tail
        psp[0x81 + len(tail)] = 0x0D
        e.write(PSP, psp)
        envb = b''.join(s.encode() + b'\0' for s in env) + b'\0' + b'\x01\x00' + PROGRAM.encode() + b'\0'
        e.write(ENV, envb)
        for h in range(5):   # stdin, stdout, stderr, aux, prn
            self.handles[h] = DosFile('CON', b'', True)
        uc.hook_add(UC_HOOK_INTR, self._intr)

    # --- paths
    def resolve(self, dos_path):
        """Case-insensitive host path for a DOS path, or None."""
        cur = self.root
        for part in self.key(dos_path).split('\\'):
            if not part:
                continue
            ent = host_dir(cur)
            hit = ent and ent.get(part.upper())
            if not hit:
                return None
            cur = os.path.join(cur, hit[0])
        return cur

    def key(self, dos_path):
        """Absolute upper-case path from C:\\ without the drive."""
        p = dos_path.replace('/', '\\').upper()
        if len(p) > 1 and p[1] == ':':
            p = p[2:]
        elif not p.startswith('\\'):
            p = CWD + '\\' + p
        out = []
        for part in p.split('\\'):
            if part == '..':
                if out:
                    out.pop()
            elif part and part != '.':
                out.append(part)
        return '\\'.join(out)

    def cstr(self, a):
        out = bytearray()
        while True:
            b = self.e.u8(a)
            if b == 0:
                return out.decode('latin-1')
            out.append(b)
            a += 1

    # --- interrupts
    def _ret(self, ok, eax=None):
        uc = self.e.uc
        fl = uc.reg_read(UC_X86_REG_EFLAGS)
        uc.reg_write(UC_X86_REG_EFLAGS, (fl & ~CF) if ok else (fl | CF))
        if eax is not None:
            self.e.set_reg('eax', eax)

    def _intr(self, uc, intno, _):
        e = self.e
        eax = e.reg('eax')
        ah, al = (eax >> 8) & 0xFF, eax & 0xFF
        if intno == 0x21:
            self._int21(ah, al, eax)
        elif intno == 0x31:
            self._int31(eax & 0xFFFF)
        elif intno == 0x10:
            pass                    # video BIOS: nothing to show
        elif intno == 0x33:
            e.set_reg('eax', eax & 0xFFFF0000)  # no mouse
        elif intno == 0:
            pass                    # divide error: emu.Emu's handler
        else:
            self.log.append('int %x ax=%x' % (intno, eax & 0xFFFF))

    def _int21(self, ah, al, eax):
        e = self.e
        edx, ebx, ecx = e.reg('edx'), e.reg('ebx'), e.reg('ecx')
        # a handle is BX alone: DOS (and DOS/4G's int 21h) reads no more of
        # EBX, and the VID player's own calls leave junk in its upper half
        bx = ebx & 0xFFFF
        if ah == 0x30:              # DOS version 6.22; ebx untouched (not Phar Lap)
            e.set_reg('eax', 0x1606)
        elif eax & 0xFFFF == 0xFF00:  # DOS/4G present
            e.set_reg('eax', (eax & 0xFFFF0000) | 0x0001)
        elif ah == 0x4A:            # resize block
            self._ret(True)
        elif ah == 0x19:            # current drive C:
            e.set_reg('eax', (eax & ~0xFF) | 2)
        elif ah == 0x0E:
            e.set_reg('eax', (eax & ~0xFF) | 26)
        elif ah == 0x47:            # cwd (no drive, no leading backslash)
            e.write(e.reg('esi'), CWD.encode() + b'\0')
            self._ret(True)
        elif ah == 0x1A:
            self.dta = edx
        elif ah == 0x2F:
            e.set_reg('ebx', self.dta)
        elif ah == 0x2A:            # date (self.clock; default 1996-09-01, a Sunday)
            y, mo, dd, wd = self.clock[:4]
            e.set_reg('ecx', y)
            e.set_reg('edx', (mo << 8) | dd)
            e.set_reg('eax', (eax & ~0xFF) | wd)
        elif ah == 0x2C:            # time (self.clock; default 12:00:00.00)
            h, mi, sec, cs = self.clock[4:]
            e.set_reg('ecx', (h << 8) | mi)
            e.set_reg('edx', (sec << 8) | cs)
        elif ah == 0x25 or ah == 0x35:  # set/get vector: ignore
            if ah == 0x35:
                e.set_reg('ebx', 0)
        elif ah == 0x44:            # ioctl
            if al == 0 and bx in self.handles:
                dev = 0x80D3 if bx < 5 else 0x0002
                e.set_reg('edx', dev)
                self._ret(True)
            else:
                self._ret(False, 1)
        elif ah in (0x3C, 0x3D, 0x5B):
            self._open(self.cstr(edx), create=ah != 0x3D, mode=al)
        elif ah == 0x3E:
            ok = self.handles.pop(bx, None) is not None
            self._ret(ok, None if ok else 6)
        elif ah == 0x3F:
            f = self.handles.get(bx)
            if f is None:
                return self._ret(False, 6)
            b = f.data[f.pos:f.pos + ecx]
            e.write(edx, b)
            f.pos += len(b)
            self._ret(True, len(b))
        elif ah == 0x40:
            f = self.handles.get(bx)
            if f is None:
                return self._ret(False, 6)
            b = e.read(edx, ecx)
            if f.name != 'CON':
                data = f.mutable()
                if ecx == 0:
                    del data[f.pos:]
                else:
                    data[f.pos:f.pos + len(b)] = b
                    f.pos += len(b)
                self.files[f.name] = data
            self._ret(True, ecx)
        elif ah == 0x42:
            f = self.handles.get(bx)
            if f is None:
                return self._ret(False, 6)
            if al > 2:
                # DOS: an unknown origin is error 1 (invalid function);
                # XnGine's seek helper C0DE7 sets only AH, and XnGine's
                # init reaches it with AL 1Ch
                return self._ret(False, 1)
            off = ((ecx & 0xFFFF) << 16) | (edx & 0xFFFF)
            off = off - (1 << 32) if off & 0x80000000 else off
            base = [0, f.pos, len(f.data)][al]
            f.pos = max(0, base + off)
            e.set_reg('edx', f.pos >> 16)
            self._ret(True, f.pos & 0xFFFF)
        elif ah == 0x41:
            path = self.cstr(edx)
            k = self.key(path)
            on_host = self.resolve(path) is not None and k not in self.deleted
            ok = self.files.pop(k, None) is not None or on_host
            if on_host:
                self.deleted.add(k)
            self._ret(ok, None if ok else 2)
        elif ah == 0x43:            # attributes
            path = self.cstr(edx)
            k = self.key(path)
            ok = k in self.files or (self.resolve(path) is not None and k not in self.deleted)
            if ok and os.path.isdir(self.resolve(path) or ''):
                e.set_reg('ecx', 0x10)
            elif ok:
                e.set_reg('ecx', 0x20)
            self._ret(ok, None if ok else 2)
        elif ah == 0x4E:            # find first (CX attributes; DTA gets the entry)
            self._find_first(self.cstr(edx), ecx & 0xFFFF)
        elif ah == 0x4F:            # find next, from the DTA's search
            self._find_next()
        elif ah == 0x4C:
            self.log.append('exit %d' % al)
            e.uc.emu_stop()
        else:
            self.log.append('int21 ah=%x al=%x' % (ah, al))
            self._ret(False, 1)

    # Directory searches. The model's order: '.' and '..' (below the root),
    # then the entries by upper-case name; names upper case; attributes 10h
    # (directory) or 20h; a fixed time and date. The search state is kept
    # per DTA address; the DTA's reserved bytes are zeroed. Files written
    # this run show in their directory; host files removed this run don't.
    def listing(self, dos_dir):
        host = self.resolve(dos_dir)
        if host is None or not os.path.isdir(host):
            return None
        k = self.key(dos_dir)
        out = [] if not k else [('.', 0x10, 0), ('..', 0x10, 0)]
        found = {}
        for up, (_, isdir, size) in host_dir(host).items():
            if (k + '\\' + up if k else up) in self.deleted:
                continue
            found[up] = (0x10 if isdir else 0x20, size)
        for fk, data in self.files.items():
            parent, _, base = fk.rpartition('\\')
            if parent == k:
                found[base] = (0x20, len(data))
        for name in sorted(found):
            out.append((name,) + found[name])
        return out

    @staticmethod
    def match(pattern, name):
        """DOS wildcards over the 8.3 halves: '*' fills, '?' any one."""
        def halves(s):
            if s in ('.', '..'):
                return s, ''
            b, _, x = s.partition('.')
            return b, x
        def fit(p, s, n):
            p = (p.split('*')[0] + '?' * n)[:n] if '*' in p else p.ljust(n)
            s = s.ljust(n)
            return all(a == '?' or a == b for a, b in zip(p, s))
        pb, px = halves(pattern.upper())
        nb, nx = halves(name)
        return fit(pb, nb, 8) and fit(px, nx, 3)

    def _find_first(self, path, attr):
        p = path.replace('/', '\\')
        cut = p.rfind('\\')
        if cut >= 0:
            dos_dir, pattern = p[:cut + 1], p[cut + 1:]
        elif len(p) > 1 and p[1] == ':':
            dos_dir, pattern = p[:2], p[2:]
        else:
            dos_dir, pattern = '.', p
        entries = self.listing(dos_dir)
        if entries is None:
            return self._ret(False, 3)
        hits = [x for x in entries if self.match(pattern, x[0]) and (x[1] != 0x10 or attr & 0x10)]
        if not hits:
            return self._ret(False, 2)
        self.searches[self.dta] = hits
        self._found(hits.pop(0))

    def _find_next(self):
        hits = self.searches.get(self.dta)
        if not hits:
            return self._ret(False, 0x12)
        self._found(hits.pop(0))

    def _found(self, entry):
        name, attr, size = entry
        dta = bytearray(0x2B)
        dta[0x15] = attr
        struct.pack_into('<HHI', dta, 0x16, 12 << 11, (16 << 9) | (9 << 5) | 1, size)
        dta[0x1E:0x1E + min(len(name), 12)] = name.encode()[:12]
        self.e.write(self.dta, dta)
        self._ret(True, 0)

    def _open(self, path, create, mode):
        e = self.e
        k = self.key(path)
        if create:
            data = b''
            self.files[k] = bytearray()
        elif k in self.files:
            data = self.files[k]
        elif k in self.deleted:
            return self._ret(False, 2)
        else:
            host = self.resolve(path)
            if host is None or os.path.isdir(host):
                return self._ret(False, 2)
            data = host_bytes(host)
        h = 5
        while h in self.handles:
            h += 1
        self.handles[h] = DosFile(k, data, create or (mode & 3) != 0)
        if create:
            self.handles[h].data = self.files[k]
        self._ret(True, h)

    def _int31(self, ax):
        e = self.e
        if ax == 0x0006:            # segment base: flat 0
            e.set_reg('ecx', 0)
            e.set_reg('edx', 0)
            self._ret(True)
        elif ax == 0x0501:          # allocate: grows down from the top of our arena
            size = ((e.reg('ebx') & 0xFFFF) << 16) | (e.reg('ecx') & 0xFFFF)
            a = self.alloc(size)
            if a is None:
                return self._ret(False, 0x8013)
            e.set_reg('ebx', a >> 16)
            e.set_reg('ecx', a & 0xFFFF)
            e.set_reg('esi', a >> 16)
            e.set_reg('edi', a & 0xFFFF)
            self._ret(True)
        elif ax in (0x0202, 0x0204):  # get exception/interrupt vector
            e.set_reg('ecx', SEL_CODE)
            e.set_reg('edx', 0)
            self._ret(True)
        elif ax in (0x0502, 0x0600, 0x0601, 0x0507, 0x0703, 0x0702, 0x0203, 0x0205):
            self._ret(True)
        elif ax == 0x0500:          # free memory info
            info = struct.pack('<12I', *([0x01000000] + [0x1000] * 11))
            e.write(e.reg('edi'), info)
            self._ret(True)
        elif ax == 0x0400:
            e.set_reg('eax', 0x005A)
            e.set_reg('ebx', 0x0003)
            e.set_reg('ecx', 0x04)
            e.set_reg('edx', 0x0870)
            self._ret(True)
        else:
            self.log.append('int31 ax=%x' % ax)
            self._ret(False, 0x8001)

    def alloc(self, size):
        """DPMI blocks come from the arena at 1000000h (mapped by emu)."""
        top = getattr(self, 'arena', None)
        if top is None:
            self.arena = top = 0x01000000
        a = (top + 0xFFF) & ~0xFFF
        if a + size > 0x02000000:
            return None
        self.arena = a + size
        return a


def boot(exe, game_dir, args=(), env=('PATH=C:\\',), budget=200_000_000):
    """An Emu with the C runtime initialised: stopped at main()'s first
    instruction. Returns (emu, dos, argc, argv)."""
    e = emu_mod.Emu(exe)
    d = Dos(e, game_dir, args, env)
    le = e.le
    h = le.raw[le.hdr:]
    esp_obj, esp = struct.unpack_from('<II', h, 0x20)
    e.set_reg('esp', le.obj_at(esp_obj).base + esp)
    stop = e.uc.hook_add(emu_mod.UC_HOOK_CODE, lambda uc, a, s, _: uc.emu_stop(), begin=MAIN, end=MAIN)
    try:
        e.uc.emu_start(le.entry, 0xFFFFFFFF, count=budget)
    except emu_mod.UcError as err:
        raise emu_mod.Fault('%s at %x; dos log %s' % (err, e.uc.reg_read(UC_X86_REG_EIP), d.log))
    eip = e.uc.reg_read(UC_X86_REG_EIP)
    if eip != MAIN:
        raise emu_mod.Hang('boot stopped at %x; dos log %s' % (eip, d.log))
    e.uc.hook_del(stop)
    return e, d, e.reg('eax'), e.reg('edx')


if __name__ == '__main__':
    e, d, argc, argv = boot(sys.argv[1], sys.argv[2], sys.argv[3:])
    print('main(%d, %x); dos log: %s' % (argc, argv, d.log))
    for i in range(argc):
        print(' argv[%d] = %r' % (i, d.cstr(e.u32(argv + 4 * i))))


class Snapshot:
    """A booted machine's state, to restore before each case instead of
    booting again: the image's objects (C runtime and game data live in
    them), the used DPMI arena, the stack/GDT/PSP/environment page, the
    CPU context and the DOS model (handles, written files, DTA, arena top),
    and low memory (0..10000h).
    Memory a case writes outside these (its own buffers) is the case's to
    reset."""
    # low memory too: writes through a null pointer land there, and a case
    # must not read what an earlier case's null pointer left (tavern's
    # unset record at 0, read back as a stay's end by a later case)
    RANGES = [(0, 0x10000), (0x10000, 0x1B6000 - 0x10000), (0x3E0000, 0x20000)]

    def __init__(self, e, d):
        import copy
        self.e, self.d = e, d
        self.top = getattr(d, 'arena', None)
        ranges = list(self.RANGES)
        if self.top:
            ranges.append((0x1000000, self.top - 0x1000000))
        self.mem = [(a, e.read(a, n)) for a, n in ranges]
        # LEAKCHECK=1 (a diagnostic): also put back every byte outside the
        # ranges above, so no case can see what an earlier case left there
        self.leak = bool(os.environ.get('LEAKCHECK'))
        self.full = None  # taken at the first restore: setup after the snapshot stays
        self.ctx = e.uc.context_save()
        self.dos = copy.deepcopy({k: v for k, v in vars(d).items() if k != 'e'})

    def restore(self, case=True):
        """`case=False`: a restore inside a case (a save, then the load from a
        fresh session) - LEAKCHECK then leaves the gaps alone, the case's own."""
        import copy
        e, d = self.e, self.d
        top = getattr(d, 'arena', None)
        if top and self.top and top > self.top:
            e.write(self.top, bytes(top - self.top))  # arena grown since
        elif top and not self.top:
            e.write(0x1000000, bytes(top - 0x1000000))
        # only the pages that changed: writing a page that holds code makes
        # unicorn throw its translations away, and re-translating every
        # case (each instruction checked against the division hooks) made
        # snapshot-restoring generators 20x slower
        for a, b in self.mem:
            cur = e.read(a, len(b))
            if cur == b:
                continue
            for p in range(0, len(b), 0x1000):
                if cur[p:p + 0x1000] != b[p:p + 0x1000]:
                    e.write(a + p, b[p:p + 0x1000])
        if self.leak and self.full is None:
            self.full = bytes(e.ram)
        elif self.full is not None and case:
            # the gaps between the ranges restored above, as they stood
            # before the first case
            ram, full = e.ram, self.full
            kept = [(a, a + len(b)) for a, b in self.mem]
            for p in range(0, len(full), 0x2000):
                if any(lo <= p < hi for lo, hi in kept):
                    continue
                if ram[p:p + 0x2000] != full[p:p + 0x2000]:
                    ram[p:p + 0x2000] = full[p:p + 0x2000]
                    e.dropped(p, 0x2000)
        e.uc.context_restore(self.ctx)
        for k, v in copy.deepcopy(self.dos).items():
            setattr(d, k, v)
