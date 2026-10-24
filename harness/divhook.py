"""The game's divide-error handler as a native unicorn code hook on every
div/idiv (see emu.Emu._division for the rule). A Python hook on each
executed division made division-heavy generators 10-40x slower; this C
version (compiled once with cc into harness/__pycache__, like fill.py's)
is registered directly with libunicorn. install() returns False when no
C compiler is available, and emu.py falls back to the Python hook."""
import ctypes
import hashlib
import os
import subprocess

SRC = r'''
#include <stdint.h>
typedef int (*reg_rw)(void *uc, int regid, void *value);
typedef int (*mem_rd)(void *uc, uint64_t addr, void *bytes, uint64_t size);
struct ctx { reg_rw rr; reg_rw rw; mem_rd mr; int32_t eax, edx, eip; int32_t count; };
struct site { struct ctx *c; int32_t reg, base, index, scale, disp, width, sign, modrm; };

static uint64_t rd(struct ctx *c, void *uc, int r) { uint64_t v = 0; c->rr(uc, r, &v); return v; }

struct span { struct site *sites; uint16_t *index; uint32_t lo, hi; };

static void divide(void *uc, uint64_t addr, struct site *s);

/* one code hook over the whole span of division sites: unicorn walks its
   hook list on every instruction while a budget is counting, so 649
   single-address hooks cost far more than this table lookup */
void division(void *uc, uint64_t addr, uint32_t size, struct span *sp) {
    if (addr < sp->lo || addr >= sp->hi) return;
    uint16_t k = sp->index[addr - sp->lo];
    if (k) divide(uc, addr, &sp->sites[k - 1]);
}

static void divide(void *uc, uint64_t addr, struct site *s) {
    struct ctx *c = s->c;
    uint64_t d = 0;
    if (s->reg >= 0) {
        d = rd(c, uc, s->reg);
    } else {
        uint64_t a = (uint32_t)s->disp;
        if (s->base >= 0) a += rd(c, uc, s->base);
        if (s->index >= 0) a += rd(c, uc, s->index) * (uint32_t)s->scale;
        c->mr(uc, a & 0xFFFFFFFFu, &d, s->width);
    }
    int bits = 8 * s->width;
    d &= bits == 32 ? 0xFFFFFFFFu : ((1u << bits) - 1);
    uint64_t eax = rd(c, uc, c->eax) & 0xFFFFFFFFu, edx = rd(c, uc, c->edx) & 0xFFFFFFFFu;
    int fault = 0;
    if (d == 0) {
        fault = 1;
    } else if (!s->sign) {
        uint64_t n = bits == 32 ? (edx << 32) | eax : bits == 16 ? ((edx & 0xFFFF) << 16) | (eax & 0xFFFF) : eax & 0xFFFF;
        fault = (n / d) >> bits != 0;
    } else {
        __int128 n, dv;
        if (bits == 32) { n = (int64_t)((edx << 32) | eax); dv = (int32_t)d; }
        else if (bits == 16) { n = (int32_t)(((edx & 0xFFFF) << 16) | (eax & 0xFFFF)); dv = (int16_t)d; }
        else { n = (int16_t)(eax & 0xFFFF); dv = (int8_t)d; }
        __int128 q = n / dv;   /* C truncates toward zero, as idiv */
        __int128 lim = (__int128)1 << (bits - 1);
        fault = q < -lim || q >= lim;
    }
    if (!fault) return;
    int m = s->modrm, skip;
    if (m == 0x35 || m == 0x3D || (m >= 0xB0 && m <= 0xBF && m != 0xB4 && m != 0xBC)) skip = 6;
    else if (m >= 0x70 && m <= 0x7F && m != 0x74 && m != 0x7C) skip = 3;
    else skip = 2;
    uint64_t zero = 0, eip = addr + skip;
    c->rw(uc, c->eax, &zero);
    c->rw(uc, c->edx, &zero);
    c->rw(uc, c->eip, &eip);
    c->count++;
}
'''


