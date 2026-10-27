# Whole turns part 15: a shop entered and left

## Done

- **turns block 15 (`shop`, 56 turns, town 23, 0).** The camera, the
  player's object and the vehicle turned to heading 740h, the camera and
  player's object 310h east and 1210h north of the start: before a
  general store's front door (building record 1099EC2, kind 9, archive
  74's front door: shops are entered like houses here, 7461D's 4Ah arm,
  keep::front_door). `character`'s pokes and the open spell (+89h bit
  40h) as `house`. The door clicked (cursor 90, 26: the pick 6 right and
  down), the store entered ([195A9C] = 1099EC2) and its welcome box
  (3F09F) shown through the fed frames, waited, turned left 40 turns to
  the inside of the front door, it clicked (cursor 205, 40), 873DE
  leaves, waited and walked on. All 56 turns match on screen and DGROUP.
- **Why wholeframe-14's placement climbed:** not the pokes. Its cursor
  (208, 68) picked the store's wall beside the door; an Engine-side scan
  with the block's own set-up (the pokes, the open spell, the move, an
  idle turn) and the click run as turns, keeping only placements whose
  click sets [195A9C], found 10 of 36 near heading 740h / 310h east /
  1210h-1250h north entering.
- **`feed view` (new vectors line; `Defaults::feed_view`).** A fed block
  took every held button's mouse read (12B136) as the next frame - so a
  click in the view never reached the view (with `feed`, the door click
  entered nothing, on both sides alike). Under `feed view` each turn's
  first read finds the turn's own buttons (a click in the view) and only
  later reads (a modal loop's wait for the release) take the next frame.
  gen_turns's `mouse_read` and the Engine's do the same; blocks fed with
  plain `feed` are unchanged (their vectors regenerate byte-identical).

## Ratchet

`MATCHING = [64, 64, 64, 32, 32, 32, 64, 32, 64, 39, 64, 32, 48, 24, 56]`.

## Checks

- `quick.sh turns engine_routes engine`: turns.txt regenerated
  byte-identical with all 15 blocks (564 s); the three tests pass.
- Mutants on the `feed_view` rule (src/engine.rs `mouse_read`): 3 of 3
  caught (the first read's index, the rule dropped, the rule widened to
  every read).
- The shop block regenerates byte-identical under `LEAKCHECK=1`;
  `LEAKCHECK=1` turns and engine_routes: 0 failed. Clippy: clean.

## Left: buying in the shop

- Inside, 13F4B's picks over a whole turn round (110 turns of 4Bh, the
  screen at 3-pixel steps) find only the interior model (kind 2Bh:
  archives ABh, 43h, 176h - the inside of the front door) and kind-20h
  objects (light flats). No person (kind 8 / 35h) is ever picked,
  although two kind-8 objects stand under the interior's block within
  A0h-190h of the camera (16F2E8E, 16F2E32): they are presumably not in
  the flats queue (hidden/inactive), so the shopkeeper can't be clicked
  from this placement and time. No shelf face (archives 47h/48h/51h) is
  inside either. Not found why; next step: check the interior NPCs'
  flags against the original after entering (are they drawn there?), and
  the store's opening hours vs the scene's clock (the open spell lets the
  player in; a shut store may not place its keeper).
- The scans used (Engine-side ignored tests) are scratch, not committed:
  `/tmp/claude-1000/-home-lucina/219309da-c883-4c5b-b42e-29f85997e432/scratchpad/shopscan/zz_shopscan2.rs`.
