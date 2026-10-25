"""One native code hook in place of a Python hook per stub address, and
native logging stubs.

Unicorn calls every UC_HOOK_CODE hook in its list for every instruction
while emu_start counts a budget (the count is itself a code hook over
all addresses), checking each hook's address range in turn; a generator
with forty stubs paid forty range checks per instruction executed. This
hook is registered once per Emu: bitmaps over the low 4 MB mark the
stubbed addresses (and RET_MAGIC, where it stops the emulator itself).

A Python stub's address calls back into Python (emu.Emu._stub, wrapped
by the binding's own uccallback so an exception in a stub stops the run
and is re-raised by emu_start as before). A logging stub (emu.record
without an answer, the time stubs) never leaves C: it appends its spec
number and the registers it logs to a buffer, pops its return address
(and stack arguments) and returns, as Emu._stub does; Python turns the
entries into the same "tag r1 r2" lines (flush), in order, before any
Python stub runs, when the buffer fills and when a call ends. A
generator spent most of its time in these callbacks (time passing logs a
dozen calls a minute).

Compiled once with cc into harness/__pycache__ like divhook.py; install()
returns None when no C compiler is available, and emu.py keeps a Python
hook per stub."""
import ctypes
import hashlib
import os
import subprocess

from unicorn.x86_const import UC_X86_REG_EAX

LIMIT =0x400000   # stubs and RET_MAGIC lie below this (code ends at 1B6000h)
CAP = 4096         # log entries buffered before a flush

SRC = r'''
#include <stdint.h>
typedef void (*code_cb)(void *uc, uint64_t addr, uint32_t size, void *user);
typedef int (*stop_fn)(void *uc);
typedef int (*reg_rw)(void *uc, int regid, void *value);
typedef int (*mem_rd)(void *uc, uint64_t addr, void *bytes, uint64_t size);
struct dlog { uint32_t h; uint32_t count; };
struct spec { uint32_t addr; int32_t nregs; int32_t regs[4]; uint32_t pop;
              struct dlog *dl; const char *tag; int32_t seteax; uint32_t eaxval; };
struct ent { uint32_t spec; uint32_t v[4]; };
struct disp {
    const uint8_t *py_bits, *log_bits; uint64_t ret_magic; code_cb py, flush; stop_fn stop;
    reg_rw rr, rw; mem_rd mr; int32_t esp, eip;
    const struct spec *specs; uint32_t nspecs; struct ent *ents; uint32_t nents, cap;
};

static void hash(struct dlog *l, const char *p, uint32_t n) {
    uint32_t h = l->h;
    while (n--) h = (h ^ (uint8_t)*p++) * 0x01000193u;
    l->h = h;
}

/* One line "tag r1 r2 .." onto a digest log (its lines joined by \n). */
void dlog_add(struct dlog *l, const char *p, uint32_t n) {
    if (l->count++) hash(l, "\n", 1);
    hash(l, p, n);
}

static void dlog_line(struct dlog *l, const char *tag, const uint32_t *v, int n) {
    char buf[64], *o = buf;
    for (const char *t = tag; *t; ) *o++ = *t++;
    for (int i = 0; i < n; i++) {
        char d[8];
        int k = 0;
        uint32_t x = v[i];
        do { d[k++] = "0123456789abcdef"[x & 15]; x >>= 4; } while (x);
        *o++ = ' ';
        while (k) *o++ = d[--k];
    }
    dlog_add(l, buf, (uint32_t)(o - buf));
}

static int find(const struct disp *d, uint32_t addr) {
    uint32_t lo = 0, hi = d->nspecs;
    while (lo < hi) {
        uint32_t mid = (lo + hi) / 2;
        if (d->specs[mid].addr < addr) lo = mid + 1; else hi = mid;
    }
    return lo < d->nspecs && d->specs[lo].addr == addr ? (int)lo : -1;
}

void dispatch(void *uc, uint64_t addr, uint32_t size, struct disp *d) {
    if (addr >= ''' + hex(LIMIT) + r''') return;
    uint32_t byte = (uint32_t)(addr >> 3), bit = 1u << (addr & 7);
    if (d->log_bits[byte] & bit) {
        int k = find(d, (uint32_t)addr);
        if (k >= 0) {
            const struct spec *s = &d->specs[k];
            uint32_t vals[4];
            for (int i = 0; i < s->nregs; i++) {
                uint64_t v = 0;
                d->rr(uc, s->regs[i], &v);
                vals[i] = (uint32_t)v;
            }
            if (s->dl) {
                dlog_line(s->dl, s->tag, vals, s->nregs);
            } else {
                if (d->nents == d->cap) d->flush(uc, 0, 0, 0);
                struct ent *e = &d->ents[d->nents++];
                e->spec = (uint32_t)k;
                for (int i = 0; i < s->nregs; i++) e->v[i] = vals[i];
            }
            uint64_t esp = 0;
            uint32_t ret = 0;
            d->rr(uc, d->esp, &esp);
            d->mr(uc, (uint32_t)esp, &ret, 4);
            uint64_t nesp = (uint32_t)(esp + 4 + s->pop), eip = ret;
            d->rw(uc, d->esp, &nesp);
            d->rw(uc, d->eip, &eip);
            if (s->seteax) {
                uint64_t a = s->eaxval;
                d->rw(uc, ''' + str(UC_X86_REG_EAX) + r''', &a);
            }
            return;
        }
    }
    if (!(d->py_bits[byte] & bit)) return;
    if (addr == d->ret_magic) { d->stop(uc); return; }
    d->py(uc, addr, size, 0);
}
'''


