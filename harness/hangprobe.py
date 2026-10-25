"""Why did a case hang? A development aid (HANGPROBE=1), never part of a
vector: on a spent budget, Emu.call (and the generators that run
emu_start themselves) call probe(), which classifies the hang and writes
one line to stderr, then puts guest memory and registers back as they
were at the hang, so the generator carries on as without it.

  loop     an exact repeat proves an endless loop: at the loop's head
           (the most visited block) the registers equal an earlier
           visit's, and no write in between changed a byte - the run
           from there is the same forever. 'stub' notes a stub inside
           the cycle (a stub's queued answers could differ next time).
  budget   the run returned or faulted within LONG more instructions:
           a finite run over the budget (n = chunks of 50M it needed).
  open     neither within the windows: no proof either way.

Printed: 'HANGPROBE <tag> <kind> head=<addr> period=<visits> ...'."""
import os
import sys
from collections import Counter

from unicorn import UC_HOOK_BLOCK, UC_HOOK_CODE, UC_HOOK_MEM_WRITE, UcError
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX,
                               UC_X86_REG_EDI, UC_X86_REG_EDX, UC_X86_REG_EFLAGS, UC_X86_REG_EIP,
                               UC_X86_REG_ESI, UC_X86_REG_ESP)

ON = bool(os.environ.get('HANGPROBE'))


class _Lines:
    """stdout that counts its lines, so a probe line names the vector line
    (0-based) the generator is about to print."""
    def __init__(self, f):
        self.f, self.n = f, 0

    def write(self, s):
        self.n += s.count('\n')
        return self.f.write(s)

    def __getattr__(self, k):
        return getattr(self.f, k)


if ON and not isinstance(sys.stdout, _Lines):
    sys.stdout = _Lines(sys.stdout)


def line():
    return sys.stdout.n if isinstance(sys.stdout, _Lines) else -1
REGS = (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI,
        UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP, UC_X86_REG_EFLAGS, UC_X86_REG_EIP)
SCAN = 2_000_000      # instructions to find the loop's head
WINDOW = 20_000_000   # instructions to look for an exact repeat
LONG = 20             # chunks of 50M for the 'budget' check


def _run(e, start, end, count):
    """emu_start; returns 'end', 'fault' or None (budget spent)."""
    e.fault = None
    e.exited = None
    try:
        e.uc.emu_start(start, end, count=count)
    except UcError:
        return 'fault'
    except BaseException as x:   # a stub's GameExit etc.
        return type(x).__name__
    if e.exited is not None:
        return 'exit'
    return 'end' if e.uc.reg_read(UC_X86_REG_EIP) == end else None


def probe(e, end, tag=''):
    """Classify the hang at the current EIP (end: the address the run was
    to return to). Restores memory and registers afterwards."""
    uc = e.uc
    saved = bytes(e.ram)
    regs = [uc.reg_read(r) for r in REGS]
    try:
        print('HANGPROBE line=%d %s %s' % (line(), tag, _classify(e, end)), file=sys.stderr, flush=True)
    finally:
        e.ram[:] = saved
        for r, v in zip(REGS, regs):
            uc.reg_write(r, v)
        uc.ctl_flush_tb()


def _classify(e, end):
    uc = e.uc
    blocks = Counter()
    h = uc.hook_add(UC_HOOK_BLOCK, lambda uc, a, s, _: blocks.update((a,)))
    uc.ctl_flush_tb()
    r = _run(e, uc.reg_read(UC_X86_REG_EIP), end, SCAN)
    uc.hook_del(h)
    if r is not None:
        return 'budget n=0 (%s within %d)' % (r, SCAN)
    head = blocks.most_common(1)[0][0]
    stubbed = sorted(a for a in blocks if a in e.hooks)
    state = {'changed': False, 'seen': set(), 'visits': 0, 'proof': None}

    def wr(uc, access, a, size, value, _):
        if not state['changed'] and 0 <= a and a + size <= len(e.ram):
            if bytes(e.ram[a:a + size]) != (value & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'):
                state['changed'] = True

    def at_head(uc, a, size, _):
        state['visits'] += 1
        if state['changed']:
            state['seen'].clear()
            state['changed'] = False
        t = tuple(uc.reg_read(x) for x in REGS[:9])
        if t in state['seen']:
            state['proof'] = len(state['seen'])
            uc.emu_stop()
        elif len(state['seen']) < 2_000_000:
            state['seen'].add(t)

    h1 = uc.hook_add(UC_HOOK_MEM_WRITE, wr)
    h2 = uc.hook_add(UC_HOOK_CODE, at_head, begin=head, end=head)
    uc.ctl_flush_tb()
    r = _run(e, uc.reg_read(UC_X86_REG_EIP), end, WINDOW)
    uc.hook_del(h1)
    uc.hook_del(h2)
    uc.ctl_flush_tb()
    if state['proof'] is not None:
        return 'loop head=%x period=%d stubs=%s' % (head, state['proof'], ','.join('%x' % a for a in stubbed) or '-')
    if r is not None:
        return 'budget n=0 (%s within %d)' % (r, SCAN + WINDOW)
    for n in range(1, LONG + 1):
        r = _run(e, uc.reg_read(UC_X86_REG_EIP), end, 50_000_000)
        if r is not None:
            return 'budget n=%d (%s) head=%x' % (n, r, head)
    return 'open head=%x visits=%d stubs=%s' % (head, state['visits'], ','.join('%x' % a for a in stubbed) or '-')
