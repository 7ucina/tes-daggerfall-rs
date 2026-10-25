"""Bounded loops: stop the original where the port gives up.

Some of the original's loops never end on some inputs (kept bugs: an
endless recursion, a walk round a cycle). The port bounds them and gives
None at a definite point - so the generator stops the original at the
same point, and the line compares state and calls like a fault line
(outcome `bound`; see HARNESS.md) instead of a result-only `hang`.

install(e, addr, limit) hooks the instruction `addr` the port's bound
stands before: the run stops when `addr` is reached with `limit` earlier
visits still active on the stack (nesting by ESP: a visit at the same or
a shallower ESP has returned from the earlier ones), i.e. at the port's
depth `limit`. revisit(e, addr, key) stops at `addr` the first time
key(e) gives a value it gave before in this run (a walk round a cycle,
which the port detects the same way). count(e, addr, limit) stops at
`addr`'s limit+1-th visit in the run (a loop that draws for ever without
an exact repeat: Machine::count_bound). Emu.call then raises
emu.Bound."""
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_ESP


def install(e, addr, limit):
    active = []

    def hit(uc, a, size, _):
        esp = uc.reg_read(UC_X86_REG_ESP)
        while active and active[-1] <= esp:
            active.pop()
        if len(active) >= limit:
            e.bounded = '%x' % addr
            uc.emu_stop()
            return
        active.append(esp)

    def reset():
        active.clear()

    e.uc.hook_add(UC_HOOK_CODE, hit, begin=addr, end=addr)
    e.bound_resets.append(reset)


def revisit(e, addr, key, reset_at=None):
    """reset_at: an address (the routine's entry) that starts a fresh set,
    when the port's set belongs to one call of the routine."""
    seen = set()
    if reset_at is not None:
        e.uc.hook_add(UC_HOOK_CODE, lambda uc, a, s, _: seen.clear(), begin=reset_at, end=reset_at)

    def hit(uc, a, size, _):
        k = key(e)
        if k in seen:
            e.bounded = '%x' % addr
            uc.emu_stop()
            return
        seen.add(k)

    e.uc.hook_add(UC_HOOK_CODE, hit, begin=addr, end=addr)
    e.bound_resets.append(seen.clear)


def count(e, addr, limit):
    n = [0]

    def hit(uc, a, size, _):
        n[0] += 1
        if n[0] > limit:
            e.bounded = '%x' % addr
            uc.emu_stop()

    e.uc.hook_add(UC_HOOK_CODE, hit, begin=addr, end=addr)
    e.bound_resets.append(lambda: n.__setitem__(0, 0))
