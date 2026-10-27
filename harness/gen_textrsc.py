"""text.c's records (tests/textrsc.rs): 3D412 (a record of an RSC file:
directory, variants, rand()) with 3D9B1 (expanded, then laid out in lines
by width with the font's 5A442) on synthetic RSC files and on the real
TEXT.RSC, and through 4A6B5: the expander's quest lists q1..q12b (4A044)
and %n with [195F5C], and 8BD50's named building records. A booted
session, restored per case; TEXT.RSC is opened afresh each case.

Synthetic files hold invented bytes (letters, spaces, the layout codes
F8h..FDh, variant splits FFh, an occasional NUL), none of the game's
text; the real TEXT.RSC's records only ever reach the line as digests.
The font is synthetic too (widths by a formula, the test makes the same).

Line: kind n flag seed | file (hex; '-' for TEXT.RSC) | args | result,
digests of DGROUP, the heap arena, 190FE4 (800h), the directory buffer,
low memory, and the seed after. flag: U where the original ran a handler
the port lacks (the port may give None)."""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import bound  # noqa: E402
from fill import fill, fnv  # noqa: E402

NAME, DIRBUF, FONT, SRC, DST, QSTR = 0x3F0000, 0x340000, 0x350000, 0x300000, 0x310000, 0x320000
PLAYER, REC, ITEM = 0x330000, 0x330400, 0x330800
DG = (0x170000, 0x44000)
SYNFILE = 'DAGGER\\SYN.RSC'
QCODES = ['q1', 'q2', 'q3', 'q4', 'q5', 'q6', 'q7', 'q8', 'q9', 'q10', 'q11', 'q12'] + \
    ['q%d%s' % (i, s) for s in 'ab' for i in range(1, 13)]

# the other handlers reading a record (4A6B5; src/text_rsc.txt)
RCODES = ['sub', 'adj', 'pp1', 'pp2', 'jok', 'oth', 'prn', 'hod', '1am', '2am', '1bm', '2bm', '1com', 'mpw']

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
# the text routines' bounds (3D412's scan, the expander's frame buffer)
bound.text(e)
snap = dos.Snapshot(e, d)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 1000
quest = []


def qstub(m):
    quest.append('%x' % m.reg('eax'))
    m.set_reg('eax', QSTR)


e.stub(0x2ce9e, qstub)


def hstub(m):
    """1664A, the conversation's answer (%hnt, %hnt2; tests/talk.rs has it)."""
    quest.append('H:%x' % m.reg('eax'))
    m.set_reg('eax', QSTR)


e.stub(0x1664a, hstub)
e.fatal_box('E', quest)

# every handler the port lacks: note that the original ran one (the real
# records hold any code; the port may give None there - flag U)
PORTED = set(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'src',
                               'text_ported.txt')).read().split())
# (%hnt and %hnt2 call the stubbed 1664A)
PORTED |= set(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'src',
                                'text_talk_ported.txt')).read().split())
hit = [0]


def dispatch(uc, a, size, _):
    """The expander's call of a handler (46625): any table, those past the
    26 letters' too."""
    f = e.u32(e.reg('eax') + 5)
    if '%x' % f not in PORTED:
        hit[0] = 1
        if os.environ.get('UNPORTED_LOG'):
            sys.stderr.write('unported %x\n' % e.u32(e.reg('eax') + 5))
    if os.environ.get('TEXTRSC_DEBUG'):
        sys.stderr.write('  token %r -> %x\n' % (e.read(e.reg('ebp') - 0x440, 8).split(b'\0')[0], f))


e.uc.hook_add(emu.UC_HOOK_CODE, dispatch, begin=0x46625, end=0x46625)

