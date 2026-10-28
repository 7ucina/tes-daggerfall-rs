"""The text expander (parse.c 4633F) on synthetic templates (tests/text.rs):
literal text, %codes (ported, unported, unknown, upper case and digits,
which read past the code tables), and the quest-symbol syntax _name_ /
=name_ / _a`b_ (2CE9E stubbed: it hands back a test string). The world the
handlers read is fill() buffers and small indices, written into the line.

Line: case flag seed | template (hex) | overrides | result, digests of the
output, the work buffer 190FE4, the checker's variables, quest calls, seed.
flag: P every code ported, U some code not (the port gives None)."""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
import factree  # noqa: E402
from fill import fill, fnv  # noqa: E402

SRC, DST, QSTR = 0x300000, 0x310000, 0x320000
BUFS = 0x330000          # 16 fill buffers of 400h
MC = (0x188a40, 0x90)
WORK = (0x190fe4, 0x100)
POWERS = (0x1913e4, 0x400)  # %mpw's lines (58B76), with the NUL it writes one past their end

# ported handlers (src/text.rs HANDLERS)
PORTED = set(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'src',
                               'text_ported.txt')).read().split())

e = emu.Emu(sys.argv[1])
# DOS with only the standard handles open (the port's Machine::new): a
# record read (4A6B5, %mpw's bit-800 powers) seeks and reads on
# [RSC_HANDLE], which this session never opened. Without it the int 21h
# faulted where the port's clib gave the DOS error.
dos.Dos(e, os.path.dirname(os.path.abspath(sys.argv[1])))
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
codes = {}
for ch in range(0x61, 0x7b):
    i = ch - 0x61
    n = struct.unpack('<h', e.read(0x17c4f2 + 2 * i, 2))[0]
    arr = e.u32(0x17c47e + 4 * i)
    for k in range(max(n, 0)):
        a = arr + 9 * k
        # the parser (4A1A2's loop) takes the first entry whose code
        # matches: a later duplicate (list 15's second 'prg', 48D21) is
        # shadowed
        codes.setdefault(e.read(a, 5).split(b'\0')[0].decode(), e.u32(a + 5))
# handlers that read NAMEGEN.DAT (or name buildings) need a booted
# session with the disk tables: gen_textnames.py covers them, here they
# are left out of the templates
SESSION = set(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'src',
                                'text_session.txt')).read().split())
# and those reading TEXT.RSC (q1..q12b): gen_textrsc.py
SESSION |= set(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'src',
                                 'text_rsc.txt')).read().split())
ported = sorted(c for c, f in codes.items() if c and '%x' % f in PORTED and '%x' % f not in SESSION)
unported = sorted(c for c, f in codes.items() if c and '%x' % f not in PORTED)
quest = []



def qstub(m):
    quest.append('%x,%x,%x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx')))
    m.set_reg('eax', QSTR)


e.stub(0x2ce9e, qstub)


# %sp (37856, run for real): its text field (8C566) and the box (3EC2A,
# answered with QSTR, the text %sp gives) logged with the quest calls
def fieldstub(m):
    quest.append('f%x,%x' % (m.reg('eax'), m.reg('edx')))


def boxstub(m):
    quest.append('b%x,%x' % (m.reg('eax'), m.reg('edx')))
    m.set_reg('eax', QSTR)


e.stub(0x8c566, fieldstub)
e.stub(0x3ec2a, boxstub)

# 3D412's stale directory-size word (a TEXT.RSC read on a handle the
# session hasn't opened gives less than 2 bytes): captured at 3D43A, as
# gen_attack does, and written at a line's end (' | dstale:W,..')
DSTALE = []


def _dir_stale(uc, a, size, _):
    ebp = uc.reg_read(emu.UC_X86_REG_EBP)
    DSTALE.append(int.from_bytes(uc.mem_read(ebp - 0x18, 2), 'little'))


e.uc.hook_add(emu.UC_HOOK_CODE, _dir_stale, begin=0x3D43A, end=0x3D43A)
# the fatal error box (a handler with no text, 4633F's 1231 path): an "exit"
# line. Unstubbed, the real box ended at the DOS exit and read as "fault".
e.fatal_box('E', [])

# (address, size): pointer globals aimed at fill buffers
PTRS = [0x195be0, 0x195a80, 0x195aa8, 0x195ac4, 0x195bdc, 0x196728, 0x196720, 0x19671c,
        0x19670c, 0x196724, 0x196714, 0x190de4, 0x190de8, 0x190dec, 0x190df0, 0x190df4,
        0x190df8, 0x190dfc, 0x195d28, 0x195ac0, 0x195ad4, 0x190eac, 0x195af0]