class Spec(ctypes.Structure):
    _fields_ = [('addr', ctypes.c_uint32), ('nregs', ctypes.c_int32), ('regs', ctypes.c_int32 * 4),
                ('pop', ctypes.c_uint32), ('dl', ctypes.c_void_p), ('tag', ctypes.c_char_p),
                ('seteax', ctypes.c_int32), ('eaxval', ctypes.c_uint32)]


class DLog(ctypes.Structure):
    _fields_ = [('h', ctypes.c_uint32), ('count', ctypes.c_uint32)]


class Ent(ctypes.Structure):
    _fields_ = [('spec', ctypes.c_uint32), ('v', ctypes.c_uint32 * 4)]


class Disp(ctypes.Structure):
    _fields_ = [('py_bits', ctypes.c_void_p), ('log_bits', ctypes.c_void_p), ('ret_magic', ctypes.c_uint64),
                ('py', ctypes.c_void_p), ('flush', ctypes.c_void_p), ('stop', ctypes.c_void_p),
                ('rr', ctypes.c_void_p), ('rw', ctypes.c_void_p), ('mr', ctypes.c_void_p),
                ('esp', ctypes.c_int32), ('eip', ctypes.c_int32),
                ('specs', ctypes.c_void_p), ('nspecs', ctypes.c_uint32), ('ents', ctypes.c_void_p),
                ('nents', ctypes.c_uint32), ('cap', ctypes.c_uint32)]


_lib = None


def _load():
    global _lib
    if _lib is None:
        here = os.path.join(os.path.dirname(os.path.abspath(__file__)), '__pycache__')
        tag = hashlib.sha1(SRC.encode()).hexdigest()[:12]
        so = os.path.join(here, 'stubhook-%s.so' % tag)
        if not os.path.exists(so):
            os.makedirs(here, exist_ok=True)
            # per-process source and output: generators run in parallel,
            # and a shared .c rewritten mid-compile once gave a .so with
            # no dispatch symbol, installed for every later run
            src = os.path.join(here, 'stubhook-%s.%d.c' % (tag, os.getpid()))
            with open(src, 'w') as f:
                f.write(SRC)
            tmp = so + '.%d' % os.getpid()
            subprocess.run(['cc', '-O2', '-shared', '-fPIC', '-o', tmp, src], check=True)
            os.remove(src)
            os.replace(tmp, so)
        _lib = ctypes.CDLL(so)
    return _lib


