"""talk.c (tests/talk.rs): starting a conversation 15674 (disposition,
refusals, the language fee's start) with 713B3, the language fee's steps
15A50, a creature's garbled speech 169D4, the topic answer 166C5 and the
distance to a topic's place 1811D, on a booted machine restored before
every case. The faction walk 192EE, membership walk 70308, resistance
tally 679BB, worn-enchantment check 67C04, object search 8E925, heap and
checked strcat run for real; the rest is stubbed and recorded.

Line: OP case seed | fills | writes | args | result calls | digests.
fills: addr:size:fillseed,...  writes: addr:hex,... (applied after the
fills, in order)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

REC, OBJ, PB, PO, FACS, EQ, CTRL, WORDS, W, POS, TOPIC, ANS, KIDS = (
    0x300000, 0x301000, 0x302000, 0x303000, 0x304000, 0x306000, 0x307000, 0x308000, 0x309000,
    0x30A000, 0x30B000, 0x30C000, 0x30D000)
BUFS = [(REC, 0x400), (OBJ, 0x400), (PB, 0x400), (PO, 0x60), (FACS, 0x2000), (EQ, 0x100),
        (CTRL, 0x10), (WORDS, 0x100), (W, 0x60), (POS, 0x60), (TOPIC, 0x40), (ANS, 0x100), (KIDS, 0x400)]

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
snap = dos.Snapshot(e, d)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 4000
calls, answers = [], {}


def rec(addr, tag, regs, ret_key=None):
    e.record(addr, tag, calls, regs=regs, ret=(lambda: answers[ret_key]) if ret_key else None)


rec(0x3F09F, 'M', ('eax',))
rec(0x7CBA1, 'N', ('eax',))
rec(0x59973, 'P', ('eax',), 'person')
rec(0x16AA3, 'F', ('eax',))
rec(0x14AE8, 'C', ('eax',))
rec(0x7DDC9, 'Q', ('eax',))
rec(0x4AB2F, 'T', ('eax',))
rec(0x4A044, 'W', ('eax',), 'word')
rec(0x17DE3, 'K', ('eax',), 'known')
rec(0x287BD, 'R', ('eax', 'edx'))
rec(0xC7FD9, 'D', ('eax', 'edx', 'ebx', 'ecx'), 'dist')


def w16(v):
    return (v & 0xFFFF).to_bytes(2, 'little')


def w32(v):
    return (v & 0xFFFFFFFF).to_bytes(4, 'little')


def world(n, writes):
    """Player block and object, its inventory (a membership, enchanted
    items), equipment, factions."""
    writes += [(0x195BE0, w32(REC)), (0x195AA0, w32(PO)), (0x195BF8, w32(CTRL)),
               (0x196268, bytes([r.choice([0, 1, 2, r.randrange(64)])])),
               (CTRL, w16(r.choice([0, 0, 4, r.getrandbits(16)]))),
               (REC + 0x40, w16(r.getrandbits(16))),
               (REC + 0x2A, w16(r.choice([r.randrange(0, 101), r.randrange(-10, 10), 99]))),
               (REC + 0x224, bytes([r.choice([0, 0, 5, 0xF6, r.randrange(256)])]))]
    for k in range(5):
        writes.append((REC + 0x91 + 2 * k, w16(r.choice([0, 10, -10, 30, -30, r.randrange(-100, 101)]))))
    # equipment: empty, or one item with enchantment 1Ah(0/1) first
    slots = bytearray(4 * 0x1B)
    if r.random() < 0.5:
        s = r.randrange(0x1B)
        slots[4 * s:4 * s + 4] = w32(EQ)
        writes.append((EQ + 0x47 + 0x43, w16(r.choice([0x1A, 0x1A, 0x19, -1]))))
        writes.append((EQ + 0x47 + 0x45, w16(r.choice([0, 0, 1]))))
    writes.append((REC + 0x16F, bytes(slots)))
    # factions: a tree of 1..12 records under [19672C]
    nf = r.randrange(1, 13)
    ids = []
    parents = []
    for i in range(nf):
        f = FACS + 0x5C * i
        fid = r.choice([r.randrange(1, 1000), 0x200, 0x326, 0x34A, 0x7FFF, 0x8001])
        ids.append(fid)
        parent = r.choice([-1, -1] + list(range(i)))
        parents.append(parent)
        writes += [(f, bytes([r.choice([1, 2, 3, 4, 4, 5, 6, 7, 8, 9, 0xE, 0xF])])),
                   (f + 1, bytes([r.choice([0, 1, 2, 0xFF, r.randrange(64)])])),
                   (f + 0x1D, w16(r.choice([0, 15, -15, 40, -40, r.randrange(-100, 101)]))),
                   (f + 0x21, w16(fid)), (f + 0x33, w16(r.choice([0, 3, 999, 1000, 1001]))),
                   (f + 0x36, bytes([r.choice([0, 1, 2, 3, 4, 5, 9])])),
                   (f + 0x50, w32(0)), (f + 0x54, w32(0)),
                   (f + 0x58, w32(FACS + 0x5C * parent if parent >= 0 else 0))]
    last = {}
    first = 0
    for i, p in enumerate(parents):
        f = FACS + 0x5C * i
        prev = last.get(p)
        if prev is None:
            if p < 0:
                first = f
            else:
                writes.append((FACS + 0x5C * p + 0x54, w32(f)))
        else:
            writes.append((prev + 0x50, w32(f)))
        last[p] = f
    writes.append((0x19672C, w32(first)))
    # inventory: a knightly membership and enchanted items under PO
    kids = []
    if r.random() < 0.5:
        kids.append(('m', r.choice([0x80, 0x81, 0x40, 0xFF]), r.choice(ids + [5]), r.randrange(10)))
    for _ in range(r.choice([0, 0, 1, 2])):
        kids.append(('i',))
    writes.append((PO + 0x3F, w32(0)))
    prev = 0
    for i, k in enumerate(kids):
        o = KIDS + 0x100 * i
        writes += [(o + 0x37, w32(0)), (o + 0x3F, w32(0)), (o + 0x43, w32(PO)), (o + 0x3B, w32(prev))]
        if k[0] == 'm':
            writes += [(o, bytes([0xA])), (o + 0x47, bytes([k[3]])), (o + 0x49, bytes([k[1]])),
                       (o + 0x4A, w16(k[2]))]
        else:
            pairs = b''
            for _ in range(r.randrange(0, 4)):
                pairs += w16(r.choice([0xE, 0x19, 3])) + w16(r.choice([5, 100, 0, 1, 2, 3, 4]))
            pairs += w16(-1)
            writes += [(o, bytes([2])), (o + 0x8A, pairs)]
        if prev:
            writes.append((prev + 0x37, w32(o)))
        else:
            writes.append((PO + 0x3F, w32(o)))
        prev = o
    return ids


def apply(fills, writes):
    for a, n, s in fills:
        e.write(a, fill(s, n))
    for a, b in writes:
        e.write(a, b)


def digests():
    top = d.arena
    # DGROUP below the start-up stack (1B4000h+: boot's residue, not modelled)
    out = [fnv(e.read(0x170000, 0x44000)), fnv(e.read(0x1000000, top - 0x1000000))]
    out += [fnv(e.read(a, n)) for a, n in BUFS]
    return ' '.join('%08x' % x for x in out) + ' %x' % e.u32(emu.RAND_SEED)


for n in range(count):
    snap.restore()
    op = r.choice(['start'] * 4 + ['fee'] * 3 + ['garble', 'answer', 'answer', 'dist']
                  + ['event', 'event', 'endevent', 'rumour', 'rumclear'])
    seed = r.getrandbits(32)
    fills = [(a, sz, n * 16 + k) for k, (a, sz) in enumerate(BUFS)]
    writes = [(emu.RAND_SEED, w32(seed))]
    for a, sz, s in fills:
        e.write(a, fill(s, sz))
    ids = world(n, writes)
    answers.update(person=PB, word=WORDS + 16 * r.randrange(8), known=r.choice([0, 1]),
                   dist=r.choice([0, 0x7FF, 0x800, 0x801, r.getrandbits(16), r.getrandbits(32)]))
    writes.append((WORDS, b''.join((bytes([0x61 + k]) * r.randrange(1, 6) + b' ').ljust(16, b'\0')
                                   for k in range(8))))
    args = ''
    if op == 'start':
        kind = r.choice([8, 8, 0x12, 0x12, 0x35, 0x35, 4, 0x13])
        blk = PB if kind in (8, 0x35) else OBJ + 0x47
        fid = r.choice(ids + [0x200, 0x200, 999])
        writes += [(OBJ, bytes([kind])), (OBJ + 0x19, w16(r.choice([0, 0, 0x8000, 0x7FFF]))),
                   (OBJ + 0x1D, w16(r.choice([0, 0, 1, 3]))),
                   (blk + 0x227, w16(fid)), (blk + 0x40, w16(r.getrandbits(16)))]
        if kind == 0x12:
            writes.append((OBJ + 0x47 + 0x43, bytes([r.choice([r.randrange(0x2B), r.randrange(0x2B, 0x40),
                                                                0, 0x2A, 0x2B])])))
        apply([], writes)
        calls.clear()
        e.call(0x15674, eax=OBJ)
        res = '-'
    elif op == 'fee':
        steps = r.randrange(1, 5)
        writes += [(0x1966B9, bytes([r.choice([1, 1, 1, 0])])), (0x1966B6, bytes([r.choice([0, 1, 2, 3, 4])])),
                   (0x195D34, w32(r.choice([0, 10, 50, 75, -20, r.randrange(-30, 100)]))),
                   (0x195D58, w32(r.choice([0, 10, 60, r.getrandbits(16)]))),
                   (0x1965E0, w32(OBJ)),
                   (REC + 0x85, w32(r.choice([0, 5, 50, 1000, r.getrandbits(32)]))),
                   (REC + 0x28, w16(r.choice([0, 60, -5, r.getrandbits(16)])))]
        apply([], writes)
        script = [r.choice([1, 2, 0]) for _ in range(steps)]
        args = ' '.join('%x' % a for a in script)
        out = []
        calls.clear()
        for a in script:
            e.w8(0x196271, a)
            out.append('%x' % e.call(0x15A50))
        res = ','.join(out)
    elif op == 'garble':
        sk = r.choice([0x10, 0x11, 0x12, r.randrange(0x23)])
        writes += [(0x1966A8, w16(sk)), (0x1966A6, w16(r.randrange(16))),
                   (REC + 0x9D + 6 * sk, w16(r.choice([0, 50, 100, 101, -5, r.randrange(0, 101)])))]
        apply([], writes)
        calls.clear()
        res = '%x' % e.call(0x169D4, eax=0x31337)
    elif op in ('event', 'endevent'):
        region = r.choice([0, 1, 17, 61, r.randrange(62)])
        event = r.choice([0x12, 0x12, r.randrange(0x1D), r.randrange(0x1D)])
        base = 0x18F044 + 0x50 * region
        writes.append((base, bytes(r.choice([0, 0, 1]) if k >= 0x1D else r.randrange(256)
                                   for k in range(0x4E))))
        apply([], writes)
        args = '%x %x' % (region, event)
        calls.clear()
        try:
            e.call(0x13E17 if op == 'event' else 0x13F06, eax=region, edx=event)
            res = 'ok'
        except (emu.Fault, emu.Hang):  # no faction of kind 1: the dice divide by zero
            res = 'fault'
    elif op in ('rumour', 'rumclear'):
        writes += [(0x1940DA, bytes([r.choice([0, 8, 0xFF, 0xF7])])), (0x196470, w32(r.getrandbits(16)))]
        apply([], writes)
        kind = r.choice(['none', 'freed', 'alloc', 'alloc'])
        size = r.choice([0x10, 0x100, 0x1234])
        args = '%s %x' % (kind, size)
        if kind == 'alloc':
            e.w32(0x178E54, e.call(0xA00AF, eax=size, edx=0x1702CC, ebx=0x10))
        else:
            e.w32(0x178E54, 0 if kind == 'none' else 0x97979797)
        calls.clear()
        if op == 'rumour':
            e.call(0x13D2D, eax=0x31337)
        else:
            e.call(0x13DB6)
        res = 'ok'
    else:
        # topic state, a world tree with the topic's place, the player's position
        tid = r.getrandbits(32)
        writes += [(0x1965DC, w32(r.choice([2, 2, 0, 1]))), (0x195D28, w32(TOPIC)),
                   (TOPIC + 4, w16(r.choice([0, 0, 0, 5]))), (TOPIC + 0x12, w32(r.choice([TOPIC + 0x20] * 3 + [0]))),
                   (TOPIC + 0x20 + 0x14, w32(tid)),
                   (0x1965E8, w32(r.randrange(8))), (0x19657C, w32(ANS)), (0x196590, w32(FACS)),
                   (FACS + 0x21, w16(r.choice([0x326, 0x34A, 7]))),
                   (0x195AC4, w32(W)), (0x195AA4, w32(POS)), (0x1789FA, bytes([r.choice([1, 1, 0, 2])])),
                   (W + 0x1F, w32(tid ^ 1)), (W + 0x37, w32(0))]
        tgt = KIDS + 0x300
        writes += [(W + 0x3F, w32(tgt)), (tgt + 0x1F, w32(tid)), (tgt + 0x37, w32(0)), (tgt + 0x3F, w32(0)),
                   (tgt + 0x43, w32(W))]
        for i in range(8):
            writes.append((ANS + 6 * i, w16(r.choice([0, 0x1234, 0x8001, -3])) + w16(r.choice([0, 0x55, 0x9000]))
                           + w16(r.choice([0, 0, 7]))))
        apply([], writes)
        calls.clear()
        if op == 'answer':
            alt = r.choice([0, 1])
            args = '%x' % alt
            res = '%x' % e.call(0x166C5, eax=alt)
        else:
            res = '%x' % e.call(0x1811D, eax=TOPIC + 0x20)
    print('%s %d %x | %s | %s | %s | %s %s | %s' % (
        op, n, seed, ','.join('%x:%x:%d' % f for f in fills),
        ','.join('%x:%s' % (a, b.hex()) for a, b in writes if b), args or '-',
        res, ' ; '.join(calls) or '-', digests()))
