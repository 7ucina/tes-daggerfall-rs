"""Bugs of the original confirmed on the original (docs/fixes-catalogue.md):
each check runs FALL.EXE's own routine under the emulator on a concrete
case and prints what it did beside what it should have done.

    confirm_fixes.py FALL.EXE [NAME ...]

Not a generator: nothing here is compared with the port (the port keeps
these bugs; the fixes mode's tests compare the fixed behaviour)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402

A, T, I, OTHER = 0x300000, 0x301000, 0x302000, 0x303000
SIZE = 0x400
PLAYER = 0x195be0
SKILL = lambda s: 0x9d + 6 * s  # noqa: E731  a skill's value in a block
DODGING = 0x14


def block(**words):
    b = bytearray(SIZE)
    for off, v in words.items():
        o = int(off[1:], 16)
        b[o:o + 2] = (v & 0xffff).to_bytes(2, 'little')
    return b


def creature():
    """An ordinary fighter: attributes 50, healthy, unarmoured, a class
    kind (< 2Bh)."""
    b = block(o26=50, o2e=50, o7c=100, o7e=100)
    b[0x43] = 0x10
    b[0x81] = 5
    return b


def hit_rate(e, attacker, target, player, chance=50, cases=2000):
    hits = 0
    for seed in range(cases):
        e.write(A, attacker)
        e.write(T, target)
        e.w32(PLAYER, player)
        e.w16(0x1a4b7a, 0)
        e.w32(0x18dddc, 0)
        e.w32(emu.RAND_SEED, seed * 7919 + 1)
        hits += e.call(0x2e032, eax=A, edx=T, ebx=0, ecx=chance, stack=(0xffffffff, 0)) & 1
    return hits * 100.0 / cases


def dodging(e):
    """2E032: the attacker's own Dodging is taken off its chance; the
    target's does nothing."""
    plain = creature()
    dodger = creature()
    dodger[SKILL(DODGING):SKILL(DODGING) + 2] = (100).to_bytes(2, 'little')
    base = hit_rate(e, plain, plain, OTHER)
    target_dodges = hit_rate(e, plain, dodger, T)
    attacker_dodges = hit_rate(e, dodger, plain, A)
    print('dodging: hit%% plain %.1f | target (the player) Dodging 100: %.1f (should be ~%.1f) | '
          'attacker (the player) Dodging 100: %.1f (should be %.1f)'
          % (base, target_dodges, base - 25, attacker_dodges, base))


def group_bonus(e):
    """2E55C: the class's bonus to hit (+23Ah low nibble) and phobia (high
    nibble) against the target's group, and an item's type 4/14h
    enchantments, are summed and then dropped when the list ends (-1)."""
    group = e.u8(0x184fd7 + 0x10)  # the target kind's group
    att = creature()
    att[0x23a] = 1 << group
    att[0x81] = 12
    tgt = creature()
    for label, ench in (('no enchantments', []), ('one: type 4 vs the group', [(4, group)]),
                        ('ten (a full list)', [(0x30, 0)] * 10)):
        item = bytearray(SIZE)
        for k, (t, p) in enumerate(ench):
            item[0x43 + 4 * k:0x47 + 4 * k] = t.to_bytes(2, 'little') + p.to_bytes(2, 'little')
        if len(ench) < 10:
            item[0x43 + 4 * len(ench):0x45 + 4 * len(ench)] = b'\xff\xff'
        e.write(I, item)
        e.write(A, att)
        e.write(T, tgt)
        e.write(A - 0x47, bytes(0x47))
        got = e.call(0x2e55c, eax=I, edx=A, ebx=T)
        want = 12 + (12 if ench and ench[0][0] == 4 else 0)
        print('group bonus (class bonus to hit vs group %d, level 12), %s: %d (should be %d)'
              % (group, label, got, want))


def expertise(e):
    """2D62F: the class's weapon expertise adds the level to the chance
    the blow passes to the to-hit roll 2E032 - tested only for a weapon
    (skill not 1Eh), so Expertise in Hand-to-Hand never counts."""
    import dmgstubs
    calls, answers = [], {'guards': 0, 'infected': 0, 'faction': 0}
    dmgstubs.install(e, calls, answers)
    seen = []

    def to_hit(m):
        seen.append(m.reg('ecx'))
        m.set_reg('eax', 0)
        m.pop_args = 8
    e.stub(0x2e032, to_hit)

    def memchr(m):
        p, ch, n = m.reg('eax'), m.reg('edx') & 0xFF, m.reg('ebx')
        i = m.read(p, n).find(bytes([ch])) if n else -1
        m.set_reg('eax', p + i if i >= 0 else (p if n == 0 else 0))
    e.stub(0xa1079, memchr)
    att, tgt, weapon, cls = 0x300000, 0x301000, 0x302000, 0x305000
    level, skill = 10, 40
    out = []
    for label, wielded in (('a short blade (expert)', True), ('hand to hand (expert)', False)):
        a = bytearray(0x400)
        a[0x47:0x47 + SIZE - 0x47] = creature()[:SIZE - 0x47]
        a[0x47 + 0x43] = 0          # a race below 9: the weapon's own skill
        a[0x47 + 0x81] = level
        for s in range(0x23):
            a[0x47 + SKILL(s):0x47 + SKILL(s) + 2] = skill.to_bytes(2, 'little')
        if wielded:
            a[0x47 + 0x16f:0x47 + 0x173] = weapon.to_bytes(4, 'little')
        t = bytearray(0x400)
        t[0x47:0x47 + SIZE - 0x47] = creature()[:SIZE - 0x47]
        w = bytearray(0x100)
        w[0x47 + 0x20] = 3          # a weapon
        w[0x47 + 0x22] = 0          # kind 0, the dagger: short blade
        w[0x47 + 0x43:0x47 + 0x45] = b'\xff\xff'
        c = bytearray(0x4a)
        c[0xd] = 0xff               # expert in every weapon class
        for addr, buf in ((att, a), (tgt, t), (weapon, w), (cls, c)):
            e.write(addr, bytes(buf))
        e.w32(PLAYER, att + 0x47)
        e.w32(0x195aa0, att)
        e.w32(0x195bec, cls)
        e.w32(0x195aa4, att)
        e.w8(0x196274, 0)
        e.w32(emu.RAND_SEED, 1)
        seen.clear()
        e.call(0x2d62f, eax=att, edx=tgt, ebx=0, budget=5_000_000)
        out.append('%s: chance %s (should be %d)' % (label, seen[0] if seen else '-', skill + level))
    print('expertise:', ' | '.join(out))


def magery(e):
    """551B1 kind 8 (Increased Magery): the option is a 3-bit field at
    class +4 bits 10-12, each pick overwriting the last; clearing one sets
    the whole flags word to 1400h, taking the word's other specials
    (bit 1 Athleticism, bit 4 damage from sunlight ...) with it."""
    cls, specials, lst = 0x305000, 0x199820, 0x190d82
    e.write(cls, bytes(0x4a))
    e.w32(0x195bec, cls)
    e.w16(lst, 0)                       # the advantages' list
    e.w16(cls + 4, 0x1400 | 2 | 0x10)   # no magery; Athleticism; sunlight
    picks = [(8, 0), (8, 3)]
    for i, (k, o) in enumerate(picks):
        e.w8(specials + 2 * i, k)
        e.w8(specials + 2 * i + 1, o)
        e.call(0x551b1, eax=i, edx=0)
    after_two = e.u16(cls + 4)
    e.call(0x551b1, eax=1, edx=1)       # the second pick removed
    after_clear = e.u16(cls + 4)
    print('magery: two picks (options 0, 3): word %04x, option %d (the last; the first is lost) | '
          'one removed: word %04x (should keep Athleticism and sunlight, %04x, with the first pick: %04x)'
          % (after_two, (after_two >> 10) & 7, after_clear, 0x12, 0x12 | (0 << 10)))


