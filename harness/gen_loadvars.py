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
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
calls = []
e.record(0x50069, 'E', calls, regs=('eax',))
# with the save missing, 1CA8C's count read fails and the original goes on
# with stale stack (the port gives None): stubbed then, real otherwise
state = {'missing': 0}
e.record(0x1ca8c, 'S', calls, regs=('eax',), unless=lambda ret: not state['missing'])
for n in range(int(sys.argv[4]) if len(sys.argv) > 4 else 300):
    snap.restore()
    calls.clear()
    # a tiny FACTION.TXT (the real one's relinking takes millions of
    # steps; it has its own vectors in factxt)
    d.files[FACFILE] = bytearray(FACTEXT)
    a, b, slot = r.getrandbits(16), r.getrandbits(16), r.randrange(6)
    version = r.choice([0, 0x125, 0x126, 0x127, 0x200, 0xFFFFFFFF])
    missing = int(r.random() < 0.1)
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
    state['missing'] = missing
    for i, (at, k) in enumerate(VARS):
        e.write(at, fill(b * 100 + i, k))
    e.w32(0x1a4fe4, version)
    e.call(0x7b9a1, eax=slot)
    print('%d %x %x %x %x %d | %s | %x %08x %08x' % (
        n, a, b, slot, version, missing, ' ; '.join(calls) or '-', e.u32(0x1ad404),
        fnv(e.read(0x170000, 0x44000)), fnv(e.read(0x1000000, d.arena - 0x1000000))))
