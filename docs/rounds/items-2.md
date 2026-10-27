# Items part 2: equip.c's and inven.c's remainder, 777B8

Scope: the routines uisupport-3.md left: equip.c's 5F1BD, 5F401,
5F50B, 5F5E7, 60100, 61398 and inven.c's 92349, 92476, 98651, 98941,
plus 77960's third placer 777B8 so 77960 runs for every kind.

## Ported (src/equipmisc.rs)

The object creation they use was already ported (8DCE3
`object::create_child`, 8EB88 `object::new_id`, 5E540 / 5E450
`itemgen`), as was 614A9 (`creature::pick_map`, now `pub(crate)`).

| Routine | What | Port |
|---|---|---|
| 5F1BD | a guild shop's stock: magic items (60430), the 1Bh/0 item, recharges | `guild_stock` |
| 5F401 | (level / 2 + 1) recharge items (1Bh/1, a quarter with an ingredient) | `recharges` |
| 61326 | a random ingredient child (re-rolled while its value is 0) | `ingredient` |
| 60100 | a container's random item (5E450 of a group at 186626) | `random_content` |
| 61398 | the map shop: (level + 1) maps holding their records | `map_stock` |
| 5F5E7 / 5F6E9 | a painting described from paint.dat's record | `describe_painting`, `pick_byte` |
| 5F50B | the painting shown | `show_painting` |
| 92349 / 92476 | the inventory's pictures loaded / freed | `load_inventory`, `free_inventory` |
| 98651 | the transport menu (a modal loop) | `transport_menu` |
| 98941 | its buttons: on foot, horse, cart, ship | `choose_transport` |
| 98A15 / 98B20 | onto and off the ship; in a ship's world | `ship`, `on_ship` |
| 777B8 | 77960's dungeon placer | `place_in_dungeon` |
| 77639 | a row of the camera's block's map | `on_map_row` |
| 773BE / 77340 | a kind-12h thing within 40h | `crowded` |
| 76F3D | the object moved where it stands (2257C) | `fits` |

Notes:
- 61398's checked memcpy (A1023) pushes only the line; its value word
  is the caller's stack slot below, the shelf (Ghidra says 4).
- 61326 re-rolls for good on a table of zeros; the port gives up after
  1000h re-rolls per call (`bound_stop`), the generator stops the
  original at the same 1001h-th re-roll (bound.count on 61355).
- 77639 builds a stand-in object on its stack (ebp-80h) and hands it to
  76E98, which reads its +3 heading word: stack left by whatever ran
  there. The hook `fake_object` gives the buffer; the generator logs the
  word at each 76E98 (Y) and the test feeds it back. The Engine uses a
  spare stretch of the stack's area (whatever it holds).
- 76F3D's move (ebp-44h) leaves +1Ch unset; 2257C is reached by address
  (the Engine routes it to `collide::creature_move`).
- 98941 is a jump table (cmp 3 / ja), the menu's buttons' routine; 98651
  calls 8059B with EAX 3 (the loop's last index).

## Tests

`harness/gen_equipmisc.py` / `tests/equipmisc.rs`, on a pool-backed
world: 2100 cases, all exact.
- 1500 random: every op.
- 300 aimed (seed * 1000 + 1): pointers at the top of memory (faults
  inside each routine), the ingredient table all zero (bound lines).
- 300 aimed (seed * 1000 + 2): 195FB1 and the camera's bytes random,
  the object where the camera is with things at the 40h edge and one 3Fh
  across and 3 or 4 up, headings past 7FFFh, a row's lo / hi exactly a
  marked cell's distance, only row 7 marked, the camera just above the
  floor, the ring's points all at lo or hi.

Stubbed both sides (logged): file loads and reads, frees, picture
copies, boxes, 876AD, 9A6D0, 82487, 8059B, 12B136 (the case's mouse),
CDD81 (the 6th frame stops the menu: a bound line), 23C72 (the case's
answers; the stand-in's place logged), 2257C (the case's flags; it
disturbs [196277] and [195C74] as the real one does, so 76F3D's putting
back is seen).

## Engine (src/engineequip.rs)

All of the above routed (one hook line in `Defaults::answer`); the menu
98651 only under a feed (it loops until a click), its frames and mouse
reads as the other modal screens (`Defaults::present`, `mouse_read`, now
`pub(crate)`). engineui's 77960 now runs for kinds 1 to 3.
`engine_routes::equipmisc_routines_run` checks each route by its effect.

## Mutation check

- `src/equipmisc.rs`: 114 mutants. The first sweep missed 16 (1 didn't
  build); after the second aimed block, 4 remain, all equivalent or
  unreachable:
  - 5F1BD's +15h word or as a byte: the mark is at most 20h.
  - 61398's memcpy 6Dh -> 6Ch: every map record's last byte is 0 and the
    new block is zeroed.
  - 98651's `[1789FA] != 3` -> `!= 2`: only reached with it 1.
  - 777B8's row `/ 100h` -> `>> 8`: a negative row returns 0 and the
    rows loop then tries row 0 the same way (same calls, same result).
- `src/engineequip.rs` routes: 12 mutants, all caught (after checking
  the routes by their effects).

## Left

- In the Engine, 77639's stand-in object's +3 word and 76F3D's move's
  +1Ch are whatever the spare stack stretch holds, not the original's
  stack (no way to know it without emulating the stack).
