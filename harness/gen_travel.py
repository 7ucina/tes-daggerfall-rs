"""travel.c rules on a booted machine (tests/travel.rs): pixel cost 9D242,
transport 9D39E (via the real 8E3F7 walk and 9D304), journey time 9CEC4
(planning and making the journey, the screen-copy path through the
heap), the fare 9D61E, planning 9CC3F, finding a location by name 9CACB.

Hooks: terrain 20057 answers terrain(x, z) below (the test computes the
same; calls are counted, not logged); 2001F is recorded. A journey made
passes time for real (4AB2F, time.rs): its callees as gen_time stubs them
(timestubs, the world update's rumours stubs), logged apart, the log's
length and digest the line's last field. The
membership walks 702A0 and 70308 run for real over the inventory tree,
which holds memberships (kind 0Ah: guild byte +49h, faction word +4Ah)
besides items; 7F2A8 can afford runs for real. DGROUP and the arena are restored
from a snapshot before every case.

Line: kind case seed | overrides | result | calls | digests | time log
(a faulting journey's result is 'fault')"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import leakcheck  # noqa: E402
import emu  # noqa: E402
import timestubs  # noqa: E402
from fill import fill, fnv  # noqa: E402

PLY, CLS, OBJS, POS, LOCS, NAMES, QUERY, SCREEN = (
    0x300000, 0x301000, 0x302000, 0x303000, 0x304000, 0x305000, 0x306000, 0x310000)
DG = (0x170000, 0x46000)
ARENA = (0x1000000, 0x20000)
WATCH = [(PLY, 0x300), (CLS, 0x40), (0x190ce0, 0x90), (0x1aa660, 0x50), (0x178a0e, 2), (0x188a40, 0x90)]


def terrain(x, z):
    return ((x >> 12) ^ (z >> 11)) % 9


e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
snap = [(a, e.read(a, n)) for a, n in (DG, ARENA)]
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
calls, answers = [], {}
# 20057 (the terrain at x, z) answers terrain() and counts its calls in
# TERMS: written as code over the routine (it is called every minute time
# passes; a Python stub there cost more than the rest of the run)
TERMS = 0x7f0000
e.write(0x20057, bytes.fromhex('5251' '89d1' 'c1e90b' 'c1e80c' '31c8' '31d2' 'b909000000' 'f7f1' '89d0'
                               'ff05') + struct.pack('<I', TERMS) + bytes.fromhex('595ac3'))
# push edx; push ecx; ecx = z >> 11; eax = (x >> 12) ^ ecx; eax %= 9 (div);
# inc [TERMS]; pop ecx; pop edx; ret
e.record(0x2001f, 'H', calls, regs=())
tlog = timestubs.TimeLog()
timestubs.install(e, tlog)


def inventory(n):
    """A tree of up to 6 objects under the player object at OBJS (kind 2
    items of groups 17h/other, memberships 0Ah); child/sibling links at
    +3F/+37; spec kind:group:sub:nest:guild:faction:first-byte."""
    e.write(OBJS, bytes(0x1000))
    e.w32(0x195aa0, OBJS)
    items, spec = [], []
    for k in range(r.randrange(0, 7)):
        o = OBJS + 0x100 * (k + 1)
        e.write(o, fill(n * 16 + 8 + k, 0x80))
        kb, g, w = r.choice([2, 2, 2, 1, 3, 0xA, 0xA]), r.choice([0x17, 0x17, 2, 0x1b]), r.choice([0, 1, 2])
        nest = 1 if k and r.random() < 0.3 else 0
        gb = r.choice([0x40, 0x40, 0x41, 0, 0x91, r.randrange(256)])
        fw = r.choice([0, 0, 1, r.randrange(0x10000)])
        b0 = r.choice([0, 10, 50, 95, 100, 200])
        spec.append('%x:%x:%x:%d:%x:%x:%x' % (kb, g, w, nest, gb, fw, b0))
        e.w8(o, kb)
        e.w32(o + 0x37, 0)
        e.w32(o + 0x3f, 0)
        e.w8(o + 0x47, b0)
        e.w8(o + 0x49, gb)
        e.w16(o + 0x4a, fw)
        e.w16(o + 0x47 + 0x20, g)
        e.w16(o + 0x47 + 0x22, w)
        items.append(o)
    first = 0
    for k, o in enumerate(items):  # chain siblings; nest some as children (spec's 4th field)
        if spec[k].split(':')[3] == '1':
            parent = items[k - 1]
            e.w32(o + 0x37, e.u32(parent + 0x3f))
            e.w32(parent + 0x3f, o)
        else:
            e.w32(o + 0x37, first)
            first = o
    e.w32(OBJS + 0x3f, first)
    return ','.join(spec) or '-'


def common(n):
    for a, b in snap:
        e.write(a, b)
    e.write(PLY, fill(n * 16, 0x300))
    e.write(CLS, fill(n * 16 + 1, 0x40))
    e.w32(0x195be0, PLY)
    e.w32(0x195bec, CLS)
    inv = inventory(n)
    opts = r.choice([0, 2, 8, 0x10, 0x18, 0x20, 0x2a, 0x3a, r.randrange(0x40)])
    e.w16(0x178a0e, opts)
    e.w32(PLY + 0x78, r.choice([0, 0, 7]))
    e.w8(0x196285, r.choice([0, 0, 0, 1]))
    e.w32(0x1aa69c, r.choice([0x100, 0xc0, 0x80, r.randrange(0x200)]))
    e.w32(0x1aa674, r.choice([0, 0, 3, 30, r.randrange(200)]))
    e.w32(0x1aa680, r.choice([0, 59, 60, 1439, 1500, r.randrange(20000)]))
    e.w8(0x190ce8, r.choice([0, 1]))
    e.w16(0x12ac04, r.choice([r.randrange(-20, 340), 0x27, 0x28, 0x117, 0x118, 0x119]) & 0xFFFF)
    e.w16(0x12ac06, r.choice([r.randrange(-20, 220), 0x1f, 0x20, 0x8b, 0x8c, 0x8d]) & 0xFFFF)
    e.w8(0x1aa6a6, r.choice([0, 0x64, 7]))
    e.w32(0x1aa698, r.choice([0, 0, 1]))
    e.w32(0x143550, SCREEN)
    e.write(SCREEN, fill(n * 16 + 2, 0xFA00))
    return ('%x %x %x %x %x %x %x %x %x %x %x' % (
        opts, e.u32(PLY + 0x78), e.u8(0x196285), e.u32(0x1aa69c), e.u32(0x1aa674), e.u32(0x1aa680),
        e.u8(0x190ce8), e.u16(0x12ac04), e.u16(0x12ac06), e.u8(0x1aa6a6), e.u32(0x1aa698)) + ' %s' % inv)


def coord():
    return r.choice([r.randrange(0, 1000 << 15), r.randrange(-(20 << 15), 20 << 15) & 0xFFFFFFFF,
                     r.randrange(0, 500) << 15, (r.randrange(0, 1000 << 15) - 0x4000) & 0xFFFFFFFF])


def locations(n):
    count = r.randrange(0, 12)
    e.w32(0x196a28, count)
    e.w32(0x196a9c, LOCS)
    e.w32(0x196a7c, NAMES)
    e.write(LOCS, fill(n * 16 + 3, 0x11 * 12))
    e.write(NAMES, bytes(0x20 * 12))
    spec = []
    words = ['Daggerfall', 'Wayrest', 'Sentinel', 'Daggerford', 'the Ruins', 'The Castle', 'Wayrest Hall',
             'Glenpoint', 'dagger', 'Theatre', 'Thebes', 'the']
    for i in range(count):
        w, f = r.choice(words), r.choice([0x40, 0x40, 0xc0, 0, 0x41])
        spec.append('%s:%x' % (w.encode().hex(), f))
        e.write(NAMES + 0x20 * i + 4, w.encode() + b'\0')
        e.w8(LOCS + 0x11 * i + 7, f)
    mf = r.choice([0, 0, 8])
    e.w8(0x195ae8, mf)
    return count, '%x;%s' % (mf, ','.join(spec) or '-')


for n in range(4000):
    leakcheck.case(e)
    kind = r.choice(['cost', 'transport', 'time', 'time', 'fare', 'plan', 'find'])
    over = common(n)
    calls.clear()
    tlog.clear()
    e.w32(TERMS, 0)
    seed = r.getrandbits(32)
    if kind == 'cost':
        x, z = r.getrandbits(32), r.getrandbits(32)
        args = '%x %x' % (x, z)
        res = e.call(0x9d242, eax=x, edx=z)
    elif kind == 'transport':
        args = '-'
        res = e.call(0x9d39e)
    elif kind == 'time':
        c = [coord() for _ in range(4)]
        if r.random() < 0.5:  # a nearby destination
            c[2] = (c[0] + r.randrange(-(300 << 15), 300 << 15)) & 0xFFFFFFFF
            c[3] = (c[1] + r.randrange(-(300 << 15), 300 << 15)) & 0xFFFFFFFF
        go = r.choice([0, 1])
        args = '%x %x %x %x %x' % (*c, go)
        try:
            res = e.call(0x9cec4, eax=c[0], edx=c[1], ebx=c[2], ecx=c[3], stack=[go])
        except (emu.Fault, emu.Hang):
            res = 'fault'
    elif kind == 'fare':
        args = '-'
        res = e.call(0x9d61e)
    elif kind == 'plan':
        cnt, locs = locations(n)
        sel = r.choice([0xFFFFFFFF, r.randrange(max(cnt, 1))])
        e.w32(0x1889bd, sel)
        e.w32(0x195aa4, POS)
        e.write(POS, fill(n * 16 + 4, 0x20))
        for f in (7, 0xf):
            e.w32(POS + f, r.randrange(0, 1000 << 15))
        pos = [e.u32(POS + 7), e.u32(POS + 0xf)]
        args = '%x %x %x %s' % (sel, pos[0], pos[1], locs)
        res = e.call(0x9cc3f)
    else:
        cnt, locs = locations(n)
        q = r.choice(['Daggerfall', 'daggerf', 'WAYREST', 'Ruins', 'the Ruins', 'Castle', 'Way', 'x', '', 'dagger', 'atre', 'Theatre', 'bes', 'the'])
        e.write(QUERY, q.encode() + b'\0')
        args = '%s %s' % (q.encode().hex() or '-', locs)
        res = e.call(0x9cacb, eax=QUERY)
    # DGROUP below the start-up stack (1B4000h+: boot's residue, not modelled)
    ds = ' '.join('%08x' % fnv(e.read(a, k)) for a, k in WATCH + [ARENA, (0x170000, 0x44000)])
    res = res if res == 'fault' else '%x %d' % (res, e.u32(TERMS))
    print('%s %d %s | %s | %s | %s | %s | %s' % (kind, n, args, over, res, ' ; '.join(calls) or '-', ds,
                                               timestubs.time_digest(tlog)))
