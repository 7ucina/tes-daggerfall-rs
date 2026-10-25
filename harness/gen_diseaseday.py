"""disease.c progression (tests/diseaseday.rs):

- tick: the daily tick 65C38 on a record (plain memory; fatigue 7242F
  stubbed; damage 2E914 and the death it can bring run for real, their
  callees and the message 7CBA1 stubbed as gen_death.py's - dmgstubs);
- tree: the werebeast check 67270 and the resistance tally 679BB/67875
  over a hand-built object tree (plain memory, links written here);
- curse: becoming a werebeast 66D3C, the cures 67309/6691F and a curse
  taking hold 676A4, becoming a vampire 66352 (with 66853 and 8AF3E), the
  skill bonuses off/on 66B7A/66C5B and curing diseases 8AF3E (with the
  equipment off/on 94E25/94F31 for real), on a booted
  object session (8D8CC); the player and its children are made with the
  real 8DCE3; the presentation and relocation callees stubbed with
  scripted answers (in the line). After a fault the session starts afresh.
- wear: 67C04/67CA4 (an equipped item with enchantment 1Ah) and cond:
  67A47 (C7FD9's distances scripted), on plain memory.

Every case's memory is rebuilt by the test from the line (fill seeds and
the overrides written there)."""
import io
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from unicorn import UC_HOOK_CODE  # noqa: E402
from unicorn.x86_const import UC_X86_REG_EBP  # noqa: E402

import dmgstubs  # noqa: E402
import dos  # noqa: E402
import leakcheck  # noqa: E402
import emu  # noqa: E402
import factree  # noqa: E402
import missilestubs  # noqa: E402
import timestubs  # noqa: E402
from fill import fill, fnv  # noqa: E402

tlog = timestubs.TimeLog()  # time passing's callees (timestubs), the curse line's last field

REC, PB, VOBJ = 0x300000, 0x301000, 0x302000
TREE = 0x310000
CLS, SPB = 0x320000, 0x330000
OTHER = 0x370000  # a block that is not the player's (8AF3E's other case)
MC = (0x188a40, 0x90)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
COUNT = int(sys.argv[4]) if len(sys.argv) > 4 else 1
# PART 'spell' (gen_diseasespell.py) prints only the held spells' block 3;
# the default prints everything else (each block has its own stream)
DAY = globals().get('PART', 'day') != 'spell'


# becoming a vampire's callees answer from here, set per case
LOC = 0x340000
ANS = {'word': 0, 'flag': 0, 'clan': 0, 'dist': []}
# the spells becoming a vampire copies, planted in the spellbook at
# fixed slots 40h.. (the test plants the same)
PLANTS = [4, 0x5a, 0x5b, 0x55, 0x14, 0x21, 0x40, 0x17, 6, 0xa, 0x32, 0x11, 0xb, 0xc, 0xd]


def load_location(m, calls):
    calls.append('L %x' % m.reg('ebx'))
    m.w32(m.reg('eax') + 0xc, LOC)
    m.w16(LOC + 0x1b, ANS['word'])


def distance(m, calls):
    v = ANS['dist'].pop(0) if ANS['dist'] else 0
    calls.append('Z %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx')))
    m.set_reg('eax', v)


def stubs(e, calls):
    e.record(0x2e914, 'D', calls, regs=('eax', 'edx'))
    e.record(0x7242f, 'F', calls, regs=('eax',))
    e.record(0x7cba1, 'M', calls, regs=('eax',))
    e.record(0x58e15, 'R', calls, regs=())
    e.record(0x3f09f, 'G', calls, regs=('eax', 'edx'))
    # becoming a vampire passes time for real (4AB2F, time.rs): its
    # callees as gen_time stubs them, logged into tlog (the curse line's
    # last field), but the message line and the paper doll (M, R above)
    # (676A4, the curse taking hold, is stubbed only as time passing's
    # callee: the 'hold' cases call it themselves)
    timestubs.install(e, tlog, skip={0x7cba1, 0x58e15, 0x676a4})
    e.record(0x676a4, '676a4', tlog, regs=(), unless=lambda ret: not 0x4ab2f <= ret < 0x4b0c3)
    e.stub(0x1e34d, lambda m: load_location(m, calls))
    e.record(0x876ad, 'P', calls, regs=('eax', 'edx', 'ebx', 'ecx'))
    e.record(0x9a0a0, 'Q', calls, regs=('eax', 'edx', 'ebx'), ret=lambda: ANS['flag'])
    e.record(0x9a6d0, 'C', calls, regs=('eax', 'edx'))
    e.record(0x86397, 'X', calls, regs=())
    # taking the equipment off and on (94E25/94F31) runs for real; what it
    # reaches outside: the quest messages, starting a held spell, sounds
    # (only as called from there: the event delivery 2B26B, 96CCF, 95F82;
    # elsewhere they run as before)
    def outside(lo, n):
        return lambda ra: not lo <= ra < lo + n
    e.record(0x3edf4, 'qP', calls, regs=('eax', 'edx', 'ebx'), unless=outside(0x2b26b, 895))
    e.record(0x7de23, 'qT', calls, regs=('eax',), unless=outside(0x2b26b, 895))
    e.record(0x5afd5, 'qS', calls, regs=('eax',), unless=outside(0x96ccf, 509))
    e.record(0x69938, 'qY', calls, regs=('eax', 'edx', 'ebx'), unless=outside(0x95f82, 1973))
    e.record(0x96f95, 'B', calls, regs=('eax',))
    e.stub(0xc7fd9, lambda m: distance(m, calls))
    # the object pool's bad-pointer box (a stale object handed to 8DA91)
    e.fatal_box('E', calls)


def sp_edge(r):
    return r.randrange(5, 25)


def subtree(e, o):
    """Pre-order kinds (and record bytes) under `o`: the tree's shape."""
    out = []
    c = e.u32(o + 0x3f)
    while c:
        out.append('%x.%x' % (e.u8(c), e.u8(c + 0x47)))
        out.extend(subtree(e, c))
        c = e.u32(c + 0x37)
    return out