def plea(e):
    """2118B, the court's step 8: the plea's skill (Etiquette +A3h, or
    Streetwise +A9h) is practised by its value, not its number (3D01C(v)
    adds a use at block + 9Fh + 6v): Etiquette 40 hits +18Fh, the
    pointer to the item in slot 8 (+16Fh + 4 * 8)."""
    calls = []
    e.record(0x20c87, 'case', calls, regs=('eax',), ret=lambda: 1)
    e.record(0x3f09f, 'msg', calls, regs=('eax', 'edx'))
    p, scr, img = 0x300000, 0x310000, 0x330000
    b = bytearray(SIZE)
    b[0xa3:0xa5] = (40).to_bytes(2, 'little')       # Etiquette 40
    b[0x2a:0x2c] = (50).to_bytes(2, 'little')
    item = 0x01002000
    b[0x18f:0x193] = item.to_bytes(4, 'little')      # the item in slot 8
    e.write(p, bytes(b))
    e.write(scr, bytes(64000))
    e.write(img, bytes(64000))
    e.w32(PLAYER, p)
    e.w32(0x143550, scr)
    e.w32(0x195be8, img)
    e.w8(0x196274, 0)
    e.w8(0x190d18, 8)
    e.w8(0x196271, 1)
    e.w8(0x196268, 0)
    e.w32(emu.RAND_SEED, 5)
    e.call(0x2118b, budget=5_000_000)
    print('plea: slot 8 item pointer %08x -> %08x (should stay %08x); Etiquette uses +9Fh+6: %d (should be 1)'
          % (item, e.u32(p + 0x18f), item, e.u16(p + 0x9f + 6)))


def sentence(e):
    """20C87: the sentence is the crime's base plus legal reputation times
    its multiplier with the reputation's sign dropped (base - rep * mult
    below 0, base + rep * mult above), so a good name costs as much as a
    bad one. rand() is held at 0 (every 40-gold chunk is three days) and
    the run stops at the wealth check 7F349 that follows the dealing out."""
    class Stop(Exception):
        pass
    calls = []
    e.record(0x6974e, 'music', calls, regs=('eax',))
    e.record(0x3f09f, 'msg', calls, regs=('eax', 'edx'))
    e.stub(0x9dc25, lambda m: m.set_reg('eax', 0))

    def wealth(m):
        raise Stop()
    e.stub(0x7f349, wealth)
    snd = 0x306000
    e.write(snd, bytes(0x10))
    e.w32(0x1a4fa0, snd)
    e.w8(0x1789fa, 1)
    e.w8(0x196268, 0)
    crime = 4
    rec = 0x179ee0 + 8 * (crime - 1)
    mult, base, lo, hi = e.u8(rec), e.u16(rec + 2), e.u16(rec + 4), e.u16(rec + 6)
    out = []
    for rep in (-50, 0, 50):
        e.w16(0x18f08c + 2, rep & 0xffff)
        e.w16(0x190dc8, 0)
        try:
            e.call(0x20c87, eax=crime, budget=5_000_000)
        except Stop:
            pass
        out.append('rep %d: %d days' % (rep, e.u16(0x190dc8)))
    print('sentence (crime %d: base %d, multiplier %d, clamp %d..%d): %s' % (crime, base, mult, lo, hi, ' | '.join(out)))


def holiday(e):
    """4A8DB, the last holiday on or before today in the region (the %hol
    text macros): the shipped list starts with an everywhere-holiday
    (region byte FFh), which the search takes for the list's end."""
    day = 0x5a0          # minutes in a day
    hits = {}
    for region in range(62):
        for d in (60, 120, 200, 300):
            v = e.call(0x4a8db, eax=d * day, edx=region)
            hits[v] = hits.get(v, 0) + 1
    first = e.u8(0x17ca8e)
    regional = sum(1 for i in range(0x35) if e.u8(0x17ca8e + i) != 0xff)
    print('holiday: answers over 62 regions x 4 days: %s; the list\'s first region byte %02x, '
          '%d regional entries never named' % (hits, first, regional))


def guild_byte(e):
    """702A0(guild): a membership (kind 0Ah) whose guild byte +49h equals
    the key - compared sign-extended, so keys from 80h never match. The
    breath bonus asks for 95h (rest.rs 1E5xx) and the journey's discount
    for 91h (travel.rs 9D41x): neither finds a membership that has them."""
    po, memb = 0x307000, 0x307400
    e.write(po, bytes(0x100))
    e.write(memb, bytes(0x100))
    e.w32(po + 0x3f, memb)          # the player object's first child
    out = []
    for guild in (0x11, 0x91, 0x95):
        e.w8(memb, 0xa)
        e.w8(memb + 0x49, guild)
        e.w16(memb + 0x4a, 0x1234)
        e.w8(memb + 0x47, 5)        # rank 5
        e.w32(0x195aa0, po)
        got = e.call(0x702a0, eax=guild)
        out.append('guild %02x: %s' % (guild, 'found' if got == memb + 0x47 else 'not found (%x)' % got))
    print('guild byte: a membership with the guild byte asked for -', ' | '.join(out))


def date_suffix(e):
    """4AA7D, "<day><suffix> of <month>": the suffix is indexed by the
    0-based day capped at 3, so the 21st..23rd read "th"."""
    buf = 0x308000
    out = []
    for day in (1, 2, 3, 4, 21, 22, 23):
        e.write(buf, bytes(0x40))
        e.call(0x4aa7d, eax=(day - 1) * 1440, edx=buf)
        out.append(e.read(buf, 0x40).split(b'\0')[0].decode('latin-1'))
    print('date suffix:', ' | '.join(out))


def reflexes(e):
    """615E0, a creature's next attack: its wait +74h is 1500..3000 ms,
    less 50 a level the player has over 10, plus ([block + 82h] - 2) *
    450 - the creature's own +82h, where the player's reflexes live in the
    player's block (0 very high .. 4 very low; 2 average). moninit 78566
    never writes a creature's +82h (object +C9h): every creature built as
    the game builds them (63495, 266C7: 8DCE3(world, 0, 293h), kind 12h,
    78566) carries what the allocator left there."""
    import scene
    exe = sys.argv[1]
    s = scene.Scene(exe, os.path.dirname(os.path.abspath(exe)))
    m = s.e
    # the creature's textures (135D00, waited on while the cache frees,
    # 135E39) are beside the point: a stand-in record
    fake = 0x309000
    m.write(fake, bytes(0x40))
    m.w32(fake + 0xc, fake + 0x20)

    def texture(mm):
        mm.set_reg('eax', fake)
    m.stub(0x135d00, texture)
    m.stub(0xcdc99, lambda mm: mm.set_reg('eax', 0))
    seen = {}
    kinds = list(range(0x2b)) + [0x80 + k for k in range(0x12)]
    for kind in kinds:
        obj = m.call(0x8dce3, eax=m.u32(0x195ac4), edx=0, ebx=0x293, budget=5_000_000)
        m.w8(obj, 0x12)
        m.call(0x78566, eax=obj, edx=kind, budget=50_000_000)
        v = m.u8(obj + 0x47 + 0x82)
        seen[v] = seen.get(v, 0) + 1
    print('reflexes: %d monster kinds built by moninit: +82h values %s; '
          'the wait term (+82h - 2) * 450 = %s ms for every creature, whatever the player picks '
          '(should be (player +82h - 2) * 450: -900 very high, 0 average, +900 very low)'
          % (len(kinds), seen, sorted({(v - 2) * 450 for v in seen})))