# (address, width, choices)
SMALL = [(0x196268, 1, 62), (0x196269, 1, 62), (0x196266, 1, 8), (0x196267, 1, 2),
         (0x19626c, 1, 8), (0x19628f, 1, 3), (0x190d17, 1, 10), (0x199640, 4, 35),
         (0x195f30, 4, 8)]
WORDS = [0x196d7c, 0x196d7e, 0x196d80, 0x196d82, 0x196d84, 0x190dc8, 0x190dca]
DWORDS = [0x195d30, 0x195d2c, 0x190cac, 0x190bec, 0x195bf4]


# the newest handlers, picked more often (their fields are aimed below)
AIMED = [c for c in ['arm', 'it', 'wep', 'mod', 'hea', 'hmd', 'thd', 'dpr', 'fon', 'god', 'kno', 'prg', 'vam',
                     'ltn', 'mat', 'qua', 'kg', 'pen', 'nh', 'nhd', 'di', 'mpw'] if c in ported]


# %di's aimed deltas: headings (C808D, run here) within 4 of an eighth's
# edge (80h + 100h k), where the offset +20h before the >> 6 decides
OCTANT = []
while len(OCTANT) < 64:
    ddx, ddz = r.randrange(-0x4000, 0x4000), r.randrange(-0x4000, 0x4000)
    if (e.call(0xC808D, eax=0, edx=0, ebx=ddx & 0xFFFFFFFF, ecx=ddz & 0xFFFFFFFF) & 0xFF) in range(124, 132):
        OCTANT.append((ddx, ddz))


# the digit codes parse.c keeps past the tables (%12m.., the heroes'
# pronouns %1g1..%3g3): a block of their own after the rest
DIGITS = [0]
DIGIT_CODES = ['12m', '12f', '36m', '36f', '1g1', '1g2', '1g3', '2g1', '2g2', '2g3', '3g1', '3g2', '3g3']


def word(text):
    if DIGITS[0]:
        return '%' + r.choice(DIGIT_CODES)
    return r.choice(['%' + r.choice(ported)] * 6 + ['%' + r.choice(AIMED)] * 4 + ['%' + r.choice(unported)] +
                    ['%' + r.choice(['rt', 't', 'tgm', 'lt1', 'lt2'])] +
                    ['%' + r.choice(['qq', 'xyz', 'Q', 'Z', 'K', 'W', '0', '5', '9', 'zab12', 'z',
                                     'pcnx', 'g2s', '', ' ', '%'])] +
                    ['_' * r.randrange(1, 3) + text + '_', '=' * r.randrange(1, 3) + text + '_',
                     '_' + text + '`' + text[::-1] + '_'])


