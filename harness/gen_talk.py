"""talk.c (tests/talk.rs): starting a conversation 15674 (disposition,
refusals, the language fee's start) with 713B3, the language fee's steps
15A50, a creature's garbled speech 169D4, the topic answer 166C5 and the
distance to a topic's place 1811D; the conversation proper 14AE8 (also
run from 15674 and 15A50) with its reaction roll 19067, greeting 18ACE /
18BDC, topic lists 17E5B / 174C3, log 17055 / 16B91 and end 15F4E; on a
booted machine restored before every case, TEXT.RSC opened afresh (a
synthetic font, as gen_textrsc). The faction walk 192EE, membership walk
70308, resistance tally 679BB, worn-enchantment check 67C04, object
search 8E925, the question 7DDC9 (its box 3F09F stubbed), the building
record 7DF35, TEXT.RSC's records 4A6B5 / 4A044, the face picture 16AA3
(FACES.CIF / CHLD00I0.RCI, read into the face block), heap and the
checked string routines run for real; the rest is stubbed and recorded (50069
too: a case the game ends there gives 'exit').

Line: OP case seed flag | fills | writes | args | result calls | digests.
flag: U where the original ran a text handler the port lacks (the port
may give None there). fills: addr:size:fillseed,...  writes:
addr:hex,... (applied after the fills, in order)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import bound  # noqa: E402
from fill import fill, fnv  # noqa: E402

REC, OBJ, PB, PO, FACS, EQ, CTRL, WORDS, W, POS, TOPIC, ANS, KIDS = (
    0x300000, 0x301000, 0x302000, 0x303000, 0x304000, 0x306000, 0x307000, 0x308000, 0x309000,
    0x30A000, 0x30B000, 0x30C000, 0x30D000)
WB, RECS, QOBJ, PERS, PLACES, QSTR, RUMS = (0x310000, 0x311000, 0x312000, 0x313000, 0x313800,
                                           0x314000, 0x314400)
DIRBUF, SCR, FONT, NAME = 0x320000, 0x340000, 0x360000, 0x3F0000
BUFS = [(REC, 0x400), (OBJ, 0x400), (PB, 0x400), (PO, 0x60), (FACS, 0x2000), (EQ, 0x100),
        (CTRL, 0x10), (WORDS, 0x100), (W, 0x60), (POS, 0x60), (TOPIC, 0x40), (ANS, 0x100), (KIDS, 0x400),
        (WB, 0x40), (RECS, 0x400), (QOBJ, 0x800), (PERS, 0x400), (PLACES, 0x400), (QSTR, 0x100),
        (RUMS, 0x100)]
# digested only: the RSC directory and topic list, the scratch texts, low memory
SEEN = [(DIRBUF, 0x14000), (SCR + 90000, 0x800), (SCR + 95000, 0x800), (0, 0x10000)]
ROSTER = 0x179D0C

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
bound.text(e)   # 3D412's scan and the expander's frame buffer (text.rs)
import fastcopy  # noqa: E402
# 169D4's runaway strcat (a word copied onto itself, 32h bytes on) runs
# through all memory to its fault: copied at host speed, the last pairs
# and the fault emulated (fastcopy.py)
fastcopy.install(e)
snap = dos.Snapshot(e, d)
# the creature careers' tongues (talk.rs TONGUES)
import struct  # noqa: E402
_rsc = dos.host_bytes(os.path.join(sys.argv[2], 'ARENA2', 'TEXT.RSC'))
_dir = [struct.unpack_from('<HI', _rsc, 2 + 6 * k) for k in range(struct.unpack_from('<h', _rsc, 0)[0] // 6)]
# records short enough for a word: 169D4 appends 4A044's text (at 190FE4)
# to 191016, 32h bytes on, so a longer one copies onto itself through all
# memory
REAL_IDS = [i for (i, a), (_, b) in zip(_dir, _dir[1:]) if i != 0xFFFF and b - a < 0x28]
TONGUES = sorted({e.u16(0x179ACC + 4 * c + 2) for c in range(0x2B)})
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 4000
calls, answers = [], {}
images = []


def rec(addr, tag, regs, ret_key=None, pop=0, unless=None):
    e.record(addr, tag, calls, regs=regs, ret=(lambda: answers[ret_key]()) if ret_key else None, pop=pop,
             unless=unless)


rec(0x3F09F, 'M', ('eax',))
rec(0x7CBA1, 'N', ('eax',))
rec(0x59973, 'P', ('eax',), 'person')
rec(0x17DE3, 'K', ('eax',), 'known')
# 287BD (the town map note) runs for real, its file load 6CB53 with it
# 1664A's quest message 4A748 runs for real (the quest's QRC, read
# through the data paths the cases set)
rec(0xC7FD9, 'D', ('eax', 'edx', 'ebx', 'ecx'), 'dist')
# 41347 runs for real in block 6 (REAL41), its lines of sight 23C72 logged "V"
REAL41 = [False]
rec(0x41347, 'G', (), 'seen', unless=lambda ret: REAL41[0])
rec(0x23C72, 'V', ('eax', 'edx'), 'sight')
rec(0x40C87, 'S', ('eax',))
rec(0x12DB50, 'X', ('eax',))
# the picture loads; 1D2F0 and 1D46A load RUMOR.DAT for real
rec(0x6CB53, 'I', ('eax', 'edx'), 'image',
    unless=lambda ret: 0x1D2F0 <= ret < 0x1D54B or 0x287BD <= ret < 0x28940)
rec(0x411BF, 'A', ('eax', 'edx'))
rec(0x12B136, 'Z', ())


def keeper(m):
    """342E3, the building's keeper among the quests, runs for real
    (quest.rs building_keeper), logged "B building"; the answer the stub
    once drew is still drawn, unused, so the random stream doesn't move."""
    answers['npc']()
    calls.append('B %x' % m.reg('eax'))
    return emu.PASS


e.stub(0x342E3, keeper)
rec(0x2CE9E, 'Q', ('eax', 'edx', 'ebx'), 'symbol')
e.fatal_box('E', calls)
# 4AB2F (the fee's journey) passes time for real: its callees as
# gen_time stubs them (timestubs), logged into tlog, its length and digest
# the line's last field; the notice line 7CBA1, the rumour text's
# 342E3/2CE9E and the fatal box stay this generator's own
import timestubs  # noqa: E402
tlog = []
timestubs.install(e, tlog, skip={0x7cba1, 0x342e3, 0x2ce9e, 0x50069})


def list_item(m):
    """17A61 (5 arguments, the width on the stack): 174C3's places pass a
    colour never set (L4, without it)."""
    if m.u32(m.reg('esp')) == 0x176B0:
        calls.append('L4 %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.stack_arg(0)))
    else:
        calls.append('L %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'),
                                           m.stack_arg(0)))
    m.pop_args = 4


e.stub(0x17A61, list_item)

# a text handler the port lacks ran (gen_textrsc's flag U)
PORTED = set(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'src',
                               'text_ported.txt')).read().split())
# and those needing the conversation's hooks (TextHooks::hint)
PORTED |= set(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'src',
                                'text_talk_ported.txt')).read().split())
hit = [0]
NOTED = [False]
STALE = []
NOTE = [None]


def _noted(uc, a, size, _):
    NOTED[0] = True


def _dir_stale(uc, a, size, _):
    # 3D412's directory-size slot [ebp-18h] before its 2-byte read: no
    # TEXT.RSC handle at [195D6C] here reads nothing, so the original
    # keeps this stale stack word
    ebp = uc.reg_read(emu.UC_X86_REG_EBP)
    STALE.append(int.from_bytes(uc.mem_read(ebp - 0x18, 2), 'little'))


e.uc.hook_add(emu.UC_HOOK_CODE, _noted, begin=0x287BD, end=0x287BD)
e.uc.hook_add(emu.UC_HOOK_CODE, _dir_stale, begin=0x3D43A, end=0x3D43A)


