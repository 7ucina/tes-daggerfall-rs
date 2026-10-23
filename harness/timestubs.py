"""Time passing's callees as gen_time.py stubs them, for generators whose
routines pass time (4AB2F / 4AC01) and now let the original's time code
run: each call is logged as "addr regs..." (hex) into the given list,
and the tests' TimeHooks::call (common::time_call) logs the same. The
log can grow long (every minute runs a dozen of these), so generators
put its length and digest (time_digest) in the line, as gen_time does;
a TimeLog keeps only those two, hashed natively as the stubs fire.

4C274 (a quest file pick) answers none. The climate's terrain kind 1FFF1,
a blessing ending 70A8E and the world update's rumours (1CF3E, 1D113,
1D176, 1D8AD: RUMOR.DAT) run for real (time.rs calls the ports; install's
`rumours` keeps them stubs for sessions without the game's files); the
rumour text's unported callees (2CE9E quest symbols, 342E3 a building's
keeper) answer 0, and the fatal box 50069 is logged and ends the run
unless an error is already being reported (emu.fatal_box)."""
from fill import fnv
from stubhook import DigestLog as TimeLog  # noqa: F401  (a log kept as its digest)

# callee -> registers it takes (as the port passes them)
STUBS = {0x8a9a3: ('eax', 'edx'), 0x278e4: (), 0x28940: (), 0x9d986: ('eax',),
         0x5a72f: ('eax',), 0x7cba1: ('eax',), 0x3ec2a: ('eax', 'edx'), 0x58e15: ('eax', 'edx'), 0x728d2: (),
         0x72360: (), 0x34f3f: (), 0x4b9a1: (), 0x4bae2: (), 0x4ba0f: (),
         0x26565: ('eax', 'edx'), 0x676a4: (), 0x8b3ea: (),
         0x2ce9e: ('eax', 'edx', 'ebx'), 0x342e3: ('eax',)}


def install(e, log, skip=(), rumours=True):
    """Stub time's callees (but those in `skip`, which the generator
    stubs its own way) logging into `log`. `rumours`: stub the world
    update's rumour routines too (a session without the game's files;
    the test's TimeHooks::real_rumours answers false)."""
    def stub(addr, regs):
        e.log_stub(addr, log, regs)

    for a, regs in STUBS.items():
        if a not in skip:
            stub(a, regs)

    def pick(m):
        """4C274 (ret 4): the level is its stack argument."""
        log.append('4c274 %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'),
                                             m.stack_arg(0)))
        m.set_reg('eax', 0)
        m.pop_args = 4

    if rumours:
        for a in (0x1d113, 0x1d176, 0x1d8ad):
            stub(a, ())

        def rumour(m):
            """1CF3E (ret 4): the text id is its stack argument."""
            log.append('1cf3e %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'),
                                                 m.stack_arg(0)))
            m.pop_args = 4
        e.stub(0x1cf3e, rumour)
    if 0x50069 not in skip:
        e.fatal_box('50069', log)
    if 0x4c274 not in skip:
        e.stub(0x4c274, pick)


def time_digest(log):
    """The log's length and digest, as one field 'count:digest' (a list
    or a TimeLog)."""
    if isinstance(log, TimeLog):
        return '%d:%08x' % log.digest()
    return '%d:%08x' % (len(log), fnv('\n'.join(log).encode()))
