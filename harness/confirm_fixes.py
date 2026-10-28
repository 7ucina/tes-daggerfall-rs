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


CHECKS = {'dodging': dodging, 'group_bonus': group_bonus, 'expertise': expertise, 'magery': magery,
          'plea': plea, 'sentence': sentence, 'holiday': holiday,
          'guild_byte': guild_byte, 'date_suffix': date_suffix}


def main():
    # each check on its own machine: their stubs stay apart
    for name in sys.argv[2:] or CHECKS:
        CHECKS[name](emu.Emu(sys.argv[1]))


if __name__ == '__main__':
    main()
