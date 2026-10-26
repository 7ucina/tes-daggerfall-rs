"""LEAKCHECK=1 for generators that reset by hand (no dos.Snapshot).

Call `leakcheck.case(e)` first thing in each case's loop body. With
LEAKCHECK unset it does nothing. With LEAKCHECK=1 the first call at a call
site takes all of e's memory as it stands (setup done, no case run yet);
every later call there puts back each 8 KB page that differs, so a case
sees nothing an earlier case left anywhere - what dos.Snapshot's LEAKCHECK
does for snapshot-restoring generators. A vector that changes under it
depends on case order. Keyed by emulator and call site, so two loops
with different setups keep their own pictures."""
import copy
import ctypes
import ctypes.util
import os
import sys

ON = bool(os.environ.get('LEAKCHECK'))
LOG = os.environ.get('LEAKCHECK_LOG')
_full = {}


_fresh = {}
# compare the guest memory in place (e.ram is the host mapping unicorn
# runs on): copying ~3 MB out through uc_mem_read every case just to
# compare it was most of gen_progress's time (89 of ~130 s)
_memcmp = ctypes.CDLL(ctypes.util.find_library('c')).memcmp
_memcmp.restype = ctypes.c_int
_memcmp.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t]


def _addr(b):
    # the bytes object's own buffer (bytes are immutable: no copy, and
    # the caller keeps b alive)
    return ctypes.cast(ctypes.c_char_p(b), ctypes.c_void_p).value


CODE_END = 0x170000  # the image's code objects; DGROUP and up is data


def _put(e, a, b):
    if a < CODE_END:
        e.write(a, b)
    else:
        # data: straight into the mapped guest memory (writing every
        # restored page through unicorn churned its translation cache -
        # gen_effect grew past its 3 GB cap); the arena can hold generated
        # code, whose translations must go
        e.ram[a:a + len(b)] = b
        e.dropped(a, len(b))
# dos.Snapshot's ranges: low memory, the image (code and DGROUP), the stack
# page; the arena below its top when a DOS model is given. Plus the case
# buffers at 300000h..3E0000h, which these generators fill only partly (a
# read past what a case set found an earlier case's bytes: magicitem,
# quest, custom, text, save)
RANGES = [(0, 0x10000), (0x10000, 0x1B6000 - 0x10000), (0x300000, 0xE0000), (0x3E0000, 0x20000)]


def fresh(e, d=None):
    """The per-case reset for generators that kept none (or only part):
    call first thing in each case's loop body, in place of case(e). The
    first call at a call site keeps dos.Snapshot's ranges as they stand;
    every later call puts back the pages that changed, and with `d` the
    arena below its top (zeroing what grew above it) and d.arena. Stack
    contents and game globals an earlier case left then can't reach a later
    one. Also does case(e)'s LEAKCHECK. tests/common fresh_case is the
    twin."""
    f = sys._getframe(1)
    key = (f.f_code.co_filename, f.f_lineno)
    held = _fresh.get(key)
    if held is None or held[0] is not e:
        top = d.arena if d is not None else None
        ranges = list(RANGES) + ([(0x1000000, top - 0x1000000)] if top else [])
        _fresh[key] = (e, top, [(a, bytes(e.ram[a:a + n])) for a, n in ranges])
    else:
        _, top, mem = held
        if d is not None and top is not None:
            if d.arena > top:
                e.write(top, bytes(d.arena - top))
            d.arena = top
        base = e.ram_base
        for a, b in mem:
            src = _addr(b)
            if not _memcmp(base + a, src, len(b)):
                continue
            for p in range(0, len(b), 0x1000):
                n = min(0x1000, len(b) - p)
                if _memcmp(base + a + p, src + p, n):
                    _put(e, a + p, b[p:p + n])
    _case(e, (f.f_code.co_filename, f.f_lineno), d)


def case(e, d=None):
    """With a DOS model `d`, its arena top goes back too (the memory
    alone, with the top left grown, broke the heap)."""
    f = sys._getframe(1)
    _case(e, (f.f_code.co_filename, f.f_lineno), d)


def _case(e, key, d=None):
    if not ON:
        return
    held = _full.get(key)
    if held is None or held[0] is not e:
        # a new emulator at this site (a fresh session per case, say) has
        # nothing earlier cases could have left
        model = None
        if d is not None:
            # the whole DOS model, as dos.Snapshot keeps it (handles too)
            model = copy.deepcopy({k: v for k, v in vars(d).items() if k != 'e'})
        _full[key] = (e, bytes(e.ram), model)
        return
    full = held[1]
    if d is not None and held[2] is not None:
        for k, v in copy.deepcopy(held[2]).items():
            setattr(d, k, v)
    base, src = e.ram_base, _addr(full)
    changed = []
    # from DGROUP up: code isn't case state, and a generator whose stubs
    # differ from the picture's would flip code pages every case,
    # retranslating them (gen_effect grew past its 3 GB cap)
    # low memory (0..10000h, below the image) is data like DGROUP: writes
    # through null pointers land there (gen_diseaseday's curse loops left
    # page-0 bytes that a later case's pool free read back)
    for p in list(range(0, 0x10000, 0x2000)) + list(range(CODE_END, len(full), 0x2000)):
        if _memcmp(base + p, src + p, 0x2000):
            _put(e, p, full[p:p + 0x2000])
            changed.append(p)
    if LOG and changed:
        # runs of changed 8 KB pages: what the last case left behind
        runs, a = [], None
        for p in changed:
            if a is None or p != b:
                if a is not None:
                    runs.append('%x-%x' % (a, b))
                a = p
            b = p + 0x2000
        runs.append('%x-%x' % (a, b))
        with open(LOG, 'a') as f:
            f.write('%s:%d %s\n' % (os.path.basename(key[0]), key[1], ' '.join(runs)))