def extra():
    """The line's optional tail: ' | stale:W,W' when 3D412 read stale
    words, ' | files:DIGEST' when 287BD ran (the DOS model's files)."""
    out = ''
    if NOTE[0]:
        out += ' | note:%s:%s' % (NOTE[0][0], NOTE[0][1].hex())
    if STALE:
        out += ' | stale:' + ','.join('%x' % v for v in STALE)
    if NOTED[0]:
        out += ' | files:%08x' % fnv('\n'.join('%s:%x:%08x' % (k, len(v), fnv(bytes(v)))
                                              for k, v in sorted(d.files.items())).encode())
    return out


def dispatch(uc, a, size, _):
    if '%x' % e.u32(e.reg('eax') + 5) not in PORTED:
        hit[0] = 1
        if os.environ.get('UNPORTED_LOG'):
            sys.stderr.write('unported %x\n' % e.u32(e.reg('eax') + 5))


e.uc.hook_add(emu.UC_HOOK_CODE, dispatch, begin=0x46625, end=0x46625)


def font():
    """gen_textrsc's synthetic font."""
    e.w32(0x12da74, FONT + 0x100)
    for i in range(-0x21, 0xDF):
        e.w16(FONT + 0x100 + 6 + 4 * i, (i * 7) % 11 + 1)


def w16(v):
    return (v & 0xFFFF).to_bytes(2, 'little')


def w32(v):
    return (v & 0xFFFFFFFF).to_bytes(4, 'little')


def world(n, writes):
    """Player block and object, its inventory (a membership, enchanted
    items), equipment, factions."""
    if r.random() < 0.7:
        # the data paths (empty in the booted session: no data file opens)
        writes += [(0x1917E4, b'c:\\dagger\\arena2\\\0'), (0x191834, b'd:\\dagger\\arena2\\\0')]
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
                   (f + 0x1D, w16(r.choice([0, 15, -15, 29, 30, 31, 40, -40, r.randrange(-100, 101)]))),
                   (f + 0x21, w16(fid)), (f + 0x33, w16(r.choice([0, 3, 999, 1000, 1001]))),
                   (f + 0x36, bytes([r.choice([0, 1, 2, 3, 4, 5, 9])])),
                   (f + 0x50, w32(0)), (f + 0x54, w32(0)),
                   (f + 0x58, w32(FACS + 0x5C * parent if parent >= 0 else 0))]
    # allies (+38h) and enemies (+44h): other records, rarely an id
    for i in range(nf):
        for k in range(6):
            v = r.choice([0, 0, 0, FACS + 0x5C * r.randrange(nf), FACS + 0x5C * r.randrange(nf),
                          r.randrange(1000)])
            writes.append((FACS + 0x5C * i + 0x38 + 4 * k, w32(v)))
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
    for _ in range(r.choice([0, 0, 1, 1, 2, 3])):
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


def convo(writes, ids):
    """The conversation's world: building records under [195BDC], the
    world tree and the player's position (1811D), running quests under
    [195A00] with people (section 3) and places (section 4), and the
    globals 14AE8 and its callees read."""
    nrec = r.choice([0, 1, 3, 6, 12])
    wid, tid = r.getrandbits(32), r.getrandbits(32)
    writes += [(0x195BDC, w32(WB)), (WB + 0x29, w16(nrec)), (WB + 0x2B, w32(RECS)),
               (0x195AC4, w32(W)), (0x195AA4, w32(POS)), (W + 0x1F, w32(wid)), (W + 0x37, w32(0)),
               (W + 0x3F, w32(KIDS + 0x300)), (KIDS + 0x300 + 0x1F, w32(tid)),
               (KIDS + 0x300 + 0x37, w32(0)), (KIDS + 0x300 + 0x3F, w32(0)), (KIDS + 0x300 + 0x43, w32(W))]
    for i in range(nrec):
        a = RECS + 0x1A * i
        writes += [(a + 0x18, bytes([r.choice([0, 1, 2, 5, 7, 0xC, 0xF, 0x10, 0x11, 0x20, r.randrange(256)])])),
                   (a + 0xF, bytes([r.choice([0, 8, r.randrange(256)])])),
                   (a + 0x14, w32(r.choice([wid, tid, tid, r.getrandbits(32)])))]
    # places: kind 2Bh with +15 bit 0 and a record, or not; parents earlier
    # places only (7DF35 walks a loop of parents forever)
    for j in range(8):
        a = PLACES + 0x40 * j
        writes += [(a, bytes([r.choice([0x2B, 0x2B, 0x2B, 1, 3])])),
                   (a + 0x15, w16(r.choice([1, 1, 0, 3]))),
                   (a + 0x1B, w16(r.choice(list(range(max(nrec, 1))) + [0xFFFF]))),
                   (a + 0x43, w32(r.choice([0, 0, PLACES + 0x40 * r.randrange(j)]) if j else 0))]
    for j in range(8):
        writes.append((PERS + 0x40 * j + 0x33, w32(r.choice([0, PLACES + 0x40 * r.randrange(8),
                                                             PLACES + 0x40 * r.randrange(8), OBJ]))))
    # quests
    nq = r.choice([0, 1, 1, 2, 3])
    writes.append((0x195A00, w32(QOBJ)))
    prev = QOBJ + 0x3F - 0x37
    for i in range(nq):
        q = QOBJ + 0x200 * i + 0x100
        b = q + 0x47
        n3, n4 = r.choice([0, 1, 2, 4]), r.choice([0, 1, 2, 4])
        writes += [(prev + 0x37, w32(q)), (q, bytes([r.choice([0xE, 0xE, 0xE, 4])])), (q + 0x37, w32(0)),
                   (b, bytes([r.randrange(256)])), (b + 0x24 + 6, w16(0xC0)), (b + 0x24 + 8, w16(0x60)),
                   (b + 0x16, w16(n3)), (b + 0x18, w16(n4))]
        for k in range(n4):
            a = b + 0x60 + 0x18 * k
            writes += [(a + 2, bytes([r.choice([0, 0, 0x80, r.randrange(256)])])),
                       (a + 0x10, w32(r.choice([PERS + 0x40 * r.randrange(8)] * 3 + [0])))]
        for k in range(n3):
            a = b + 0xC0 + 0x14 * k
            writes += [(a + 2, w16(r.choice([0, 0, 0x8000, r.getrandbits(16)]))),
                       (a + 0xC, w32(r.choice([PERS + 0x40 * r.randrange(8)] * 3 + [0])))]
        prev = q
    if nq == 0:
        writes.append((QOBJ + 0x3F, w32(0)))
    for k in range(8):
        writes.append((QSTR + 0x20 * k, b'Q%d some place\0' % k))
    writes.append((RUMS, b'They say the %s are restless.\0' % r.choice([b'rats', b'dead'])))
    # the list window's rows
    writes += [(0x1965B8, w32(r.choice([0, 0, 2, 5]))), (0x1965F4, w32(r.choice([0, 0, 1, 3]))),
               (0x1965F0, w32(r.choice([0xD, 4, 2]))), (0x1965E8, w32(r.choice([0, 1, 2, 3]))),
               (0x1966B8, bytes([r.choice([0, 1, 2])])),
               (0x142309, b'\0'), (0x12AC00, b'\0')]
    # the player's etiquette and streetwise, the person
    writes += [(REC + 0xA3, w16(r.choice([0, 30, 70, 100, r.randrange(101)]))),
               (REC + 0xA9, w16(r.choice([0, 30, 70, 100, r.randrange(101)]))),
               (OBJ + 0x1F, w32(r.getrandbits(32))), (OBJ + 0x1A, bytes([r.randrange(256)])),
               (OBJ + 0x43, w32(r.choice([0, 0, 0, PLACES])))]
    answers.update(seen=lambda: r.choice([0, 0, 1, 2, 3]), image=lambda: images.pop(0) if images else 0,
                   npc=lambda: r.choice([0, 0, 1]), symbol=lambda: QSTR + 0x20 * r.randrange(8))


