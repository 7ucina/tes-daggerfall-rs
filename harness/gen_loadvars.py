"""SAVEVARS.DAT round trip (tests/loadvars.rs): the globals filled from
fill(seedA*100+i), written by 7BEFC into save<slot>\\, overwritten from
fill(seedB*100+i), then loaded by 7B9A1(slot) at a given save version
(1CA8C, the faction load, stubbed). Sometimes the file is gone first.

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
VARS = vars_table(e)
DG = (0x170000, 0x44000)
dgroup = e.read(*DG)
devices = {h: d.handles[h] for h in range(5)}
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
calls = []
e.record(0x1ca8c, 'F', calls, regs=('eax',))
for n in range(int(sys.argv[4]) if len(sys.argv) > 4 else 300):
    e.write(DG[0], dgroup)
    d.files.clear()
    d.handles.clear()
    d.handles.update(devices)
    calls.clear()
    a, b, slot = r.getrandbits(16), r.getrandbits(16), r.randrange(6)
    version = r.choice([0, 0x125, 0x126, 0x127, 0x200, 0xFFFFFFFF])
    missing = int(r.random() < 0.1)
    e.write(0x1903a4, ('save%d\\' % slot).encode() + b'\0')
    for i, (at, k) in enumerate(VARS):
        e.write(at, fill(a * 100 + i, k))
    e.w32(0x196710, 0)
    e.w32(0x19672c, 0)
    e.call(0x7befc)
    if missing:
        d.files.clear()
    for i, (at, k) in enumerate(VARS):
        e.write(at, fill(b * 100 + i, k))
    e.w32(0x1a4fe4, version)
    e.call(0x7b9a1, eax=slot)
    print('%d %x %x %x %x %d | %s | %x %08x' % (n, a, b, slot, version, missing, ' ; '.join(calls) or '-',
                                              e.u32(0x1ad404), fnv(e.read(0x170000, 0x44000))))
