"""The text field's set-up 8C566 (with XnGine's key flush 142790) on a
booted machine (src/textfield.rs, tests/textfield.rs):
gen_textfield.py FALL.EXE GAME_DIR [seed] [count].

Every case: XnGine's scan table and key count random, the field's
variables random, the memory checker [188AAD] on or off, then
8C566(buf, n) on a text (empty, short, up to past A0h bytes: the copy
into 190B44 runs on past its room) in the case's own buffer or near the
top of memory (aimed cases at the end, their own stream), `n` random.

Line: textfield n seed | writes (a:size:v; bytes:at:hex) | buf n |
result | digests: DGROUP, the scan table and key count 142300..142400,
the heap."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fnv  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
SEED = int(sys.argv[3]) if len(sys.argv) > 3 else 1
r = random.Random(SEED)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 400
TEXTS = 0x1E60000
LETTERS = b'abcdefghijklmnopqrstuvwxyz ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.,'


def case(n, aim=False):
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    e.write(TEXTS, bytes(0x1000))
    e.write(0x1FFE000, bytes(0x2000))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    def raw(a, b):
        writes.append('bytes:%x:%s' % (a, b.hex()))
        e.write(a, b)

    raw(0x142300, bytes(r.choice([0, 0, 1, r.getrandbits(8)]) for _ in range(0x100)))
    # the field's variables, and the byte after the held key (a word
    # written as a dword would reach it); the memory checker on now and
    # then ([188AAD] 1: the checked copy notes its size)
    for a, size in ((0x1a9ab0, 4), (0x195b94, 4), (0x1a9aae, 2), (0x1a9aac, 2)):
        w(a, size, r.getrandbits(8 * size))
    w(0x188aad, 1, r.choice([0, 0, 1]))
    k = r.choice([0, 1, 5, 0x20, 0x9f, 0xa0, 0xa1, 0xc0])
    t = bytes(r.choice(LETTERS) for _ in range(k)) + b'\0'
    buf = 0x2000000 - len(t) if aim and r.random() < 0.6 else TEXTS + r.choice([0, 1, 0x100])
    raw(buf, t)
    ln = r.choice([0, 1, 0x10, 0x20, 0xa0, r.getrandbits(16), r.getrandbits(32)])
    try:
        e.call(0x8c566, eax=buf, edx=ln, budget=10_000_000)
        result = 'ok'
    except emu.Fault:
        result = 'fault'
    dig = [fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x142300, 0x100)), fnv(e.read(0x1000000, d.arena - 0x1000000))]
    print('textfield %d %x | %s | %x %x | %s | %s' % (
        n, seed, ' '.join(writes), buf, ln, result, ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n)
r = random.Random(SEED * 1000 + 1)
for n in range(count, count + 80):
    case(n, True)
