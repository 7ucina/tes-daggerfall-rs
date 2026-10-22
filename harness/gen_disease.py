"""disease.c: catching a disease 65937, a special disease 65A8C, setting
one up 65BBA (tests/disease.rs). The object allocator 8DCE3 is stubbed
(it hands out OBJ, prefilled); the saving throw 8ADC3, dice and checked
memcpy run for real.

Line: kind case seed args | overrides | result calls | digests creature
object class checker-vars, seed"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

CRE, OBJ, CLS, LIST = 0x300000, 0x301000, 0x302000, 0x303000
SIZE = 0x400
MC = (0x188a40, 0x90)
e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
calls = []
e.record(0x8dce3, 'O', calls, regs=('eax', 'edx', 'ebx'), ret=lambda: OBJ)

for n in range(6000):
    kind = r.choice(['catch', 'catch', 'special', 'init'])
    for k, a in enumerate((CRE, OBJ, CLS)):
        e.write(a, fill(n * 4 + k, SIZE))
    e.write(MC[0], bytes(MC[1]))
    block = CRE + 0x47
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
    over = '%x %x %x %x %x %x' % (player, level, flags, imm, mods[0], mods[1])
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    calls.clear()
    forced = r.choice([0, 0, 1])
    res = 'ok'
    try:
        if kind == 'catch':
            ln = r.choice([0, 0, 1, 2, 5])
            lst = [r.randrange(0, 17) for _ in range(ln - 1)] + [0xFF] if ln else []
            which = r.randrange(0, 17)
            if lst:
                e.write(LIST, bytes(lst))
            args = (CRE, LIST if lst else 0, which, forced)
            argtxt = '%x %x %x %s' % (args[2], args[3], args[1], bytes(lst).hex() or '-')
            e.call(0x65937, eax=args[0], edx=args[1], ebx=args[2], ecx=args[3])
        elif kind == 'special':
            sk = r.choice([0x80, 0x81, 0x82, 0x83, r.randrange(0x80, 0x90)])
            argtxt = '%x %x' % (sk, forced)
            e.call(0x65a8c, eax=CRE, edx=sk, ebx=forced)
        else:
            sk = r.choice([0x80, 0x81, 0x82, r.randrange(0x80, 0x90)])
            argtxt = '%x' % sk
            e.call(0x65bba, eax=OBJ + 0x47, edx=sk)
    except (emu.Fault, emu.Hang):  # unicorn stops at a division by zero
        res = 'fault'
    ds = ' '.join('%08x' % fnv(e.read(a, SIZE)) for a in (CRE, OBJ, CLS)) + ' %08x' % fnv(e.read(*MC))
    print('%s %d %x %s | %s | %s %s | %s %x' % (kind, n, seed, argtxt, over, res, ' ; '.join(calls) or '-',
                                                   ds, e.u32(emu.RAND_SEED)))