# --- tick ---------------------------------------------------------------
# its own emulator: the damage it deals runs for real (2E914, 2ECBE when
# it kills), their callees stubbed as gen_death.py's (dmgstubs), whose
# tags differ from the other sections' stubs of the same routines
et = emu.Emu(sys.argv[1])
calls = []
dmg = {'guards': 0, 'infected': 0}
dmgstubs.install(et, calls, dmg)
et.record(0x7242f, 'F', calls, regs=('eax',))
for n in range(3000 * COUNT if DAY else 0):
    leakcheck.case(et)
    rec = fill(n * 4, 0x30)
    pb = fill(n * 4 + 1, 0x240)
    vo = fill(n * 4 + 2, 0x100)
    pb[0x16f:0x16f + 4 * 0x1b] = bytes(4 * 0x1b)  # nothing equipped: a death scans the slots
    vo[0x37:0x47] = bytes(0x10)  # no tree around the victim
    num = r.choice(list(range(0x80, 0x8c)) * 3 + [r.randrange(0x80), 0x8c, r.randrange(0x8c, 0x100)])
    inc = r.choice([0, 0, 0, 1, 3])
    days = r.choice([0, 0, 1, 5, 0xffff])
    state = r.choice([0, 1, 2])
    rec[0] = num
    rec[0x17:0x19] = inc.to_bytes(2, 'little')
    rec[0x1b:0x1d] = days.to_bytes(2, 'little')
    rec[0x1d:0x1f] = state.to_bytes(2, 'little')
    attrs = [r.choice([1, 2, 3, 5, 10, 50, 100, r.randrange(-3, 120) & 0xffff]) for _ in range(8)]
    for i, a in enumerate(attrs):
        pb[0x20 + 2 * i:0x22 + 2 * i] = a.to_bytes(2, 'little')
    sp, spmax = r.choice([0, 3, 50, 200, r.randrange(0, 20)]), r.choice([0, 5, 60, 300, sp_edge(r)])
    vo[0x47 + 0x8d:0x47 + 0x91] = sp.to_bytes(2, 'little') + spmax.to_bytes(2, 'little')
    # the damage's draws from their own stream, so the other sections'
    # cases stay as they were
    rd = random.Random(n * 7919 + 1)
    if rd.random() < 0.3:  # a victim near death, so the damage can kill
        vo[0x47 + 0x7c:0x47 + 0x7e] = rd.choice([1, 2, 5, rd.randrange(1, 20)]).to_bytes(2, 'little')
    et.write(REC, rec)
    et.write(PB, pb)
    et.write(VOBJ, vo)
    et.w32(0x195be0, PB)
    et.w32(0x195aa8, VOBJ)
    et.w8(0x196290, 0)
    et.w8(0x19628d, 0)  # damage's once-only flags, so cases stay apart
    et.w8(0x1970c4, 0)
    seed = r.getrandbits(32)
    dmg['guards'], dmg['infected'] = rd.choice([0, 0, 1]), rd.choice([0, 1])
    et.w32(emu.RAND_SEED, seed)
    calls.clear()
    res = et.call(0x65c38, eax=REC)
    print('tick %d %x %x.%x %x | %x %x %x %x | %s %x %x | %s | %x %08x %08x %08x %x' % (
        n, seed, dmg['guards'], dmg['infected'], int.from_bytes(vo[0xc3:0xc5], 'little'),
        num, inc, days, state, ' '.join('%x' % a for a in attrs), sp, spmax,
        ' ; '.join(calls) or '-', res, fnv(et.read(REC, 0x30)), fnv(et.read(PB, 0x240)),
        fnv(et.read(VOBJ, 0x100)), et.u8(0x196290)) + ' %x' % et.u32(emu.RAND_SEED))

e = emu.Emu(sys.argv[1])
calls = []
stubs(e, calls)

# --- tree ---------------------------------------------------------------
# objects TREE + 0x100*i (player = object 0); each line spells out the
# tree: per object 'parent:kind:number' and an item's enchantment pairs.
for n in range(1500 * COUNT if DAY else 0):
    leakcheck.case(e)
    count = r.randrange(1, 12)
    objs = []
    for i in range(count):
        parent = -1 if i == 0 else r.choice([0, 0, 0] + list(range(1, i)))
        kind = r.choice([2, 2, 0xb, 0xb, 0x1c, 9, r.randrange(256)]) if i else 1
        number = r.choice([0x64, 0x65, 0x66, 0x80, r.randrange(256)])
        pairs = []
        if kind == 2:
            for _ in range(r.choice([0, 1, 2, 4, 10])):
                pairs.append((r.choice([0xe, 0x19, 0xe, 0x19, r.randrange(0x30)]),
                              r.choice([5, 0, 1, 2, 3, 4, 5, r.randrange(0x10), 0xffff])))
        objs.append((parent, kind, number, pairs))
    for i, (parent, kind, number, pairs) in enumerate(objs):
        o = TREE + 0x100 * i
        b = fill(n * 16 + i, 0x100)
        b[0] = kind
        for k in (0x37, 0x3b, 0x3f, 0x43):
            b[k:k + 4] = bytes(4)
        b[0x47] = number
        if kind == 2:
            ps = pairs + ([(0xffff, 0xffff)] if len(pairs) < 10 else [])
            for j, (t, a) in enumerate(ps):
                b[0x8a + 4 * j:0x8e + 4 * j] = t.to_bytes(2, 'little') + a.to_bytes(2, 'little')
        e.write(o, b)
    last = {}
    for i, (parent, kind, number, pairs) in enumerate(objs):
        if parent < 0:
            continue
        o, po = TREE + 0x100 * i, TREE + 0x100 * parent
        e.w32(o + 0x43, po)
        if parent in last:
            e.w32(last[parent] + 0x37, o)
            e.w32(o + 0x3b, last[parent])
        else:
            e.w32(po + 0x3f, o)
        last[parent] = o
    pb = fill(n * 16 + 15, 0x240)
    e.write(PB, pb)
    e.w32(0x195aa0, TREE)
    e.w32(0x195be0, PB)
    element = r.choice([0, 1, 2, 3, 4, 5, r.randrange(256)])
    were = e.call(0x67270)
    res = e.call(0x679bb, eax=element)
    spec = ' '.join('%d:%x:%x:%s' % (p, k, nb, ','.join('%x.%x' % pa for pa in ps) or '-')
                    for p, k, nb, ps in objs)
    print('tree %d %x | %s | %x %x %x' % (n, element, spec, were, res, e.u32(0x195b84)))

