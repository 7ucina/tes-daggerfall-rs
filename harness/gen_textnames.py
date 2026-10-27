"""The expander's name handlers (NAMEGEN.DAT) and the building-name
generator 8BD50, on a booted session with the disk tables listing
NAMEGEN.DAT (tests/textnames.rs). Templates mix the session codes
(src/text_session.txt), the sprintf ones and plain text; 'b' cases call
8BD50 directly on a crafted building record, 'h' cases a hero's name's
handler (49DD4, 49EAF, 49F68: no text reaches 49F68, its table entry being
named "1hn"). The quest lookup 2CE9E and
the building keeper 342E3 are stubbed.

Each case starts from the session's DGROUP (restored); a fault starts a
fresh session. A case where the original runs a handler the port lacks
(game templates reached through 8BD50 hold any code) is flagged U: the
port may give None there.

Line: kind n flag seed | template-hex or record | overrides | result,
output length and digest, digests of 190FE4, 190B44, 1903A4, the name
state, the checker's variables; seed, [19972C]; keeper calls"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import leakcheck  # noqa: E402
import emu  # noqa: E402
import factree  # noqa: E402
from fill import fill, fnv  # noqa: E402

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
PORTED = set(open(os.path.join(ROOT, 'src', 'text_ported.txt')).read().split())
SESSION = set(open(os.path.join(ROOT, 'src', 'text_session.txt')).read().split())

NAME, FILES_AREA, DIRS_AREA = 0x3F0000, 0x360000, 0x368000
SRC, DST, QSTR = 0x300000, 0x310000, 0x320000
BUFS = 0x330000  # 8 fill buffers of 400h
FAC0, FAC1, OBJ, REC, TOWN, NPC = 0x340000, 0x340100, 0x340200, 0x340400, 0x340500, 0x340800
DGROUP = (0x170000, 0x46000)
REGIONS = [(0x190fe4, 0x100), (0x190b44, 0x100), (0x1903a4, 0x100), (0x1a9a08, 0x98), (0x188a40, 0x90)]

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 2500
quest, keeper = [], []
answer = [0]
hit = [0]


def session():
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    e.write(0x1917E4, b'c:\\dagger\\arena2\\\0')
    e.write(0x191834, b'd:\\dagger\\arena2\\\0')
    e.w32(0x1A49FC, DIRS_AREA)
    e.w32(0x1A49F8, DIRS_AREA)
    e.w32(0x1A49F4, FILES_AREA)
    e.w32(0x1A4A00, FILES_AREA)
    e.w32(0x1A4A08, 0)
    for fn, s in ((0x6D491, 'NAMEGEN.DAT'), (0x6D430, 'dummy')):
        e.write(NAME, s.encode() + b'\0')
        e.call(fn, eax=NAME)

    def qstub(m):
        quest.append('%x,%x,%x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx')))
        m.set_reg('eax', QSTR)

    def kstub(m):
        keeper.append('%x' % m.reg('eax'))
        m.set_reg('eax', answer[0])

    e.stub(0x2ce9e, qstub)
    e.stub(0x342e3, kstub)
    # the fatal error box (a handler with no text): an "exit" line. Unstubbed,
    # the real box ended at the DOS exit and read as "fault".
    e.fatal_box('E', [])
    # every handler the port lacks: note that the original ran one
    for ch in range(0x61, 0x7b):
        n = struct.unpack('<h', e.read(0x17c4f2 + 2 * (ch - 0x61), 2))[0]
        arr = e.u32(0x17c47e + 4 * (ch - 0x61))
        for k in range(max(n, 0)):
            f = e.u32(arr + 9 * k + 5)
            if '%x' % f not in PORTED:
                e.uc.hook_add(emu.UC_HOOK_CODE, lambda uc, a, s, _: hit.__setitem__(0, 1), begin=f, end=f)
    return e, e.read(*DGROUP)


e, snap = session()
codes = {}
for ch in range(0x61, 0x7b):
    n = struct.unpack('<h', e.read(0x17c4f2 + 2 * (ch - 0x61), 2))[0]
    arr = e.u32(0x17c47e + 4 * (ch - 0x61))
    for k in range(max(n, 0)):
        a = arr + 9 * k
        codes.setdefault('%x' % e.u32(a + 5), []).append(e.read(a, 5).split(b'\0')[0].decode())
session_codes = sorted(c for f in SESSION for c in codes.get(f, []) if c)
# parse.c's heroes' names %1hn..%3hn (49DD4/49EAF/49F68) and pronouns
# %1g1..%3g3 sit past the letter tables
session_codes += ['1hn', '2hn', '3hn'] + ['%dg%d' % (i, j) for i in (1, 2, 3) for j in (1, 2, 3)]
sprintf_codes = ['dat', 'tim', 'po', 'wdm', 'dbp', 'qdt']


def world(n):
    """The state the handlers read; every choice goes into the line."""
    over = []
    for k in range(8):
        e.write(BUFS + 0x400 * k, fill(n * 8 + k, 0x400))

    def put(a, w, v):
        (e.w8 if w == 1 else e.w16 if w == 2 else e.w32)(a, v)
        over.append(v)
    player = BUFS
    put(0x195be0, 4, player)
    # the name's first word (%1hn's copy stops at a byte of 20h or below)
    for i, b in enumerate(r.choice([b'Jo Brisk\0', b'Fargoth\x15\0', b'Ann\x21\x01xxxx', b'Lia\x20\x30abcd'])):
        put(player + i, 1, b)
    put(player + 0x43, 1, r.randrange(10))
    put(player + 0x74, 4, r.choice([0x1234, 0x55, 0x10055]))
    put(0x195aa0, 4, OBJ)
    e.write(OBJ, bytes(0x100))  # the player object: no inventory
    put(0x190c78, 1, r.randrange(256))
    put(0x196267, 1, r.randrange(11))
    put(0x196268, 1, r.randrange(62))
    put(0x1940d7, 1, r.choice([0, 4, 0xfb]))
    put(0x195a84, 4, r.choice([0, 0, BUFS + 0x400]))
    put(0x195f5c, 2, 0)  # (4A6B5's text records are not ported)
    for k in range(3):  # the heroes' seeds (%1hn's 0: the player's name) and genders
        put(0x190cd4 + 4 * k, 4, r.choice([0, r.getrandbits(32)]))
        put(0x190d20 + k, 1, r.choice([0, 1]))
    put(0x190d1f, 1, r.randrange(8))
    for at in (0x19671c, 0x19670c):
        f = r.choice([FAC0, FAC1, BUFS + 0x800])
        put(at, 4, f)
    e.write(FAC0, fill(n + 7000, 0x5c))
    e.write(FAC1, fill(n + 9000, 0x5c))
    put(FAC0, 1, r.choice([7, 7, 3]))
    put(FAC0 + 0x54, 4, r.choice([FAC1, 0]))
    put(FAC1, 1, r.choice([4, 4, 2]))
    put(FAC0 + 0x21, 2, 0x21)
    put(FAC1 + 0x21, 2, 0x22)
    put(FAC0 + 0x50, 4, 0)
    put(FAC1 + 0x50, 4, 0)
    put(FAC1 + 0x54, 4, 0)
    put(0x19672c, 4, FAC0)
    put(0x195b30, 4, BUFS + 0xc00)
    # %pqn's person
    e.write(NPC, fill(n + 5000, 0x100))
    put(0x195d50, 4, NPC)
    put(NPC, 1, r.choice([8, 0x35, 2]))
    put(NPC + 0x47, 2, r.choice([0, 0x21, 0x22]))
    put(NPC + 0x33, 4, r.choice([0, 0x12345]))
    # the building records %cpn, %loc and %dbl name
    e.write(REC, fill(n + 3000, 0x1a))
    put(REC, 2, r.randrange(0x8000))
    put(REC + 0x12, 2, r.choice([0x21, 0x22, 0x6c, 0x2a, 0x99]))
    put(REC + 0x14, 4, r.choice([0x1234, 0x55, r.getrandbits(32)]))
    put(REC + 0x18, 1, r.choice(list(range(0x18)) + [0x17] * 3))
    put(0x195a9c, 4, r.choice([REC, 0]))
    put(0x195d28, 4, BUFS + 0x1000 - 0x40)
    put(BUFS + 0x1000 - 0x40 + 0x12, 4, REC)
    put(0x195ac4, 4, BUFS + 0x1400)
    put(BUFS + 0x1400 + 0x1f, 4, r.choice([0, 0x10000, 0x10007, r.getrandbits(32)]))
    town = r.choice([TOWN, 0])
    put(0x195bdc, 4, town)
    e.write(TOWN, bytes(0x40))
    put(TOWN + 0x29, 2, r.choice([0, 1, 3]))
    put(TOWN + 0x2b, 4, REC - r.choice([0, 0x1a]))
    # what %brd and %dnc read through 4A8B6's 0: low memory's +1B and +1F
    put(0x1b, 2, r.choice([0, 0x10, 0x1F, r.getrandbits(16)]))
    put(0x1f, 4, r.getrandbits(32))
    # the building-kind table (504D8: 28h records at 1918D4, [195C90] of
    # them; empty at boot) - the kind %brd/%dnc ask for at one place or
    # another, or none, and its gender byte (+6)
    want = e.u16(0x1b)
    nk = r.choice([0, 2, 4, 6, 6])
    put(0x195c90, 4, nk)
    for i in range(6):
        put(0x1918d4 + 0x28 * i, 2, r.choice([want, want ^ 1, r.getrandbits(16)]))
        put(0x1918d4 + 0x28 * i + 6, 1, r.randrange(256))
    answer[0] = r.choice([0, NPC])
    over.append(answer[0])
    # %qdt's clock and the clock
    put(0x190be4, 4, r.getrandbits(32))
    put(0x195bf4, 4, r.getrandbits(32))
    return over


for n in range(count):
    leakcheck.case(e)
    e.write(DGROUP[0], snap)
    over = world(n)
    # some cases put a faction tree under [19672C] for %rn (ruling family,
    # seeded type-0Eh faction), half of it in the player's region
    spec = '-'
    if r.random() < 0.3:
        spec = factree.random_spec(r, focus=e.u8(0x196268))
        factree.build(e, spec)
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    e.write(DST, bytes(0x400))
    for a, k in REGIONS:
        if a != 0x1a9a08:
            e.write(a, bytes(k))
    e.w32(0x190be4, over[-2])  # %qdt's clock lies in 190B44's buffer
    quest.clear()
    keeper.clear()
    hit[0] = 0
    k = r.random()
    if k < 0.08:
        # the heroes' names' handlers called directly: no text reaches
        # 49F68 (its '3' table entry is named "1hn", so "%3hn" matches
        # nothing) - an 'h' line, compared like a 'b' one
        kind = 'h'
        call = (r.choice([0x49dd4, 0x49eaf, 0x49f68, 0x49f68]), dict())
        arg = '%x' % call[0]
    elif k < 0.3:
        kind, arg = 'b', '-'
        call = (0x8bd50, dict(eax=r.choice([REC, REC, 0])))
        arg = '%x' % call[1]['eax']
    else:
        kind = 't'
        parts = []
        for _ in range(r.randrange(1, 5)):
            k = r.random()
            if k < 0.6:
                parts.append('%' + r.choice(session_codes))
            elif k < 0.75:
                parts.append('%' + r.choice(sprintf_codes))
            else:
                parts.append(r.choice(['Hi ', ', ', 'x', ' and ']))
        tmpl = ''.join(parts)
        e.write(SRC, tmpl.encode() + b'\0')
        arg = tmpl.encode().hex()
        call = (0x4633f, dict(eax=SRC, edx=DST))
    try:
        got = e.call(call[0], **call[1])
        res = '%x' % got
        if kind in 'bh':
            out = e.read(got, 0x100).split(b'\0')[0] if got >= 1000 else b''
        else:
            out = e.read(DST, got - DST) if DST <= got < DST + 0x400 else b''
        fresh = False
    except (emu.Fault, emu.Hang):
        res, out, fresh = 'fault', b'', True
    except emu.GameExit:
        res, out, fresh = 'exit', b'', True
    flag = 'U' if hit[0] else 'P'
    print('%s %d %s %x | %s | %s | %s %x %08x %s %x %x | %s | %s' % (
        kind, n, flag, seed, arg, ' '.join('%x' % v for v in over), res, len(out), fnv(out),
        ' '.join('%08x' % fnv(e.read(a, k)) for a, k in REGIONS), e.u32(emu.RAND_SEED), e.u32(0x19972c),
        ';'.join(keeper + quest) or '-', spec))
    if fresh:
        e, snap = session()