# each case starts from the image's DGROUP: cases with unported codes run
# whole here (their handlers write tables), the port stops at the first
DGROUP = (0x170000, 0x46000)
image = e.read(*DGROUP)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 3000
for n in range(N + N // 10):
    DIGITS[0] = n >= N
    leakcheck.fresh(e)
    e.write(DGROUP[0], image)
    for k in range(16):
        e.write(BUFS + 0x400 * k, fill(n * 16 + k, 0x400))
    e.write(QSTR, b'quest%d\0' % n)
    e.write(MC[0], bytes(MC[1]))
    e.write(WORK[0], bytes(WORK[1]))
    e.write(POWERS[0], b'\xaa' * POWERS[1])  # not 0: the NUL past the end shows
    e.w32(0x199734, 0)  # the %z number, reset per case
    over = []
    for a in PTRS:
        v = 0 if r.random() < 0.05 and a in (0x195d94,) else BUFS + 0x400 * r.randrange(16) + r.randrange(0x40)
        e.w32(a, v)
        over.append(v)
    nul = r.choice([0, 0, BUFS + 0x400 * r.randrange(16)])
    e.w32(0x195d94, nul)
    over.append(nul)
    lev = r.choice([0, BUFS + 0x400 * r.randrange(16) + 0x80])
    e.w32(0x1a4a14, lev)
    over.append(lev)
    if lev:  # the event record (%gdd then reads its table one byte off: faults)
        e.w8(lev, r.randrange(4))
        e.w8(lev + 2, r.randrange(12))
        over += [e.u8(lev), e.u8(lev + 2)]
    else:
        over += [0, 0]
    for a, w, k in SMALL:
        v = r.randrange(k)
        (e.w8 if w == 1 else e.w32)(a, v)
        over.append(v)
    for a in WORDS:
        v = r.getrandbits(16)
        e.w16(a, v)
        over.append(v)
    for a in DWORDS:
        v = r.getrandbits(32) if r.random() < 0.5 else r.randrange(100000)
        e.w32(a, v)
        over.append(v)
    # player record: race below 8 mostly, words sane-ish
    p = e.u32(0x195be0)
    e.w8(p + 0x43, r.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 9]))
    e.w8(p + 0x1f2, r.randrange(8))
    for off in range(0x20, 0x30, 2):  # attributes 0..100
        e.w16(p + off, r.randrange(101))
    over += [e.u8(p + 0x43), e.u8(p + 0x1f2)] + [e.u16(p + off) for off in range(0x20, 0x30, 2)]
    e.w8(e.u32(0x195d28) + 7, r.randrange(62))
    e.w32(e.u32(0x190eac) + 0x10, BUFS + 0x400 * r.randrange(16))
    # %tcn's name: a buffer, or a pointer below 1000 (the error path)
    e.w32(0x195db0, r.choice([BUFS + 0x400 * r.randrange(16)] * 8 + [0, 500, 999, 1000]))
    for k in range(5):  # r1..r5: the old value sometimes equals the new
        if r.random() < 0.3:
            e.w16(0x196d7c + 2 * k, e.u16(p + 0x91 + 2 * k))
    over += [e.u8(e.u32(0x195d28) + 7), e.u32(e.u32(0x190eac) + 0x10), e.u32(0x195db0)]
    over += [e.u16(0x196d7c + 2 * k) for k in range(5)]
    # the item and target objects: a 0 or real child pointer at +3F
    for a in (0x195aa8,):
        o = e.u32(a)
        c = r.choice([0, BUFS + 0x400 * r.randrange(16)])
        e.w32(o + 0x3f, c)
        over.append(c)
        if c:
            e.w16(c + 0x1b, r.choice([0, 5, 0x2a, 0x2b, 0x40]))
            e.w8(c + 0x47, r.randrange(20))
            over += [e.u16(c + 0x1b), e.u8(c + 0x47)]
        else:
            over += [0, 0]
    c = r.choice([0, BUFS + 0x400 * r.randrange(16)])
    e.w32(e.u32(0x196720) + 0x54, c)
    over.append(c)
    e.w16(e.u32(0x195ac4) + 0x1b, r.choice([0xFFFF, 0, 7]))
    e.w8(e.u32(0x195bdc) + 0x22, r.randrange(8))
    over += [e.u16(e.u32(0x195ac4) + 0x1b), e.u8(e.u32(0x195bdc) + 0x22)]
    # a faction tree for the region codes (rt, t, tgm: 191DA), half its
    # nodes in the player's region or the target's
    spec = factree.random_spec(r, focus=r.choice([e.u8(0x196268), e.u8(e.u32(0x195d28) + 7)]))
    # what the item, faction and record codes read, aimed (written as
    # address, width, value triples after their count)
    aim = []

    def put(a, w, v):
        (e.w8 if w == 1 else e.w16 if w == 2 else e.w32)(a, v)
        aim.append((a, w, v))

    ids = [int(nd.split('.')[6], 16) for nd in spec.split(';')]
    fid = lambda: r.choice(ids + [0, r.randrange(0x400)])  # noqa: E731
    it = e.u32(0x195a80)
    put(it + 0x20, 2, r.choice([2, 2, 2, 0, 1, 3]))
    put(it + 0x22, 2, r.choice([0, 1, 4, 5, 6, 7, 8, 9]))
    # (materials 42 and 44: the bonus table's 4s, where %mod's +2Dh shows)
    put(it + 0x36, 1, r.choice([r.randrange(10)] * 4 + [42, 44]))
    put(it + 0x37, 1, r.choice([0, 1, 2, 2, 3]))
    put(it + 0x2a, 2, r.choice([0, 0x20, 0x20]))
    put(it + 0x43, 2, r.choice([0xFFFF, 0x1A, 0, 3, 3]))
    # the powers 58B76 lists (type, subtype words from +43; the first is
    # the name codes' +43 above)
    for k in range(1, 10):
        put(it + 0x43 + 4 * k, 2, r.choice([0xFFFF, 0xFFFF, 0, 1, 2, 5, 0xE, 0xF, 0x10, 0x14]))
    for k in range(10):
        put(it + 0x45 + 4 * k, 2, r.choice([0xFFFF, 0, 1, 2, 3]))
    # %di's points: the player object's (+7, +F) and (195A90, 195A94)
    me = BUFS + 0x400 * r.randrange(16) + r.randrange(0x40)
    put(0x195aa4, 4, me)
    x0, z0 = r.getrandbits(32), r.getrandbits(32)
    put(me + 7, 4, x0)
    put(me + 0xf, 4, z0)
    d = lambda: r.choice([0, 0, 1, -1, 5, -5, r.randrange(-0x800, 0x800), r.randrange(-0x40000, 0x40000),  # noqa: E731
                          r.getrandbits(32)])
    if r.random() < 0.4:  # a heading next to an eighth's edge
        ddx, ddz = r.choice(OCTANT)
    else:
        ddx, ddz = d(), d()
    put(0x195a90, 4, (x0 + ddx) & 0xFFFFFFFF)
    put(0x195a94, 4, (z0 + ddz) & 0xFFFFFFFF)
    sp = BUFS + 0x400 * r.randrange(16)
    put(0x195b04, 4, sp)
    for j in range(3):
        put(sp + 0x59 * j + 0x2f, 1, r.choice([0, 0x41]))
        put(sp + 0x59 * j + 0x49, 1, r.randrange(4))
    mx = r.choice([0, 1, 100, 1000, r.randrange(1, 0x10000)])
    put(it + 0x2e, 2, mx)
    put(it + 0x2c, 2, r.randrange(mx + 1) if r.random() < 0.8 else r.getrandbits(16))
    name = r.choice([b'Ring %ab\0\0\0\0', b'%xx of y\0\0\0\0', b'Plain\0\0\0\0\0\0\0', b'a%b%cd%e\0\0\0\0'])
    for k in range(3):
        put(it + 4 * k, 4, struct.unpack_from('<I', name, 4 * k)[0])
    for a in (0x195a84, 0x195a9c, 0x195b30, 0x195c44):
        put(a, 4, BUFS + 0x400 * r.randrange(16) + r.randrange(0x40))
    put(e.u32(0x195a84) + 0x43, 1, r.randrange(256))
    put(e.u32(0x195a9c) + 0x12, 2, fid())
    put(e.u32(0x195a9c) + 0x18, 1, r.choice([0xE, 0xE, 0]))
    put(0x1789fa, 1, r.choice([2, 2, 1, 0]))
    put(e.u32(0x195b30) + 0x4c, 2, fid())
    put(0x17c912 + 4 * e.u8(0x196268), 2, fid())
    put(0x18f090 + 0x50 * e.u8(e.u32(0x19671c) + 1), 2, fid())
    put(0x18f08e + 0x50 * e.u8(0x196268), 2, r.choice([-150, -100, -99, -40, 0, 40, 99, 100, 101, 150,
                                                       r.randrange(-100, 101)]) & 0xFFFF)
    p = e.u32(0x195be0)
    put(p + 0x42, 1, r.randrange(256))
    put(p + 0x21d, 1, r.choice(ids + [r.randrange(256)]) & 0xFF)
    put(0x190d16, 1, r.choice([2, 2, 0, 1, 3, 0xFF]))
    # the target's child (%kg's weight walk): no further links
    c = e.u32(e.u32(0x195aa8) + 0x3f)
    if BUFS <= c < BUFS + 0x4000:
        put(c + 0x37, 4, 0)
        put(c + 0x3f, 4, 0)
    # half the cases: a carried-weight tree under the target (%kg, 4A3EC)
    # - the target an item (arrows, gold, plain), a creature or other, its
    # children kind-2 items owned by it with weights of any quarter - or
    # the player's memberships (%kno, 70308: guild byte, faction word)
    k = r.random()
    if k < 0.5:
        tgt = e.u32(0x195aa8)
        kind = r.choice([2, 2, 2, 0x12, 0x12, 0xA])
        put(tgt, 1, kind)
        put(tgt + 0x43, 4, 0)
        if kind == 2:
            g, s = r.choice([(3, 0x12), (3, 0x12), (0x17, 0), (1, 2), (0x1C, 0)])
            put(tgt + 0x67, 2, g)
            put(tgt + 0x69, 2, s)
            put(tgt + 0x78, 1, r.randrange(256))
            put(tgt + 0x80, 4, r.randrange(1, 0x400))
            put(tgt + 0x8a, 2, 0xFFFF)
        elif kind == 0x12:
            # (2Ch: the first of the people, weighed by sex, not the table)
            put(tgt + 0x8a, 1, r.choice([r.randrange(0x2C), 0x2B, 0x2C, 0x2C, 0x40]))
            put(tgt + 0x87, 2, r.randrange(4))
        first = 0
        # (each node its own place: a repeat would link it to itself, and
        # the walk would go round for ever)
        homes = r.sample(range(16), 4)
        for j in range(r.choice([1, 2, 3, 4])):
            ch = BUFS + 0x400 * homes[j] + 0x200
            put(ch, 1, r.choice([2, 2, 2, 7]))
            put(ch + 0x37, 4, first)
            put(ch + 0x3f, 4, 0)
            put(ch + 0x43, 4, tgt)
            put(ch + 0x67, 2, r.choice([1, 2, 3, 0x1C, 0x17]))
            put(ch + 0x69, 2, r.choice([0, 0, 0x12]))
            put(ch + 0x6b, 4, r.randrange(0x10000))
            put(ch + 0x80, 4, r.choice([r.randrange(1, 0x200), 0, 1, 3, 4, 5, 6, 7]))
            # (a weight-scaling power 17h first: four times the weight, at least 14h)
            put(ch + 0x8a, 2, r.choice([0xFFFF, 0xFFFF, 0x17, 0x17, 0xB, 0]))
            for i in range(1, 10):
                put(ch + 0x8a + 4 * i, 2, r.choice([0xFFFF] * 6 + [0xB, 0x17, 0]))
            first = ch
        put(tgt + 0x3f, 4, first)
        put(0x1959ec, 4, r.choice([0, 0, 0, tgt]))   # weightless containers
        put(0x1959e8, 4, r.choice([0, tgt, tgt]))    # the wagon
        put(0x1962ae, 1, r.choice([0, 1]))
        put(0x195aa0, 4, r.choice([0, 0, 0, tgt]))   # the player's own (+CC gold)
        put(tgt + 0xcc, 4, r.randrange(0x10000))
    elif k < 0.8:
        homes = r.sample(range(16), 4)
        me = BUFS + 0x400 * homes[3] + 0x200
        put(0x195aa0, 4, me)
        first = 0
        for j in range(r.choice([1, 2, 3])):
            ms = BUFS + 0x400 * homes[j] + 0x300
            put(ms, 1, r.choice([0xA, 0xA, 0xA, 2]))
            put(ms + 0x37, 4, first)
            put(ms + 0x3f, 4, 0)
            put(ms + 0x49, 1, r.choice([0x40, 0x41, 0xC0, 0, 1, 0x80, 0x20]))
            put(ms + 0x4a, 2, fid())
            first = ms
        put(me + 0x3f, 4, first)
    # the factions' names (the tree is built first; its nodes are zeroed)
    factree.build(e, spec)
    for i in range(len(ids)):
        put(factree.BASE + factree.SIZE * i + 3, 4, struct.unpack('<I', bytes([0x41 + i % 26, 0x61 + i % 7, 0x62, 0]))[0])
    if DIGITS[0]:  # the digit codes' numbers and the heroes' genders
        for k in range(4):
            put(0x190bf4 + 4 * k, 4, r.choice([0, r.randrange(100), r.getrandbits(32)]))
        for k in range(3):
            put(0x190d20 + k, 1, r.choice([0, 1]))
    over += [len(aim)] + [x for t in aim for x in t]
    text = ''.join(r.choice('abc XY.,') for _ in range(r.randrange(0, 4)))
    tmpl = ''.join(r.choice([word('n%d' % k) for k in range(3)] + [r.choice('Hello, there! ') * r.randrange(1, 3)])
                   for _ in range(r.randrange(1, 8))) + text
    used = [c for c in codes if c and ('%' + c) in tmpl]
    flag = 'P'
    toks = []
    i = 0
    while i < len(tmpl):
        if tmpl[i] == '%':
            j = i + 1
            while j < len(tmpl) and tmpl[j].isalnum():
                j += 1
            toks.append(tmpl[i + 1:j])
            i = j
        else:
            i += 1
    if any(t and t in codes and '%x' % codes[t] not in PORTED for t in toks):
        flag = 'U'
    e.write(SRC, tmpl.encode() + b'\0')
    e.write(DST, bytes(0x2000))
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    quest.clear()
    DSTALE.clear()
    try:
        res = '%x' % e.call(0x4633f, eax=SRC, edx=DST)
    except (emu.Fault, emu.Hang) as ex:
        res = 'fault'
    except emu.GameExit:
        res = 'exit'
    print('%d %s %x | %s | %s | %s %08x %08x %08x %s %x %x %x %08x | %s' % (
        n, flag, seed, tmpl.encode().hex(), ' '.join('%x' % v for v in over), res,
        fnv(e.read(DST, 0x2000)), fnv(e.read(*WORK)), fnv(e.read(*MC)), ';'.join(quest) or '-',
        e.u32(emu.RAND_SEED), e.u32(0x19972c), e.u32(0x199734), fnv(e.read(*POWERS)), spec)
        + (' | dstale:' + ','.join('%x' % v for v in DSTALE) if DSTALE else ''))