# --- wear: 67C04 / 67CA4 ------------------------------------------------
# items ITEMS + 100h*i in equipment slots of the player block PB; each
# line spells out 'slot:type:arg:condition' per item (first enchantment)
ITEMS = 0x350000
for n in range(1000 * COUNT if DAY else 0):
    leakcheck.case(e)
    pb = fill(n * 32, 0x240)
    pb[0x16f:0x16f + 4 * 0x1b] = bytes(4 * 0x1b)
    arg = r.choice([0, 1, 2, 3, r.randrange(0x10), 0xffff])
    items = []
    for i in range(r.randrange(0, 6)):
        slot = r.randrange(0x1b)
        ty = r.choice([0x1a, 0x1a, 0x1a, 0xffff, r.randrange(0x30)])
        a = r.choice([arg, arg, r.randrange(0x10), 0xffff])
        cond = r.choice([0, 1, 5, 100, r.randrange(0x10000)])
        items.append((slot, ty, a, cond))
    # the six item blocks start clear: the digest covers all of them, and
    # the blocks a case doesn't fill held an earlier case's items
    e.write(ITEMS, bytes(0x600))
    for i, (slot, ty, a, cond) in enumerate(items):
        o = ITEMS + 0x100 * i
        b = fill(n * 32 + 1 + i, 0x100)
        b[0x47 + 0x43:0x47 + 0x47] = ty.to_bytes(2, 'little') + a.to_bytes(2, 'little')
        b[0x47 + 0x2c:0x47 + 0x2e] = cond.to_bytes(2, 'little')
        e.write(o, b)
        pb[0x16f + 4 * slot:0x173 + 4 * slot] = o.to_bytes(4, 'little')
    e.write(PB, pb)
    e.w32(0x195be0, PB)
    amount = r.choice([0, 1, 5, 99, 100, r.randrange(0x10000), 0xffffffff])
    calls.clear()
    has = e.call(0x67c04, eax=arg)
    e.call(0x67ca4, eax=arg, edx=amount)
    spec = ' '.join('%x:%x:%x:%x' % it for it in items) or '-'
    print('wear %d %x %x | %s | %x %s | %08x' % (n, arg, amount, spec, has, ' ; '.join(calls) or '-',
                                                 fnv(e.read(ITEMS, 0x600))))

# --- cond: 67A47 --------------------------------------------------------
# creatures CRE + 100h*i listed at 190504, the player object PO2
CRE, PO2 = 0x360000, 0x368000
for n in range(1500 * COUNT if DAY else 0):
    leakcheck.case(e)
    kind = r.choice(list(range(12)) + [0xffffffff, r.randrange(0x20)])
    month = r.choice(list(range(12)) + [r.randrange(0x100)])
    a = r.choice([0, 8, 0x10, 0x18, r.randrange(22)])
    b = r.choice([0, 8, 0x10, r.randrange(16)])
    count = r.choice([0, 1, 3, 5, r.randrange(8)])
    e.w32(0x195b38, month)
    e.w8(0x195f24, a)
    e.w8(0x195f25, b)
    e.w32(0x195b14, count)
    e.write(PO2, fill(n * 32 + 20, 0x100))
    e.w32(0x195aa0, PO2)
    cres = []
    for i in range(count):
        o = CRE + 0x100 * i
        e.write(o, fill(n * 32 + 21 + i, 0x100))
        career = r.choice([r.randrange(0x30), r.randrange(256)])
        e.w8(o + 0x47 + 0x43, career)
        e.w32(0x190504 + 4 * i, o)
        cres.append(career)
    dist = [r.choice([0, 0x3ff, 0x400, 0x401, 0x7fffffff, 0xffffffff, r.randrange(0x800)]) for _ in range(count)]
    ANS['dist'] = list(dist)
    calls.clear()
    got = e.call(0x67a47, eax=kind)
    print('cond %d %x %x %x %x | %s | %s | %x %s' % (
        n, kind, month, a, b, ' '.join('%x' % c for c in cres) or '-',
        ' '.join('%x' % d for d in dist) or '-', got, ' ; '.join(calls) or '-'))

# --- curse --------------------------------------------------------------
# child kinds: 'd' disease (number), 'c' saved class (1Ch), 'b' the
# spellbook item (kind 2, 1Bh/0) with spells 's' under it, 'a'/'z'
# objects of kinds 0Ah/1Dh, 'e' an item equipped in a slot
# (e<slot>.<group>.<kind>.<enchantment>.<parameter>, FFFF: none; the
# slots are otherwise empty); the player is made first, the children in
# order (a spell goes under the last book).
SIZES = {'d': 0x2f, 'c': 0x4a, 'b': 0x80, 's': 0x59, 'a': 0x20, 'z': 0x20, 'e': 0x6b, 'h': 0x59}


def session():
    s, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    s.call(0x8d8cc)
    return s, d


# the cures' locals they fill only when the walk finds the object, read
# at entry (after the frame is made): 67309's record [ebp-1Ch], saved
# class [ebp-28h], disease [ebp-2Ch]; 6691F's record [ebp-18h], saved
# class [ebp-24h], disease [ebp-28h] - (record, saved class, disease)
STALE = []
CURE_SLOTS = {0x67317: (0x1c, 0x28, 0x2c), 0x6692d: (0x18, 0x24, 0x28)}


def _cure_stale(uc, addr, size, ud):
    ebp = uc.reg_read(UC_X86_REG_EBP)
    STALE.append(tuple(int.from_bytes(uc.mem_read(ebp - k, 4), 'little') for k in CURE_SLOTS[addr]))


def session_hooked():
    s, dd = session()
    for a in CURE_SLOTS:
        s.uc.hook_add(UC_HOOK_CODE, _cure_stale, begin=a, end=a)
    s.uc.ctl_flush_tb()  # the boot translated blocks before the hooks
    return s, dd


e, d = session_hooked()
calls = []
stubs(e, calls)

# --- held spells (aimed block 3) -----------------------------------------
# an item with a cast-when-held spell (enchantment type 1) going back on
# starts the spell for real (96CCF -> 5AFD5, effect.rs): its own session,
# stubbed as gen_effect.py stubs the effect runtime's callees (damage and
# death run, their callees as dmgstubs records them; missiles as
# missilestubs; the appliers' presentation recorded), so the equipment's
# own messages and quest calls take dmgstubs' tags here (msgid, qmsg,
# qtext, sound). The spells are crafted records at spellbook entries
# 0..2 (in the line).
LISTEN, NAMES = 0x390000, 0x3a0000
HELD = {'guards': 0, 'infected': 0}
HMQ = {'sight': [], 'way': [], 'col': [], 'met': 0}
held_stale = [0]
held_stray = [False]
held_priced = []


def held_dispatch(m):
    if m.reg('eax') < 0x34:
        return emu.PASS
    held_stray[0] = True
    m.uc.emu_stop()


