"""SOS's digital sample queries A2460 (done?) and A2687 (stop) under the
original, for src/sos.rs's sample_done/sample_stop (tests/sosdigi.rs):
the driver table [18B52C + drv*4] (0, or a structure), its sample table
(+58h; 0, or entries of F0h bytes) and a sample's flag byte +21h drawn,
including tables near the top of memory (a fault) and a null table.

Line: case op drv hd | table pointer, structure pointer, sample table
pointer, flag byte | outcome (ok EAX / fault) | the flag byte after
(- with no sample address)"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
snap = dos.Snapshot(e, d)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
STRUCT, TABLE = 0x3A0000, 0x3B0000
for n in range(int(sys.argv[4]) if len(sys.argv) > 4 else 1500):
    snap.restore()
    op = r.choice([0xa2460, 0xa2687])
    drv = r.choice([0, 0, 1, 2, 7, r.randrange(16)])
    hd = r.choice([0, 1, 2, 3, r.randrange(32), r.randrange(0x100)])
    dp = r.choice([0, STRUCT, STRUCT, STRUCT])
    tp = r.choice([0, TABLE, TABLE, TABLE, emu.MEM_TOP - 0x30, 0xFFFFFF00])
    flag = r.choice([0, 0x80, 0xC0, 0x40, 0x81, r.randrange(0x100)])
    e.w32(0x18B52C + drv * 4, dp)
    if dp:
        e.w32(dp + 0x58, tp)
    s = (tp + hd * 0xF0) & 0xFFFFFFFF
    if tp and s + 0x22 <= emu.MEM_TOP:
        e.write(s + 0x21, bytes([flag]))
    try:
        out = 'ok %x' % e.call(op, eax=drv, edx=hd)
    except emu.Fault:
        out = 'fault'
    after = '%02x' % e.read(s + 0x21, 1)[0] if dp and tp and s + 0x22 <= emu.MEM_TOP else '-'
    print('%d %x %x %x | %x %x %x %02x | %s | %s' % (n, op, drv, hd, 0x18B52C + drv * 4, dp, tp, flag, out, after))
