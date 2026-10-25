"""career.c's background questionnaire 245EF (character::questionnaire,
tests/story.rs) with its parts 2487C, 248FE, 249CE, 24BD9, 24C06 and
XnGine's CE7A7: twelve questions found in BIOGnnT0.TXT, answered at
random or by the player, each answer's effect lines applied (24C88, as
tests/career.rs has it), then the class's biography (TEXT.RSC record
1014h + class through the ported 3D412/3D9B1 and the expander) written
to BIO.DAT.

The questionnaires are synthetic (numbered questions of CR LF lines,
lettered answers, tab-led effect lines from gen_career's vocabulary),
written into the line; the load 6CB53 puts one in place (the class files
and the picture only log). The biography record comes from the real
TEXT.RSC (digests only) or a synthetic RSC in the line. A pool-backed
session (harness/poolworld.py) restored per case, with the player
object's containers for the starting items.

Stubbed and logged: the load 6CB53 (L), the faction lookup 192EE (F,
its answer from the line), the item maker's magic items 60430 (I),
artifacts 6077F (A) and books 5F75B (B), the quest symbols 2CE9E (Q),
drawing 7CA1F (D), the player's click 24AB1 (C: writes the scripted
answer to [190D66]) and the message box 3F09F (M). The fatal error box
50069 ends a case (exit).

Line: story K U|P class shown seed answers faction hd | questionnaire
hex | rsc hex or - | calls | result | digests (DGROUP, the arena and its
top, the work areas, low memory, the seed)"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

PLAYER, FACTION, CLASS = 0x302000, 0x303000, 0x305000
TEXTBUF = 0x310000           # [195C44]: the questionnaire (64000 bytes)
WORK, SCREEN = 0x330000, 0x340000   # [147954], [143550]
NAME = 0x3B0000
QSTR = 0x3B8000
PSIZE = 0x400
SYNFILE = 'DAGGER\\SYN.RSC'
DG = (0x170000, 0x44000)

pw = PoolWorld(sys.argv[1], sys.argv[2])
e, d = pw.e, pw.d

# The questionnaire's walks (2487C finding question n, 248FE laying it
# out) go on for ever where no newline comes: memchr gives 0, the walk
# starts again at 1 and the second time round only repeats itself. The
# port gives up at the second restart, or past WALK_LIMIT lines
# (character.rs) - bound stops; the original is stopped at the same place
# (the walks' visits and restarts counted per call). 2487C's loop only
# reads; 248FE's outer loop counts answers and lays them out, so its
# steps are counted where the port counts them.
WALK_LIMIT = 0x4_0000
_fq = {}
_qu = {}


def _stop(uc, a):
    e.bounded = '%x' % a
    uc.emu_stop()


def _fq_enter(uc, a, size, _):
    _fq.update(v=0, r=0)


def _fq_after_memchr(uc, a, size, _):
    _fq['v'] += 1
    if _fq['v'] > WALK_LIMIT:
        return _stop(uc, a)
    if e.u32(e.reg('ebp') - 0x1c) == 1:
        _fq['r'] += 1
        if _fq['r'] == 2:
            _stop(uc, a)


def _qu_enter(uc, a, size, _):
    _qu.update(s=0, r=0)


def _qu_step(uc, a, size, _):
    _qu['s'] += 1
    if _qu['s'] > WALK_LIMIT:
        _stop(uc, a)


def _qu_restart(uc, a, size, _):
    if e.u32(e.reg('ebp') - 0x18) == 1:
        _qu['r'] += 1
        if _qu['r'] == 2:
            _stop(uc, a)


for _a, _f in ((0x2487c, _fq_enter), (0x248ba, _fq_after_memchr), (0x248fe, _qu_enter),
               (0x2495f, _qu_step), (0x249a2, _qu_step), (0x249bd, _qu_restart)):
    e.uc.hook_add(emu.UC_HOOK_CODE, _f, begin=_a, end=_a)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 800

calls = []
answers = []
picks = []
qtext = [b'']


def cstr(a):
    b = e.read(a, 64)
    return b[:b.index(0)].decode('latin-1')


def load(m):
    name, dest = cstr(m.reg('eax')), m.reg('edx')
    calls.append('L %s %x' % (name, dest))
    if name.upper().startswith('BIOG') and name.upper().endswith('.TXT'):
        e.write(dest, qtext[0])


def choose(m):
    a = picks.pop(0)
    calls.append('C %x' % a)
    e.w16(0x190d66, a)


def faction(m):
    v = answers.pop(0) if answers else 0
    calls.append('F %x %x' % (m.reg('eax'), v))
    m.set_reg('eax', v)


def qsym(m):
    calls.append('Q %x' % m.reg('eax'))
    m.set_reg('eax', QSTR)


e.stub(0x6cb53, load)
e.stub(0x24ab1, choose)
e.stub(0x192ee, faction)
e.stub(0x2ce9e, qsym)
e.record(0x60430, 'I', calls, regs=('eax', 'edx'))
e.record(0x6077f, 'A', calls, regs=('eax', 'edx'))
e.record(0x5f75b, 'B', calls, regs=('eax', 'edx'))
e.record(0x7ca1f, 'D', calls, regs=('eax', 'edx', 'ebx'))
e.record(0x3f09f, 'M', calls, regs=('eax', 'edx'))
e.fatal_box('E', calls)
_box = e.hooks[0x50069]
item_box = [0]


def box(m):
    """The fatal box; from the item maker 5DE74 (a template past the
    table) unlogged, as itemgen.rs does not model that message."""
    n = len(calls)
    _box(m)
    if e.u32(e.reg("esp")) == 0x5dfe2:
        del calls[n:]
        item_box[0] = 1


e.stub(0x50069, box)

# the expander's handlers the port lacks (the port may give None: U)
PORTED = set(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'src',
                               'text_ported.txt')).read().split())
hit = [0]


def dispatch(uc, a, size, _):
    if '%x' % e.u32(e.reg('eax') + 5) not in PORTED:
        hit[0] = 1
        if os.environ.get('UNPORTED_LOG'):
            sys.stderr.write('unported %x\n' % e.u32(e.reg('eax') + 5))
        if os.environ.get('STORY_DEBUG'):
            sys.stderr.write('U %x %r\n' % (e.u32(e.reg('eax') + 5), e.read(e.reg('ebp') - 0x440, 8).split(b'\0')[0]))


e.uc.hook_add(emu.UC_HOOK_CODE, dispatch, begin=0x46625, end=0x46625)


def num():
    return r.choice(['%d' % r.randint(-20, 20), '+%d' % r.randint(0, 99), str(r.randint(0, 40))])


def effect():
    """One effect line's text (gen_career's vocabulary, the common ones)."""
    k = r.randrange(16)
    if k == 0:
        return 'GP ' + num()
    if k == 1:
        return 'rf' + str(r.choice([r.randint(0, 400), r.randint(-40, 70)])) + ' ' + num()
    if k == 2:
        return 'rr ' + num()
    if k in (3, 4, 5, 6, 7):
        return ['RR', 'RD', 'MR', 'TH', 'RP', 'FT'][k - 3] + ' ' + num()
    if k == 8:
        return 'IT %d %d %d' % (r.choice([3, 0, 1, 2, 6]), r.randint(0, 8), r.randint(0, 3))
    if k in (9, 10):
        return r.choice('&#!?') + str(r.choice([r.randint(0, 0x2f), r.randint(0, 10)]))
    if k in (11, 12):
        return str(r.randint(0, 34)) + ' ' + num()
    if k == 13:
        return 'r%d %s' % (r.randint(0, 10), num())
    if k == 14:
        return 'A%s %s %s %d %s' % (r.choice('EFO'), r.choice('FMO'), num(), r.randint(0, 17), num())
    return 'MI ' + num()


def words():
    return r.choice(['Who', 'What now', 'A b c', 'Q', 'x y'])


def questionnaire(aim=0):
    """Twelve numbered questions (now and then one missing, a stray line,
    a line led by a capital among the answers, a question of no answers).
    With `aim`, question 1 has two answers, the second ("b.") `aim` bytes
    into them: at the edge of CE7A7's 2000-byte search."""
    out = [r.choice(['', 'Background\r\n', '; notes\r\n'])]
    numbers = list(range(1, 13))
    if r.random() < 0.01:
        numbers.remove(r.choice(numbers))
    for q in numbers:
        out.append('%s%d. %s\r\n' % (' ' if r.random() < 0.003 else '', q, words()))
        for _ in range(r.choice([0, 0, 0, 1, 2])):
            out.append('\t%s\r\n' % words())
        n = r.choice([0, 1, 2, 2, 3, 3, 3, 4, 5]) if r.random() < 0.15 else r.choice([2, 3, 3, 4])
        letters = 'abcdefgh'
        if aim and q == 1:
            out[-1] = '1. %s\r\n' % words()
            out.append('a. ' + 'x' * (aim - 5) + '\r\nb. y\r\n\tGP 7\r\n\t#5\r\n')
            continue
        for a in range(n):
            out.append('%s. %s\r\n' % (letters[a], words()))
            for _ in range(r.choice([0, 1, 1, 2, 3])):
                out.append('\t%s\r\n' % effect())
            if r.random() < 0.05:
                out.append(r.choice(['-- x\r\n', '\r\n', 'Extra x\r\n']))
    if r.random() < 0.5:
        out.append('13. stray\r\n')
    return ''.join(out).encode('latin-1')


