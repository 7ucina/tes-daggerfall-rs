# fin-A: the three ported routines answered by default

Audit-6's item 1 (docs/rounds/audit-6.md, "Remaining").

## What changed

- **7D068** (`input::key_pressed`): the talk screen's
  `TalkHooks::pressed` for `Screens` (src/engine.rs) runs the port
  instead of answering by address. Reached by 17348
  (`converse::click_list`), turns block 21.
- **8CA9A / 8CCC8** (`picklist::setup` / `add`): engineservices'
  `ServiceHooks` for `By` routes them to picklist.rs, as engineui.rs
  does for its callers (22 / 3 arguments); its `PickHooks::blit` is
  engineui's (144E84).
- **6FDBE's port** (`guildsvc::spells_offered`) passes 8CA9A the 22
  arguments the original pushes (6FDF4..6FE71: EAX 1A9AB8h, EDX 1Bh,
  EBX 1Eh, ECX 6Fh, then 83h 90h 1Dh 8 Fh 90h 96h 8 Fh 90h 2Dh 9 68h,
  92h 92h F4h 72h, 0 undrawn). gen_guildsvc now records 8CA9A's four
  registers and 18 stack words (and pops its `ret 48h`); regenerated,
  only the 98 `8ca9a` call lines changed (checked by stripping the new
  arguments: byte-identical to the old file).

## Tests

- `engine_routes::fina_talk_key_edge_runs`: enter's first edge picks
  row 0's subject and latches; held on, no edge.
- `engine_routes::fina_spell_list_runs`: 6FDBE with a spellbook sets up
  the list (window, words, colours, undrawn) and every entry is the
  name of the spell its order notes at [195C44] + 20000.
- tests/guildsvc.rs compares the 22 arguments with the original's.

## Mutation check

| File | Mutants | Caught | Missed |
|---|---|---|---|
| src/engineservices.rs (engine_routes, guildsvc) | 5 | 4 | 1, equivalent |
| src/guildsvc.rs (engine_routes, guildsvc) | 3 | 3 | 0 |
| src/engine.rs (engine_routes) | 1 | 1 | 0 |

Caught: either route renamed away (`0x8_CA9A_0`, `0x8_CCC8_0`), the
register words swapped, the list address off by one in 8CCC8, the
window's height, the drawn byte, a colour, and 7D068 answering 0.

Equivalent: the `drawn` byte forced to 0 in engineservices' 8CA9A arm.
The only caller through these hooks is 6FDBE, which pushes 0. For the
same reason `By`'s `PickHooks::blit` is never reached here (an undrawn
list draws nothing). It matches engineui's.