def rumour_file(pid):
    """A synthetic RUMOR.DAT (gen_rumour's layout): a few rumours, some
    about the person `pid` (flag 2), with invented text."""
    out = b''
    for _ in range(r.randrange(0, 5)):
        body = bytes(r.choice(b'abcdefgh ijk.,') for _ in range(r.randrange(1, 40))) + b'\0'
        flags = r.choice([2, 2, 8, 1, 0x22])
        who = r.choice([pid, pid, r.getrandbits(32)])
        out += struct.pack('<HHIBBB9sHIII', 0, 0, 100, 0, flags, 0, b'', 0, who, len(body), 0) + body
    return out


def session():
    """Per case, after the restore (tests/talk.rs does the same): low
    memory and the directory buffer cleared, the font, TEXT.RSC opened,
    the scratch pointer, three heap blocks the picture loads hand out."""
    e.write(0, bytes(0x10000))
    # the directory buffer, the topic list and the scratch texts (174C3's
    # runaway list can run on through them, as far as the font)
    e.write(DIRBUF, bytes(FONT + 0x400 - DIRBUF))
    font()
    e.write(NAME, b'ARENA2\\TEXT.RSC\0')
    e.w32(0x195d78, e.call(0x9dc59, stack=[NAME, 0x200, 0]))
    e.w32(0x195c44, DIRBUF)
    e.w32(0x147954, SCR)
    images[:] = [e.call(0xA00AF, eax=0x100, edx=0x1703F0, ebx=0) for _ in range(3)]


def apply(fills, writes):
    for a, n, s in fills:
        e.write(a, fill(s, n))
    for a, b in writes:
        e.write(a, b)


def digests():
    top = d.arena
    # DGROUP below the start-up stack (1B4000h+: boot's residue, not modelled)
    out = [fnv(e.read(0x170000, 0x44000)), fnv(e.read(0x1000000, top - 0x1000000))]
    out += [fnv(e.read(a, n)) for a, n in BUFS + SEEN]
    return ' '.join('%08x' % x for x in out) + ' %x' % e.u32(emu.RAND_SEED)


# A case that faulted or ended the game may have run wild through memory
# the snapshot doesn't restore (fault lines compare the result only), and
# the port's runaway differs from the original's: before the next case
# both sides wipe what the restore leaves (tests/talk.rs mirrors it).
wild = [False]


def restore():
    NOTED[0] = False
    STALE.clear()
    NOTE[0] = None
    snap.restore()
    if wild[0]:
        e.write(0x1B6000, bytes(0x3E0000 - 0x1B6000))
        e.write(0x400000, bytes(0x1000000 - 0x400000))
        e.write(snap.top, bytes(0x2000000 - snap.top))
        wild[0] = False


def ran(res):
    """Note whether the case's result was a fault or the game's end."""
    wild[0] = 'fault' in res or 'hang' in res or 'exit' in res or 'bound' in res


def run(addr, **regs):
    """Call addr: its result in hex, 'fault', 'bound' (stopped where the
    port gives up an endless loop: compared like a fault), 'hang' (the
    budget ran out anywhere: compared on the result only) or 'exit' (the
    game ended)."""
    try:
        return '%x' % e.call(addr, **regs)
    except emu.Bound:
        return 'bound'   # where the port gives up an endless scan: compared
    except emu.Hang:
        return 'hang'
    except emu.Fault:
        return 'fault'
    except emu.GameExit:
        return 'exit'


def factions(writes, ids):
    """The talked-to faction (and its social one), the disposition."""
    f = FACS + 0x5C * r.randrange(len(ids))
    writes += [(0x196590, w32(f)), (0x196594, w32(r.choice([f, f, FACS + 0x5C * r.randrange(len(ids))]))),
               (0x195D34, w32(r.choice([-30, -1, 0, 5, 9, 10, 29, 30, 50, r.randrange(-40, 60)])))]


OPS = (['start'] * 4 + ['fee'] * 3 + ['garble', 'answer', 'answer', 'dist']
       + ['event', 'event', 'endevent', 'rumour', 'rumclear']
       + ['converse'] * 6 + ['reaction'] * 3 + ['greet'] * 3 + ['layout', 'layout', 'end'] + ['qtopics'] * 3
       + ['places'] * 2)