def session_held():
    s, dd = session()
    s.uc.hook_add(emu.UC_HOOK_CODE, _roll6, begin=0x7D6AE, end=0x7D6AE)
    dmgstubs.install(s, calls, HELD, skip={0x5aae4, 0x2f490, 0x5a9f8, 0x67270})
    s.record(0x5a9f8, 'cast', calls, regs=('eax', 'edx'))
    # the werebeast check: recorded as damage reaches it, but the skill
    # bonuses' own calls (66B7A, 66C5B) run it (disease.rs)
    s.record(0x67270, 'infected', calls, regs=(), ret=lambda: HELD['infected'],
             unless=lambda ra: 0x66b7a <= ra < 0x66d3c)
    s.record(0x2f490, 'hurt', calls, regs=('eax', 'edx', 'ebx'), unless=lambda ra: 0x5abe6 <= ra < 0x5b206)
    missilestubs.install(s, calls, HMQ, NAMES, skip={0x69938, 0x5abe6, 0x2f72f})
    for addr, tag, regs in [(0x3ec2a, 'notice', ('eax', 'edx')), (0x58e15, 'doll', ()), (0x728d2, 'hands', ()),
                            (0x7d3ca, 'pick', ('eax',)), (0x82487, 'chan', ()), (0x92349, 'win', ()),
                            (0x1d739, 'stray', ()), (0x60430, 'mitem', ('eax', 'edx')),
                            (0x6077f, 'art', ('eax', 'edx')), (0x5f75b, 'book', ('eax', 'edx'))]:
        s.record(addr, tag, calls, regs=regs)

    def input_read(m):
        calls.append('input')
        m.w8(0x12ac00, 0)
    s.stub(0x12b136, input_read)

    def ask(m):
        calls.append('ask %x %x %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'),
                                                    m.stack_arg(0), m.stack_arg(1), m.stack_arg(2)))
        m.pop_args = 12
    s.stub(0x7d62b, ask)
    s.stub(0xcae0e, held_dispatch)
    s.uc.hook_add(emu.UC_HOOK_CODE, lambda uc, a, sz, _: held_priced.append(s.read(s.reg('eax'), 6)),
                  begin=0x3a0c0, end=0x3a0c0)
    s.uc.hook_add(emu.UC_HOOK_CODE, lambda uc, a, sz, _: s.w32(s.reg('esp') - 0x20, held_stale[0]),
                  begin=0x5b408, end=0x5b408)
    # block 5's dry run: each landing's (spell, target object)
    s.uc.hook_add(emu.UC_HOOK_CODE, lambda uc, a, sz, _: LANDED.append((s.reg('eax'), s.u32(s.reg('edx')))),
                  begin=0x5b408, end=0x5b408)
    s.fatal_box('E', calls)
    s.uc.ctl_flush_tb()  # the boot translated blocks before the hooks
    return s, dd


def session_curse():
    s, dd = session_hooked()
    stubs(s, calls)
    return s, dd


FRESH = [session_curse]
LATE = []  # block 3: (child index, offset, byte) set once the children are made
ABS = []  # block 5: (address, byte) set at the same point
LANDED = []  # every 5B408 entry's (spell, [target_ptr]) - block 5's dry run
HELD_AIM = [False]  # block 5: own-record landings, flags planted (see there)
HELD_AIM6 = [False]  # block 6: as block 5, the stale word 50 or 30h, a landing roll aimed
FORCE_SEED = [None]  # block 6: the case's seed, forced on a rerun
LAST_SEED = [0]
ROLLS6 = []  # block 6: the seed before each roll 5B408 makes itself
A6 = 0x41C64E6D
A6_INV = pow(A6, -1, 1 << 32)


def roll_of(x):
    """range(1, 100) drawn from seed x."""
    return 1 + ((((x * A6 + 0x3039) & 0xFFFFFFFF) >> 16) & 0x7FFF) % 100


def lcg_steps(seed0, x, limit=1 << 20):
    k, y = 0, seed0
    while y != x and k < limit:
        y = (y * A6 + 0x3039) & 0xFFFFFFFF
        k += 1
    return k if y == x else None


def lcg_back(x, k):
    for _ in range(k):
        x = ((x - 0x3039) * A6_INV) & 0xFFFFFFFF
    return x


def _roll6(uc, a, size, _):
    esp = uc.reg_read(emu.UC_X86_REG_ESP)
    ret = int.from_bytes(uc.mem_read(esp, 4), 'little')
    if 0x5B408 <= ret < 0x5B408 + 678:
        ROLLS6.append(int.from_bytes(uc.mem_read(emu.RAND_SEED, 4), 'little'))
KINDS = e.read(0x17b202, 0x100)
# the seven cost formulas' types below the appliers' table end (34h);
# kinds 4 and 5 survive 96CCF zeroing a held spell's durations
REAL = [t for t in range(0x34) if 1 <= KINDS[t] <= 7]
SAFE = [t for t in REAL if KINDS[t] in (4, 5)]


def held_record(q, n, sid):
    """A spellbook entry for a held spell (gen_effect.spell_record's
    shape, types from REAL), id `sid`, in use."""
    b = bytearray(fill(n * 16 + 9, 0x59))
    pool = SAFE if q.random() < 0.5 else REAL
    effects = q.randrange(1, 4)
    for i in range(3):
        b[2 * i] = q.choice(pool) if i < effects else 0xff
        b[2 * i + 1] = q.choice([0, 1, 2, 3, q.randrange(8), 8, 9, 10, q.randrange(256)])
        b[0xe + 3 * i] = q.choice([0xff, 1, 2, 5, q.randrange(30)])
        b[0xf + 3 * i] = q.choice([0, 1, 2, q.randrange(10)])
        b[0x10 + 3 * i] = q.choice([1, 1, 2, 4, q.randrange(1, 20), 0xfe])
        b[0x17 + 3 * i] = q.randrange(60)
        b[0x18 + 3 * i] = q.randrange(6)
        b[0x19 + 3 * i] = q.choice([1, 2, 3, 5, q.randrange(1, 10)])
        lo1, lo2 = q.randrange(10), q.randrange(5)
        b[0x20 + 5 * i:0x25 + 5 * i] = bytes([lo1, lo1 + q.randrange(10), lo2, lo2 + q.randrange(5),
                                              q.choice([1, 1, 2, 3, q.randrange(1, 8)])])
    for k in (0x12, 0x14, 0x16):
        b[k] = q.choice(REAL + [0xff])
    b[6] = q.randrange(6)
    b[7] = q.choice([0, 1, 1, 2, 3, 3, 4, 5])  # target kinds; 3 goes off at the listener
    b[0x2f] = 1
    if q.random() < 0.5:
        # no child list (+3Fh, read when the spell lands on its own record
        # as the target): the reflection and resistance chances then are
        # 5B408's stale word
        b[0x3f:0x43] = bytes(4)
    b[0x48] = q.choice([0, 5, 0xfa])
    b[0x49] = sid
    # the name (+2Fh) ends inside the record, as the game's do; block 4
    # runs names on past it (UNTERM)
    b[0x50] = 0
    return bytes(b)