def magic_immunity(e):
    """UESP: Immunity to Magic also stops disease, paralysis and poison.
    The saving throw 8ADC3 (as gen_spell calls it) tests the class bits
    the caller passes: a spell's come from its element (185C3A[element]),
    and the spiders' paralysis, Spider Touch (spell 42h), is element 4,
    magic (SPELLS.STD byte 6), so magic's bit 2; a disease's throw passes
    the disease bit 40h alone."""
    tgt, res = 0x30a000, 0x30b000
    out = []
    spider = e.u8(0x185c3a + 4)
    for label, element, flags, immune in (
            ('Spider Touch (element 4, flags %x), immune to magic' % spider, 4, spider, 2),
            ('Spider Touch, immune to paralysis only', 4, spider, 1),
            ('a disease (element 2, flags 40h), immune to magic', 2, 0x40, 2),
            ('a disease, immune to disease', 2, 0x40, 0x40)):
        landed = 0
        for seed in range(200):
            e.write(tgt, bytes(0x300))
            r = bytearray(0x10)
            r[1] = immune
            e.write(res, bytes(r))
            e.w32(0x18ddd8, 0)
            e.w32(emu.RAND_SEED, seed * 7919 + 1)
            landed += e.call(0x8adc3, eax=element, edx=flags, ebx=tgt, ecx=res, stack=[2, 0]) != 0
        out.append('%s: lands %d/200' % (label, landed))
    print('magic immunity:', ' | '.join(out))


def restart_items(e):
    """UESP: restarting at the end of creation keeps the earlier
    backgrounds' items. intro.c's loop (3A3CE) runs career.c's background
    245EF once per pass; a pass ends in generate.c's screens 9063D, whose
    RESTART answers nonzero and starts the loop again, which then clears
    only the player's record and the class (memset 230h and 4Ah). The items
    245EF gives are children of the player's entity [195AA0]: two passes
    (the fast start, edx 0), counted after each, in a booted scene."""
    import scene
    exe = sys.argv[1]
    s = scene.Scene(exe, os.path.dirname(os.path.abspath(exe)))
    m = s.e
    for box in (0x3f09f, 0x3ec2a, 0x7ca1f, 0x7cba1):
        m.stub(box, lambda mm: mm.set_reg('eax', 0))

    def items():
        n, c = 0, m.u32(m.u32(0x195aa0) + 0x3f)
        while c and n < 10000:
            n += 1
            c = m.u32(c + 0x37)
        return n
    counts = [items()]
    for _ in range(2):
        p = m.u32(PLAYER)
        m.write(p, bytes(0x230))            # intro.c's clear (3A3CE)
        m.w16(p + 0x83, 1)
        m.w8(p + 0x82, 2)
        m.w8(p + 0x1fa, 0xc8)
        m.write(m.u32(0x195bec), bytes(0x4a))
        m.w32(p + 0x85, 100)
        m.call(0x245ef, eax=0, edx=0, budget=200_000_000)
        counts.append(items())
    print('restart items: the player entity\'s children before / after one background / after a restart\'s '
          'second: %s (should be the same after each pass)' % counts)


def disease_save(e):
    """65937, catching a disease: not immune, then the saving throw 8ADC3
    against the disease bit (40h) - whose answer is the share that lands
    (100 the save failed, 0 resisted) - with `== 100` taken as escaping
    it. So a failed save avoids the disease and a passed one catches it:
    resistance to disease (resistances +230h bit 40h) catches more, low
    tolerance (+232h) fewer and critical weakness (+233h, always 100)
    never. A creature made under the world root as gen_disease makes them,
    300 seeds each, disease 1, not forced."""
    import dos
    exe = sys.argv[1]
    m, _, _, _ = dos.boot(exe, os.path.dirname(os.path.abspath(exe)), ['Z.CFG'])
    m.call(0x8d8cc)
    cls = 0x302000
    m.write(cls, bytes(0x40))
    m.w32(0x195bec, cls)
    m.w32(0x195be0, 0x305000)
    m.w32(0x18ddd4, 0)
    out = []
    for label, at in (('no resistance', None), ('resistant', 0), ('low tolerance', 2), ('critical weakness', 3)):
        caught = 0
        for seed in range(300):
            cre = m.call(0x8dce3, eax=m.u32(0x195ac4), edx=0, ebx=0x300)
            block = cre + 0x47
            m.write(block, bytes(0x300))
            m.w8(block + 0x81, 5)
            if at is not None:
                m.w8(block + 0x230 + at, 0x40)
            m.w32(emu.RAND_SEED, seed * 7919 + 1)
            m.call(0x65937, eax=cre, edx=0, ebx=1, ecx=0)
            caught += m.u32(cre + 0x3f) != 0
            m.call(0x8da91, eax=cre)
        out.append('%s: caught %d/300' % (label, caught))
    print('disease save:', ' | '.join(out), '(should fall from weakness to resistance)')


def cancel_refund(e):
    """425F2, the frame's input, action 1Eh (cancel a readied spell): the
    points owed come back ([195F62] onto the player's +8Dh) and the spell's
    practice is taken back (3A2AD(record, -1)) - from [195B40] (the aimed
    spell) + 47h even when the spell held is a touch one ([195B48]), so a
    touch spell readied and cancelled keeps the use it was given and costs
    nothing. A spell object (kind 9) with one effect, its school's skill at
    5 uses (as the ready left it), cancelled held each way."""
    import dos
    exe = sys.argv[1]
    m, _, _, _ = dos.boot(exe, os.path.dirname(os.path.abspath(exe)), ['Z.CFG'])
    m.call(0x8d8cc)
    p = 0x306000
    ty = 1
    skill = m.u8(0x185c34 + m.u8(0x17a84c + ty))
    uses = p + 0x9d + 6 * skill + 2
    m.write(0x195eb0, m.read(0x18484c, 0x26))   # the default bindings (init.c)
    code = m.u8(0x195eb0 + 0x1e)        # the key bound to action 1Eh
    out = []
    for label, held in (('aimed', 0x195b40), ('touch', 0x195b48)):
        m.write(p, bytes(0x230))
        m.w16(p + 0x8d, 20)
        m.w16(p + 0x8f, 100)
        m.w16(uses, 5)
        m.w32(0x195be0, p)
        spell = m.call(0x8dce3, eax=m.u32(0x195ac4), edx=0, ebx=0x59)
        m.w8(spell, 9)
        rec = spell + 0x47
        m.write(rec, bytes([ty, 0, 0xff, 0, 0xff, 0]))
        m.w32(0x195b40, 0)
        m.w32(0x195b48, 0)
        m.w32(held, spell)
        m.w16(0x195f62, 10)
        m.write(0x142308, bytes(0x80))
        m.w8(0x142308 + code, 1)
        for flag in (0x142325, 0x196272, 0x196274):
            m.w8(flag, 0)
        m.call(0x425f2, budget=20_000_000)
        out.append('%s: points 20 -> %d, the skill\'s uses 5 -> %d' % (label, m.u16(p + 0x8d), m.u16(uses)))
    print('cancel refund (key %02x):' % code, ' | '.join(out), '(should be 4 uses both ways)')