for n in range(count):
    restore()
    session()
    hit[0] = 0
    tlog.clear()
    rumours = None
    op = r.choice(OPS)
    seed = r.getrandbits(32)
    fills = [(a, sz, n * 16 + k) for k, (a, sz) in enumerate(BUFS)]
    writes = [(emu.RAND_SEED, w32(seed))]
    for a, sz, s in fills:
        e.write(a, fill(s, sz))
    ids = world(n, writes)
    dist = r.choice([0, 0x7FF, 0x800, 0x801, r.getrandbits(16), r.getrandbits(32)])
    known = r.choice([0, 1])
    answers.update(person=lambda: PB, known=lambda: known, dist=lambda: dist)
    if op in ('start', 'fee', 'converse', 'qtopics', 'places'):
        convo(writes, ids)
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
        res = run(0x15674, eax=OBJ)
        if res not in ('fault', 'bound', 'hang', 'exit'):
            res = '-'
    elif op == 'fee':
        steps = r.randrange(1, 5)
        factions(writes, ids)
        writes += [(0x1966B9, bytes([r.choice([1, 1, 1, 0])])), (0x1966B6, bytes([r.choice([0, 1, 2, 3, 4])])),
                   (0x195D34, w32(r.choice([0, 10, 50, 75, -20, r.randrange(-30, 100)]))),
                   (0x195D58, w32(r.choice([0, 10, 60, r.getrandbits(16)]))),
                   (0x1965E0, w32(OBJ)), (OBJ, bytes([r.choice([8, 0x35, 0x12])])),
                   (REC + 0x85, w32(r.choice([0, 5, 50, 1000, r.getrandbits(32)]))),
                   (REC + 0x28, w16(r.choice([0, 60, -5, r.getrandbits(16)])))]
        apply([], writes)
        script = [r.choice([1, 2, 0]) for _ in range(steps)]
        args = ' '.join('%x' % a for a in script)
        out = []
        calls.clear()
        for a in script:
            e.w8(0x196271, a)
            out.append(run(0x15A50))
            if out[-1] in ('fault', 'bound', 'hang', 'exit'):
                break
        res = ','.join(out)
    elif op == 'garble':
        sk = r.choice([0x10, 0x11, 0x12, r.randrange(0x23)])
        tongue = r.choice(TONGUES) if r.random() < 0.7 else r.randrange(0x24)
        # the tongue's word (4A044: the record named at 190BE4 + 4 * tongue);
        # without a real record there TEXT.RSC's scan spins (a fault)
        if r.random() < 0.9:
            writes.append((0x190BE4 + 4 * tongue, w16(r.choice(REAL_IDS))))
        writes += [(0x1966A8, w16(sk)), (0x1966A6, w16(tongue)),
                   (REC + 0x9D + 6 * sk, w16(r.choice([0, 0, 0, 10, 50, 101, -5, r.randrange(0, 101)])))]
        apply([], writes)
        calls.clear()
        # an unterminated word's strcat runs on through memory to its end
        # (about 155M instructions) and faults there, as the port does
        res = run(0x169D4, eax=0x31337, budget=200_000_000)
    elif op in ('event', 'endevent'):
        region = r.choice([0, 1, 17, 61, r.randrange(62)])
        event = r.choice([0x12, 0x12, r.randrange(0x1D), r.randrange(0x1D)])
        base = 0x18F044 + 0x50 * region
        writes.append((base, bytes(r.choice([0, 0, 1]) if k >= 0x1D else r.randrange(256)
                                   for k in range(0x4E))))
        apply([], writes)
        args = '%x %x' % (region, event)
        calls.clear()
        res = run(0x13E17 if op == 'event' else 0x13F06, eax=region, edx=event)
        if res not in ('fault', 'bound', 'hang'):
            res = 'ok'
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
    elif op in ('converse', 'reaction', 'greet', 'end', 'qtopics', 'places'):
        factions(writes, ids)
        writes += [(0x1965E0, w32(OBJ)), (OBJ, bytes([r.choice([8, 0x35, 0x35, 0x12])])),
                   (0x19626F, bytes([r.choice([0, 0, 0, 0xC])])), (0x196274, bytes([r.choice([0, 0, 0, 8])])),
                   (0x190D10, bytes([r.choice([0, 1])])), (0x1966BA, bytes([r.choice([0, 0, 1])])),
                   (0x1966B2, bytes([r.choice([0, 1, 2])])), (0x1966AE, bytes([r.choice([0, 1, 1])])),
                   (0x1966B1, bytes([r.choice([0, 0, 1, 2, 3])])),
                   (0x1966AC, w16(r.choice([0, 0, 10, -10, r.randrange(-50, 50)])))]
        for k in range(3):
            writes.append((0x1965CC + 4 * k, w32(r.choice([0, 0, 0, 5, -20, r.randrange(-10, 50), r.randrange(30, 51)]))))
        apply([], writes)
        # the face block and pictures: none, freed, or a heap block
        for at in (0x1965EC, 0x195BE8, 0x1965E4, 0x19658C, 0x1965F8):
            k = r.choice(['none', 'freed', 'alloc'])
            args += ' %s' % k
            e.w32(at, {'none': 0, 'freed': 0x97979797}[k] if k != 'alloc'
                  else e.call(0xA00AF, eax=0x40, edx=0x1703F0, ebx=1))
        e.w32(0x196598, DIRBUF + 0xFD00)
        e.write(DIRBUF + 0xFD00, fill(n * 16 + 15, 0x800))
        calls.clear()
        if op == 'converse':
            obj = r.choice([OBJ, OBJ, OBJ, 0])
            args += ' %x' % obj
            if r.random() < 0.5:  # RUMOR.DAT, read for real by 1D46A
                pid = struct.unpack('<I', [b for a, b in writes if a == OBJ + 0x1F][0])[0]
                rumours = rumour_file(pid)
                d.files['DAGGER\\RUMOR.DAT'] = bytearray(rumours)
            res = run(0x14AE8, eax=obj)
        elif op == 'reaction':
            res = run(0x19067)
        elif op == 'greet':
            fid = r.choice(ids + [0x200, 999])
            args += ' %x' % fid
            res = run(0x18ACE, eax=fid)
        elif op == 'end':
            res = run(0x15F4E)
        elif op == 'qtopics':
            mode = r.choice([4, 4, 5, 5, 6, 3])
            count0 = r.choice([0, 1, 3])
            e.w32(0x196574, count0)
            args += ' %x %x' % (mode, count0)
            res = run(0x174C3, eax=mode)
        else:
            res = run(0x17E5B)
        if op in ('end', 'places', 'qtopics') and res not in ('fault', 'bound', 'hang', 'exit'):
            res = 'ok:%x' % e.u32(0x196574)
        args = args.strip()
    elif op == 'layout':
        apply([], writes)
        calls.clear()
        e.call(0x17055)
        texts = []
        for _ in range(r.randrange(1, 5)):
            words = [bytes(r.choice(b'abcdefghij%,.') for _ in range(r.randrange(1, 12)))
                     for _ in range(r.randrange(0, 30))]
            t = b' '.join(words)
            if r.random() < 0.2:
                t = t.replace(b' ', b'\x01', 2)
            x1, x2 = r.choice([(0xBE, 0x12E), (0x86, 0xF5), (0, 40), (100, 50)])
            head = r.choice([0, 0, 1])
            texts.append('%s,%x,%x,%x' % (t.hex() or '-', x1, x2, head))
            e.write(RUMS, t + b'\0')
            e.w8(0x190D0F, head)
            e.call(0x16B91, eax=RUMS, edx=x1, ebx=0x42, ecx=x2, stack=[0xBF])
        args = ' '.join(texts)
        res = '%x:%x' % (e.u32(0x1965A8), e.u32(0x1965D8))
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
            res = run(0x166C5, eax=alt)
        else:
            res = '%x' % e.call(0x1811D, eax=TOPIC + 0x20)
    ran(str(res))
    print(('%s %d %x %s | %s | %s | %s | %s %s | %s | %s | %s' % (
        op, n, seed, 'U' if hit[0] else 'P', ','.join('%x:%x:%d' % f for f in fills),
        ','.join('%x:%s' % (a, b.hex()) for a, b in writes if b), args or '-',
        res, ' ; '.join(calls) or '-', digests(), '-' if rumours is None else rumours.hex() or 'e',
        timestubs.time_digest(tlog))) + extra())


# The lists and the ask button (converse.rs: 1889E/1839C news, 17179 topic
# lines with 17B98/17C58/17CEF, 18172/182C6 categories, 17348 the list
# click, 18F7C, 4CC82, 1625D ask with 15D47/15C18/16C87): a second pass
# after the cases above (their lines stay as they were), with the key
# test 7D068 stubbed from here on.
EXTRA = int(sys.argv[5]) if len(sys.argv) > 5 else 900
rec(0x7D068, 'J', ('eax',), 'pressed')
PEOPLE = 0x315000
QUESTS = 0x316000  # the quest root and running quests %hnt's quest messages find
OPS2 = ['news'] * 3 + ['lines'] * 3 + ['cats'] * 2 + ['click'] * 3 + ['knows'] * 2 + ['person'] * 2 + ['ask'] * 6


def news_world(writes):
    """Sections 0 (items) of the running quests, and some empty or hidden
    news words in sections 3/4."""
    for i in range(3):
        b = QOBJ + 0x200 * i + 0x100 + 0x47
        n0 = r.choice([0, 1, 2, 4])
        writes += [(b + 0x24, w16(0x100)), (b + 0x10, w16(n0))]
        for k in range(n0):
            a = b + 0x100 + 0x13 * k
            writes += [(a + 2, bytes([r.choice([0, 0, 0x80])])),
                       (a + 3, w16(r.choice([9, 9, 1]))), (a + 5, w16(r.choice([5, 5, 2]))),
                       (a + 0xF, w16(r.choice([0, 0x10, 3]))), (a + 0x11, w16(r.choice([0, 0, 7])))]
        for k in range(4):
            a = b + 0x60 + 0x18 * k
            writes += [(a + 0x14, w16(r.choice([0, 0, 5]))), (a + 0x16, w16(r.choice([0, 0, 9])))]
            a = b + 0xC0 + 0x14 * k
            writes += [(a + 0x10, w16(r.choice([0, 0, 5]))), (a + 0x12, w16(r.choice([0, 0, 9])))]


def topics(writes):
    """The topic list (at DIRBUF + FD00h) with categories and building
    records, the subject and the rows noted."""
    nt = r.choice([0, 1, 3, 6])
    writes += [(0x196598, w32(DIRBUF + 0xFD00)), (0x196574, w32(nt))]
    for k in range(16):
        a = DIRBUF + 0xFD00 + 0x13 * k
        writes += [(a, bytes([r.choice([0, 1, 2, 5, 0xE])])), (a + 3, w32(RECS + 0x1A * r.randrange(12)))]
    writes += [(0x1966B5, bytes([r.choice([0, 1, 2, 5, 0xE, 0xE])])),
               (0x1966B0, bytes([r.choice([0, 0, 1])])),
               (0x1966AE, bytes([r.choice([0, 1, 1, 2])])), (0x1966B1, bytes([r.choice([0, 0, 1, 2, 3])])),
               (0x196612, bytes(r.randrange(16) for _ in range(16))),
               (0x1964B0, bytes(r.randrange(6) for _ in range(16))),
               (0x1965A4, w32(r.choice([0, 1, 2]))), (0x1965C0, w32(r.choice([0, 1]))),
               (0x1965BC, w32(r.choice([0, 1, 2]))), (0x190D0F, b'\0')]
    for i in range(12):
        writes.append((RECS + 0x1A * i + 0x12, w16(r.choice([0, 1, 0x10, 0x8001, r.randrange(32), 0x29, 0x1A,
                                                               0x19E]))))
        if r.random() < 0.3:
            writes.append((RECS + 0x1A * i + 0x18, bytes([r.choice([0x29, 0xF, 0xA, 2])])))


