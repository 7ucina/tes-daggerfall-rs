# Whole turns part 17: the person in the store picked

Task: with the scene band fixed (sceneband.md), find why the general
store's people couldn't be clicked (wholeframe-15/-16), then extend the
store block to buy an item.

## Why nothing was picked: the wrong room

Not a pick bug, on either side. Block 15's door leads into a small
**vestibule**: four bare walls and an inner door. Every earlier scan
(wholeframe-15/-16, sceneband's 144-point grid) clicked inside that room,
where no person stands. The store's people are in the **hall** beyond
the inner door. Run from the original (the shop block's entry, then 17
turns left, 11 steps, the inner door clicked at (125, 90), 16 steps in):

- The hall has shelves, a lamp and a counter; a person stands behind the
  shelf block, head above it (screen (192, 77) after 15 turns right).
- XnGine's pick there: 12A608(C1h, 4Eh) answers the flat DB514 (picture
  5B00, object 16F2E32). 155508's test for it: depth E8E0h, the point
  unprojected to x 161Fh..y FEB5h at that depth against the flat's
  corners x 1C64h..5724h, y FFFFF6A5h..A84Fh - inside. An earlier try at
  cursor (173, 70) (pick (B3h, 4Ch)) missed it by 5 pixels: my reading
  of the screen, not the original.
- The click (mode 0, distance E9h) goes 13F4B -> 74024 -> 751DB. The
  person is of faction 1FEh, so 751DB's 4CD80 starts the first quest
  ([1997AE] set, 4BDB7 at 1A5BE4) and the person leaves the store. No talk
  screen or shop window: that's this person's rule, in the original.

## The block (new block 16, `store`, 83 turns)

gen_turns `store_script` on `shop`'s set-up, fed with the view's clicks
kept: the store entered (as block 15), through the vestibule's inner
door into the hall, turned right to the counter, the quest-giver clicked
on the head (cursor (187, 72)), waiting. All 83 turns match the original
on screen and DGROUP with no port change - the Engine's 751DB, 4CD80 and
the first quest's start run as their ports already.

`MATCHING = [64, 64, 64, 32, 32, 32, 64, 32, 64, 39, 64, 32, 48, 24, 56, 83]`
(794 turns, 0 differing).

## Buying: not reachable in this store

- The store is building kind 9 (rec +18h). 751DB's kind-9 rule (ported
  bit-exact in building.rs) opens the repair screen (1A4C9D = FFh) for a
  person whose +47h word has bit 3; the selling menu (76A15 / 176297) is
  only for kinds 0, 5, 6, 8, 0Ch with a serving person (+49h bit 3).
- The store's other person, 16F2E8E (picture 5C02, word 20Eh: bit 3 set,
  so the repair screen), stands about 170 units from the hall's entry
  and 129 units above eye level (y -935 vs the camera's -806). It is
  queued every frame but 155508 skips it ([158210] = 0Ah: all corners
  outside one plane) and no turn of the hall's floor shows it. Reaching
  it needs a different stance (looking up, or its raised floor); I didn't
  find one.
- Buying an item needs a store of kind 0, 5, 6, 8 or 0Ch with a serving
  person, found by a scan like wholeframe-15's over town (23, 0)'s
  building records - not done.

## Checks

- tests/turns.rs: 0 of 794 turns differ; the ratchet holds.
- The new block regenerates byte-identical with `LEAKCHECK=1`
  (TURN_BLOCKS=15).
- quick.sh turns engine_routes engine, clippy: see the commit.
- No port code changed, so no mutants.

Scratch (not committed): target/s17/look.py (the shop block's entry plus
a script; `LOOK_FLATS=1` logs 155508's per-flat test at 155580).
