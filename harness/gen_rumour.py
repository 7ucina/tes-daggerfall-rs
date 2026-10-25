"""Rumours (tests/rumour.rs): RUMOR.DAT's writers and readers in faction.c,
on a booted session restored per case. 'w' opens the file (1D113),
writes rumours (1CF3E, its text a TEXT.RSC record expanded for real)
and closes it (1D176); 'n' shows the region's news (1D739 over 1D1A1);
'r' picks a random rumour (1D2F0); 'p' finds one about a person (1D46A);
'q' tells a quest's message as a rumour (1D766, the message 4A748
stubbed: it writes a synthetic text); 'c' compacts the file (1D8AD).

RUMOR.DAT is synthetic (invented text, headers from the case's factions
and quests), the real ARENA2 one (only ever digested), or missing. The
hard-disk and CD roots are both the current directory, both ARENA2\\, or
one of each (the file found by 6CE7E but read by 6CB53 from elsewhere:
the fatal error box). Faction trees as harness/factree.py; the player's
memberships as gen_world; running quests are kind-0Eh objects under
[195A00]'s child list (number word +47h, name +4Dh).

Line: kind n flag seed | spec secret (node mask) | members (kind.id) | quests (num.name hex)
| globals ([1962A5] [196268] [195BF4] [195B84] [196704] roots) | file
(hex, 'real' or '-') | ops (';', args '.') | results (';') | calls |
digests of DGROUP, the work and directory buffers, low memory, the files
written (name:length:digest), the seed. flag: U where the original ran a
text handler the port lacks."""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import factree  # noqa: E402
from fill import fnv  # noqa: E402

WORK, DIRBUF, FONT = 0x280000, 0x2A0000, 0x350000
NAME, PNAME, QSTR, MSG = 0x3F0000, 0x3F0100, 0x3F0200, 0x3F0300
PLAYER, QROOT = 0x3A0000, 0x3B0000
BUF = 0x20000
DG = (0x170000, 0x44000)
TEXTS = [0x57E, 0x57F, 0x580, 0x582, 0x5C3, 0x5C4, 0x5C5, 0x5C6, 0x5C7, 0x5C8, 0x5C9, 0x5CA, 0x1C7, 0x1C8]
EVENTS = [100, 100, 100, 0xA, 0x12, 7, 4, 0x1C, 0x1B, 0x1A, 0xB, 0xC, 0]
ROOTS = {'c': (b'', b''), 'a': (b'ARENA2\\', b'ARENA2\\'), 'h': (b'', b'ARENA2\\'), 'd': (b'ARENA2\\', b'')}

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
snap = dos.Snapshot(e, d)
# a faulting copy (a rumour's length running off) writes on up to the end
# of memory before it faults: the memory between is put back after one
MID = (0x200000, 0x1E00000)
pristine_mid = e.read(*MID)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000
calls = []
msg_text = [b'']


def qstub(m):
    calls.append('S %x' % m.reg('eax'))
    m.set_reg('eax', QSTR)


REAL_MSG = [False]


def message(m):
    """4A748: the quest message into 190FE4 (the case's synthetic text);
    in the aim block ('Q') it runs for real on the quest's QRC."""
    calls.append('M %x %x' % (m.reg('eax'), m.reg('edx') & 0xFFFF))
    if REAL_MSG[0]:
        return emu.PASS
    e.write(0x190fe4, msg_text[0] + b'\0')


e.stub(0x2ce9e, qstub)
e.stub(0x4a748, message)
e.record(0x3ec2a, 'N', calls, regs=('eax', 'edx'))
e.fatal_box('E', calls)

PORTED = set(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'src',
                               'text_ported.txt')).read().split())
hit = [0]


def dispatch(uc, a, size, _):
    if '%x' % e.u32(e.reg('eax') + 5) not in PORTED:
        hit[0] = 1
        if os.environ.get('UNPORTED_LOG'):
            sys.stderr.write('unported %x\n' % e.u32(e.reg('eax') + 5))


e.uc.hook_add(emu.UC_HOOK_CODE, dispatch, begin=0x46625, end=0x46625)