def case2(n, force=False):
    """One block 2 case (force: block 5's aimed 'ask' with a running
    quest named after a real QRC and answers flagged as its messages)."""
    global r
    restore()
    session()
    hit[0] = 0
    tlog.clear()
    rumours = None
    op = r.choice(OPS2)
    if force:
        op = 'ask'
    seed = r.getrandbits(32)
    fills = [(a, sz, n * 16 + k) for k, (a, sz) in enumerate(BUFS)]
    writes = [(emu.RAND_SEED, w32(seed))]
    for a, sz, s in fills:
        e.write(a, fill(s, sz))
    ids = world(n, writes)
    convo(writes, ids)
    factions(writes, ids)
    news_world(writes)
    topics(writes)
    writes += [(0x1965E0, w32(r.choice([OBJ] * 5 + [0]))), (0x195D28, w32(TOPIC)),
               (0x1965F0, w32(r.choice([0xD, 4, 2, 0xD, -1]))), (0x196268, bytes([r.choice([0, 1, 2, 5])])),
               (0x1966B7, bytes([r.choice([0, 1, 1, 1])])), (0x1966B4, bytes([r.choice([0, 0, 1])])),
               (0x1966AA, bytes([r.randrange(256)])), (0x1789FA, bytes([r.choice([3, 1, 0])])),
               (0x12AC06, w16(r.choice([0x47, 0x4E, 0x55, 0x40, 0x70, r.randrange(200)]))),
               (0x12AC02, bytes([r.choice([0, 0, 1])])), (0x142948, w16(r.randrange(0x10000)))]
    # people of the world tree for 4CC82 (kind 8, +49h bit 80h)
    prev = 0
    for j in range(r.choice([0, 1, 3, 5])):
        o = PEOPLE + 0x80 * j
        writes += [(o, bytes([r.choice([8, 8, 2])])), (o + 0x49, bytes([r.choice([0x80, 0x80, 0])])),
                   (o + 0x37, w32(0)), (o + 0x3F, w32(0)), (o + 0x43, w32(W)), (o + 0x3B, w32(prev))]
        writes.append((prev + 0x37 if prev else KIDS + 0x300 + 0x37, w32(o)))
        prev = o
    pressed = [r.choice([0, 0, 1]) for _ in range(2)]
    if op == 'click' and r.random() < 0.6:
        # the "where is" page, its categories up or not, a row listed
        writes += [(0x1966AE, b'\1'), (0x1966B1, b'\0'), (0x1966B0, bytes([r.choice([0, 1])])),
                   (0x12AC02, bytes([r.choice([0, 1])])), (0x1965B8, w32(5)), (0x1965F4, w32(0)),
                   (0x12AC06, w16(0x47 + 7 * r.randrange(5)))]
    aim = r.random() if op == 'ask' else 1
    if force:
        aim = 0.7
    if aim < 0.4:
        # any work: answered on the person's reaction once someone is about
        writes += [(0x1966B1, b'\3'), (0x1966B0, b'\0'), (0x1789FA, bytes([r.choice([1, 1, 3])])),
                   (0x1965BC, w32(r.randrange(3)))]
        if aim < 0.2:
            writes += [(0x1966B7, b'\1'), (0x1966B4, b'\0'), (0x1965E8, w32(1)), (0x1966AE, b'\0')]
    elif aim < 0.6:
        # where is, the subject 0Eh (15C18 sets no building)
        writes += [(0x1966AE, b'\1'), (0x1966B1, b'\0'), (0x1966B0, b'\0'), (0x1966B5, b'\x0e'),
                   (0x1966B7, b'\1')]
    elif aim < 0.9:
        # the first page's answer (179A7E) a %hnt/%hnt2 record (1C6B..)
        # with no topic asked: 166C5's answer table, flagged answers a
        # quest's message
        writes += [(0x1966AE, b'\0'), (0x1966B1, b'\0'), (0x1966B4, b'\0'), (0x1966B7, b'\1'),
                   (0x1965C0, w32(1)), (0x1965A4, w32(r.randrange(3))), (0x1965BC, w32(r.randrange(3))),
                   (0x1965DC, w32(r.choice([0, 0, 1]))), (0x19657C, w32(ANS)), (0x1965E8, w32(r.randrange(4))),
                   (0x190D11, bytes([r.randrange(256)]))]
        # running quests (4BB64 walks the quest root's kind-0Eh children
        # by their number word): the number is the answer's flag byte (166C5
        # puts it in [190D11]: 1 or 80h below), sign-extended - FF80h
        # matches 80h, 0080h does not
        if r.random() < 0.7:
            nxt = 0
            for k in range(r.choice([1, 2, 3])):
                q = QUESTS + 0x100 * (k + 1)
                num = r.choice([1, 0xFF80, 0xFF80, 0x80, 2])
                writes += [(q, bytes([r.choice([0xE, 0xE, 0xE, 0xD])])), (q + 0x37, w32(nxt)),
                           (q + 0x47, w16(num))]
                nxt = q
            writes += [(0x195A00, w32(QUESTS)), (QUESTS + 0x3F, w32(nxt))]
        for k in range(4):
            writes += [(ANS + 6 * k, w16(r.choice([0, 0x1C52, 0x1C61, r.randrange(0x10000)]))),
                       (ANS + 6 * k + 2, w16(r.choice([0, 0x1C53, 0x4C62, r.randrange(0x10000)]))),
                       (ANS + 6 * k + 4, w16(r.choice([0, 1, 0x80, 0x80])))]
        if force:
            # one running quest named after a real QRC (4A748 takes its
            # block, the object's +47h: +4 a number for "%08d", else the
            # name at +6), every answer flagged as one of its messages
            name = r.choice(QRCS)
            ids_ = qrc_ids(name)
            if r.random() < 0.3:
                # a message whose expansion ends the game (a code with no
                # text here: 4633F's fatal box) - 4A748's None reaches 1664A
                name, m0 = r.choice(EXITS)
                ids_ = [m0]
            q = QUESTS + 0x100
            num = r.choice([1, 0xFF80])
            writes += [(q, b'\x0e'), (q + 0x37, w32(0)), (q + 0x47, w16(num)),
                       (q + 0x47 + 4, w16(r.choice([0, 0, 0, 0x100]))), (q + 0x47 + 6, name),
                       (0x195A00, w32(QUESTS)), (QUESTS + 0x3F, w32(q)),
                       (0x1910EC, bytes([r.choice([0, 0, 0x41])]))]
            for k in range(4):
                writes += [(ANS + 6 * k, w16(0x8000 | r.choice(ids_ * 3 + [r.randrange(0x8000)]))),
                           (ANS + 6 * k + 2, w16(0x8000 | r.choice(ids_))),
                           (ANS + 6 * k + 4, w16(1 if num == 1 else 0x80))]
    answers.update(pressed=lambda: pressed.pop(0) if pressed else 0)
    if op in ('news', 'ask') and r.random() < 0.6:
        pid = struct.unpack('<I', [b for a, b in writes if a == OBJ + 0x1F][0])[0]
        rumours = rumour_file(pid)
        d.files['DAGGER\\RUMOR.DAT'] = bytearray(rumours)
    apply([], writes)
    args = '-'
    calls.clear()
    if op == 'news':
        res = run(0x1889E)
        if res not in ('fault', 'bound', 'hang', 'exit'):
            # (its first 1000h bytes: a row's text kept at 196620 can run over
            # the count, 1966A2, and the list then on past the cleared area)
            res = 'ok:%x:%08x' % (e.u16(0x1966A2), fnv(e.read(e.u32(0x19657C), min(6 * e.u16(0x1966A2), 0x1000))))
    elif op == 'lines':
        res = run(0x17179)
        if res not in ('fault', 'bound', 'hang', 'exit'):
            res = 'ok:%x:%x' % (e.u32(0x1965B8), e.u16(0x142948))
    elif op == 'cats':
        res = run(0x18172)
        if res not in ('fault', 'bound', 'hang', 'exit'):
            res = 'ok:%x' % e.u32(0x1965B8)
    elif op == 'click':
        k = r.choice([100, 0, 100])
        args = '%x' % k
        res = run(0x17348, eax=k)
        if res not in ('fault', 'bound', 'hang', 'exit'):
            res = 'ok:%x' % e.u32(0x1965E8)
    elif op == 'knows':
        res = run(0x18F7C)
    elif op == 'person':
        res = run(0x4CC82)
    else:
        e.call(0x17055)
        heads = r.choice([0, 0, 1, 3])
        args = '%x' % heads
        e.w8(0x190D0F, 1)
        for k in range(heads):
            e.write(RUMS, b'Heading %d\0' % k)
            e.call(0x16CF2, eax=RUMS)
        e.w8(0x190D0F, 0)
        res = run(0x1625D)
        if res not in ('fault', 'bound', 'hang', 'exit'):
            res = 'ok:%x' % e.u32(0x1965A8)
    ran(str(res))
    print(('%s %d %x %s | %s | %s | %s | %s %s | %s | %s | %s' % (
        op, n, seed, 'U' if hit[0] else 'P', ','.join('%x:%x:%d' % f for f in fills),
        ','.join('%x:%s' % (a, b.hex()) for a, b in writes if b), args,
        res, ' ; '.join(calls) or '-', digests(), '-' if rumours is None else rumours.hex() or 'e',
        timestubs.time_digest(tlog))) + extra())


