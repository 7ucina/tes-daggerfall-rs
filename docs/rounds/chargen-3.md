# chargen-3: intro.c's new game, the yes/no box, the Engine's whole creation

Scope asked: (1) 3A3CE, intro.c's new game, with its callees 7CF6D,
8D800, 7B222, 7B0FC, A1004; (2) the yes/no box 3B0B4; (3) custom.c's
screens 52DC3, 53494, 537B6; (4) the whole creation in the Engine and an
Engine test against the original's character block.

## Done: `src/intro.rs`, bit-exact and pixel-exact

- 3A3CE the new game: the main menu (pick03i0.img, its palette x4 through
  CD33A; the keys "LSE" [17B4B0] or the three rectangles: load through
  7B222 - back to the menu when [190D16] - start, exit through 4FF57);
  then copyfile.dat removed (A1004), the player's and the class's
  records cleared (twice: 7Ah/7Eh, then 94h/98h each pass), +81h, the
  automaps removed (7B0FC, save.rs); the province: map.pal x4,
  map100i0.img and the prompt (7CA85), tamriel2.img's pixel under the
  click (0: none; escape back to the main menu), its sound (D0h + n) and
  box (2000 + [17B4B7 + n], kind 5), until a box says yes ([196271] 1);
  the race the pixel less one; the sex (3B0B4 898h); butn01i0.img
  (144F68 at 44h,1Ch B8h x 90h, freed) and its two buttons (strict
  boxes, the left button only); the questionnaire (51026; below 0 the
  list) or the class list (7D3CA 17CCFAh / 7D5D9 each frame; 12h the
  custom class 52DC3, else 3B0B4 834h + n and CLASSnn.CFG into
  [195BEC]); butn02i0.img (its record's place) and its two buttons;
  +85h = 100; 245EF(class, button); 9063D (1: back to the province);
  then the VGA page and the screen cleared, 3AF3F, 3B1D6, 50220, the
  screen cleared (143914), 4FF2E, 4F4B7, [195C40] the BIOS ticks, 4BCFA.
- 7CF6D support.c's key menu: the buttons let go, then a click (-2),
  escape (-1 when [1940D4] bit 0), or one of n keys (toupper; the count
  a signed word); each frame the cursor and the flip (support.c EAh).
- 3B0B4 the yes/no box: [196271] 0, the colour 92h, the box's place and
  buttons, the picture (or the screen cleared), 3F09F kind 5, then
  frames (425F2, the mouse, 3F358, the cursor, the flip) until answered;
  the answer less one.

Hooks (`IntroHooks`): the file loads, the flips and clears of the VGA
page A0000h (the game's code in this memory layout), the mouse, the
cursor, the key read 1427A8, the palette (CD367 / CD33A), the screen
clear, and `call` for the rest by address.

### Test

`harness/gen_intro.py` / `tests/intro.rs`: 600 cases (key menus, yes/no
boxes, whole new games on scripts that walk the menu, the provinces, the
boxes, the class by either path, the background's buttons and
generate.c's answer, a few states perturbed), all exact: every hook
call, the result, the screen, DGROUP, the heap, the player, the class,
the text colours, the flags at 147960, the work buffer and loadsave.c's
buffer.

Set-up findings:
- pick03i0.img and map100i0.img are only on the CD (ESdagger/arena2):
  the cases set the CD path [191834] to "C:\\" (the model's C:\ is
  ESdagger), so 6D13E builds C:\ARENA2\name. The test skips without the
  CD's directory.
- loadsave.c's work buffer [147954] must be set: 7B0FC builds its paths
  there. Left 0, the memory checker complained (Mc_startcheck: invalid
  destination 0) and opened MEMCHECK.LOG each time without closing it,
  so after 15 cases every file open failed.

### Mutants (src/intro.rs)

60 in the first sweep, 11 missed. Six were gaps, closed in the
generator (the right button generated - the two-button screens take the
left only -, the sex box's answer 3, 9063D's 2, the work buffer and
loadsave.c's buffer digested: the palettes' brightening and 7B0FC's
paths); re-swept, all caught. Five left, equivalent:
- 7CF6D's `n as u16 != 0` vs `n != 0`: the loop's own bound is the same
  word, so n 10000h runs no iteration either way;
- `p != FREED` on the button pictures: a load never returns 97979797h;
- the province's pixel 0 made -1 vs -3: both go round as "not -2";
- `[12AC00] = [196279]` (0): the buttons were let go just before;
- the player's +81h = 1: the race loop's memset clears it again.

## The Engine

`Creation::intro` (an `IntroScript`: mouse states, the menus' keys, the
yes/no boxes' answers) runs 3A3CE through enginequiz.rs's `Intro`: the
questionnaire (51026, question.rs) on `Creation::quiz`, the background
(245EF, character.rs) on `Creation::answers`, generate.c's screens
(9063D, generate.rs) on `Creation::screens` with `Options::name`; the
box answers from the script (a kind-5 box opened takes the next, a
frame's input one while [196271] is 0) or, with the front end's feed,
the feed (the keys through XnGine's last key, textfield.rs `last_key`,
made public). The class list, the custom class, the films, the load
screen and the boxes' drawing go to `Defaults` by address; 50220, 4F4B7
and 4BCFA are left to the Engine's set-up (which runs them after).
`tests/engine_intro.rs`: a scripted creation - the start key, a
province clicked and taken, the sex box, the questionnaire, the
background at random, generate.c's guided run - starts the game with the
race from the map's pixel, the sex from the box, the name, every point
spent; the same script gives the same player record; another province
and box answer another race and sex. Skips without the CD's directory.

Found while running the original's 3A3CE through a whole creation:
245EF keeps EDX's byte as [196D86], set meaning the questions are shown
(butn02's second button); the Engine's `Intro` had it reversed.

## Not done

- **The Engine against the original's character block, end to end**: a
  generator running the original's 3A3CE with 7CF6D, 3B0B4, 245EF and
  9063D for real (the mouse switching to generate.c's own script as
  9063D starts, as the Engine's two queues do) was started, not
  finished: its runs stopped in the province stage or ended at
  BIOG00T0.TXT's read in 245EF (a fatal box) - not chased. Not
  committed. The pieces are each checked against the original
  (intro.txt, question.txt, generate.txt, the background's vectors); the
  Engine's sequencing of them through `Intro` is not.
- **custom.c's screens 52DC3, 53494, 537B6**: not started (still by
  address; the rules are in custom.rs).
- The `Intro` adapter's routes were not mutation-swept.
- dagger-view has no switch for the intro creation yet.
