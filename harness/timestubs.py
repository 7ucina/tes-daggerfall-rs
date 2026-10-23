"""Time passing's callees as gen_time.py stubs them, for generators whose
routines pass time (4AB2F / 4AC01) and now let the original's time code
run: each call is logged as "addr regs..." (hex) into the given list,
and the tests' TimeHooks::call (common::time_call) logs the same. The
log can grow long (every minute runs a dozen of these), so generators
put its length and digest (time_digest) in the line, as gen_time does.

1FFF1 answers region 0; 4C274 (a quest file pick) answers none."""
from fill import fnv

# callee -> registers it takes (as the port passes them)
STUBS = {0x8a9a3: ('eax', 'edx'), 0x1fff1: (), 0x278e4: (), 0x28940: (), 0x9d986: ('eax',),
         0x5a72f: ('eax',), 0x7cba1: ('eax',), 0x3ec2a: ('eax', 'edx'), 0x58e15: ('eax', 'edx'), 0x728d2: (),
         0x72360: (), 0x34f3f: (), 0x4b9a1: (), 0x4bae2: (), 0x4ba0f: (), 0x70a8e: (),
         0x26565: ('eax', 'edx'), 0x676a4: (), 0x8b3ea: (),
         0x1d113: (), 0x1d176: (), 0x1d8ad: ()}


def install(e, log, skip=()):
    """Stub time's callees (but those in `skip`, which the generator
    stubs its own way) logging into `log`."""
    def stub(addr, regs):
        def fn(m):
            log.append(' '.join(['%x' % addr] + ['%x' % m.reg(x) for x in regs]))
            if addr == 0x1fff1:
                m.set_reg('eax', 0)
        e.stub(addr, fn)

    for a, regs in STUBS.items():
        if a not in skip:
            stub(a, regs)

    def rumour(m):
        """1CF3E (ret 4): the text id is its stack argument."""
        log.append('1cf3e %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'),
                                             m.stack_arg(0)))
        m.pop_args = 4

    def pick(m):
        """4C274 (ret 4): the level is its stack argument."""
        log.append('4c274 %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'),
                                             m.stack_arg(0)))
        m.set_reg('eax', 0)
        m.pop_args = 4

    if 0x1cf3e not in skip:
        e.stub(0x1cf3e, rumour)
    if 0x4c274 not in skip:
        e.stub(0x4c274, pick)


def time_digest(log):
    """The log's length and digest, as one field 'count:digest'."""
    return '%d:%08x' % (len(log), fnv('\n'.join(log).encode()))