def syn_rsc(class_id):
    """A synthetic RSC holding the class's biography record (text with the
    line codes FDh/FCh and FBh, codes the port has) and others."""
    ids = sorted(set([class_id & 0xFFFF] + [r.randrange(0x1010, 0x1030) for _ in range(3)]))
    recs = []
    for _ in ids:
        body = bytearray()
        for _ in range(r.randrange(0, 30)):
            k = r.random()
            if k < 0.6:
                body += bytes([r.choice(b'abcdef GH,.')])
            elif k < 0.85:
                body.append(r.choice([0xFB, 0xFC, 0xFD]))
            else:
                body += r.choice([b'%ra', b'%q1', b'%q3a', b'%fn'])
        recs.append(bytes(body) + b'\xfe')
    head = 6 * (len(ids) + 1)
    offs, at = [], 2 + head
    for b in recs:
        offs.append(at)
        at += len(b)
    offs.append(at)
    dirb = b''.join(struct.pack('<HI', i, o) for i, o in zip(ids + [0xFFFF], offs))
    return struct.pack('<h', head) + dirb + b''.join(recs) + bytes(8)


def plausible(seed):
    """A plausible player record from fill(seed) (the test builds the
    same): attributes 1..100, the sex bit, reputations -20..20, skills
    0..100, race 0..7, gold below 2000; the rest zero."""
    f = fill(seed, 0x40)
    rec = bytearray(PSIZE)
    for i in range(8):
        rec[0x20 + 2 * i:0x22 + 2 * i] = (1 + f[i] % 100).to_bytes(2, 'little')
    rec[0x40] = f[8] & 1
    for i in range(10):
        rec[0x91 + i] = (f[9 + i] % 41 - 20) & 0xFF
    for i in range(0x23):
        rec[0x9d + 6 * i:0x9f + 6 * i] = (f[(19 + i) % 0x40] % 101).to_bytes(2, 'little')
    rec[0x43] = f[0x3c] % 8
    rec[0x85:0x89] = ((f[0x3d] | f[0x3e] << 8) % 2000).to_bytes(4, 'little')
    return bytes(rec)