def forbidden_h2h(e):
    """2D62F, the blow, never looks at the class's forbidden weapons
    (+0Eh, bits 0..5 the class maker's six weapon options, bit 2 hand to
    hand); only 98CE4, the equip check, does - and bare hands are never
    equipped. A class forbidding hand to hand punches at full chance: the
    same blow with +0Eh 0 and 4, and 98CE4 on a dagger with +0Eh bit 0
    (short blade) for the contrast."""
    import dmgstubs
    calls, answers = [], {'guards': 0, 'infected': 0, 'faction': 0}
    dmgstubs.install(e, calls, answers)
    seen, damage = [], []

    def to_hit(m):
        seen.append(m.reg('ecx'))
        m.set_reg('eax', 1)
        m.pop_args = 8
    e.stub(0x2e032, to_hit)

    def hurt(m):
        damage.append(m.reg('edx'))
        m.set_reg('eax', 0)
    e.stub(0x2e914, hurt)
    boxes = []
    e.stub(0x3f09f, lambda m: boxes.append(m.reg('eax')))
    att, tgt, cls = 0x300000, 0x301000, 0x305000
    out = []
    for forbid in (0, 4):
        a = bytearray(0x400)
        a[0x47:0x47 + SIZE - 0x47] = creature()[:SIZE - 0x47]
        a[0x47 + 0x43] = 0
        a[0x47 + 0x81] = 10
        a[0x47 + SKILL(0x1e):0x47 + SKILL(0x1e) + 2] = (40).to_bytes(2, 'little')
        a[0x47 + 0x151:0x47 + 0x153] = (50).to_bytes(2, 'little')
        t = bytearray(0x400)
        t[0x47:0x47 + SIZE - 0x47] = creature()[:SIZE - 0x47]
        c = bytearray(0x4a)
        c[0xe:0x10] = forbid.to_bytes(2, 'little')
        for addr, buf in ((att, a), (tgt, t), (cls, c)):
            e.write(addr, bytes(buf))
        e.w32(PLAYER, att + 0x47)
        e.w32(0x195aa0, att)
        e.w32(0x195bec, cls)
        e.w32(0x195aa4, att)
        e.w8(0x196274, 0)
        e.w32(emu.RAND_SEED, 1)
        seen.clear()
        damage.clear()
        e.call(0x2d62f, eax=att, edx=tgt, ebx=0, budget=5_000_000)
        out.append('+0Eh %x: bare hands, chance %s, damage rolled %s' % (forbid, seen[0] if seen else '-',
                                                                          'yes' if damage else 'no'))
    # the equip check on a dagger (group 3, kind 0) with short blade forbidden
    item = 0x306000
    e.write(item, bytes(0x80))
    e.w16(item + 0x20, 3)
    e.w16(item + 0x22, 0)
    c = bytearray(0x4a)
    c[0xe:0x10] = (1).to_bytes(2, 'little')
    e.write(cls, bytes(c))
    boxes.clear()
    r = e.call(0x98ce4, eax=item, budget=1_000_000)
    out.append('98CE4 dagger, short blade forbidden: %d (box %s)' % (r & 0xffffffff, ' '.join('%x' % b for b in boxes) or '-'))
    print('forbidden hand to hand:', ' | '.join(out), '(should be: no blow with +0Eh 4)')


def open_door(e):
    """7425E, a door worked with an open spell waiting (player +89h bit 6,
    its chance at +21Eh): it opens on 1..100 at most the chance, the lock's
    level (+17h) never looked at - though the spell's text (TEXT.RSC, Open)
    says "Opens chest or door with lock-level equal to or less than the
    caster's level", and the chest and entrance paths (1345E, 4E... ) take
    the level off. A level-1 caster, chance 100, against levels 1, 5, 19
    and 25 (20 and up: magically held)."""
    moved, said = [], []

    def move(m):
        moved.append((m.reg('eax'), m.reg('edx')))
        m.set_reg('eax', 1)
    e.stub(0x99922, move)
    e.stub(0x13a00, lambda m: m.set_reg('eax', 0))
    e.stub(0x7cba1, lambda m: said.append(m.reg('eax')))
    player, door, bld = 0x300000, 0x301000, 0x302000
    out = []
    for level in (1, 5, 19, 25):
        e.write(player, bytes(0x300))
        e.write(door, bytes(0x80))
        e.write(bld, bytes(0x40))
        pb = player + 0x47
        e.w8(pb + 0x81, 1)
        e.w8(pb + 0x89, 0x40)
        e.w8(pb + 0x21e, 100)
        e.w32(pb + 0x74, 7)
        e.w8(door, 0x20)
        e.w16(door + 0x17, level)
        e.w32(bld + 0x14, 1)
        e.w32(PLAYER, pb)
        e.w32(0x195aa0, player)
        e.w32(0x195a9c, bld)
        e.w8(0x1789fa, 3)
        e.w32(emu.RAND_SEED, 1)
        moved.clear()
        said.clear()
        e.call(0x7425e, eax=door, edx=0, budget=5_000_000)
        opened = e.u16(door + 0x15) & 0x140 == 0x140
        out.append('level %d: %s' % (level, 'opened' if opened else 'failed'))
    print('open spell (caster level 1, chance 100):', ' | '.join(out),
          '(should be: only level 1 opens)')