def curse_case(n, r, aim):
    global e, d
    world = e.u32(0x195ac4)
    po = e.call(0x8dce3, eax=world, edx=0, ebx=0x300)
    blk = po + 0x47
    pb = fill(n * 8, 0x300)
    level = r.choice([1, 2, 10])
    state = r.choice([0, 0, 3, 7, 8, 8, 9])
    due = r.choice([0, 0, 100, 5000])
    pending = r.choice([0, 1, 2])
    clock = r.choice([50, 200, 6000, due, due])
    pb[0x81] = level
    pb[0x43] = state
    pb[0x1f3:0x1f7] = due.to_bytes(4, 'little')
    pb[0x6c:0x6e] = pending.to_bytes(2, 'little')
    pb[0x16f:0x16f + 4 * 0x1b] = bytes(4 * 0x1b)  # equipped: only the 'e' children
    vals = [r.choice([20, 50, 70, 90, 100]) for _ in range(8)]
    maxes = [r.choice([v, 80, 100, 60, 61]) for v in vals]
    for i in range(8):
        pb[0x20 + 2 * i:0x22 + 2 * i] = vals[i].to_bytes(2, 'little')
        pb[0x30 + 2 * i:0x32 + 2 * i] = maxes[i].to_bytes(2, 'little')
    e.write(blk, pb)
    e.w32(0x195aa0, po)
    e.w32(0x195be0, blk)
    e.w32(0x195aa8, po)
    e.w32(0x195bec, CLS)
    e.write(CLS, fill(n * 8 + 1, 0x60))
    e.w32(0x195b04, SPB)
    spb = fill(n * 8 + 2, 0x80 * 0x59)
    k = r.randrange(0, 40)
    spb[k * 0x59 + 0x2f] = 1
    spb[k * 0x59 + 0x49] = 0x5c
    for j, sid in enumerate(PLANTS):
        spb[(0x40 + j) * 0x59 + 0x2f] = 1
        spb[(0x40 + j) * 0x59 + 0x49] = sid
    # names end inside their record, as the game's do: 66853 marks '$'
    # one past the name's NUL, and a name running to the record's end
    # would put the mark past the spell object's block onto the pool
    for j in range(0x80):
        spb[j * 0x59 + 0x50] = 0
    e.write(SPB, spb)
    # becoming a vampire: locations, region, the location's word, the
    # world flag's answer, the clan (0: no faction)
    locs = r.choice([0, 0, 1, 5, 0xfffffffd])
    region = r.randrange(0, 0x3e)
    ANS['word'] = r.randrange(0x10000)
    ANS['flag'] = r.choice([0, 1])
    ANS['clan'] = r.choice([0] + list(range(0x96, 0x9f)) + [0x95, 0x9f, r.randrange(0x10000)])
    e.w32(0x196a30, locs)
    e.w8(0x196268, region)
    e.w8(0x196294, n % 3)  # the flag 66352 saves around the time passing
    other = fill(n * 8 + 7, 0x60)
    e.write(OTHER, other)
    e.w32(0x195bf4, clock)
    e.write(MC[0], bytes(MC[1]))
    # 94E25's record of what it took off: none (an earlier case's would
    # name objects deleted since)
    e.write(0x1aa460, bytes(0xd8))
    kids = []
    if aim == 2:
        # a werebeast's cure without its saved class, a chosen word planted
        # in that slot (below): the werebeast check needs the disease, so
        # the record and disease are always found and only the saved class
        # can be stale - planted as one of the player's own objects, its
        # delete is clean (or, the disease itself, deleted twice)
        op = 'curew'
        kids.append('d%x' % r.choice([0x65, 0x66]))
        for c in r.sample(['d64', 'd80', 'b', 'z', 'a', 'a'], r.randrange(1, 4)):
            kids.append(c)
    elif aim == 3:
        # the equipment off and back on with items holding cast-when-held
        # spells (type 1): crafted spells at spellbook entries 0..2, the
        # effect runtime's state (listener, dispel names, no creatures
        # about), its callees' answers and 5B408's stale word in the line
        # only the cure takes the equipment off and puts it back on (94F31
        # puts back what 94E25 took off; skon alone finds nothing)
        op = r.choice(['cured', 'cured', 'cured', 'cured', 'skon', 'skoff'])
        ids = r.sample(range(1, 0x5c), 3)
        pokes = []
        if r.random() < 0.3:
            # the special spell 5Ch, held: the werebeast's change of shape
            # (67027), its once-a-day clock (+201h) near the case's clock
            ids[0] = 0x5c
            state = r.choice([0, 7, 9, 10])
            e.w8(blk + 0x43, state)
            last = (clock - r.choice([0, 0x4af, 0x4b0, 5000])) & 0xffffffff
            e.w32(blk + 0x201, last)
            pokes.append('@d201:%x' % last)
            if r.random() < 0.7:
                kids.append('d%x' % r.choice([0x65, 0x66]))
        recs = []
        for i, sid in enumerate(ids):
            b = held_record(r, n * 3 + i, sid)
            if UNTERM[0] and r.random() < 0.7:
                # no NUL left in the name's record (+2Fh..+58h; the id at
                # +49h kept): 5CA87's checked strcpy runs on into the next
                # entry, over the spell object past its +59h
                b = bytearray(b)
                for off in range(0x2f, 0x59):
                    if off != 0x49 and b[off] == 0:
                        b[off] = r.randrange(1, 256)
                b = bytes(b)
            e.write(SPB + 0x59 * i, b)
            recs.append(b)
        e.write(LISTEN, fill(n * 8 + 6, 0x40))
        e.write(NAMES, bytes(0x400))
        e.w32(0x195aa4, LISTEN)
        e.w32(0x195c44, NAMES)
        e.w32(0x195b14, 0)
        HELD['guards'], HELD['infected'] = r.choice([0, 0, 1]), r.choice([0, 1])
        HMQ.update(sight=[r.choice([0, 1, 1]) for _ in range(4)], way=[r.choice([0, 0, 1])],
                   col=[r.choice([0, 0, 2, 8, 0xa]) for _ in range(3)], met=r.choice([0, LISTEN]))
        held_stale[0] = r.choice([0, 50, 100, r.randrange(256)])
        slots = r.sample(range(0x1b), r.choice([1, 1, 2, 3]))
        items, held = [], []
        for j, sl in enumerate(slots):
            g, k2 = r.choice([(2, r.randrange(11)), (3, r.randrange(0x12)), (0x19, r.randrange(8))])
            if j == 0 and pokes:
                t, a = 1, 0x5c
            elif r.random() < 0.85:
                t, a = 1, r.choice(ids)
            else:
                t, a = r.choice([3, 5, 9, 10, 0xffff]), r.choice([0, 1, 5, r.randrange(0x40)])
            items.append('e%x.%x.%x.%x.%x' % (sl, g, k2, t, a))
            if t == 1 and not HELD_AIM[0] and r.random() < 0.6:
                # the spell the item already holds (kind 9 under the player,
                # +48h = C8h + slot, its id): taking the item off ends it,
                # and the freed block (filled 96h) is where putting it back
                # on makes the new one
                held.append('h%x.%x' % (sl, a))
        if len(held) == 1 and r.random() < 0.6:
            # the new spell lands on its own record as the target, whose
            # flags (+8Ah of the block at +8Eh: the spell's +118h, past it)
            # and resistance bits (+239h: +2C7h) lie in whatever follows: a
            # reflection or resistance flag without absorption (bit 2) and
            # no resistance bits, so the chances are 5B408's stale word
            j = len(kids)
            for off, v in ((0x118, r.choice([4, 8, 0xc])), (0x2c7, 0)):
                LATE.append((j, off, v))
                pokes.append('@k%d+%x:%x' % (j, off, v))
            # and that spell cast at its record (kind 1 or 2), with no child
            # list, against a stale word that can win the roll
            sid = int(held[0].split('.')[1], 16)
            if sid in ids:
                i = ids.index(sid)
                b = bytearray(recs[i])
                b[7] = r.choice([1, 2])
                b[0x3f:0x43] = bytes(4)
                recs[i] = bytes(b)
                e.write(SPB + 0x59 * i, recs[i])
                held_stale[0] = r.choice([50, 100, 100])
        if HELD_AIM[0]:
            # every record cast at itself (kind 1 or 2), no child list: the
            # landing's flags are ABS's planted bytes, its chances the
            # stale word (one that can win the roll)
            for i in range(3):
                b = bytearray(recs[i])
                b[7] = r.choice([1, 2])
                b[0x3f:0x43] = bytes(4)
                recs[i] = bytes(b)
                e.write(SPB + 0x59 * i, recs[i])
            held_stale[0] = r.choice([50, 100, 100, 0x30])
            if HELD_AIM6[0]:
                # block 6: a stale word whose ^1 differs below 101
                held_stale[0] = r.choice([50, 0x30])
            pokes += ['@a%x:%x' % t for t in ABS]
        kids += held + items
        for c in r.sample(['d64', 'd80', 'b', 'a'], r.randrange(0, 2)):
            kids.append(c)
        HELD_FIELD[0] = ' | held %x %x.%x sight:%s way:%s col:%s met:%x %s' % (
            held_stale[0], HELD['guards'], HELD['infected'],
            *[','.join('%x' % v for v in HMQ[k]) for k in ('sight', 'way', 'col')], HMQ['met'],
            ' '.join(pokes + ['%d=%s' % (i, b.hex()) for i, b in enumerate(recs)]))
        held_stray[0] = False
        held_priced.clear()
    elif aim:
        # the cures on trees the game wouldn't build: a werebeast's disease
        # without its saved class, a vampire without its saved class, its
        # vampirism or any disease record (the locals stay stale)
        op = r.choice(['curew', 'curew', 'werecure', 'curev', 'curev', 'vampcure'])
        if op == 'curew':
            kids.append('d%x' % r.choice([0x65, 0x66]))
        for c in r.sample(['c', 'd64', 'd80', 'd65', 'b', 'z', 'a'], r.randrange(0, 4)):
            kids.append(c)
        if 'b' in kids and r.random() < 0.7:
            kids.append('s%x.%d.%d' % (r.choice([0x5c, 0x10]), r.randrange(0, 20), r.choice([0, 1])))
        if op in ('curev', 'vampcure'):
            state = 8
            e.w8(blk + 0x43, state)
    else:
        for _ in range(r.randrange(0, 6)):
            c = r.choice('ddcbsaz')
            if c == 'd':
                kids.append('d%x' % r.choice([0x64, 0x65, 0x66, 0x80, 0x64]))
            elif c == 's':
                kids.append('s%x.%d.%d' % (r.choice([0x5c, 0x5c, 0x10]), r.randrange(0, 20), r.choice([0, 1])))
            else:
                kids.append(c)
        if state == 8 and r.random() < 0.8:  # a vampire as the game makes one
            kids += ['c', 'd64', 'b'] + ['s10.%d.1' % r.randrange(20)]
        op = r.choice(['were', 'were', 'curew', 'curev', 'curev', 'hold', 'werecure',
                       'vamp', 'vamp', 'vamp', 'vampcure', 'skoff', 'skon', 'cured', 'curedo'])
    if op in ('skoff', 'skon', 'cured') and aim != 3:
        # equipped items, where the player's equipment comes off and back on
        # (from their own stream, so the other cases stay as they were); no
        # held spells (type 1): starting one (5AFD5) is not modelled
        q = random.Random(n * 7 + 1)
        for _ in range(q.choice([0, 1, 1, 2, 3])):
            g, k2 = q.choice([(2, q.randrange(11)), (3, q.randrange(0x12)), (0xe, q.choice([0xa, 0xb])),
                              (0x19, q.randrange(8)), (6, q.randrange(0x20))])
            t = q.choice([0xffff, 0xffff, 3, 5, 9, 10, 0x1a, q.randrange(2, 0x20)])
            kids.append('e%x.%x.%x.%x.%x' % (q.randrange(0x1b), g, k2, t, q.choice([0, 1, 5, q.randrange(0x40)])))
    if op in ('vamp', 'vampcure', 'hold') and not aim and r.random() < 0.6:
        state = r.choice([0, 3, 7])  # mostly a player who can turn
        e.w8(blk + 0x43, state)
    if op == 'hold' and r.random() < 0.5:
        pending = 0  # a pending vampirism
        e.w16(blk + 0x6c, 0)
        due = r.choice([100, 5000])
        clock = due + 1
        e.w32(blk + 0x1f3, due)
        e.w32(0x195bf4, clock)
    # the cures read the saved class and disease records into locals they
    # never clear, and without them use those stale stack words (captured
    # at entry): this block keeps to trees the game builds, the aimed
    # block doesn't
    were = any(c in ('d65', 'd66') for c in kids)
    if aim:
        pass
    elif op in ('curew', 'werecure') and were and 'c' not in kids:
        kids.append('c')
    if op in ('curev', 'vampcure') and state == 8 and not aim:
        if 'c' not in kids:
            kids.append('c')
        if 'd64' not in kids and ('b' in kids or not any(c[0] == 'd' for c in kids)):
            kids.append('d64')
    book = 0
    worn = []
    made = []
    for j, c in enumerate(kids):
        size = SIZES[c[0]]
        parent = book if c[0] == 's' and book else po
        o = e.call(0x8dce3, eax=parent, edx=0, ebx=size)
        made.append(o)
        e.write(o + 0x47, fill(n * 8 + 3 + j * 100, size))
        if c[0] == 'd':
            e.w8(o, 0xb)
            e.w8(o + 0x47, int(c[1:], 16))
        elif c == 'c':
            e.w8(o, 0x1c)
        elif c == 'b':
            e.w8(o, 2)
            e.w16(o + 0x67, 0x1b)
            e.w16(o + 0x69, 0)
            book = o
        elif c[0] == 's':
            sid, ln, mark = c[1:].split('.')
            e.w8(o, 9)
            e.w8(o + 0x90, int(sid, 16))
            e.w8(o + 0x76 + int(ln), 0)
            e.w8(o + 0x77 + int(ln), 0x24 if mark == '1' else 0x41)
        elif c[0] == 'e':
            sl, g, k, t, a = (int(x, 16) for x in c[1:].split('.'))
            e.w8(o, 2)
            e.w16(o + 0x67, g)
            e.w16(o + 0x69, k)
            e.w16(o + 0x8a, t)
            e.w16(o + 0x8c, a)
            e.w16(o + 0x8e, 0xffff)
            e.w32(blk + 0x16f + 4 * sl, o)
            worn.append(o)
        elif c[0] == 'h':
            sl, sid = (int(x, 16) for x in c[1:].split('.'))
            e.w8(o, 9)
            e.w8(o + 0x8f, 0xc8 + sl)
            e.w8(o + 0x90, sid)
        elif c == 'a':
            e.w8(o, 0xa)
        else:
            e.w8(o, 0x1d)
    # block 3's bytes relative to a child, once all are made (inside the
    # DPMI memory handed out so far: the game holds nothing past its top)
    for j, off, v in LATE:
        assert made[j] + off < d.arena, 'a planted byte past the arena top'
        e.w8(made[j] + off, v)
    LATE.clear()
    for at, v in ABS:
        assert at < d.arena, 'a planted byte past the arena top'
        e.w8(at, v)
    # 191DA runs for real on a faction tree: with a clan, half its nodes in
    # the player's region; every node carries the clan (+23h)
    spec = factree.random_spec(r, focus=region if ANS['clan'] else None)
    factree.build(e, spec)
    for i in range(spec.count(';') + 1):
        e.w16(factree.BASE + i * factree.SIZE + 0x23, ANS['clan'] & 0xffff)
    arg = r.choice([0, 1])
    seed = r.getrandbits(32)
    if FORCE_SEED[0] is not None:
        seed = FORCE_SEED[0]
    LAST_SEED[0] = seed
    ROLLS6.clear()
    e.w32(emu.RAND_SEED, seed)
    if aim == 2:
        # 67309's slots (ebp = STACK_TOP - 8 for a call with no stack
        # arguments): one of the player's objects as the saved class
        # [ebp-28h], distinct junk in the record's and disease's
        top = emu.STACK_TOP - 8
        e.w32(top - 0x28, r.choice(made))
        e.w32(top - 0x1c, 0x2f)
        e.w32(top - 0x2c, 0x8dd09)
    calls.clear()
    tlog.clear()
    STALE.clear()
    head = 'curse %d %x %s %x | %x %x %x %x %x %x %x %x %x %x %x %x | %s | %s | %s' % (
        n, seed, op, arg, level, state, due, pending, clock, k, world,
        locs, region, ANS['word'], ANS['flag'], ANS['clan'],
        ' '.join('%x' % v for v in vals + maxes), ' '.join(kids) or '-', spec)
    try:
        if op in ('were', 'werecure'):
            e.call(0x66d3c, eax=arg)
        if op in ('curew', 'werecure'):
            e.call(0x67309)
        if op in ('curev', 'vampcure'):
            if op == 'vampcure':
                e.call(0x66352)
            e.call(0x6691f)
        if op == 'hold':
            e.call(0x676a4)
        if op == 'vamp':
            e.call(0x66352)
        if op == 'skoff':
            e.call(0x66b7a)
        if op == 'skon':
            e.call(0x66c5b)
        if op == 'cured':
            e.call(0x8af3e, eax=po, edx=blk)
        if op == 'curedo':
            e.call(0x8af3e, eax=po, edx=OTHER)
    except emu.Hang:
        # ran out the budget anywhere: the result only
        print(head + (' | garbage' if held_garbage(aim) else ' | hang') + stale_field(aim))
        e, d = FRESH[0]()
        return
    except emu.Fault:
        if held_garbage(aim):
            print(head + ' | garbage' + stale_field(aim))
        else:
            # the calls and state at the faulting instruction (no tree
            # shape and no 8DA91 after it: the original stopped here)
            block = fnv(e.read(blk, 0x300) + e.read(0x1aa460, 0xd8) + b''.join(e.read(o, 0xb2) for o in worn))
            top = d.arena
            print(head + ' | fault | %s | %08x %08x %08x %08x %x %x %08x %x %x' % (
                ' ; '.join(calls) or '-', block, fnv(e.read(CLS, 0x60)), fnv(e.read(*MC)),
                fnv(e.read(0x1000000, top - 0x1000000)), top, e.u8(0x1940d8), fnv(e.read(OTHER, 0x60)),
                e.u8(0x196294), e.u32(emu.RAND_SEED)) + ' | ' + timestubs.time_digest(tlog) + stale_field(aim))
        e, d = FRESH[0]()
        return
    except emu.GameExit:
        # a stale saved class or disease handed to 8DA91: its bad-pointer
        # box ends the game
        print(head + ' | exit | %s' % (' ; '.join(calls) or '-') + stale_field(aim))
        e, d = FRESH[0]()
        return
    if held_garbage(aim):
        # a held spell's type outside the seven cost formulas, or past the
        # appliers' table (CAE0E stopped): the original runs on through
        # unrelated code - 'garbage', the port gives None (gen_effect's
        # convention). A name with no NUL in its record copies on over the
        # spell object's own types (5CA87), which is how these arise.
        print(head + ' | garbage' + stale_field(aim))
        e, d = FRESH[0]()
        return
    shape = ' '.join(subtree(e, po)) or '-'
    # the block, 94E25's record and the equipped items (their conditions)
    block = fnv(e.read(blk, 0x300) + e.read(0x1aa460, 0xd8) + b''.join(e.read(o, 0xb2) for o in worn))
    e.call(0x8da91, eax=po)
    top = d.arena
    print(head + ' | %s | %s | %08x %08x %08x %08x %x %x %08x %x %x' % (
        ' ; '.join(calls) or '-', shape, block, fnv(e.read(CLS, 0x60)), fnv(e.read(*MC)),
        fnv(e.read(0x1000000, top - 0x1000000)), top, e.u8(0x1940d8), fnv(e.read(OTHER, 0x60)),
        e.u8(0x196294), e.u32(emu.RAND_SEED)) + ' | ' + timestubs.time_digest(tlog) + stale_field(aim))