for n in range(count, count + EXTRA):
    case2(n)

# block 3 (its own stream, after block 2): the face picture 411BF and a
# list line 17A61 (its drawing 7CA1F stubbed) called directly; the rest
# as block 1. (A 'qrc' op, 4A748 on a quest's QRC, is left out until the
# expander's divergence on M0B00Y07's message 3EAh is found - ROUNDS.md.)
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 3)
rec(0x411BF, 'A', ('eax', 'edx'), unless=lambda ret: ret == emu.RET_MAGIC)


def list_item3(m):
    if m.u32(m.reg('esp')) == emu.RET_MAGIC:
        return emu.PASS
    list_item(m)


e.stub(0x17A61, list_item3)


def draw(m):
    """7CA1F (5 arguments, the width on the stack)."""
    calls.append('T %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'), m.stack_arg(0)))
    m.pop_args = 4


e.stub(0x7CA1F, draw)
QRCS = sorted(f[:-4].encode() for f in os.listdir(os.path.join(sys.argv[2], 'ARENA2'))
              if f.upper().endswith('.QRC') and len(f) == 12)


def qrc_ids(name):
    b = dos.host_bytes(os.path.join(sys.argv[2], 'ARENA2', name.decode() + '.QRC'))
    n = struct.unpack_from('<h', b, 0)[0] // 6
    return [struct.unpack_from('<H', b, 2 + 6 * k)[0] for k in range(max(n, 0))]


BLOCK3 = int(sys.argv[6]) if len(sys.argv) > 6 else 300
for n in range(count + EXTRA, count + EXTRA + BLOCK3):
    restore()
    session()
    hit[0] = 0
    tlog.clear()
    op = r.choice(['face', 'face', 'line'])
    seed = r.getrandbits(32)
    fills = [(a, sz, n * 16 + k) for k, (a, sz) in enumerate(BUFS)]
    writes = [(emu.RAND_SEED, w32(seed))]
    for a, sz, s in fills:
        e.write(a, fill(s, sz))
    ids = world(n, writes)
    if op == 'qrc':
        name = r.choice(QRCS + [b'ZZZZZZZZ', b'00b00y00'])
        num = r.choice([0, 0, 0, 0, 1, 0x80, 0xFFFB, 0x3039])
        ids_ = qrc_ids(name) if name in QRCS else []
        msg = r.choice(ids_ * 3 + [r.randrange(0x10000), 0x3E8, 0x3EB]) if ids_ else r.randrange(0x10000)
        width = r.choice([0, 0, 0, 0x40, 0x100])
        writes += [(QSTR, bytes([0xE])), (QSTR + 4, w16(num)), (QSTR + 6, (name + b'\0' * 8)[:8]),
                   (QSTR + 0xE, bytes([r.choice([0, 0x41])])), (0x196295, bytes([r.choice([0, 0, 1])]))]
        args = '%x %x %x' % (QSTR, msg, width)
        apply([], writes)
        calls.clear()
        res = run(0x4A748, eax=QSTR, edx=msg, ebx=0, ecx=width)
    elif op == 'face':
        table = [e.u16(0x17B66D + 2 * k) for k in range(0x18)]
        pic = r.choice([r.choice(table) << 7 | r.randrange(128), r.randrange(0x10000), r.randrange(0x40) << 7,
                        r.randrange(0x30)])
        writes += [(OBJ + 0x1B, w16(pic)), (OBJ + 0x1F, w32(r.getrandbits(32))),
                   (0x195A84, w32(r.choice([OBJ, REC, PB]))),
                   (0x19627B, bytes([r.randrange(256)]))]
        args = '%x %x' % (OBJ, FACS)
        apply([], writes)
        calls.clear()
        res = run(0x411BF, eax=OBJ, edx=FACS)
    else:
        text = bytes(r.choice(b' abcdefghijklmnopqrstuvwxyzABC.\x7f\x01') for _ in range(r.randrange(0, 40)))
        writes += [(RUMS, text + b'\0'), (0x196580, w16(r.choice([0, 5, -3, r.randrange(0x10000)]))),
                   (0x196578, w32(r.choice([0, 0x40, 0xFFFF, 0x80000000, r.randrange(0x200)]))),
                   (0x12DA40, w16(r.choice([3, 0, -2, r.randrange(0x10000)]))),
                   (0x12DA48, w16(r.choice([1, 0, -1, r.randrange(0x10000)]))),
                   (0x142940, w16(r.randrange(0x10000))), (0x142948, w16(r.randrange(0x10000)))]
        x, y, c, wd = (r.randrange(0x10000), r.randrange(0x10000), r.randrange(0x10000),
                       r.choice([0x9C, 0, r.randrange(0x10000)]))
        args = '%x %x %x %x %x' % (RUMS, x, y, c, wd)
        apply([], writes)
        calls.clear()
        res = run(0x17A61, eax=RUMS, edx=x, ebx=y, ecx=c, stack=[wd])
    if res not in ('fault', 'bound', 'hang', 'exit'):
        res = 'ok'  # (none of the three returns a value)
    ran(str(res))
    print(('%s %d %x %s | %s | %s | %s | %s %s | %s | %s | %s' % (
        op, n, seed, 'U' if hit[0] else 'P', ','.join('%x:%x:%d' % f for f in fills),
        ','.join('%x:%s' % (a, b.hex()) for a, b in writes if b), args,
        res, ' ; '.join(calls) or '-', digests(), '-', timestubs.time_digest(tlog))) + extra())

