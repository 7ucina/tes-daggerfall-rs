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
- `src/engine.rs` route: dropping the cast and passing the spell as the
  target are both caught.

## Left

- Aimed spells (kinds 2-4) fire as missiles. Their flight in the Engine
  goes through XnGine's movement and line of sight (23C72, 219B8, C2000),
  which are still defaults there; no Engine test covers an aimed spell or
  a held touch spell let go on a creature.
- Recasting the last spell (5B24C, reached from input.rs) is not covered
  by an Engine test.