HELD_FIELD = ['']
UNTERM = [False]


def held_garbage(aim):
    """Block 3: did a held spell price a type outside the seven cost
    formulas, or dispatch one past the appliers' table?"""
    return aim == 3 and (held_stray[0] or any(not 1 <= KINDS[t[2 * k]] <= 7 for t in held_priced
                                               for k in range(3) if t[2 * k] != 0xff))


def stale_field(aim):
    """The aimed lines' last field: each cure call's stale (record, saved
    class, disease) words, in call order; block 3's: the held spells'
    state (stale word, damage answers, missile answers, the records)."""
    if aim == 3:
        return HELD_FIELD[0]
    if not aim:
        return ''
    return ' | stale ' + (' '.join('.'.join('%x' % v for v in t) for t in STALE) or '-')


# every curse case starts from the session as set up (leakcheck.fresh:
# the image, DGROUP, low memory, the case buffers and the pool's arena
# below its top) - before, each case ran on the pool the previous case's
# tree had been built and deleted in, so every line depended on the ones
# before it (and LEAKCHECK, restoring only from DGROUP up, left a
# previous case's page-0 bytes for a later 8DA91 to read back)
def curse_fresh():
    # one call site for all three loops: leakcheck.fresh keys its picture
    # by caller, and every block must start from the session as set up
    # (tests/diseaseday's one fresh_case)
    leakcheck.fresh(e, d)