# block 4 (its own stream, after block 3): a running quest's message
# 4A748 (3E7D7 on its QRC, the expander 4633F on the record) called
# directly; quest symbols answered by the 2CE9E stub as in block 1
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 4)
BLOCK4 = int(sys.argv[7]) if len(sys.argv) > 7 else 300
FORCE = os.environ.get('QRC_FORCE')  # name:msg:width, for debugging only
for n in range(count + EXTRA + BLOCK3, count + EXTRA + BLOCK3 + BLOCK4):
    restore()
    session()
    hit[0] = 0
    tlog.clear()
    seed = r.getrandbits(32)
    fills = [(a, sz, n * 16 + k) for k, (a, sz) in enumerate(BUFS)]
    writes = [(emu.RAND_SEED, w32(seed))]
    for a, sz, s in fills:
        e.write(a, fill(s, sz))
    world(n, writes)
    answers.update(seen=lambda: r.choice([0, 0, 1, 2, 3]), image=lambda: images.pop(0) if images else 0,
                   npc=lambda: r.choice([0, 0, 1]), symbol=lambda: QSTR + 0x20 * r.randrange(8))
    name = r.choice(QRCS + [b'ZZZZZZZZ', b'00b00y00'])
    # numbers with a zero low byte name their file by "%08d" all the same
    num = r.choice([0, 0, 0, 0, 1, 0x80, 0xFFFB, 0x3039, 0x100, 0x3000])
    ids_ = qrc_ids(name) if name in QRCS else []
    msg = r.choice(ids_ * 3 + [r.randrange(0x10000), 0x3E8, 0x3EB]) if ids_ else r.randrange(0x10000)
    width = r.choice([0, 0, 0, 0x40, 0x100])
    quiet = r.choice([0, 0, 1])
    # 3E7D7's copy of the name ends itself at 1910ECh (left 0 by any
    # earlier call)
    stale = r.choice([0, 0, 0x41, 0xFF])
    if n - (count + EXTRA + BLOCK3) < 2:
        # the message the backed-out port once failed on after a runaway
        # case (ROUNDS.md): at width 0 (what 1664A and 1D766 pass) and 100h
        name, num, msg, width, quiet = b'M0B00Y07', 0, 0x3EA, 0x100 * (n - (count + EXTRA + BLOCK3)), 0
    if FORCE:
        f = FORCE.split(':')
        name, num, msg, width, quiet = f[0].encode(), 0, int(f[1], 16), int(f[2], 16), 0
    writes += [(QSTR, bytes([0xE])), (QSTR + 4, w16(num)), (QSTR + 6, (name + b'\0' * 8)[:8]),
               (QSTR + 0xE, bytes([r.choice([0, 0x41])])), (0x196295, bytes([quiet])),
               (0x1910EC, bytes([stale]))]
    args = '%x %x %x' % (QSTR, msg, width)
    apply([], writes)
    calls.clear()
    res = run(0x4A748, eax=QSTR, edx=msg, ebx=0, ecx=width)
    if res not in ('fault', 'bound', 'hang', 'exit'):
        res = 'ok'
    ran(str(res))
    print(('%s %d %x %s | %s | %s | %s | %s %s | %s | %s | %s' % (
        'qrc', n, seed, 'U' if hit[0] else 'P', ','.join('%x:%x:%d' % f for f in fills),
        ','.join('%x:%s' % (a, b.hex()) for a, b in writes if b), args,
        res, ' ; '.join(calls) or '-', digests(), '-', timestubs.time_digest(tlog))) + extra())

# messages the one-off sweep found ending the game at both widths
EXITS = [(b'$CUREVAM', 0x3FC), (b'$CUREVAM', 0x3FE), (b'$CUREVAM', 0x401), (b'C0B00Y02', 0x3FC),
         (b'P0A01L00', 0x3E8), (b'P0B00L01', 0x3F7), (b'P0B00L03', 0x3E9), (b'P0B00L04', 0x3EC),
         (b'P0B01L02', 0x3F3), (b'P0B10L08', 0x3FA), (b'P0B20L09', 0x3FD)]

# block 5 (its own stream, after block 4): block 2's 'ask' aimed at a
# flagged answer, so 1664A reads a running quest's message from a real QRC
# (4A748 for real)
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 5)
BLOCK5 = int(sys.argv[8]) if len(sys.argv) > 8 else 200
for n in range(count + EXTRA + BLOCK3 + BLOCK4, count + EXTRA + BLOCK3 + BLOCK4 + BLOCK5):
    case2(n, force=True)

# block 6 (its own stream, after block 5): 14AE8 with the talked-to
# person's faction a guard's (+36h = 4) and 41347 run for real - the
# area's people planted under [199670] (guards by picture 399, others,
# empty slots), the area kind, and each line of sight 23C72 answered from
# a script ("V")
BLOCK6 = int(sys.argv[9]) if len(sys.argv) > 9 else 200
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 6)
PPL6 = 0x318000
start6 = count + EXTRA + BLOCK3 + BLOCK4 + BLOCK5
for n in range(start6, start6 + BLOCK6):
    restore()
    session()
    hit[0] = 0
    tlog.clear()
    rumours = None
    op = 'converse'
    seed = r.getrandbits(32)
    fills = [(a, sz, n * 16 + k) for k, (a, sz) in enumerate(BUFS)]
    writes = [(emu.RAND_SEED, w32(seed))]
    for a, sz, s_ in fills:
        e.write(a, fill(s_, sz))
    ids = world(n, writes)
    dist = r.choice([0, 0x7FF, 0x800, r.getrandbits(16)])
    known = r.choice([0, 1])
    answers.update(person=lambda: PB, known=lambda: known, dist=lambda: dist)
    convo(writes, ids)
    writes.append((WORDS, b''.join((bytes([0x61 + k]) * r.randrange(1, 6) + b' ').ljust(16, b'\0')
                                   for k in range(8))))
    factions(writes, ids)
    writes += [(0x1965E0, w32(OBJ)), (OBJ, bytes([r.choice([8, 0x35, 0x35, 0x12])])),
               (0x19626F, bytes([0])), (0x196274, bytes([0])),
               (0x190D10, bytes([r.choice([0, 1])])), (0x1966BA, bytes([r.choice([0, 0, 1])])),
               (0x1966B2, bytes([r.choice([0, 1, 2])])), (0x1966AE, bytes([r.choice([0, 1, 1])])),
               (0x1966B1, bytes([r.choice([0, 0, 1, 2, 3])])),
               (0x1966AC, w16(r.choice([0, 0, 10, -10])))]
    for k in range(3):
        writes.append((0x1965CC + 4 * k, w32(r.choice([0, 0, 5, -20, r.randrange(-10, 50)]))))
    # the faction a guard's, the people about
    fac = FACS + 0x5C * r.randrange(len(ids))
    writes += [(0x196594, w32(fac)), (fac + 0x36, bytes([r.choice([4, 4, 4, 3])])),
               (0x1789FA, bytes([r.choice([0, 1, 2, 2, 3])]))]
    npp = r.choice([0, 1, 2, 3, 4, 5])
    for i in range(npp):
        o = PPL6 + 0x100 * i
        pic = r.choice([399, 399, 398, 400, r.randrange(512)])
        writes += [(o + 0x1B, w16((pic << 7) | r.randrange(0x80))),
                   (0x199670 + 4 * i, w32(r.choice([o, o, o, 0])))]
    writes.append((0x1996F4, w32(npp if r.random() < 0.9 else r.choice([0, 0xFFFFFFFF]))))
    sights = [r.choice([0, 1, 1]) for _ in range(8)]
    answers['sight'] = lambda: sights.pop(0) if sights else 0
    apply([], writes)
    args = ''
    for at in (0x1965EC, 0x195BE8, 0x1965E4, 0x19658C, 0x1965F8):
        k = r.choice(['none', 'freed', 'alloc'])
        args += ' %s' % k
        e.w32(at, {'none': 0, 'freed': 0x97979797}[k] if k != 'alloc'
              else e.call(0xA00AF, eax=0x40, edx=0x1703F0, ebx=1))
    e.w32(0x196598, DIRBUF + 0xFD00)
    e.write(DIRBUF + 0xFD00, fill(n * 16 + 15, 0x800))
    calls.clear()
    args += ' %x' % OBJ
    REAL41[0] = True
    res = run(0x14AE8, eax=OBJ)
    REAL41[0] = False
    args = args.strip()
    ran(str(res))
    print(('%s %d %x %s | %s | %s | %s | %s %s | %s | %s | %s' % (
        op, n, seed, 'U' if hit[0] else 'P', ','.join('%x:%x:%d' % f for f in fills),
        ','.join('%x:%s' % (a, b.hex()) for a, b in writes if b), args or '-',
        res, ' ; '.join(calls) or '-', digests(), '-', timestubs.time_digest(tlog))) + extra())

