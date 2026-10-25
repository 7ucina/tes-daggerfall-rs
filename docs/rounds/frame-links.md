# The frame's links callees for real

Before: frame.rs's links adapter (`Links`) answered the five ported link
callees by address - the door 99922, damage 2E914, the diseases 65A8C and
65937, the effect's applier 89035 - because gen_frame stubbed them.

Now: `Links` keeps only `call`, so LinkHooks' defaults run them for real
from the frame (attack::set_moving, damage::apply_damage,
disease::catch_special / catch_disease, effect's damage applier); what they
call that isn't ported comes back to the frame's hooks by address through
linkframe.rs's `Via`.

## Generator (harness/gen_frame.py)

- The five run for real when the links call them: an entry hook at each
  (call sites 64FE6/65017/65054/65091 → 99922, 6511F → 2E914,
  651B9 → 65A8C, 651FB → 65937, 654D4 → 89035 from 6546F) marks "inside",
  a code hook at the call's return clears it, and every frame resets it.
- Inside, the stubs follow `Via` as gen_linkframe.py does: its by-address
  callees (`VIA`, with the argument counts the port passes) are logged and
  answered; the frame's stubs of 40AFD, 40FC1 and 2F3FA (run for real by
  the port, DamageHooks' defaults) pass; outside, every stub is unchanged.
- PART 2's second aim block (own stream seed×1000+13, 80 cases after the
  creature block, on the monster session; lines start with `monster`):
  one link of a kind whose callee is ported (doors 10h/12h..14h, damage
  15h, effects 16h..19h, curses 1Ah, diseases 1Bh), the traps' countdown,
  the class's immunity bits (a class record at the player's +280h), the
  diseases' saving-throw modifiers, the player's resistances and
  absorbing pool at its edge, a guard about (40AFD; 99922's alert walks
  the same list), the door's flags, lock word and area kind, creatures
  hearing (6328F answers). `FRAME_LINKSTATS=1` prints entries per callee:
  2E914 11, 65937 8, 65A8C 10, 89035 15, 99922 8. Results: 40 ok, 38
  faults (records past memory, faults inside the callees), 2 exits.

Vectors: frame2.txt's first 870 lines byte-identical (+80); frame.txt 4
lines of PART 1's links block changed (its doors and a 1Bh disease now
run for real instead of the queued answers - the queue is still drawn);
mainloop.txt identical. gen_frame2 21.9 s alone.

## Mutations (tools/mutate.py, tests/frame alone)

- frame.rs: the adapter answering each callee by address again (the old
  behaviour) - 5/5 caught.
- linkframe.rs defaults and Via: closing ^1, amount +1, kind ^1, which +1,
  the applier's target, 1B470's delta - 6/6 caught. Two misses, both
  unreachable through the links (also missed by tests/linkframe):
  - HitHooks::disease's argument count (65937 from a hit): only
    damage::monster_hit calls it, and none of the five reaches it (Via
    implements HitHooks for the trait bound only).
  - hurt_effect's argument (2F490): apply_damage calls it only for a
    target other than the player, and every link's target is the player.
- disease.rs on the reached paths: the record's flags word, +1Dh, both
  immunity bits - 4/4 caught.

## Left

- gen_linkframe and tests/linkframe still miss the same two Via mutants
  (unreachable from 6480F); a monster_hit or non-player damage caller
  would be the place to check them.
