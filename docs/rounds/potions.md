# Potions round: the potion maker's screen and small interface routines

## The potion maker (src/potionmaker.rs)

Ported bit-exact, the screen pixel-exact:

- **8F31F**, the frame: MASK00I0.IMG shaded on (CB552), the potion's name
  and the gold in font 4, the offered ingredients gathered afresh from the
  player's objects (8E3F7 of 8F9E1) and the chosen ones drawn (their
  pictures through CD1C5 with a 9Ch shadow two right and two down, their
  names centred under them, 7CA85), the "nothing to make" message (3F09F
  22h) and closing, the pick list's answer (392AD, a recipe shown by
  90426), escape, the five buttons (sound CBh, the handler with the
  button's offset in EAX) and the clicks that put a chosen ingredient back
  or choose an offered one (potion.rs's 8F94D / 8F89A).
- **8F246** opening, **8FC79** closing (the escape spin as a hook),
  **8F9E1** an offered ingredient, **90426** a recipe shown, **CD1C5**
  XnGine's shadowed picture copy (unclipped, source rows 100h apart).

`harness/gen_potionmaker.py` / `tests/potionmaker.rs`: 900 cases, all
exact. The whole 320x200 screen, DGROUP, the colours, the scan codes, the
heap, the mouse and the font's state are compared, with the calls by
address. Real art: MASK00I0.IMG and the game's fonts; the ingredient
pictures are eight random-size, random-pixel pictures behind a stubbed
135D00 (the real picture fetch is tested elsewhere). Streams:

- 600 random: opened for real (8F246) or shut or under a box, trees of up
  to 16 objects (most ingredients of the recipes' groups and kinds), up to
  eight chosen (from the tree or apart), the mouse aimed at the buttons
  and both ingredient grids;
- 60 aimed at the top of memory (the background, a picture, the tree);
- 240 edges: nothing offered or chosen (the message and closing), 1FFh to
  202h offered (the 200h cap), seven or eight chosen with a click on an
  offered one, an offered ingredient of a chosen one's group and kind, the
  opening's own state kept.

Harness notes:

- 5E540 (making the chosen ingredient's item) logs 60430 / 6077F / 5F75B
  with their second argument only: the first is 8F89A's stack buffer,
  which the port keeps at potion.rs's SCRATCH.
- Offered ingredients are of groups and kinds 5E540 makes without its box:
  an index past the 120h templates ends the game in 50069 after a message
  (sprintf into 1911E4) the port doesn't model. The box is still stubbed
  ("E", result exit) should one slip through. Nor groups 4 and 5: the
  magic item and artifact stubs leave 8F89A's buffer unwritten, which in
  the original is uninitialised stack the identity byte is then read from.

## Small interface routines (src/uisupport.rs)

Bit-exact: the message line's text 7CB4F (A0AD9 into 1A5928, shown from
the next 24h ticks), the camera's saved views 7E0FB / 7E14E, the trail's
step back 784EE, the light toggle 5D486 (its sound by the held light's
kind), the two debug keys 45F25 / 45F8F (kludge.c) and the guild box
7DE23. `harness/gen_uisupport.py` / `tests/uisupport.rs`: 1500 cases, all
exact, faults included (a sixth aim a pointer near the top of memory).
Each case puts back what the routines write outside its filled areas
(DGROUP, the keys, the colours) and fills the top 1000h of memory, so the
output is byte-identical with LEAKCHECK=1.

## Engine routing (src/engineui.rs)

8F31F, 8F246, 8FC79, 90426, 7CB4F (the text still kept for the front end),
7E0FB, 7E14E, 784EE, 5D486, 45F25, 45F8F and 7DE23 run their ports
(one hook line in `Defaults::answer`). The frame still calls 8F31F by
address (gen_frame stubs it); the Engine answers it with the port.
`tests/engine_potion.rs`: the maker opened, a carried ingredient offered
and chosen on a click, escape closing it; each interface route's effect.

## Mutation check

| File | Mutants | Caught | Missed |
|---|---|---|---|
| potionmaker.rs | 64 | 63 | 1 unreachable |
| uisupport.rs | 36 | 35 | 1 equivalent |
| engineui.rs routes | 14 (11 rewritten with @@) | 14 | 0 |

- uisupport's survivor: 784EE re-reading [1A4FC8] for the step vs the
  local - the same value.
- potionmaker.rs: the first sweep missed 10 (64 run); the edge stream
  and a picture stub that depends on the archive closed nine of them (the
  full set re-run on the final vectors: 63 caught). The one left, the
  close's `p != FREED` test, can't be reached through the frame: a freed
  background faults in CB552 before the frame ever closes.

## Left

- The rest of the "UI support" group (STATUS.md): support.c's 7D3CA (the
  list popup), 7D5D9, 7DE82, 7E350, 7E441, 7EC8F, 7EF86, 7F394, 7F41F,
  7F4DB, 7F558; click.c's 7567B, 757C9, 75E7B, 7606C, 76503, 76A15,
  77960, the none-reached click.c+ block 76E98..777B8; icons.c 5D2DE;
  intrface.c 80637 / 80727 (80637 ported elsewhere); kludge.c's 44EE0,
  45E45, 46114. Not traced afresh: the reach round's trace files were gone.
- 8F31F stays by address in frame.rs (Engine-only routing): routing it in
  the frame needs gen_frame to let it run and regenerating frame, frame2
  and mainloop.

## Checks (after merging master, 1d5e489)

- quick.sh: potionmaker, uisupport, turns, potion and all 20 engine_*
  tests pass; potionmaker and uisupport regenerate byte-identical.
- Both generators are byte-identical with LEAKCHECK=1; `TESTS="potionmaker
  uisupport engine_potion" LEAKCHECK=1 tools/test_all.sh`: 0 failed.
- `cargo clippy --release --all-targets`: clean.
