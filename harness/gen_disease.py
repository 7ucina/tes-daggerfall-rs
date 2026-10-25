"""disease.c: catching a disease 65937, a special disease 65A8C, setting
one up 65BBA (tests/disease.rs), on the real object system: one session
(boot, object start-up 8D8CC), each case a creature object made under
the world root (8DCE3) with a fill-based block, deleted afterwards with
its tree (8DA91). The saving throw 8ADC3, dice and checked memcpy run for
real.

Line: kind case seed args | overrides | result creature | digests class
record checker-vars arena, arena top, seed. After a 'fault' line the
session starts afresh (boot, start-up)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import leakcheck  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

CLS, LIST, REC = 0x302000, 0x303000, 0x304000
BLOCK = 0x300
MC = (0x188a40, 0x90)
e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.call(0x8d8cc)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)

for n in range(int(sys.argv[4]) if len(sys.argv) > 4 else 3000):
    leakcheck.fresh(e, d)
    kind = r.choice(['catch', 'catch', 'special', 'init'])
    cre = e.call(0x8dce3, eax=e.u32(0x195ac4), edx=0, ebx=BLOCK)
    block = cre + 0x47
    e.write(block, fill(n * 4, BLOCK))
    e.write(CLS, fill(n * 4 + 1, 0x40))
    e.write(REC, fill(n * 4 + 2, 0x40))
    e.write(MC[0], bytes(MC[1]))
    player = r.choice([block, 0x305000])
    level = r.choice([1, 2, r.randrange(256)])
    flags = r.choice([0, 0x40, 4, 0x44, r.randrange(256)])
    mods = [r.choice([0, 10, -10 & 0xFFFFFFFF, r.randrange(100)]) for _ in range(2)]
    imm = r.choice([0, 0, r.getrandbits(32)])  # immunity mask: mostly none
    e.w32(0x195be0, player)
    e.w32(0x195bec, CLS)
    e.w8(CLS + 1, flags)
    e.w8(block + 0x81, level)
    e.w32(block + 0x89, imm)
    e.w32(0x18ddd4, mods[0])
    e.w32(0x18dde0, mods[1])
    over = '%d %x %x %x %x %x' % (player == block, level, flags, imm, mods[0], mods[1])
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    forced = r.choice([0, 0, 1])
    res = 'ok'
    try:
        if kind == 'catch':
            ln = r.choice([0, 0, 1, 2, 5])
            lst = [r.randrange(0, 17) for _ in range(ln - 1)] + [0xFF] if ln else []
            which = r.randrange(0, 17)
            if lst:
                e.write(LIST, bytes(lst))
            argtxt = '%x %x %x %s' % (which, forced, LIST if lst else 0, bytes(lst).hex() or '-')
            e.call(0x65937, eax=cre, edx=LIST if lst else 0, ebx=which, ecx=forced)
        elif kind == 'special':
            sk = r.choice([0x80, 0x81, 0x82, 0x83, r.randrange(0x80, 0x90)])
            argtxt = '%x %x' % (sk, forced)
            e.call(0x65a8c, eax=cre, edx=sk, ebx=forced)
        else:
            sk = r.choice([0x80, 0x81, 0x82, r.randrange(0x80, 0x90)])
            argtxt = '%x' % sk
            e.call(0x65bba, eax=REC, edx=sk)
    except (emu.Fault, emu.Hang):
        res = 'fault'
        # the session cannot go on past a fault: a fresh one follows
        print('%s %d %x %s | %s | %s %x' % (kind, n, seed, argtxt, over, res, cre))
        e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
        e.call(0x8d8cc)
        continue
    e.call(0x8da91, eax=cre)
    top = d.arena
    ds = '%08x %08x %08x %08x %x' % (fnv(e.read(CLS, 0x40)), fnv(e.read(REC, 0x40)), fnv(e.read(*MC)),
                                     fnv(e.read(0x1000000, top - 0x1000000)), top)
    print('%s %d %x %s | %s | %s %x | %s %x' % (kind, n, seed, argtxt, over, res, cre, ds,
                                                e.u32(emu.RAND_SEED)))