class StubHook:
    """The dispatcher on one Emu: python(addr) routes addr to fn(uc, addr,
    size, user_data) (emu._stub); log(addr, ...) makes it a native
    logging stub."""

    def __init__(self, emu, fn, ret_magic):
        lib = _load()
        from unicorn.unicorn_py3 import unicorn as u
        from unicorn.unicorn_py3.unicorn import uccallback, HOOK_CODE_CFUNC
        from unicorn import UC_HOOK_CODE
        from unicorn.x86_const import UC_X86_REG_ESP, UC_X86_REG_EIP
        cast = lambda f: ctypes.cast(f, ctypes.c_void_p).value  # noqa: E731

        @uccallback(emu.uc, HOOK_CODE_CFUNC)
        def py(uc, address, size, key):
            self.flush()
            fn(uc, address, size, None)

        @uccallback(emu.uc, HOOK_CODE_CFUNC)
        def flush(uc, address, size, key):
            self.flush()

        self.py_bits = (ctypes.c_uint8 * (LIMIT // 8))()
        self.log_bits = (ctypes.c_uint8 * (LIMIT // 8))()
        self.ents = (Ent * CAP)()
        self.specs = (Spec * 0)()
        self.logs = []          # per spec, in address order: (addr, log list, tag, nregs)
        self.py, self.flush_cb = py, flush
        self.disp = Disp(ctypes.cast(self.py_bits, ctypes.c_void_p), ctypes.cast(self.log_bits, ctypes.c_void_p),
                         ret_magic, cast(py), cast(flush), cast(u.uclib.uc_emu_stop),
                         cast(u.uclib.uc_reg_read), cast(u.uclib.uc_reg_write), cast(u.uclib.uc_mem_read),
                         UC_X86_REG_ESP, UC_X86_REG_EIP, ctypes.cast(self.specs, ctypes.c_void_p), 0,
                         ctypes.cast(self.ents, ctypes.c_void_p), 0, CAP)
        self.handle = u.uc_hook_h()
        status = u.uclib.uc_hook_add(emu.uc._uch, ctypes.byref(self.handle), UC_HOOK_CODE, cast(lib.dispatch),
                                     ctypes.cast(ctypes.pointer(self.disp), ctypes.c_void_p),
                                     ctypes.c_uint64(0), ctypes.c_uint64(LIMIT - 1))
        if status != 0:
            raise RuntimeError('uc_hook_add %d' % status)
        self.python(ret_magic)

    def python(self, addr):
        """Route addr to the Python stub; True if dispatched here (False:
        past the bitmaps)."""
        if not 0 <= addr < LIMIT:
            return False
        self._drop(addr)
        self.py_bits[addr >> 3] |= 1 << (addr & 7)
        return True

    def log(self, addr, log, tag, regids, pop, eax=None):
        """Make addr a native logging stub: it appends "tag r1 r2 .." (the
        registers regids, hex) to `log` and returns, popping `pop` bytes
        of arguments, with EAX set to `eax` unless it is None (not logged).
        False if addr is past the bitmaps or logs too many registers."""
        if not 0 <= addr < LIMIT or len(regids) > 4 or (isinstance(log, DigestLog) and len(tag) > 20):
            return False
        self.flush()
        self._drop(addr)
        self.py_bits[addr >> 3] &= ~(1 << (addr & 7)) & 0xFF
        self.logs.append((addr, log, tag, len(regids), regids, pop, eax))
        self._rebuild()
        self.log_bits[addr >> 3] |= 1 << (addr & 7)
        return True

    def _drop(self, addr):
        if any(a == addr for a, *_ in self.logs):
            self.flush()
            self.logs = [x for x in self.logs if x[0] != addr]
            self._rebuild()
            self.log_bits[addr >> 3] &= ~(1 << (addr & 7)) & 0xFF

    def _rebuild(self):
        self.logs.sort(key=lambda x: x[0])
        specs = (Spec * len(self.logs))()
        self.tags = []
        for k, (addr, log, tag, n, regids, pop, eax) in enumerate(self.logs):
            specs[k].addr, specs[k].nregs, specs[k].pop = addr, n, pop
            if eax is not None:
                specs[k].seteax, specs[k].eaxval = 1, eax & 0xFFFFFFFF
            for i, r in enumerate(regids):
                specs[k].regs[i] = r
            if isinstance(log, DigestLog) and log.native is not None:
                t = tag.encode()
                self.tags.append(t)    # (kept alive while the spec points at it)
                specs[k].dl = ctypes.cast(ctypes.byref(log.native), ctypes.c_void_p)
                specs[k].tag = t
        self.specs = specs
        self.disp.specs = ctypes.cast(specs, ctypes.c_void_p)
        self.disp.nspecs = len(self.logs)

    def flush(self):
        """The buffered entries as lines on their logs, in order."""
        n = self.disp.nents
        if not n:
            return
        logs, ents = self.logs, self.ents
        for i in range(n):
            e = ents[i]
            _, log, tag, k, _, _, _ = logs[e.spec]
            if k == 0:
                log.append(tag)
            else:
                v = e.v
                log.append(' '.join([tag] + ['%x' % v[j] for j in range(k)]))
        self.disp.nents = 0


class DigestLog:
    """A call log kept only as its length and digest: append(line) as on a
    list, len(), clear(), digest() = (count, fnv of the lines joined by
    newlines), the same as len(log) and fill.fnv('\n'.join(log)) of a
    list. Native logging stubs (StubHook.log) hash their lines into it in C
    as they fire, in order with the Python appends, never building a line
    (time passing logs a dozen calls a minute; only the digest is kept)."""

    def __init__(self):
        try:
            lib = _load()
            self._add = lib.dlog_add
            self._add.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_uint32]
            self.native = DLog(0x811C9DC5, 0)
        except Exception:
            self._add, self.native = None, None
            self._h, self._n = 0x811C9DC5, 0

    def append(self, line):
        b = line.encode()
        if self.native is not None:
            self._add(ctypes.byref(self.native), b, len(b))
            return
        h = self._h
        for x in (b'\n' + b if self._n else b):
            h = ((h ^ x) * 0x01000193) & 0xFFFFFFFF
        self._h, self._n = h, self._n + 1

    def clear(self):
        if self.native is not None:
            self.native.h, self.native.count = 0x811C9DC5, 0
        else:
            self._h, self._n = 0x811C9DC5, 0

    def digest(self):
        if self.native is not None:
            return self.native.count, self.native.h
        return self._n, self._h

    def __len__(self):
        return self.digest()[0]


def install(emu, fn, ret_magic):
    """A StubHook on emu, or None when it cannot be built."""
    try:
        _load()
    except Exception:
        return None
    return StubHook(emu, fn, ret_magic)