# the real directory's ids (TEXT.RSC: size word, then id word + offset dword)
real = dos.host_bytes(os.path.join(sys.argv[2], 'ARENA2', 'TEXT.RSC'))
size = struct.unpack_from('<h', real, 0)[0]
real_ids = [struct.unpack_from('<H', real, 2 + 6 * i)[0] for i in range(size // 6)]
real_ids = [i for i in real_ids if i != 0xFFFF]
# the records with no % code (4A82A's cases: an expansion's handlers read
# state only the 't' cases set, so a case would meet what others left)
_ents = [struct.unpack_from('<HI', real, 2 + 6 * i) for i in range(size // 6)]
plain_ids = [i for k, (i, o) in enumerate(_ents[:-1])
             if i != 0xFFFF and b'%' not in real[o:_ents[k + 1][1]]]


def font():
    """The synthetic font: [12DA74] at FONT+100h; width words from a formula
    (the bytes below 21h index before the table)."""
    e.w32(0x12da74, FONT + 0x100)
    for i in range(-0x21, 0xDF):
        e.w16(FONT + 0x100 + 6 + 4 * i, (i * 7) % 11 + 1)


def syn_text():
    out = bytearray()
    for _ in range(r.randrange(0, 40)):
        k = r.random()
        if k < 0.6:
            out.append(r.choice(b'abcdefghij KLMNOP xyz.,'))
        elif k < 0.8:
            c = r.choice([0xF8, 0xF9, 0xFA, 0xFB, 0xFC, 0xFD])
            out.append(c)
            if c in (0xF9, 0xFA, 0xFB) and r.random() < 0.9:
                out.append(r.randrange(1, 0xF8))
        elif k < 0.97:
            out.append(r.randrange(0x21, 0xF8))
        else:
            out.append(0)
    return bytes(out)


def syn_file():
    """A synthetic RSC: records of variants split by FFh, ending FEh."""
    n = r.randrange(1, 8)
    ids = [r.choice([r.randrange(0x40), r.getrandbits(16)]) for _ in range(n)]
    recs = []
    for _ in range(n):
        parts = [syn_text() for _ in range(r.choice([1, 1, 2, 3, 5]))]
        body = b'\xff'.join(parts)
        if r.random() < 0.1:
            body = body.replace(b'\xff', b'\xff\xfe', 1) if b'\xff' in body else body + b'\xff\xfe'
        if r.random() < 0.95:
            body += b'\xfe'
        recs.append(body)
    head = 6 * (n + 1)
    hsize = r.choice([head] * 8 + [6 * n, head + 3, 0, 2])
    offs, at = [], 2 + max(hsize, 0)
    for b in recs:
        offs.append(at)
        at += len(b)
    offs.append(at)
    if r.random() < 0.04:
        k = r.randrange(n)
        offs[k + 1], offs[k] = offs[k], offs[k + 1]   # a record of negative length
    dirb = b''.join(struct.pack('<HI', i, o) for i, o in zip(ids + [0xFFFF], offs))
    dirb = (dirb + bytes(max(hsize, 0)))[:max(hsize, 0)]
    data = struct.pack('<h', hsize) + dirb + b''.join(recs) + bytes(r.randrange(0, 12))
    want = r.choice(ids) if r.random() < 0.8 else r.getrandbits(16)
    return data, want


def case(n, aim=None):
    """One case; `aim` (the aim block): a text of that many %n codes, [195F5C]
    naming a real record."""
    snap.restore()
    e.write(0, bytes(0x10000))
    e.write(DIRBUF, bytes(0x10000))
    e.write(DST, bytes(0x1000))
    quest.clear()
    hit[0] = 0
    font()
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    e.write(NAME, b'ARENA2\\TEXT.RSC\0')
    text_fd = e.call(0x9dc59, stack=[NAME, 0x200, 0])
    e.w32(0x195d78, text_fd)
    e.w32(0x195c44, DIRBUF)
    space, spacing = r.choice([4, 3, 0, 0xFFFF]), r.choice([1, 0, 2, 0xFFFF])
    quiet = r.choice([0, 0, 0, 1])
    e.w16(0x12da40, space)
    e.w16(0x12da48, spacing)
    e.w8(0x196295, quiet)
    common = '%x %x %x' % (space, spacing, quiet)
    k = r.random()
    if aim == 'into':
        k = 2.0
        aim = None
    elif aim:
        k = 0.7   # a text
    file = '-'
    if k < 0.65:
        flags = r.choice([0, 8, 1, 9, 2, 0x10, 0x8000, r.getrandbits(16)])
        width = r.choice([0, 20, 60, 200, 0x7FFF, 0xFFFF, r.getrandbits(16)])
        if k < 0.45:
            kind = 'syn'
            data, want = syn_file()
            d.files[SYNFILE] = bytearray(data)
            file = data.hex()
            e.write(NAME, b'SYN.RSC\0')
            fd = e.call(0x9dc59, stack=[NAME, 0x200, 0])
        else:
            kind = 'real'
            want = r.choice(real_ids) if r.random() < 0.85 else r.getrandbits(16)
            fd = text_fd
        e.w32(0x195d6c, fd)
        args = '%s %x %x %x' % (common, want, flags, width)
        call = (0x3d412, dict(eax=want, edx=flags, ebx=width))
    elif k == 2.0:
        # aim block 2: 4A82A, a TEXT.RSC record copied into a buffer
        # (191400h, inside the DGROUP digest)
        kind = 'into'
        old = r.choice([0, 7, 0x1234ABCD, 0xFFFF8000])
        e.w32(0x195d6c, old)
        # real ids only (a missing one ends the game; the 'real' cases
        # cover that), and only plain records (plain_ids)
        want = r.choice(plain_ids)
        args = '%s %x %x' % (common, old, want)
        call = (0x4a82a, dict(eax=want, edx=0x191400))
    elif k < 0.9:
        kind = 't'
        old = r.choice([0, 7, 0x12345678, 0x1234ABCD])
        e.w32(0x195d6c, old)
        ids = [r.choice(real_ids) if r.random() < 0.9 else r.getrandbits(16) for _ in range(0x24)]
        for i, v in enumerate(ids):
            e.w16(0x190be4 + 4 * i, v)
        # the records %sub, %adj, %pp1 and %pp2 name: the first four ids
        for i in range(4):
            e.w16(0x195dc6 + 2 * i, ids[i])
        # the class (%1am.. ) and the comment state (%1com) from the next ids
        e.w16(0x195f30, ids[4] & 0x3F)
        e.w16(0x1966aa, ids[5])
        e.w8(0x1966b2, ids[6] & 3)
        e.w32(0x195d34, ids[7] & 1)
        # the class's advancement bytes (%1am.. read +20h..+23h): unloaded
        # at boot, so set from the next ids, each different
        cls = e.u32(0x178a0a) + 5 * (ids[4] & 0x3F)
        for j in range(4):
            e.w8(cls + 0x20 + j, (ids[8 + j] + 0x11 * j) & 0xFF)
        # %mpw's item: bit 800h of +2A, its record (+69 from 21FCh) the next id
        e.write(ITEM, bytes(0x80))
        e.w32(0x195a80, ITEM)
        e.w16(ITEM + 0x2a, 0x800)
        e.w16(ITEM + 0x69, (ids[12] - 0x21FC) & 0xFFFF)
        named = r.choice([0, 0, r.choice(real_ids)])
        e.w16(0x195f5c, named)
        parts = []
        for _ in range(r.randrange(1, 4)):
            parts.append(r.choice(['%' + r.choice(QCODES)] * 3 + ['%' + r.choice(RCODES)] * 2 +
                                  ['%n', 'Hi ', ', ']))
        tmpl = ''.join(parts)
        if aim:
            # many sequential %n expansions in one run, none nested deeper
            # than 2: the expander's nesting count must come back down
            # after each (text.rs EXPAND_DEPTH)
            named = r.choice(real_ids)
            e.w16(0x195f5c, named)
            tmpl = '%n' * aim
        e.write(SRC, tmpl.encode() + b'\0')
        args = '%s %x %x %s %s' % (common, old, named, ''.join('%04x' % v for v in ids), tmpl.encode().hex())
        call = (0x4633f, dict(eax=SRC, edx=DST))
    else:
        kind = 'b'
        old = r.choice([0, 7, 0x1234ABCD])
        e.w32(0x195d6c, old)
        e.write(PLAYER, fill(n, 0x100))
        e.w32(0x195be0, PLAYER)
        e.write(REC, fill(n + 1, 0x1a))
        word = 0x8000 | (r.choice(real_ids) if r.random() < 0.9 else r.getrandbits(15)) & 0x7FFF
        e.w16(REC, word)
        args = '%s %x %x' % (common, old, word)
        call = (0x8bd50, dict(eax=REC))
    if os.environ.get('TEXTRSC_DEBUG'):
        sys.stderr.write('case %d %s\n' % (n, kind))
    try:
        # an aimed text's 33..40 expansions can run past 10M instructions
        res = '%x' % e.call(call[0], **call[1], budget=300_000_000 if aim else 10_000_000)
    except emu.GameExit:
        res = 'exit'
    except emu.Fault as why:
        res = 'fault'
        if os.environ.get('TEXTRSC_FAULTAT') == str(n):  # debugging aid: where it faulted
            sys.stderr.write('fault %s eip %x\n' % (why, e.uc.reg_read(emu.UC_X86_REG_EIP)))
    except emu.Hang:
        res = 'hang'   # none left: case 978's endless nesting is now a bound
    except emu.Bound:
        res = 'bound'  # where the port gives up on that scan: compared
    top = d.arena
    print('%s %d %s %x | %s | %s | %s %s %08x %08x %08x %08x %08x %x' % (
        kind, n, 'U' if hit[0] else 'P', seed, file, args, res, ';'.join(c.replace(' ', ':') for c in quest) or '-',
        fnv(e.read(*DG)), fnv(e.read(0x1000000, top - 0x1000000)), fnv(e.read(0x190fe4, 0x800)),
        fnv(e.read(DIRBUF, 0x10000)), fnv(e.read(0, 0x10000)), e.u32(emu.RAND_SEED)))


for n in range(count):
    case(n)
# Aim block 1 (its own stream, after the random cases): texts of 33..40
# %n codes, [195F5C] naming a real record - each expands it once (nested
# one or two deep), so a run passes the expander's depth bound in total
# but never in nesting
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(40):
    case(count + n, aim=r.randrange(33, 41))
# Aim block 2 (its own stream, after aim block 1): 4A82A, a TEXT.RSC record
# copied into a buffer, [195D6C] put back as a sign-extended word
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 2)
for n in range(200):
    case(count + 40 + n, aim='into')
