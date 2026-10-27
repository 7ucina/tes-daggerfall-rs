# Whole turns part 16: why the general store's keeper can't be clicked

Task: find out (in the original first) why no person can be picked
inside the general store of turns block 15, then extend the block to
buy an item. Investigation only: the cause is a scene-harness rendering
defect both sides share, not a port divergence; the block is unchanged.

## What the original does inside the store

Turns block 15's set-up and script, run with gen_turns's debugging aids
(`TURN_BLOCKS=14`, `TURN_PNG`, `TURN_DEBUG`, `TURN_CALLS`, `TURN_PEEK`):

- **The people are made and drawn.** The two kind-8 objects under the
  store's interior model (16F2E8E: picture 5C02, archive B8h; 16F2E32:
  5B00, archive B6h) have their texture word +1Bh set (not hidden by
  townblock's `hidden`), and their +1 frame number advances every turn
  (830C7's kind-8 arm runs). 135D00 fetches B8h/2 in the turns facing
  them, and the flats queue ([154C48] = 6 entries, 153C3C + 8 x n from
  n = 1) holds 5B00 and 5C02 with sane headers (2Fh x 4Ch, 2Bh x 38h,
  scale 100h). [CEA98] (155508's "no flats" byte) is 0 on both sides.
  Turning left by keys, both flats come into the view (flatpoly::by_kind
  leaves [158210] clear) from about heading 6DEh to 529h.
- **The screen's middle is garbage.** Every turns-block screen (outdoors,
  in town and inside, original and port alike) has a band of rows about
  50..110 drawn as stripes; inside, rows 60/80 show a 4-byte stride
  pattern (`01 4b 4b 1c 01 4a 4b 1c ...`) found nowhere else in memory.
  This is the band scene-2/engine3d noted ("span drawers fed unloaded
  texture pointers"). The people stand at eye level, inside the band.
- **XnGine's pick never finds them where it matters.** 12A608 over the
  view (2-pixel grid) answers a flat only on the view's bottom row
  (y 9Ch, 5B00); everywhere else a span's surface wins. Real clicks run
  as turns (a 144-point grid, standing 40h from 5C02 after walking up to
  it) all pick the interior model 16F1F20 (the click buffer 3EFB50:
  flags 0Dh), never a person; no talk starts, no message.

## Why the earlier scans saw nothing (testing artifacts, now understood)

- 13F4B called between turns can't match a flat: its walk matches a flat
  by picture record and the frame [1959AC], which has moved on past the
  frame that drew it. Only clicks run inside a turn are meaningful.
- Writing the camera's +3 heading between turns doesn't turn the view
  (the queue and picks stay the same); only turning by keys does.
- 155508 isn't routed by address in the Engine; h.answer(155508) is the
  default 0. Use 12A608 (which calls it).

## Conclusion and next step

The original can't pick the keeper in this state either: the turns
harness's scenes draw the middle of the view from unloaded/garbage
texture state, and the flats there lose to garbage spans. Making the
store block buy an item needs that band fixed in the scene set-up
(harness/scene.py and its mirror Engine::scene_at) first - which will
change every turns block's screens (a full turns.txt regeneration).
Candidates to check: main's steps scene.py skips between 4F4B7 and the
loop (4FF11, 4BA70, 3A325/3A3CE, 4AB2F's start) and the view/detail set-up
whose patched span-drawer immediates (pitch/stride) give the 4-byte
stride pattern.

Scratch tests (not committed; Engine-side, ignored):
`/tmp/claude-1000/-home-lucina/219309da-c883-4c5b-b42e-29f85997e432/scratchpad/shop2/zz_shopscan3.rs`
(`aim`, `near`, `clicks`), and the original's dumps beside it (`o.*.png`).