for n in range(800 * COUNT if DAY else 0):
    curse_fresh()
    curse_case(n, r, False)

# aimed block (own stream, seed * 1000 + 1): the cures on trees without
# their saved class or disease objects (the stale locals)
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(800 * COUNT, 800 * COUNT + 200 * COUNT if DAY else 800 * COUNT):
    curse_fresh()
    curse_case(n, r, 1)

# aimed block 2 (seed * 1000 + 2): the werebeast's cure with a planted
# saved class (one of the player's objects)
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 2)
for n in range(1000 * COUNT, 1000 * COUNT + 100 * COUNT if DAY else 1000 * COUNT):
    curse_fresh()
    curse_case(n, r, 2)

# aimed block 3 (seed * 1000 + 3), gen_diseasespell.py's part
# (tests/vectors/diseasespell.txt): the equipment back on with held
# spells, started for real, each case on a fresh session of its own
# (session_held): a kind 1 or 2 spell is cast at its own record as the
# target (kept), which can leave the pool unusable for the next case
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 3)
FRESH[0] = session_held
for n in range(1100 * COUNT, 1100 * COUNT + 120 * COUNT if not DAY else 1100 * COUNT):
    e.close()
    e, d = session_held()
    curse_case(n, r, 3)

# aimed block 4 (seed * 1000 + 4), also gen_diseasespell.py's: block 3's
# cases with spellbook names that have no NUL inside their record, so
# 5CA87's copy runs on into the next entries (once thought to diverge;
# it was an earlier version's reused session - ROUNDS.md audit 6 §5)
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 4)
UNTERM[0] = True
for n in range(1220 * COUNT, 1220 * COUNT + 120 * COUNT if not DAY else 1220 * COUNT):
    e.close()
    e, d = session_held()
    curse_case(n, r, 3)
