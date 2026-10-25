"""Stubs for the callees of the ported damage routines (2E914 apply
damage, 2ECBE death, 2E2CF strike enchantments, 2FC03 strike-back), as
gen_death.py records them - for generators of routines that now reach
real damage (blow, enchantment bonus, the disease tick). The tests'
`damage_hooks!` (tests/common) logs the same lines.

`answers` holds the scripted results ('guards', 'infected'); the region's
faction 191DA runs for real (politics.rs)."""
from fill import fnv


def install(e, calls, answers, skip=()):
    """Stub everything but the addresses in `skip` (a caller's own stub)."""
    def rec(addr, tag, regs, key=None):
        if addr in skip:
            return
        e.record(addr, tag, calls, regs=regs, ret=(lambda: answers[key]) if key else None)

    rec(0x1b470, 'fevent', ('eax', 'edx'))
    rec(0x3f09f, 'msgid', ('eax', 'edx'))
    rec(0x2f490, 'hurt', ('eax', 'edx', 'ebx'))
    rec(0x797e2, 'transform', ('eax', 'edx'))
    # the quest events 4BBD8 run; their quest messages:
    rec(0x3edf4, 'qmsg', ('eax', 'edx', 'ebx'))
    rec(0x7de23, 'qtext', ('eax',))
    rec(0x69938, 'sound', ('eax', 'edx', 'ebx'))
    rec(0x7cba1, 'msg', ('eax',))
    rec(0x96f95, 'break', ('eax',))
    rec(0x67270, 'infected', (), 'infected')
    rec(0x5a9f8, 'cast', ('eax', 'edx'))
    rec(0x5aae4, 'effect', ('eax', 'edx', 'ebx'))

    def loot(m):
        calls.append('loot %x %x %08x %x' % (m.reg('eax'), m.reg('edx'), fnv(m.read(m.reg('ebx'), 0x1c)),
                                             m.reg('ecx')))
    if 0x2257c not in skip:
        e.stub(0x2257c, loot)
    # 40AFD, 40FC1 and 2F3FA run for real; the court 40FC1 opens and the
    # hurt flash's XnGine call (logged with the view row it set):
    rec(0x20c87, 'case', ('eax',))

    def flash(m):
        calls.append('cd53c %x' % m.u16(0x14294c))
    if 0xcd53c not in skip:
        e.stub(0xcd53c, flash)
