"""The bank's 3D view of an offer, 6C29B(count, records) (src/bankview.rs,
tests/bankview.rs), run whole on the scene session (harness/scene.py:
Privateer's Hold; a block in a town after it): the fog off, XnGine's
camera at the view's distance (the zoom keys [142314]/[142315] moving it
8, kept in 64h..7D0h), the view set up, the records moved round the last
house's or ship's place, the first record whose model loads (8523E: its
kind x 64h + its number + the region's variant, through the model cache
85163 and ARCH3D.BSA for real) queued (1401D4), XnGine's frame 12A870
for real, the records moved back. Nothing is stubbed past the scene's own.

Each case restores the session and sets: the distance [1A41E0], the zoom
keys, the region [19627B], the climate index [196268] and the weather
byte it picks (195E2A + index), the BIOS clock [46C] (its low bits stamp
the drawn record's +34h), XnGine's light scale left by an earlier frame;
then `count` records of 42h bytes at RECS: a word kind (a house's, 0..Ah,
or a ship's 19Fh, with a number that names a model in ARCH3D.BSA, or a
number that doesn't; or another kind), a byte number, the rest random
(the place +24h.. moderate, now and then large). With no house or ship
among them the original's centre is three stack locals as the stack left
them: logged at 6C39A ("S x y z") and fed to the port.

Lines:
  case N | dist zin zout region cidx weather clock light count refused | RECS hex |
    S x y z | <scene log: X the fatal box's text> | ok|fault|exit|hang |
    scr <digest> dg <digest> xn <digest> recs <digest>
  start REGION LOCATION t     (the blocks after the first)

    gen_bankview.py FALL.EXE GAME_DIR [seed [count]]"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from scene import Scene  # noqa: E402
from unicorn import UC_HOOK_CODE  # noqa: E402

BUDGET = 400_000_000
RECS = 0x3A0000
RECORD = 0x42
XN, XN_END = 0xC0000, 0x160000
DG, DG_END = 0x170000, 0x1B6000
# as gen_automap: the C runtime's start-up stack, 13F4B's pointer to its
# caller's buffer, the DOS model's last read length, and 132F64 the town
# scene's set-up leaves differently
MASKED_DG = ((0x1B53D8, 0x1B5520), (0x196484, 0x196488))
MASKED_XN = ((0xC0BA8, 0xC0BAC), (0x132F64, 0x132F68))
STARTS = [(23, 0, 't', 24)]


def model_ids(game):
    """ARCH3D.BSA's model ids: (houses: kind 0..Ah, n < 100), ships 19Fh's."""
    d = open(os.path.join(game, 'ARENA2', 'ARCH3D.BSA'), 'rb').read()
    n, t = struct.unpack_from('<HH', d, 0)
    ent = 8 if t == 0x200 else 18
    idx = d[len(d) - n * ent:]
    ids = [struct.unpack_from('<I', idx, i * ent)[0] for i in range(n)]
    houses = [(i // 100, i % 100) for i in ids if i < 1100]
    ships = [(0x19F, i - 0x19F * 100) for i in ids if 0x19F * 100 <= i < 0x19F * 100 + 100]
    return houses, ships


def record(r, houses, ships, aimed):
    rec = bytearray(fill(r.getrandbits(32), RECORD))
    k = r.random()
    if k < 0.45:
        kind, n = r.choice(houses)
    elif k < 0.6:
        kind, n = r.choice(ships)
    elif k < 0.75:
        # a house's or ship's kind, a number naming no model
        kind, n = r.choice([r.randrange(0, 0xB), 0x19F]), r.randrange(100, 256)
    else:
        kind, n = r.choice([0xB, 0x19E, 0x1A0, r.randrange(0xC, 0x400), 0xFFFF]), r.randrange(256)
    struct.pack_into('<HB', rec, 0, kind, n)
    k = r.random()
    for off in (0x24, 0x28, 0x2C):
        if aimed or k < 0.1:
            v = r.getrandbits(32)
        elif k < 0.6:
            v = r.randint(-0x200, 0x200)
        else:
            v = r.randint(-0x8000, 0x8000)
        struct.pack_into('<I', rec, off, v & 0xFFFFFFFF)
    return bytes(rec)


class Stale:
    """6C39A: the centre's three locals ([ebp-28h], -24h, -20h) before the
    first loop sets them (as the stack left them: with no house among the
    records they stay so)."""
    def __init__(self, e):
        self.e = e
        self.v = (0, 0, 0)
        e.uc.hook_add(UC_HOOK_CODE, self.hit, begin=0x6c39a, end=0x6c39a)

    def hit(self, uc, addr, size, _):
        bp = self.e.reg('ebp')
        self.v = (self.e.u32(bp - 0x28), self.e.u32(bp - 0x24), self.e.u32(bp - 0x20))


def block(s, rng, houses, ships, count, first):
    e = s.e
    st = getattr(s, 'stale', None) or Stale(e)
    s.stale = st
    assert e.read(RECS, 0x2000) == bytes(0x2000), 'RECS not free in the scene session'
    for n in range(first, first + count):
        s.restore()
        del s.log[:]
        st.v = (0, 0, 0)
        aimed = n % 5 == 4
        # mostly a distance the house is seen from; now and then the
        # clamps' edges
        if rng.random() < 0.7:
            dist = rng.randrange(0x200, 0x7D1)
        else:
            dist = rng.choice([0x64, 0x6C, 0x68, 0x5C, 0x7D0, 0x7C8, 0x7D8, rng.randrange(0x7D1, 0x900),
                               rng.randrange(-0x40, 0x64)]) & 0xFFFFFFFF
        zin, zout = rng.choice([(0, 0), (0, 0), (1, 0), (0, 1), (1, 1)])
        region = rng.randrange(62)
        cidx = rng.randrange(8)
        weather = rng.randrange(6)
        clock = rng.getrandbits(32)
        light = rng.choice([0x3F00, 0x1000, rng.getrandbits(16)])
        cnt = rng.choice([1, 1, 2, 3, 4, 6, 8, 12]) if n != first else 1
        recs = b''.join(record(rng, houses, ships, aimed) for _ in range(cnt))
        if n != first and rng.random() < 0.5:
            # the first record loads and is the last house or ship (the
            # rest of other kinds): drawn at the centre, in view
            kind, num = rng.choice(houses + ships)
            rs = [bytearray(recs[i:i + RECORD]) for i in range(0, len(recs), RECORD)]
            struct.pack_into('<HB', rs[0], 0, kind, num)
            for x in rs[1:]:
                struct.pack_into('<H', x, 0, rng.choice([0xB, 0x19E, 0x1A0, rng.randrange(0xC, 0x19F)]))
            recs = b''.join(bytes(x) for x in rs)
        if n == first:
            # the first: one house that loads
            kind, num = houses[0]
            recs = struct.pack('<HB', kind, num) + recs[3:]
        e.w32(0x1A41E0, dist)
        e.w8(0x142314, zin)
        e.w8(0x142315, zout)
        e.w8(0x19627B, region)
        e.w8(0x196268, cidx)
        e.w8(0x195E2A + cidx, weather)
        e.w32(0x46C, clock)
        e.w32(0x136911, light)
        # the frame refused earlier ([132F58]: the textures dropped and
        # loaded again after this frame)
        refused = 1 if rng.random() < 0.2 else 0
        e.w8(0x132F58, refused)
        e.write(RECS, recs)
        head = 'case %d | %x %d %d %d %d %d %x %x %d %d | %s' % (n, dist, zin, zout, region, cidx, weather, clock,
                                                                light, cnt, refused, recs.hex())
        try:
            e.call(0x6c29b, eax=cnt, edx=RECS, budget=BUDGET)
            out = 'ok'
        except emu.GameExit:
            out = 'exit'
        except emu.Fault as x:
            out = 'fault %s' % x
        except emu.Hang:
            out = 'hang'
        e.flush_logs()
        # the fatal box's text, not its pointer (the port's lies elsewhere)
        for i, x in enumerate(s.log):
            if x.startswith('X '):
                a = int(x[2:], 16)
                s.log[i] = 'X ' + bytes(e.read(a, 0x100)).split(b'\0')[0].decode('latin-1')
        dg = bytearray(e.read(DG, DG_END - DG))
        for a, b in MASKED_DG:
            dg[a - DG:b - DG] = bytes(b - a)
        xn = bytearray(e.read(XN, XN_END - XN))
        for a, b in MASKED_XN:
            xn[a - XN:b - XN] = bytes(b - a)
        print('%s | S %x %x %x | %s | %s | scr %08x dg %08x xn %08x recs %08x' % (
            head, st.v[0], st.v[1], st.v[2], ' '.join(s.log) or '-', out.split(' ')[0], fnv(s.screen()),
            fnv(bytes(dg)), fnv(bytes(xn)), fnv(e.read(RECS, RECORD * cnt))), flush=True)
        e.write(RECS, bytes(RECORD * cnt))
    return first + count


def main():
    exe, game = sys.argv[1], sys.argv[2]
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 60
    houses, ships = model_ids(game)
    sc = Scene(exe, game)
    n = block(sc, random.Random(seed), houses, ships, count, 0)
    for i, (region, location, kind, cases) in enumerate(STARTS):
        print('start %d %d %s' % (region, location, kind), flush=True)
        n = block(Scene(exe, game, start=(region, location, kind)), random.Random(seed * 1000 + i + 1),
                  houses, ships, cases, n)


if __name__ == '__main__':
    main()