class Ctx(ctypes.Structure):
    _fields_ = [('rr', ctypes.c_void_p), ('rw', ctypes.c_void_p), ('mr', ctypes.c_void_p),
                ('eax', ctypes.c_int32), ('edx', ctypes.c_int32), ('eip', ctypes.c_int32),
                ('count', ctypes.c_int32)]


class Span(ctypes.Structure):
    _fields_ = [('sites', ctypes.c_void_p), ('index', ctypes.c_void_p), ('lo', ctypes.c_uint32),
                ('hi', ctypes.c_uint32)]


class Site(ctypes.Structure):
    _fields_ = [('c', ctypes.POINTER(Ctx))] + [(n, ctypes.c_int32) for n in
                                               ('reg', 'base', 'index', 'scale', 'disp', 'width', 'sign', 'modrm')]


_lib = None


def _load():
    global _lib
    if _lib is None:
        here = os.path.join(os.path.dirname(os.path.abspath(__file__)), '__pycache__')
        tag = hashlib.sha1(SRC.encode()).hexdigest()[:12]
        so = os.path.join(here, 'divhook-%s.so' % tag)
        if not os.path.exists(so):
            os.makedirs(here, exist_ok=True)
            # per-process source and output: generators run in parallel,
            # and a shared .c rewritten mid-compile once gave a .so with
            # no dispatch symbol, installed for every later run
            src = os.path.join(here, 'divhook-%s.%d.c' % (tag, os.getpid()))
            with open(src, 'w') as f:
                f.write(SRC)
            tmp = so + '.%d' % os.getpid()
            subprocess.run(['cc', '-O2', '-shared', '-fPIC', '-o', tmp, src], check=True)
            os.remove(src)
            os.replace(tmp, so)
        _lib = ctypes.CDLL(so)
    return _lib


def install(emu, sites):
    """Register the native hook for every site on emu's unicorn; keeps the
    structures alive on emu. False if it cannot be built."""
    try:
        lib = _load()
    except Exception:
        return False
    from unicorn.unicorn_py3 import unicorn as u
    from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EDX, UC_X86_REG_EIP
    from unicorn import UC_HOOK_CODE
    cast = lambda f: ctypes.cast(f, ctypes.c_void_p).value  # noqa: E731
    ctx = Ctx(cast(u.uclib.uc_reg_read), cast(u.uclib.uc_reg_write), cast(u.uclib.uc_mem_read),
              UC_X86_REG_EAX, UC_X86_REG_EDX, UC_X86_REG_EIP, 0)
    fn = cast(lib.division)
    addrs = sorted(sites)
    lo, hi = addrs[0], addrs[-1] + 1
    table = (Site * len(addrs))()
    index = (ctypes.c_uint16 * (hi - lo))()
    for k, addr in enumerate(addrs):
        s = sites[addr]
        table[k] = Site(ctypes.pointer(ctx), -1 if s.reg is None else s.reg, -1 if s.base is None else s.base,
                        -1 if s.index is None else s.index, s.scale, ((s.disp + 2 ** 31) % 2 ** 32) - 2 ** 31,
                        s.width, int(s.signed), s.raw[1])
        index[addr - lo] = k + 1
    span = Span(ctypes.cast(table, ctypes.c_void_p), ctypes.cast(index, ctypes.c_void_p), lo, hi)
    h = u.uc_hook_h()
    status = u.uclib.uc_hook_add(emu.uc._uch, ctypes.byref(h), UC_HOOK_CODE, fn,
                                 ctypes.cast(ctypes.pointer(span), ctypes.c_void_p), lo, hi - 1)
    if status != 0:
        raise RuntimeError('uc_hook_add %d' % status)
    keep = [ctx, table, index, span, h]
    emu._divhook = (ctx, keep)
    return True
