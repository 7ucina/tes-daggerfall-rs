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


def count(e, addr, limit, reset_at=None):
    """reset_at: an address (the call that starts the loop) that restarts
    the count, when the port counts per call."""
    n = [0]
    if reset_at is not None:
        e.uc.hook_add(UC_HOOK_CODE, lambda uc, a, s, _: n.__setitem__(0, 0), begin=reset_at, end=reset_at)

    def hit(uc, a, size, _):
        n[0] += 1
        if n[0] > limit:
            e.bounded = '%x' % addr
            uc.emu_stop()

    e.uc.hook_add(UC_HOOK_CODE, hit, begin=addr, end=addr)
    e.bound_resets.append(lambda: n.__setitem__(0, 0))


def text(e):
    """The text routines' bounds, for every generator that runs them
    (the port's text.rs stops there):
    - 3D412's first scan (its variants, to FEh) runs a 16-bit index over
      the record: with no FEh in the 64K bytes around it, it goes round
      for ever. The port gives up when the index comes round to 0 again:
      3D5F9 with the index word [EBP-10h] repeating, a fresh set per scan.
    - The expander (4633F) copies a symbol's name (and after a backquote
      its second part) into a 400h-byte frame buffer at EBP-440h until
      '_' or '`'; its index is 16 bits wide, so past 400h bytes the copy
      writes over the source pointer at EBP-40h and runs wild. The port
      gives up at a 401st byte that is no terminator (text.rs FRAME):
      the store paths 4641D/46480 with the index at 400h - all the
      original wrote is that stack buffer, which no generator compares.
      (A terminator right after 400h bytes ends the copy normally.)
    - The expander's own nesting: a record naming itself again (%n with
      [195F5C] naming a record holding %n) nests 4633F without end; the
      port gives up entering the 33rd level (text.rs EXPAND_DEPTH)."""
    revisit(e, 0x3d5f9, lambda e: e.u16(e.reg('ebp') - 0x10), reset_at=0x3d5eb)
    # the expander's nesting (text.rs EXPAND_DEPTH): a record that names
    # itself again nests 4633F without end; stop at the entry with 32
    # levels active, before the original's stack leaves its own region
    install(e, 0x4633f, 32)

    def frame_full(uc, a, size, _):
        if e.u32(e.reg('ebp') - 0x20) >= 0x400:
            e.bounded = '%x' % a
            uc.emu_stop()

    for head in (0x4641d, 0x46480):
        e.uc.hook_add(UC_HOOK_CODE, frame_full, begin=head, end=head)