def nearest_recs(rseed, cseed, mod):
    """The class records 25340 compares (gen_career.near's)."""
    recs = bytearray(fill(rseed, 18 * 0x4a))
    cls = bytearray(fill(cseed, 0x4a))
    if mod:
        for c in range(18):
            for i in range(12):
                recs[c * 0x4a + 0x10 + i] %= mod
        for i in range(12):
            cls[0x10 + i] %= mod
    return bytes(recs), bytes(cls)


for k in range(count):
    pw.restore()
    e.write(0, bytes(0x10000))
    e.write(PLAYER, bytes(0x50000))
    e.write(NAME, bytes(0x10000))
    calls.clear()
    hit[0] = 0
    item_box[0] = 0
    why = ''
    pw.player()
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    # the player record: mostly a plausible one (fill() pointers send the
    # item code's carry limit and the expander off into memory), now and
    # then fill() throughout
    pkind, pseed, fseed = r.choice('ppppppppfp'), r.getrandbits(32), r.getrandbits(32)
    e.write(PLAYER, plausible(pseed) if pkind == 'p' else fill(pseed, PSIZE))
    e.write(FACTION, fill(fseed, 0x40))
    e.w32(0x195be0, PLAYER)
    e.w32(0x147954, WORK)
    e.w32(0x143550, SCREEN)
    enemies, allies = r.randrange(9), r.randrange(9)
    e.w32(0x1966fc, enemies)
    e.w32(0x196700, allies)
    cls = r.choice(list(range(18)) * 3 + [0x12, 0x12, 0x12, 0x13, 0x30, 0xFFF])
    shown = r.choice([0, 0, 1])
    mod, rseed, cseed = r.choice([0, 0x23, 8, 4]), r.getrandbits(32), r.getrandbits(32)
    recs, ccls = nearest_recs(rseed, cseed, mod)
    # the buffers hold something before (the class records, a picture)
    e.write(TEXTBUF, fill(rseed ^ 0x55, 64000))
    e.write(WORK, fill(cseed ^ 0x55, 64000))
    flag = r.getrandbits(8)
    e.w8(0x147964, flag)
    e.write(TEXTBUF, recs)
    e.write(CLASS, ccls)
    e.w32(0x195c44, TEXTBUF)
    e.w32(0x195bec, CLASS)
    hd = r.choice(['C:\\DAGGER\\', 'C:\\DAGGER\\SAVE0\\'])
    e.write(0x1917e4, hd.encode() + b'\0')
    aim = r.choice([1999, 2000]) if r.random() < 0.04 else 0
    qtext[0] = questionnaire(aim)
    pk = [r.choice([0, 0, 1, 1, 2, 3, r.randrange(8)]) for _ in range(12)]
    if aim:
        shown, pk[0] = 1, 1
    picks[:] = pk
    answers[:] = [r.choice([FACTION, 0]) for _ in range(8)]
    fans = list(answers)
    # TEXT.RSC: the real one, or a synthetic one holding the record
    e.write(NAME, b'ARENA2\\TEXT.RSC\0')
    text_fd = e.call(0x9dc59, stack=[NAME, 0x200, 0])
    e.w32(0x195d78, text_fd)
    rsc = '-'
    if r.random() < 0.3:
        data = syn_rsc((cls if cls != 0x12 else r.randrange(18)) + 0x1014)
        d.files[SYNFILE] = bytearray(data)
        rsc = data.hex()
        e.write(NAME, b'SYN.RSC\0')
        fd = e.call(0x9dc59, stack=[NAME, 0x200, 0])
    else:
        fd = text_fd
    e.w32(0x195d6c, fd)
    quiet = r.choice([0, 0, 0, 1])
    e.w8(0x196295, quiet)
    head = 'story %x %%s %x %x %x %s %s %s %x %x %s %x %x %x %x %x %x %x' % (
        k, cls, shown, seed, ''.join('%x' % p for p in pk), ''.join('1' if a else '0' for a in fans),
        hd.encode().hex(), mod, quiet, pkind, pseed, fseed, rseed, cseed, enemies, allies, flag)
    try:
        e.call(0x245ef, eax=cls, edx=shown, budget=10_000_000)
        res = '-'
    except emu.GameExit:
        res = 'exit'
    except emu.Fault as x:
        res = 'fault'
        why = str(x)
    except emu.Bound:
        res = 'bound'   # a question not there: stopped where the port gives up
    except emu.Hang:
        res = 'hang'
    if os.environ.get('STORY_DEBUG'):
        sys.stderr.write('%s %s %s\n' % (res, why, ' ; '.join(calls)[-200:]))
    if res == 'hang':
        # ran out the budget anywhere: the result only
        print(head % ('U' if hit[0] else 'P'), '|', qtext[0].hex(), '|', rsc, '| - |', res, '| -')
        continue
    # a fault line prints the calls and state at the faulting instruction
    # the item maker's message (sprintf into 1911E4, puts) is not
    # modelled: no digests after its box
    bio = d.files.get(d.key(hd + 'bio.dat'))
    dig = '-' if item_box[0] else '%s %08x %08x %08x %08x %x %s' % (
        pw.digests(), fnv(e.read(PLAYER, 0x50000)), fnv(e.read(0, 0x10000)), fnv(e.read(QSTR, 0x100)),
        e.u32(emu.RAND_SEED), e.u8(0x147964), '-' if bio is None else '%x:%08x' % (len(bio), fnv(bytes(bio))))
    print(head % ('U' if hit[0] else 'P'), '|', qtext[0].hex(), '|', rsc, '|', ' ; '.join(calls) or '-', '|',
          res, '|', dig)