UNTERM[0] = False

# aimed block 5 (seed * 1000 + 5): a held spell cast at its own record,
# its landing (5B408) reading the target's flags at the spell's +118h and
# resistance bits at +2C7h - in block 3 those lie in an old held spell's
# freed block (96h fill: bit 2, absorption, which overwrites the chance),
# so the stale word never decided anything. A dry run finds the object
# the first own-record landing reads; the case then runs again with the
# same draws and reflection or resistance planted there (no absorption,
# no resistance bits): the chances are the stale word's
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 5)
HELD_AIM[0] = True
for n in range(1340 * COUNT, 1340 * COUNT + 60 * COUNT if not DAY else 1340 * COUNT):
    state = r.getstate()
    e.close()
    e, d = session_held()
    LANDED.clear()
    ABS.clear()
    out, sys.stdout = sys.stdout, io.StringIO()
    try:
        curse_case(n, r, 3)
    finally:
        sys.stdout = out
    own = [t for sp, t in LANDED if t == sp + 0x47]
    flags = r.choice([4, 8, 0xc])
    r.setstate(state)
    e.close()
    e, d = session_held()
    if own:
        ABS[:] = [(own[0] + 0x47 + 0x8a, flags), (own[0] + 0x47 + 0x239, 0)]
    curse_case(n, r, 3)
HELD_AIM[0] = False
ABS.clear()

# aimed block 6 (seed * 1000 + 6): block 5's own-record landings with the
# stale word 50 or 30h, and the first roll 5B408 makes (the reflection or
# resistance roll, both against the stale word) landed on the stale word's
# odd neighbour (51 or 31h), where a stale word one off (^ 1) decides it
# the other way. Two passes as gen_click's block 6: a measuring run finds
# the seed before that roll and the draws leading to it; the case's seed
# comes from running the LCG back from a state whose roll is the target,
# checked by another measuring run (up to 8 tries); then the printed run
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 6)
HELD_AIM[0] = HELD_AIM6[0] = True
aimed6 = 0


def quiet(n, r):
    global e, d
    out, sys.stdout = sys.stdout, io.StringIO()
    try:
        e.close()
        e, d = session_held()
        curse_case(n, r, 3)
    finally:
        sys.stdout = out


for n in range(1400 * COUNT, 1400 * COUNT + 60 * COUNT if not DAY else 1400 * COUNT):
    state = r.getstate()
    LANDED.clear()
    ABS.clear()
    quiet(n, r)
    own = [t for sp, t in LANDED if t == sp + 0x47]
    flags = r.choice([4, 8, 0xc])
    after = r.getstate()
    if own:
        ABS[:] = [(own[0] + 0x47 + 0x8a, flags), (own[0] + 0x47 + 0x239, 0)]
    r.setstate(state)
    quiet(n, r)
    want = held_stale[0] | 1
    seed = None
    for attempt in range(8):
        if not ROLLS6:
            break
        k = lcg_steps(LAST_SEED[0], ROLLS6[0])
        if k is None:
            break
        while True:
            target = r.getrandbits(32)
            if roll_of(target) == want:
                break
        cand = lcg_back(target, k)
        r.setstate(state)
        FORCE_SEED[0] = cand
        quiet(n, r)
        FORCE_SEED[0] = None
        if ROLLS6 and roll_of(ROLLS6[0]) == want:
            seed = cand
            break
    aimed6 += seed is not None
    r.setstate(state)
    e.close()
    e, d = session_held()
    FORCE_SEED[0] = seed
    curse_case(n, r, 3)
    FORCE_SEED[0] = None
    r.setstate(after)
HELD_AIM[0] = HELD_AIM6[0] = False
ABS.clear()
if not DAY:
    sys.stderr.write('block 6: %d landing rolls aimed\n' % aimed6)