real = dos.host_bytes(os.path.join(sys.argv[2], 'ARENA2', 'TEXT.RSC'))
size = struct.unpack_from('<h', real, 0)[0]
real_ids = [struct.unpack_from('<H', real, 2 + 6 * i)[0] for i in range(size // 6)]
real_ids = [i for i in real_ids if i != 0xFFFF]


def text(lo=1, hi=60):
    return bytes(r.choice(b'abcdefgh ijklmnop.,') for _ in range(r.randrange(lo, hi)))


def syn_file(ids, quests, region, clock):
    """Synthetic rumours; a 'crowd' file is mostly person rumours (past the
    200 compaction keeps unmarked)."""
    out = bytearray()
    people = [r.getrandbits(32) for _ in range(3)]
    crowd = r.random() < 0.08
    n = r.randrange(240, 300) if crowd else r.choice([0, 1, 3, 6, 12, 30, r.randrange(150, 260)])
    for _ in range(n):
        body = text() + b'\0'
        if crowd:
            flags = r.choice([2] * 12 + [0x22, 8, 4])
        else:
            flags = r.choice([1, 1, 8, 8, 2, 2, 4, 4, 9, 0x22, 0xC, 0, r.getrandbits(8)])
        q = r.choice(quests) if quests and r.random() < 0.7 else (r.getrandbits(8), text(1, 9))
        if quests and r.random() < 0.2:  # a running quest's number, another name
            q = (r.choice(quests)[0], text(1, 9))
        name = (q[1] + bytes(9))[:9]
        ln = len(body)
        if r.random() < 0.01:
            ln = r.choice([0, 0xFFFFFF00, 0x7FFFFFFF, len(body) + 3])
        head = struct.pack('<HHIBBB9sHII', r.choice(ids + [0, r.getrandbits(16)]),
                           r.choice(ids + [0, 0, r.getrandbits(16)]), r.choice(EVENTS + [r.getrandbits(32)]),
                           r.choice([region, region, r.randrange(62), 0]), flags, q[0] & 0xFF, name,
                           r.getrandbits(16), r.choice(people + [r.getrandbits(32)]), ln)
        until = clock + r.choice([r.randrange(-3000, 3000), 0, 0, -1] if not crowd else [r.randrange(1, 3000)])
        head += struct.pack('<I', until & 0xFFFFFFFF)
        out += head + body
    return bytes(out), people


def font():
    e.w32(0x12da74, FONT + 0x100)
    for i in range(-0x21, 0xDF):
        e.w16(FONT + 0x100 + 6 + 4 * i, (i * 7) % 11 + 1)


def build_player(members):
    e.write(PLAYER, bytes(0x80 * 12))
    prev = 0
    for i, (kind, fid) in enumerate(members):
        o = PLAYER + 0x80 * (i + 1)
        e.w8(o, kind)
        e.w16(o + 0x4A, fid)
        e.w32(prev + 0x37 if prev else PLAYER + 0x3F, o)
        prev = o


def build_quests(quests):
    e.write(QROOT, bytes(0x80 * 10))
    prev = 0
    for i, (num, name) in enumerate(quests):
        o = QROOT + 0x80 * (i + 1)
        e.w8(o, 0x0E)
        e.w16(o + 0x47, num)
        e.write(o + 0x4D, name + b'\0')
        e.w32(prev + 0x37 if prev else QROOT + 0x3F, o)
        prev = o


def digests():
    files = ' '.join('%s:%x:%08x' % (k, len(v), fnv(bytes(v))) for k, v in sorted(d.files.items())) or '-'
    return '%08x %08x %08x %08x %s %x' % (
        fnv(e.read(*DG)), fnv(e.read(WORK, BUF)), fnv(e.read(DIRBUF, BUF)), fnv(e.read(0, 0x10000)),
        files, e.u32(emu.RAND_SEED))


KINDS = ['w'] * 5 + ['n'] * 2 + ['r'] * 3 + ['p'] * 2 + ['q'] * 3 + ['c'] * 4
QRCS = sorted(f[:-4].encode() for f in os.listdir(os.path.join(sys.argv[2], 'ARENA2'))
              if f.upper().endswith('.QRC') and len(f) == 12)


def qrc_ids(name):
    b = dos.host_bytes(os.path.join(sys.argv[2], 'ARENA2', name.decode() + '.QRC'))
    k = struct.unpack_from('<h', b, 0)[0] // 6
    return [struct.unpack_from('<H', b, 2 + 6 * i)[0] for i in range(max(k, 0))]


def one(n, aim=False):
    """One case; aim: the aim block's 'Q' (4A748 for real on a quest
    named after a real QRC)."""
    snap.restore()
    e.write(0, bytes(0x10000))
    e.write(WORK, bytes(BUF))
    e.write(DIRBUF, bytes(BUF))
    # past the buffer too: a runaway copy into it (a length near 2^32)
    # reads on through here before its fault, and the boot leaves residue
    e.write(DIRBUF + BUF, bytes(0x10000))
    calls.clear()
    hit[0] = 0
    font()
    kind = r.choice(KINDS)
    if aim:
        kind = 'Q'
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    e.write(NAME, b'ARENA2\\TEXT.RSC\0')
    e.w32(0x195d78, e.call(0x9dc59, stack=[NAME, 0x200, 0]))
    e.w32(0x195d6c, 0)
    spec = factree.random_spec(r, r.randrange(1, 12))
    factree.build(e, spec)
    ids = [int(nd.split('.')[6], 16) for nd in spec.split(';')]
    nodes = [factree.BASE + factree.SIZE * i for i in range(len(ids))]
    secret = 0
    for i, a in enumerate(nodes):  # some secret factions (flag 1 at +25h)
        if r.random() < 0.3:
            secret |= 1 << i
            e.w16(a + 0x25, 1)
    members = [(r.choice([0xA, 0xA, 2]), r.choice(ids + [r.randrange(0x400)]))
               for _ in range(r.choice([0, 0, 1, 2]))]
    build_player(members)
    e.w32(0x195AA0, PLAYER)
    quests = [(r.randrange(0x100), text(1, 9)) for _ in range(r.choice([0, 1, 3]))]
    if aim:
        # named after real QRCs (numberless: +4 is 0, so 4A748 opens the
        # name at +6), now and then a name with no file
        quests = [(r.randrange(0x100), r.choice(QRCS * 6 + [b'ZZZZZZZZ']))
                  for _ in range(r.choice([1, 1, 2, 3]))]
    build_quests(quests)
    e.w32(0x195A00, QROOT)
    region = r.randrange(62)
    clock = r.getrandbits(24)
    roots = r.choice('cccaaaaahd')
    glob = [r.choice([1, 1, 1, 0]), region, clock, r.choice([0, 3]), r.choice([0xFFFFFFFF, 9])]
    e.w8(0x1962A5, glob[0])
    e.w8(0x196268, glob[1])
    e.w32(0x195BF4, glob[2])
    e.w32(0x195B84, glob[3])
    e.w32(0x196704, glob[4])
    e.write(0x1917E4, ROOTS[roots][0] + b'\0')
    e.write(0x191834, ROOTS[roots][1] + b'\0')
    e.w32(0x147954, WORK)
    e.w32(0x195C44, DIRBUF)
    e.write(PNAME, b'Mara Brightstar\0')
    e.w32(0x195BDC, PNAME)
    file, people = '-', [0]
    if roots in 'ch' and r.random() < 0.85:
        data, people = syn_file(ids, quests, region, clock)
        d.files['DAGGER\\RUMOR.DAT'] = bytearray(data)
        file = data.hex() or 'e'
    elif roots in 'ad':
        file = 'real'
    ops = []
    if kind == 'w':
        if r.random() < 0.9:
            ops.append('o')
        for _ in range(r.randrange(1, 5)):
            a = r.choice(nodes + [0])
            b = r.choice(nodes + [0, 0])
            ev = r.choice(EVENTS)
            told = r.choice([0, 0, region, r.randrange(1, 62)])
            t = r.choice(TEXTS * 3 + [r.choice(real_ids)])
            ops.append('w.%x.%x.%x.%x.%x' % (a, b, ev, told, t))
        ops.append('x')
    elif kind == 'n':
        ops.append('n')
    elif kind == 'r':
        ops.append('r.%x' % r.choice([0, 7, 0xFFFF8000]))
    elif kind == 'p':
        ops.append('p.%x' % r.choice(people + [r.getrandbits(32)]))
    elif kind == 'q':
        objs = [QROOT + 0x80 * (i + 1) + 0x47 for i in range(len(quests))]
        msg_text[0] = r.choice([b'', text(), text(100, 300)])
        q = r.choice(objs) if objs else QROOT + 0x47
        long = text(20, 30) if r.random() < 0.05 else b''  # a name past the header's 9 bytes
        if long:
            e.write(q + 6, long + b'\0')
        ops.append('q.%x.%x.%x.%x.%s.%s' % (q, r.getrandbits(16), r.getrandbits(32),
                                             r.choice([0, 2, 6, 0x22, r.getrandbits(8)]), msg_text[0].hex() or '-',
                                             long.hex() or '-'))
    elif kind == 'Q':
        k = r.randrange(len(quests))
        q = QROOT + 0x80 * (k + 1) + 0x47
        ids_ = qrc_ids(quests[k][1]) if quests[k][1] in QRCS else []
        msg = r.choice(ids_ * 4 + [r.randrange(0x10000)]) if ids_ else r.randrange(0x10000)
        msg_text[0] = b''
        ops.append('Q.%x.%x.%x.%x.-.-' % (q, msg | (r.getrandbits(16) << 16 if r.random() < 0.2 else 0),
                                         r.getrandbits(32), r.choice([0, 2, 6, 0x22, r.getrandbits(8)])))
    else:
        ops.append('c')
    results = []
    for op in ops:
        f = op.split('.')
        a = [int(x, 16) for x in f[1:5]] if f[0] in 'wqQ' else [int(x, 16) for x in f[1:]]
        REAL_MSG[0] = f[0] == 'Q'
        try:
            if f[0] == 'o':
                res = e.call(0x1d113)
            elif f[0] == 'x':
                res = e.call(0x1d176)
            elif f[0] == 'w':
                res = e.call(0x1cf3e, eax=a[0], edx=a[1], ebx=a[2], ecx=a[3], stack=[int(f[5], 16)],
                             budget=20_000_000)
            elif f[0] == 'n':
                res = e.call(0x1d739)
            elif f[0] == 'r':
                res = e.call(0x1d2f0, eax=a[0])
            elif f[0] == 'p':
                res = e.call(0x1d46a, eax=a[0])
            elif f[0] in 'qQ':
                res = e.call(0x1d766, eax=a[0], edx=a[1], ebx=a[2], ecx=a[3])
            else:
                res = e.call(0x1d8ad, budget=20_000_000)
            results.append('%x' % res)
            if os.environ.get('RUMOUR_DEBUG') == str(n):
                sys.stderr.write('%s: %r seed %x\n' % (op, e.read(0x190fe4, 0x100).split(b'\0')[0],
                                                       e.u32(emu.RAND_SEED)))
        except emu.GameExit:
            results.append('exit')
            break
        except emu.Fault:
            results.append('fault')
            break
        except emu.Hang:
            results.append('hang')
            break
    print('%s %d %s %x | %s %x | %s | %s | %s %s | %s | %s | %s | %s | %s' % (
        kind, n, 'U' if hit[0] else 'P', seed, spec, secret, ' '.join('%x.%x' % mb for mb in members) or '-',
        ' '.join('%x.%s' % (q[0], q[1].hex()) for q in quests) or '-', ' '.join('%x' % g for g in glob), roots,
        file, ';'.join(ops), ';'.join(results), ';'.join(c.replace(' ', ':') for c in calls) or '-', digests()))
    REAL_MSG[0] = False
    if results and results[-1] in ('fault', 'hang'):
        e.write(MID[0], pristine_mid)


for n in range(count):
    one(n)

# aim block (its own stream, after the random cases): 'Q' - 1D766 with
# 4A748 for real, a running quest named after a real QRC and one of its
# messages (now and then another number or a name with no file)
AIM = 300
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(count, count + AIM):
    one(n, aim=True)
