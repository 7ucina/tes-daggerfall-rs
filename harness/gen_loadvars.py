"""SAVEVARS.DAT round trip (tests/loadvars.rs): the globals filled from
fill(seedA*100+i), written by 7BEFC into save<slot>\\, overwritten from
fill(seedB*100+i), then loaded by 7B9A1(slot) at a given save version
(1CA8C, the faction load, for real: FACTION.TXT, then the saved records). Sometimes the file is gone first.

Line: case seedA seedB slot version missing | calls | errno, digest of
DGROUP"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from unicorn import UC_HOOK_CODE  # noqa: E402
from unicorn.x86_const import UC_X86_REG_EBP  # noqa: E402

import dos  # noqa: E402
from fill import fill, fnv  # noqa: E402
from savevars import vars_table  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
# the faction load (1CA8C) runs for real: FACTION.TXT through the CD root,
# read into a work buffer
e.write(0x191834, b'd:\\dagger\\arena2\\\0')
e.w32(0x147954, 0x600000)
VARS = vars_table(e)
FACFILE = 'DAGGER\\ARENA2\\FACTION.TXT'
FACTEXT = b'#1\r\n\t#2\r\n\t\t#3\r\n#4\r\n'
snap = dos.Snapshot(e, d)
calls = []
e.fatal_box('E', calls)
# with the save missing, 1CA8C's count read fails and the original goes on
# with its stale stack count and record: stubbed then in the random block
# (which predates capturing them), real in the aimed block, whose lines
# end with the stale words (captured at 1CAA7, before the count's read:
# [ebp-1Ch] the count, [ebp-80h] the 5Ch-byte record), which the test
# hands to the port (FactionLoadHooks::saved_stale)
state = {'stub': 0}
e.record(0x1ca8c, 'S', calls, regs=('eax',), unless=lambda ret: not state['stub'])
STALE = []


# the aimed block plants its own count and record there first: the stack
# word this session leaves is a huge count (the original then repeats the
# same failed read and copy past any step budget)
PLANT = []
NATURAL = []


def _saved_stale(uc, addr, size, ud):
    ebp = uc.reg_read(UC_X86_REG_EBP)
    NATURAL.append(int.from_bytes(uc.mem_read(ebp - 0x1c, 4), 'little'))
    if PLANT:
        count, rec = PLANT
        uc.mem_write(ebp - 0x1c, count.to_bytes(4, 'little'))
        uc.mem_write(ebp - 0x80, rec)
    STALE.append((int.from_bytes(uc.mem_read(ebp - 0x1c, 4), 'little'), bytes(uc.mem_read(ebp - 0x80, 0x5c))))


e.uc.hook_add(UC_HOOK_CODE, _saved_stale, begin=0x1caa7, end=0x1caa7)
e.uc.ctl_flush_tb()  # the boot translated blocks before the hook


def case(n, r, aim):
    snap.restore()
    calls.clear()
    # a tiny FACTION.TXT (the real one's relinking takes millions of
    # steps; it has its own vectors in factxt)
    d.files[FACFILE] = bytearray(FACTEXT)
    a, b, slot = r.getrandbits(16), r.getrandbits(16), r.randrange(6)
    version = r.choice([0, 0x125, 0x126, 0x127, 0x200, 0xFFFFFFFF])
    missing = 1 if aim else int(r.random() < 0.1)
    e.write(0x1903a4, ('save%d\\' % slot).encode() + b'\0')
    for i, (at, k) in enumerate(VARS):
        e.write(at, fill(a * 100 + i, k))
    e.w32(0x196710, 0)
    e.w32(0x19672c, 0)
    e.call(0x7befc)
    if (version if version < 0x80000000 else version - (1 << 32)) < 0x126:
        # an old save: it lacks the last three globals the reader then skips
        key = 'DAGGER\\SAVE%d\\SAVEVARS.DAT' % slot
        cut = sum(k for _, k in VARS[:-3])
        del d.files[key][cut:cut + sum(k for _, k in VARS[-3:])]
    if missing:
        d.files.clear()
        d.files[FACFILE] = bytearray(FACTEXT)
    state['stub'] = missing and not aim
    STALE.clear()
    PLANT.clear()
    if aim:
        # a few records' worth: the count, and a record whose id (+21h) is
        # one of FACTION.TXT's (1..4) or none, its reputation (+1Dh) about
        # the clamps
        rec = bytearray(fill(n * 100 + 99, 0x5c))
        rec[0x21:0x23] = r.choice([1, 2, 3, 4, 4, 0, 99, 0xffff]).to_bytes(2, 'little')
        rep = r.choice([0, 100, 101, -100, -101, 0x7fff, -0x8000, r.randrange(-200, 200)])
        rec[0x1d:0x1f] = (rep & 0xffff).to_bytes(2, 'little')
        PLANT.extend([r.choice([0, 1, 1, 2, 3, 0xffffffff, 0x80000000]), bytes(rec)])
    for i, (at, k) in enumerate(VARS):
        e.write(at, fill(b * 100 + i, k))
    e.w32(0x1a4fe4, version)
    e.call(0x7b9a1, eax=slot)
    line = '%d %x %x %x %x %d | %s | %x %08x %08x' % (
        n, a, b, slot, version, missing, ' ; '.join(calls) or '-', e.u32(0x1ad404),
        fnv(e.read(0x170000, 0x44000)), fnv(e.read(0x1000000, d.arena - 0x1000000)))
    if aim:
        line += ' | stale ' + (' '.join('%x.%s' % (c, rec.hex()) for c, rec in STALE) or '-')
    print(line)


r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
for n in range(int(sys.argv[4]) if len(sys.argv) > 4 else 300):
    case(n, r, False)

# aimed block (own stream, seed * 1000 + 1): the save gone, 1CA8C for real
# on its stale count and record
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(1000, 1060):
    case(n, r, True)
print('natural stale counts: %s' % ' '.join('%x' % v for v in sorted(set(NATURAL))), file=sys.stderr)