# block 7 (its own stream, after block 6): 166C5 asked where a place is,
# outdoors and near enough (or on the roll) that 287BD notes it on the town
# map for real: the hard-disk root set or not, the world's kind's notes
# file planted (a line's "note:") or another's or none, the place
# record's name word an ordinary one or TEXT.RSC-named. Those lines carry
# the files after 287BD and 3D412's stale words (gen_talk.extra).
BLOCK7 = int(sys.argv[10]) if len(sys.argv) > 10 else 200
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 7)
NOTE_NAMES = [b'Tavern', b'The Dancing Pig', b'Mages Guild', b'TAVERN', b'tavern', b'', b'Odd']


def notes_file(clock):
    """gen_keep's notes file: the clock, then (x, y, name) notes, some
    ending early, some with an x whose low byte is zero."""
    out = bytearray(clock.to_bytes(4, 'little'))
    for _ in range(r.choice([0, 1, 2, 5])):
        x = r.choice([r.randrange(1, 0x100), 0x100, r.getrandbits(16) | 1])
        out += x.to_bytes(2, 'little') + r.getrandbits(16).to_bytes(2, 'little') + r.choice(NOTE_NAMES) + b'\0'
    out += bytes(r.choice([0, 2, 4]))
    return bytes(out)


start7 = start6 + BLOCK6
for n in range(start7, start7 + BLOCK7):
    restore()
    session()
    hit[0] = 0
    tlog.clear()
    seed = r.getrandbits(32)
    fills = [(a, sz, n * 16 + k) for k, (a, sz) in enumerate(BUFS)]
    writes = [(emu.RAND_SEED, w32(seed))]
    for a, sz, s_ in fills:
        e.write(a, fill(s_, sz))
    ids = world(n, writes)
    dist = r.choice([0, 0x10, 0x7FF, 0x7FF, 0x800, r.getrandbits(16)])
    answers.update(person=lambda: PB, known=lambda: 0, dist=lambda: dist)
    tid = r.getrandbits(32)
    kind = r.choice([1, 2, 5, 0x10, r.randrange(0x10000)])
    wid = (kind << 16) | r.getrandbits(16)
    rec7 = TOPIC + 0x20
    writes += [(0x1965DC, w32(2)), (0x195D28, w32(TOPIC)), (TOPIC + 4, w16(0)), (TOPIC + 0x12, w32(rec7)),
               (rec7 + 0x14, w32(tid)), (0x1789FA, b'\1'),
               (0x195AC4, w32(W)), (0x195AA4, w32(POS)), (W + 0x1F, w32(wid)), (W + 0x37, w32(0)),
               (0x195C44, w32(DIRBUF))]
    tgt = KIDS + 0x300
    writes += [(W + 0x3F, w32(tgt)), (tgt + 0x1F, w32(tid)), (tgt + 0x37, w32(0)), (tgt + 0x3F, w32(0)),
               (tgt + 0x43, w32(W))]
    # the place about the world's corner, the town's rows (2829B)
    wx, wz = r.getrandbits(24), r.getrandbits(24)
    writes += [(W + 7, w32(wx)), (W + 0xF, w32(wz)),
               (tgt + 7, w32((wx + r.choice([0, 0x3F, 0x40, -1, r.randrange(-0x40000, 0x40000)])) & 0xFFFFFFFF)),
               (tgt + 0xF, w32((wz + r.choice([0, 0x40, -0x40, r.randrange(-0x40000, 0x40000)])) & 0xFFFFFFFF))]
    # the record's name word: an ordinary building name or TEXT.RSC-named
    word = r.choice([r.randrange(0x40), r.getrandbits(15), r.getrandbits(15) | 0x8000])
    writes += [(rec7 + 0x12, w16(word)), (rec7 + 0x18, bytes([r.choice([0, 2, 5, 0xE, 0xF, 0x14])]))]
    hd = r.choice([b'', b'c:\\dagger\\', b'c:\\dagger\\arena2\\'])
    writes.append((0x1917E4, hd + b'\0'))
    name = 'at%05d.atf' % kind
    roll = r.random()
    if roll < 0.5:
        NOTE[0] = (name, notes_file(r.getrandbits(32)))
    elif roll < 0.6:
        NOTE[0] = ('at%05d.atf' % ((kind + 1) & 0xFFFF), notes_file(r.getrandbits(32)))
    if NOTE[0]:
        d.files['DAGGER\\' + NOTE[0][0].upper()] = bytearray(NOTE[0][1])
    apply([], writes)
    calls.clear()
    alt = r.choice([0, 1])
    args = '%x' % alt
    res = run(0x166C5, eax=alt)
    ran(str(res))
    print(('%s %d %x %s | %s | %s | %s | %s %s | %s | %s | %s' % (
        'answer', n, seed, 'U' if hit[0] else 'P', ','.join('%x:%x:%d' % f for f in fills),
        ','.join('%x:%s' % (a, b.hex()) for a, b in writes if b), args,
        res, ' ; '.join(calls) or '-', digests(), '-', timestubs.time_digest(tlog))) + extra())

# a one-off sweep (QRC_SWEEP=1, not in the vectors): every message of every
# QRC through 4A748 at widths 0 and 100h, and every TEXT.RSC record
# through 4A6B5, each on a fresh session
if os.environ.get('QRC_SWEEP'):
    rsc = dos.host_bytes(os.path.join(sys.argv[2], 'ARENA2', 'TEXT.RSC'))
    rsc_ids = [struct.unpack_from('<H', rsc, 2 + 6 * k)[0] for k in range(struct.unpack_from('<h', rsc, 0)[0] // 6)]
    jobs = [('qrc', nm, i, w) for nm in QRCS for i in qrc_ids(nm) for w in (0, 0x100)]
    jobs += [('rsc', None, i, 0) for i in rsc_ids]
    r = random.Random(4242)
    for n, (op, name, msg, width) in enumerate(jobs, 100000):
        restore()
        session()
        hit[0] = 0
        tlog.clear()
        seed = r.getrandbits(32)
        fills = [(a, sz, n * 16 + k) for k, (a, sz) in enumerate(BUFS)]
        writes = [(emu.RAND_SEED, w32(seed))]
        for a, sz, s in fills:
            e.write(a, fill(s, sz))
        world(n, writes)
        answers.update(seen=lambda: 0, image=lambda: images.pop(0) if images else 0,
                       npc=lambda: 0, symbol=lambda: QSTR + 0x20 * r.randrange(8))
        if op == 'qrc':
            writes += [(QSTR, bytes([0xE])), (QSTR + 4, w16(0)), (QSTR + 6, (name + b'\0' * 8)[:8]),
                       (QSTR + 0xE, b'\0'), (0x196295, b'\0')]
            args = '%x %x %x' % (QSTR, msg, width)
            apply([], writes)
            calls.clear()
            res = run(0x4A748, eax=QSTR, edx=msg, ebx=0, ecx=width)
        else:
            writes += [(0x196295, b'\0')]
            args = '%x' % msg
            apply([], writes)
            calls.clear()
            res = run(0x4A6B5, eax=msg, edx=0, ebx=0)
        if res not in ('fault', 'bound', 'hang', 'exit'):
            res = 'ok'
        ran(res)
        print(('%s %d %x %s | %s | %s | %s | %s %s | %s | %s | %s' % (
            op, n, seed, 'U' if hit[0] else 'P', ','.join('%x:%x:%d' % f for f in fills),
            ','.join('%x:%s' % (a, b.hex()) for a, b in writes if b), args,
            res, ' ; '.join(calls) or '-', digests(), '-', timestubs.time_digest(tlog))) + extra())