def lycan_recast(e):
    """5B24C, casting the last spell again, searches only the spellbook;
    a werebeast's Lycanthropy (spell 5Ch) lives under the saved class (a
    kind-1Ch object under the player), which the spellbook's list (5A...)
    also shows. Readying it leaves [185C14] = 5Ch, so the search finds
    nothing and the copy readied is made from address 47h: RecastMissingSpell."""
    import dos
    exe = sys.argv[1]
    m, _, _, _ = dos.boot(exe, os.path.dirname(os.path.abspath(exe)), ['Z.CFG'])
    m.call(0x8d8cc)
    for a in (0x69938, 0x7cba1, 0x3ec2a, 0x58e15, 0x728d2, 0x4bc43, 0x5abe6):
        m.stub(a, lambda mm: mm.set_reg('eax', 0))
    m.stub(0x12b136, lambda mm: mm.w8(0x12ac00, 0))
    world = m.u32(0x195ac4)
    player = m.call(0x8dce3, eax=world, edx=0, ebx=0x200)
    pb = player + 0x47
    m.write(pb, bytes(0x200))
    m.w16(pb + 0x8d, 100)
    m.w16(pb + 0x8f, 100)
    m.w16(pb + 0x40, 4)                 # a werebeast
    m.w32(0x195aa0, player)
    m.w32(0x195be0, pb)
    m.w32(0x195aa4, player)
    book = m.call(0x8dce3, eax=player, edx=0, ebx=0x80)
    m.w8(book, 2)
    m.w16(book + 0x67, 0x1b)
    m.w16(book + 0x69, 0)
    sp = m.call(0x8dce3, eax=book, edx=0, ebx=0x59)
    m.w8(sp, 9)
    m.w8(sp + 0x90, 0x10)
    saved = m.call(0x8dce3, eax=player, edx=0, ebx=0x4a)
    m.w8(saved, 0x1c)
    lyc = m.call(0x8dce3, eax=saved, edx=0, ebx=0x59)
    m.w8(lyc, 9)
    m.w8(lyc + 0x90, 0x5c)
    m.w16(0x185c14, 0x5c)               # as readying Lycanthropy leaves it
    m.w16(0x195f62, 0)
    m.w32(0x195b40, 0)
    m.w32(0x195b48, 0)
    from unicorn import UC_HOOK_CODE
    readied = []
    low = m.read(0x47, 0x59)

    def at_ready(uc, addr, size, _):
        o = m.reg('eax')
        readied.append((o, m.read(o + 0x47, 0x59) == low, m.u8(o + 0x90)))
    m.uc.hook_add(UC_HOOK_CODE, at_ready, begin=0x5ae5f, end=0x5ae5f)
    r = m.call(0x5b24c, budget=20_000_000) & 0xffffffff
    got = ' '.join('%x (record %s, id %x)' % (o, 'from address 47h' if same else 'other', i)
                   for o, same, i in readied) or '-'
    print('lycanthropy recast: answer %d, found %x, 5AE5F readied %s (should be: nothing cast, as '
          'RecastMissingSpell\'s fix)' % (r, m.u32(0x195b50), got))


def shortcut_thumb(e):
    """425F2 opens the save screen 7B222(1) on ctrl+B ([142325] and
    [142338]) without the screen's thumbnail 7EE38, which only the options
    screen 4330A takes: IMAGE.RAW (7A4F9) then writes whatever [147954] +
    5DC0h last held. Each run stops at the save screen, or (4330A) at its
    first fault past the thumbnail."""
    out = []
    for addr, keys, args in ((0x425f2, (0x142325, 0x142338), {}), (0x4330a, (), dict(eax=1))):
        m = emu.Emu(sys.argv[1])
        seen = []

        def rec(a, stop):
            def f(mm):
                seen.append('%X' % a)
                mm.set_reg('eax', 0)
                if stop:
                    mm.uc.emu_stop()
            return f
        m.stub(0x7ee38, rec(0x7ee38, False))
        m.stub(0x7b222, rec(0x7b222, True))
        for k in keys:
            m.w8(k, 1)
        try:
            m.call(addr, budget=2_000_000, **args)
        except (emu.Hang, emu.Fault):
            pass
        out.append('%X%s: %s' % (addr, ' ctrl+B' if keys else '', ' '.join(seen)))
    print('shortcut save thumbnail:', ' | '.join(out), '(should be: 7EE38 before 7B222)')


def drop_gold(e):
    """97DE2, dropping gold: the amount typed ([195B8C], asked for by
    3F09F) comes off the gold carried (+85h) and nothing is made of it:
    no object is allocated (8DCE3) and none given (97101)."""
    p = 0x306000
    made = []
    out = []
    for a in (0x8dce3, 0x97101):
        e.stub(a, lambda m, a=a: (made.append('%X' % a), m.set_reg('eax', 0)))
    e.stub(0x8c4e4, lambda m: m.set_reg('eax', 0))
    for typed in (40, 100, 101, 0):
        def ask(m, typed=typed):
            m.w32(0x195b8c, typed)
            m.set_reg('eax', 0)
        e.stub(0x3f09f, ask)
        e.write(p, bytes(0x230))
        e.w32(p + 0x85, 100)
        e.w32(PLAYER, p)
        before = e.read(p, 0x230)
        e.call(0x97de2)
        after = e.read(p, 0x230)
        other = [i for i in range(0x230) if before[i] != after[i] and not 0x85 <= i < 0x89]
        out.append('%d of 100: %d left%s' % (typed, e.u32(p + 0x85), '' if not other else ', also %s' % other))
    print('drop gold:', ' | '.join(out), '| objects made: %s (should be: a pile of the gold dropped)' % (made or 'none'))


def skills_over_100(e):
    """3CCA3, the skill tally, caps skills at 100 - with the equipment's
    boosts (enchantment 10, +15) taken off by 66B7A before the cap and put
    back by 66C5B after it. An item worn in slot 8 boosting skill 5: the
    skill worn before and after the tally, and once taken off (94E25)."""
    import dos
    exe = sys.argv[1]
    m, _, _, _ = dos.boot(exe, os.path.dirname(os.path.abspath(exe)), ['Z.CFG'])
    m.call(0x8d8cc)
    for a in (0x69938, 0x7cba1, 0x3ec2a, 0x3f09f, 0x6974e):
        m.stub(a, lambda mm: mm.set_reg('eax', 0))
    out = []
    for base in (80, 90, 100):
        player = m.call(0x8dce3, eax=m.u32(0x195ac4), edx=0, ebx=0x300)
        pb = player + 0x47
        m.write(pb, bytes(0x230))
        m.w8(pb + 0x81, 5)
        m.w32(0x195aa0, player)
        m.w32(0x195be0, pb)
        m.w32(0x195aa4, player)
        item = m.call(0x8dce3, eax=player, edx=0, ebx=0x80)
        m.w8(item, 2)
        b = item + 0x47
        for i in range(10):
            m.w16(b + 0x43 + 4 * i, 0xffff)
        m.w16(b + 0x43, 10)
        m.w16(b + 0x45, 5)
        m.w16(b + 0x20, 0x19)           # jewellery, kind 4: slot 8
        m.w16(b + 0x22, 4)
        m.w16(b + 0x2c, 50)             # its condition: not broken
        m.w16(b + 0x2e, 50)
        at = pb + 0x9d + 6 * 5
        m.w16(at, base + 15)
        m.w32(pb + 0x16f + 4 * 8, item)
        m.call(0x3cca3, budget=20_000_000)
        worn = m.u16(at)
        m.call(0x94e25, budget=20_000_000)
        out.append('%d+15: %d worn after the tally, %d taken off' % (base, worn, m.u16(at)))
    print('skills over 100:', ' | '.join(out), '(right: base+15 worn, base taken off)')


