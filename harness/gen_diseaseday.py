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
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from unicorn import UC_HOOK_CODE  # noqa: E402
from unicorn.x86_const import UC_X86_REG_EBP  # noqa: E402

import dmgstubs  # noqa: E402
import dos  # noqa: E402
import emu  # noqa: E402
import factree  # noqa: E402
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
for n in range(3000 * COUNT):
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
for n in range(1500 * COUNT):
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
for n in range(1000 * COUNT):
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
for n in range(1500 * COUNT):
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
SIZES = {'d': 0x2f, 'c': 0x4a, 'b': 0x80, 's': 0x59, 'a': 0x20, 'z': 0x20, 'e': 0x6b}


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
    if op in ('skoff', 'skon', 'cured'):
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
        elif c == 'a':
            e.w8(o, 0xa)
        else:
            e.w8(o, 0x1d)
    # 191DA runs for real on a faction tree: with a clan, half its nodes in
    # the player's region; every node carries the clan (+23h)
    spec = factree.random_spec(r, focus=region if ANS['clan'] else None)
    factree.build(e, spec)
    for i in range(spec.count(';') + 1):
        e.w16(factree.BASE + i * factree.SIZE + 0x23, ANS['clan'] & 0xffff)
    arg = r.choice([0, 1])
    seed = r.getrandbits(32)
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
    except (emu.Fault, emu.Hang):
        print(head + ' | fault' + stale_field(aim))
        e, d = session_hooked()
        stubs(e, calls)
        return
    except emu.GameExit:
        # a stale saved class or disease handed to 8DA91: its bad-pointer
        # box ends the game
        print(head + ' | exit | %s' % (' ; '.join(calls) or '-') + stale_field(aim))
        e, d = session_hooked()
        stubs(e, calls)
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


def stale_field(aim):
    """The aimed lines' last field: each cure call's stale (record, saved
    class, disease) words, in call order."""
    if not aim:
        return ''
    return ' | stale ' + (' '.join('.'.join('%x' % v for v in t) for t in STALE) or '-')


for n in range(800 * COUNT):
    curse_case(n, r, False)

# aimed block (own stream, seed * 1000 + 1): the cures on trees without
# their saved class or disease objects (the stale locals)
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(800 * COUNT, 800 * COUNT + 200 * COUNT):
    curse_case(n, r, 1)

# aimed block 2 (seed * 1000 + 2): the werebeast's cure with a planted
# saved class (one of the player's objects)
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 2)
for n in range(1000 * COUNT, 1000 * COUNT + 100 * COUNT):
    curse_case(n, r, 2)
