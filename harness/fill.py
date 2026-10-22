"""Deterministic buffer filler shared with tests/common (splitmix64), so a
test rebuilds a case's memory from its number instead of storing it."""


def splitmix(state):
    while True:
        state = (state + 0x9E3779B97F4A7C15) & 0xFFFFFFFFFFFFFFFF
        z = state
        z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & 0xFFFFFFFFFFFFFFFF
        z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & 0xFFFFFFFFFFFFFFFF
        yield z ^ (z >> 31)


def fill(seed, n):
    """n bytes: the low byte of each successive splitmix64 output."""
    g = splitmix(seed)
    return bytearray(next(g) & 0xFF for _ in range(n))


def _fnv_py(b):
    h = 0x811C9DC5
    for x in b:
        h = ((h ^ x) * 0x01000193) & 0xFFFFFFFF
    return h


def _fnv_c():
    """FNV-1a in C (compiled once with cc into harness/__pycache__): the
    pure-Python loop dominated generators digesting megabytes per case."""
    import ctypes
    import os
    import subprocess
    here = os.path.join(os.path.dirname(os.path.abspath(__file__)), '__pycache__')
    so = os.path.join(here, 'fnv.so')
    if not os.path.exists(so):
        os.makedirs(here, exist_ok=True)
        src = os.path.join(here, 'fnv.c')
        with open(src, 'w') as f:
            f.write('unsigned fnv(const unsigned char *p, unsigned long n) {'
                    ' unsigned h = 0x811C9DC5u;'
                    ' while (n--) h = (h ^ *p++) * 0x01000193u;'
                    ' return h; }\n')
        subprocess.run(['cc', '-O2', '-shared', '-fPIC', '-o', so, src], check=True)
    lib = ctypes.CDLL(so)
    lib.fnv.restype = ctypes.c_uint
    lib.fnv.argtypes = [ctypes.c_char_p, ctypes.c_ulong]
    return lambda b: lib.fnv(bytes(b), len(b))


try:
    fnv = _fnv_c()
except Exception:  # no C compiler: the slow loop gives the same digests
    fnv = _fnv_py


class Bufs:
    """Case buffers: fill(seed0 + k) per buffer, then field overrides
    recorded as 'k+off:size=val' tokens (hex), which tests/common::Bufs
    replays. str(bufs) is the override list for the vector line."""

    def __init__(self, seed0, sizes):
        self.b = [fill(seed0 + k, s) for k, s in enumerate(sizes)]
        self.over = []

    def set(self, k, off, size, val):
        val &= (1 << (8 * size)) - 1
        self.b[k][off:off + size] = val.to_bytes(size, 'little')
        self.over.append('%x+%x:%x=%x' % (k, off, size, val))

    def __str__(self):
        return ','.join(self.over) or '-'