def lycan_vampire(e):
    """2F2FA, a vampire's bite, tests the player's level and state but not
    lycanthropy: a werebeast gets a vampirism pending (+1F3h the time,
    +6Ch 0, +40h bit 4 - the vampire dream's test, rest.c) that 66352
    refuses when 676A4 comes to it. A player made a werewolf by 66D3C,
    bitten, the clock moved past the time."""
    import dos
    exe = sys.argv[1]
    m, _, _, _ = dos.boot(exe, os.path.dirname(os.path.abspath(exe)), ['Z.CFG'])
    m.call(0x8d8cc)
    shown = []
    for a in (0x69938, 0x7cba1, 0x3ec2a, 0x3f09f):
        m.stub(a, lambda mm, a=a: (shown.append('%X' % a), mm.set_reg('eax', 0)))
    player = m.call(0x8dce3, eax=m.u32(0x195ac4), edx=0, ebx=0x300)
    pb = player + 0x47
    m.write(pb, bytes(0x230))
    m.w8(pb + 0x81, 5)
    m.w32(0x195aa0, player)
    m.w32(0x195be0, pb)
    m.w32(0x195aa4, player)
    cls = 0x302000
    m.write(cls, bytes(0x4a))
    m.w32(0x195bec, cls)
    book = m.call(0x8dce3, eax=m.u32(0x195ac4), edx=0, ebx=0x3000)
    m.write(book + 0x47, bytes(0x2000))
    m.w8(book + 0x47 + 0x2f, 1)
    m.w8(book + 0x47 + 0x49, 0x5c)
    m.w32(0x195b04, book + 0x47)
    m.w32(0x195bf4, 1000)

    def state():
        return 'pending %d, kind+1 %d, flags %02x, state %d' % (
            m.u32(pb + 0x1f3), m.u16(pb + 0x6c), m.u8(pb + 0x40), m.u8(pb + 0x43))
    m.call(0x66d3c, eax=0, budget=20_000_000)
    out = ['a werewolf: ' + state()]
    m.w8(pb + 0x40, m.u8(pb + 0x40) & 0xef)     # its own dream over
    m.call(0x2f2fa)
    out.append('bitten: ' + state())
    due = m.u32(pb + 0x1f3)
    m.w32(0x195bf4, due + 1)
    del shown[:]
    m.call(0x676a4, budget=20_000_000)
    out.append('come due: ' + state() + ', shown %s' % (shown or 'nothing'))
    print('lycanthrope and vampirism:', ' | '.join(out), '(should be: never infected, no dream)')


def immunities(e):
    """8ADC3 for Spider Touch (element 4) against each immunity bit of the
    class alone: which ones stop the spiders' and scorpions' paralysis."""
    tgt, res = 0x30a000, 0x30b000
    out = []
    flags = e.u8(0x185c3a + 4)
    for bit in range(8):
        landed = 0
        for seed in range(100):
            e.write(tgt, bytes(0x300))
            r = bytearray(0x10)
            r[1] = 1 << bit
            e.write(res, bytes(r))
            e.w32(0x18ddd8, 0)
            e.w32(emu.RAND_SEED, seed * 7919 + 1)
            landed += e.call(0x8adc3, eax=4, edx=flags, ebx=tgt, ecx=res, stack=[2, 0]) != 0
        out.append('%02x: %d' % (1 << bit, landed))
    print('Spider Touch lands of 100, by the class\'s immunity bit:', ' | '.join(out))


