# Casting round: spells cast for real in the Engine

## Finding

5ABE6, the cast proper, was already ported bit-exact as `effect::cast`
and is compared in `tests/effect.rs` (`gen_effect.py`'s `cast` op: real
spell records, the landing 5B408, stacking, forced casts, the shielded
player and the self-cast refusal, faults). The link frame (`linkframe.rs`)
already runs it for real. Only the Engine still answered 5ABE6 by default,
so a spell chosen in the spellbook was paid for and readied (5AE5F) but
never took effect. No new port or generator was needed.

## Done

- `src/enginecast.rs`: the spell runtime's hooks over `Defaults`. Every
  unported callee goes back to `Defaults::answer` by address, as in
  `linkframe.rs`'s `Via`: message lines and boxes are kept as text, the
  paper doll 58E15 is drawn by the port, and sound and XnGine return their
  defaults. There is no stale stack, so the landing's word is 0.
- `src/engine.rs`: `Defaults::answer` runs 5ABE6 through it, in the ported
  block. Every Engine path that reaches 5ABE6 by address now casts for
  real: the spellbook's cast (`Screens::cast`), a held spell let go on a
  creature (click.c) and queued missile hits (7D7BA).
- `tests/engine_cast.rs`:
  - Heal chosen from the book is paid for and raises health. The book
    opens on its binding, Enter picks the spell, and the book closes on
    the cast.
  - A touch spell is held ([195B48], "Press button to fire spell") and
    nothing is cast yet.
  - With no spell points, nothing is paid or cast.

## Mutants

- `src/enginecast.rs`: of 3 mutants, 1 was caught, 1 was missed and 1
  was not applied.
  - Caught: the cast replaced by nothing.
  - Missed: dropping `paper_doll`. Only a change of shape (effect type 5Ch)
    reaches it, and these tests cast none. It is not equivalent; the tests
    just never reach it.
  - Not applied: the `7CBA1` line appears twice in the file.
  - fin2-c: both `7CBA1` lines, applied with their own context, are
    caught by `engine_routes::fin2c_a_casts_messages_reach_the_message_line`
    (5ABE6 by address: effect 0Dh's note on the player through
    SpellHooks, effect 5's " just died." through DamageHooks).
    `paper_doll` is unreachable: `Casting` is built only by
    enginecast::cast (effect::cast), enginecast::tick
    (effect::tick_effects) and enginetime's 65C38 (disease::daily_tick);
    the change of shape 67027 is reached generically only from
    effect::start_ (its `Shape` wrapper), which runs from strike_cast_
    (always with damage.rs's `Eff` around the hooks, whose own
    paper_doll answers 58E15) and start_held (`RealInv`, which needs
    InvHooks - `Casting` has none), and from disease::moon and
    spellbook.rs with ScheduleHooks (`Casting` has none). The
    spellbook's own change of shape (engine.rs's `Screens`) is caught by
    `fin2c_a_change_of_shape_redraws_the_paper_doll`.
- `src/engine.rs` route: dropping the cast and passing the spell as the
  target are both caught.

## Left

- Aimed spells (kinds 2-4) fire as missiles. Their flight in the Engine
  goes through XnGine's movement and line of sight (23C72, 219B8, C2000),
  which are still defaults there; no Engine test covers an aimed spell or
  a held touch spell let go on a creature.
- Recasting the last spell (5B24C, reached from input.rs) is not covered
  by an Engine test.