def info_figures(e):
    """The INFO box's figures, through the text expander 4633F: an
    armour's %mod (46A00) divides its value (4CF37) by 10 where the doll's
    numbers (92C.., [player + 44h] / 5) divide by 5; a weapon's %wdm
    (49BAD) adds its material's word (17CF72) / 5 to the dice where the
    blow (2D62F) adds a tenth."""
    import dos
    exe = sys.argv[1]
    m, _, _, _ = dos.boot(exe, os.path.dirname(os.path.abspath(exe)), ['Z.CFG'])
    item, src, dst = 0x306000, 0x307000, 0x307100

    def text(code):
        m.write(src, code + bytes(1))
        m.write(dst, bytes(0x80))
        m.call(0x4633f, eax=src, edx=dst, budget=5_000_000)
        return bytes(m.read(dst, 0x80)).split(bytes(1))[0].decode('latin1')

    def s16(a):
        v = m.u16(a)
        return v - 0x10000 if v & 0x8000 else v
    m.w32(0x195a80, item)
    out = []
    for label, kind, mat in [('leather', 0, 0), ('chain', 1, 0)] + [('plate %d' % k, 2, k) for k in range(10)]:
        m.write(item, bytes(0x80))
        m.w16(item + 0x43, 0xffff)
        m.w16(item + 0x20, 2)
        m.w16(item + 0x22, 1)
        m.w8(item + 0x36, mat)
        m.w8(item + 0x37, kind)
        value = m.call(0x4cf37, eax=item + 0, edx=item) & 0xffff
        out.append('%s: %s, doll +%d' % (label, text(b'%mod'), value // 5))
    print('info armour:', ' | '.join(out))
    out = []
    for mat in range(10):
        m.write(item, bytes(0x80))
        m.w16(item + 0x43, 0xffff)
        m.w16(item + 0x20, 3)
        m.w8(item + 0x36, mat)
        w = s16(0x17cf72 + 2 * mat)
        lo, hi, t = s16(0x17cf86), s16(0x17cf88), int(w / 10)
        out.append('metal %d (word %d): %s, struck %d-%d' % (mat, w, text(b'%wdm'), lo + t, hi + t))
    print('info damage (weapon kind 0):', ' | '.join(out))


def item_maker(e):
    """574DA, the item maker's pick list of the positive types (180A7A):
    "Low damage vs" (14h, in the other list) is kept for weapons, but "Cast
    when strikes" (2) and "Potent vs" (4) - read only from the block of a
    weapon that strikes (2E2CF, 2E55C) - are offered on any item."""
    item, work = 0x306000, 0x310000
    e.stub(0x7d3ca, lambda m: m.set_reg('eax', 0))
    out = []
    for label, group in (('armour', 2), ('weapon', 3), ('ring', 0x19)):
        for names, first in ((0x180a7a, 0), (0x180b0a, 0xf)):
            e.write(item, bytes(0x80))
            e.w16(item + 0x20, group)
            e.w32(0x199908, item)
            e.w32(0x195c44, work)
            e.write(0x199868, bytes([0xff]) * 0x78)
            e.write(0x190ce4, bytes([0xff]) * 10)
            e.call(0x574da, eax=names, edx=first)
            kinds = []
            while e.u32(0x190ee4 + 4 * len(kinds)):
                kinds.append('%x' % (first + e.u8(work + 0xfa00 + len(kinds))))
            out.append('%s: %s' % (label, ' '.join(kinds)))
    print('item maker:', ' | '.join(out), '(2 and 4 should be the weapon\'s only, as 14 is)')


def text_at(e, a):
    b = e.read(a, 80)
    return b[:b.index(0)].decode('latin1')


# a region's people (type 0Fh, region 17) with a family of theirs: spec of
# harness/factree.py, type.region.name.parent.rep.power.id.seed
PEOPLE = 'f.11.1.ffff.0.32.1ff.0'


def court(e, step, plea, defence, fine, days, gold=1000):
    """The court from step `step` until it ends or 40 steps: the player
    comes with 1 of 100 health and a crime that cost 40 (half of it, 20, in
    [196B08]); what of it is undone."""
    import factree
    calls = []
    factree.build(e, PEOPLE)
    e.record(0x3f09f, 'msg', calls, regs=('eax',))
    e.record(0x9a744, 'out', calls, regs=('edx',), ret=lambda: 1)
    e.record(0x217e7, 'prison', calls, regs=('eax',))
    ended = []

    def end(m):
        ended.append(1)
        m.w8(0x196274, 0)
        m.set_reg('eax', 0)
    e.stub(0x21680, end)
    favour = []

    def event(m):
        d = m.reg('edx')
        favour.append(d - (1 << 32) if d >> 31 else d)
        m.set_reg('eax', 0)
    e.stub(0x1b470, event)
    e.stub(0x7d6ae, lambda m: m.set_reg('eax', m.reg('eax')))     # the dice: lowest
    p, scr, img = 0x300000, 0x310000, 0x330000
    b = bytearray(SIZE)
    for off, v in ((0x7c, 1), (0x7e, 100), (0x20, 50), (0x28, 50), (0x2a, 50), (0xa3, 50)):
        b[off:off + 2] = v.to_bytes(2, 'little')
    b[0x85:0x89] = gold.to_bytes(4, 'little')
    e.write(p, bytes(b))
    e.write(scr, bytes(64000))
    e.write(img, bytes(64000))
    obj = 0x340000
    e.write(obj, bytes(0x400))
    e.w32(0x195aa0, obj)
    e.w32(PLAYER, p)
    e.w32(0x143550, scr)
    e.w32(0x195be8, img)
    e.w8(0x196274, 0x15)
    e.w8(0x190d18, step)
    e.w8(0x196271, plea)
    e.w8(0x190d16, defence)
    e.w32(0x190cac, fine)
    e.w16(0x190dc8, days)
    e.w32(0x196b08, 20)
    e.w8(0x196268, 0x11)
    e.w16(0x18f08e + 0x11 * 0x50, 0xffd8)       # -40
    for _ in range(40):
        if ended:
            break
        e.call(0x2118b, budget=5_000_000)
    rep = e.u16(0x18f08e + 0x11 * 0x50)
    return e.u16(p + 0x7c), rep - 0x10000 if rep >> 15 else rep, favour


COURTS = (('a fine alone, paid', (1, 1, 2, 80, 0)), ('acquitted', (8, 1, 2, 80, 6)),
          ('banished', (1, 1, 0, 80, 6)), ('guilty, fine and prison', (1, 1, 2, 80, 6)),
          ('guilty, too poor', (1, 1, 2, 800, 6, 10)), ('found guilty', (2, 0, 2, 0, 6)))


def court_ways(e):
    """2118B to its end by each way: the health left, the legal reputation
    (from -40; half of the 40 lost comes back, less one) and what 21603
    tells the region's people (1B470; the crime took 20 from them)."""
    out = []
    for label, case in COURTS:
        hp, rep, favour = court(emu.Emu(sys.argv[1]), *case)
        out.append('%s: health %d, legal %d, people %s' % (label, hp, rep, favour))
    print('court:', ' | '.join(out), '(should be health 100, legal -21, people [9] each; banished: nothing back)')


def endurance(e):
    """71606, an hour's rest: of 100 maximum health with Medical 0, 6 and
    (endurance - 50) / 10."""
    p = 0x300000
    e.stub(0x3d01c, lambda m: None)
    e.stub(0x7242f, lambda m: None)
    out = []
    for end in (10, 35, 41, 45, 49, 50, 60):
        b = bytearray(SIZE)
        b[0x47 + 0x7c:0x47 + 0x80] = (10).to_bytes(2, 'little') + (100).to_bytes(2, 'little')
        b[0x47 + 0x28] = end
        e.write(p, bytes(b))
        e.w32(PLAYER, p + 0x47)
        e.call(0x71606, eax=p)
        out.append('%d: %d' % (end, e.u16(p + 0x47 + 0x7c) - 10))
    print('an hour of rest by endurance:', ' | '.join(out), '(should be 2, 4, 5, 5, 5, 6, 7)')


def greeting(e):
    """18BDC, what the player's guilds count for with a person's faction:
    one member's guild whose enemy that faction is, from three standings
    [1966AC]."""
    import factree
    factree.build(e, '2.ff.1.ffff.0.32.29.0;2.ff.2.ffff.0.32.2a.0')
    mine, them = factree.BASE, factree.BASE + factree.SIZE
    e.w32(mine + 0x44, them)
    obj, card = 0x300000, 0x301000
    e.write(obj, bytes(0x400))
    e.write(card, bytes(0x100))
    e.w8(card, 0xa)
    e.w16(card + 0x4a, 0x29)
    e.w32(obj + 0x3f, card)
    e.w32(0x195aa0, obj)
    out = []
    for before in (-50, 0, 50):
        e.w16(0x1966ac, before & 0xffff)
        kind = e.call(0x18bdc, eax=0x2a) & 0xff
        now = e.u16(0x1966ac)
        out.append('%d: %d (relation %d)' % (before, now - 0x10000 if now >> 15 else now, kind))
    print('an enemy guild\'s member, standing before and after:', ' | '.join(out), '(should be -70, -20, 30)')


def lock_hint(e):
    """138E4, a look at a lock, beside the chance 1345E picks it with (a
    door inside): skill + 5 * (level - lock), 5..95."""
    p = 0x300000
    said = []

    def say(m):
        said.append(text_at(m, m.reg('eax')))
    e.stub(0x7cb4f, say)
    e.write(p, bytes(SIZE))
    e.w32(PLAYER, p)
    out = []
    for skill, level, lock in ((30, 1, 10), (30, 20, 10), (100, 1, 1), (100, 10, 1), (30, 1, 20)):
        e.w16(p + 0xeb, skill)
        e.w8(p + 0x81, level)
        e.call(0x138e4, eax=lock)
        out.append('skill %d, level %d, lock %d (chance %s): %s' % (
            skill, level, lock, 'none' if lock > 19 else max(5, min(95, skill + 5 * (level - lock))), said[-1]))
    print('lock hints:', ' | '.join(out))


def armour_cap(e):
    """792C1's end: the seven armour values, those above 50 set to 60 (a
    tier with no equipment, 3; a level 1 player: no poison)."""
    p, c = 0x300000, 0x301000
    e.write(p, bytes(SIZE))
    e.w8(p + 0x81, 1)
    e.w32(PLAYER, p)
    e.write(c, bytes(SIZE))
    e.write(c + 0x47 + 0x44, bytes([20, 50, 51, 55, 60, 65, 100]))
    e.call(0x792c1, eax=c, edx=c + 0x47, ebx=3)
    print('enemy armour 20 50 51 55 60 65 100:', list(e.read(c + 0x47 + 0x44, 7)),
          '(should be [20, 50, 51, 55, 60, 60, 60])')


def province(e):
    """48160 (%lp) and 46754: the province by [196267], which nothing in
    FALL.EXE writes; and the regions' races at 1841E3."""
    out = []
    for region in (17, 1):
        e.w8(0x196268, region)
        out.append('region %d (race %d): %s, not %s' % (
            region, e.u8(0x1841e3 + region), text_at(e, e.call(0x48160)), text_at(e, e.call(0x46754))))
    print('the province:', ' | '.join(out), '(region 1 should be Hammerfell, not High Rock)')


def vampire_clan(e):
    """31B8A, a quest's person of faction type 6: the faction 1961A picks
    for it, over 60 seeds, in a region whose family's clan is 97h."""
    import factree
    spec = ['7.11.1.ffff.0.32.c9.0'] + ['6.ff.2.ffff.0.32.%x.0' % i for i in range(0x96, 0x9f)]
    factree.build(e, ';'.join(spec))
    e.w16(factree.BASE + 0x23, 0x97)
    e.w8(0x196268, 0x11)

    class Stop(Exception):
        pass

    def asked(m):
        m.kind = m.reg('eax') & 0xff
        raise Stop()
    rec = 0x300000
    e.write(rec, bytes(0x20))
    e.w16(rec + 4, 0xfffe)
    e.w16(rec + 6, 6)
    e.stub(0x1961a, asked)
    try:
        e.call(0x31b8a, eax=rec)
    except Stop:
        pass
    f = emu.Emu(sys.argv[1])
    factree.build(f, ';'.join(spec))
    clans = set()
    for seed in range(60):
        f.w32(emu.RAND_SEED, seed * 7919 + 1)
        clans.add(f.u16(f.call(0x1961a, eax=6) + 0x21))
    print('a quest\'s vampire: 1961A asked for type %s, gives %s (should be 97, the region\'s)'
          % (getattr(e, 'kind', None), ' '.join('%x' % c for c in sorted(clans))))


def regional_news(e):
    """1D54B, may a rumour be told (not on a notice board): a crime wave's
    (event 0Bh) and a war's (0) of region 5."""
    r = 0x300000
    out = []
    for label, event, flags in (('crime wave', 0xb, 8), ('war', 0, 8)):
        for region in (5, 17):
            e.write(r, bytes(0x40))
            e.w32(r + 4, event)
            e.w8(r + 8, 5)
            e.w8(r + 9, flags)
            e.w8(0x196268, region)
            out.append('%s of region 5, in %d: %d' % (label, region, e.call(0x1d54b, eax=r, edx=0, ebx=0, ecx=50) & 0xff))
    print('rumours told:', ' | '.join(out), '(in 17 should be 0)')


def shared_ties(e):
    """1AEF9, how much two factions agree: with three allies and two
    enemies in common, and with none, the counter [195B84] left at 0 and 7."""
    import factree
    factree.build(e, ';'.join('7.%x.1.ffff.0.32.%x.0' % (i, 0x100 + i) for i in range(8)))
    n = [factree.BASE + factree.SIZE * i for i in range(8)]
    out = []
    for label, ties in (('five in common', True), ('none', False)):
        for left in (0, 7):
            for f in n[:2]:
                for i in range(3):
                    e.w32(f + 0x38 + 4 * i, n[2 + i] if ties else 0)
                    e.w32(f + 0x44 + 4 * i, n[5 + i] if ties and i < 2 else 0)
            e.w32(0x195b84, left)
            out.append('%s, counter %d: %d' % (label, left, e.call(0x1aef9, eax=n[0], edx=n[1])))
    print('agreement:', ' | '.join(out), '(should be 5, 5, 0, 0)')


def map_mark(e):
    """306FE, quest actions 13h/14h: mark the place's location on the map,
    found by counting the region's dungeons up to its word +1Bh. The action
    may name a person in a town, whose word is the town's number. In region 1 with
    its real table: a number it has, then 18Fh (quest M0B30Y08's) - and
    whether leaving the region (86314, which frees the table) goes through."""
    from regionworld import RegionWorld
    out = []
    for n in (0, 0x18f):
        rw = RegionWorld(sys.argv[1], os.path.dirname(sys.argv[1]), 1)
        e = rw.e
        table, count = e.u32(0x196a9c), e.u32(0x196a28)
        a, place = 0x300000, 0x300100
        e.write(a, bytes(0x200))
        e.w32(a + 0x20, place)
        e.w16(place + 0x1b, n)
        end = table + 0x11 * count
        was = e.read(table, 0x11 * count + 0x20)
        e.call(0x306fe, eax=a, edx=a, ebx=1)
        now = e.read(table, 0x11 * count + 0x20)
        at = [i for i in range(len(was)) if was[i] != now[i]]
        try:
            e.call(0x86314)
            left = 'the region is left'
        except (emu.Fault, emu.Hang, emu.GameExit) as x:
            left = 'leaving the region stops the game (%s)' % type(x).__name__
        out.append('number %x: %s, %s' % (n, 'record %d of %d' % (at[0] // 0x11, count) if at and at[0] < end - table
                                          else 'a byte %d past the table' % (at[0] - (end - table)) if at else 'no change', left))
    print('marked on the map:', ' | '.join(out), '(should mark nothing past the table)')


def place_nowhere(e):
    """31B8A, a quest's place in another town: a kind of building no town
    has (17h), and an ordinary one (0Fh, a tavern), in region 17 with its
    real towns: how many towns 87E68 draws, stopped at 300."""
    import bound
    from regionworld import RegionWorld
    out = []
    for kind in (0xf, 0x17):
        rw = RegionWorld(sys.argv[1], os.path.dirname(sys.argv[1]), 17)
        e = rw.e
        draws = [0]
        e.uc.hook_add(4, lambda uc, a, s, _: draws.__setitem__(0, draws[0] + 1), begin=0x87e68, end=0x87e68)
        bound.count(e, 0x87e68, 300)
        e.w32(0x195c44, 0x372000)
        rec = 0x300000
        e.write(rec, bytes(0x100))
        e.w32(rec + 0x40 + 0x34, 0)
        e.w16(rec + 2, 1)
        e.w16(rec + 4, kind)
        e.w32(0x195d00, 0)
        e.w32(0x199764, rec + 0x40)
        e.w32(emu.RAND_SEED, 77)
        try:
            r = 'found (%d)' % e.call(0x31b8a, eax=rec)
        except emu.Bound:
            r = 'still drawing'
        except emu.Fault:
            r = 'placed, then the quest-less case faults'
        out.append('kind %x: %d towns drawn, %s, +04 now %x' % (kind, min(draws[0], 300), r, e.u16(rec + 4)))
    print('a quest\'s place:', ' | '.join(out), '(+04 should be fffa after 50)')


CHECKS = {'dodging': dodging, 'group_bonus': group_bonus, 'expertise': expertise, 'magery': magery,
          'plea': plea, 'sentence': sentence, 'holiday': holiday,
          'guild_byte': guild_byte, 'date_suffix': date_suffix, 'reflexes': reflexes,
          'magic_immunity': magic_immunity, 'restart_items': restart_items,
          'disease_save': disease_save, 'cancel_refund': cancel_refund,
          'forbidden_h2h': forbidden_h2h, 'open_door': open_door, 'lycan_recast': lycan_recast,
          'shortcut_thumb': shortcut_thumb, 'drop_gold': drop_gold,
          'skills_over_100': skills_over_100, 'lycan_vampire': lycan_vampire, 'immunities': immunities,
          'info_figures': info_figures, 'item_maker': item_maker, 'court_ways': court_ways, 'endurance': endurance,
          'greeting': greeting, 'lock_hint': lock_hint, 'armour_cap': armour_cap, 'province': province,
          'vampire_clan': vampire_clan, 'regional_news': regional_news, 'shared_ties': shared_ties,
          'map_mark': map_mark, 'place_nowhere': place_nowhere}


def main():
    # each check on its own machine: their stubs stay apart
    for name in sys.argv[2:] or CHECKS:
        CHECKS[name](emu.Emu(sys.argv[1]))


if __name__ == '__main__':
    main()
