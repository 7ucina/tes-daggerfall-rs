# chargen-2: generate.c's screens

Scope asked: generate.c 9063D's screens (name, face, attributes, skills,
reflexes, summary, the button loop), the yes/no box 3B0B4, custom.c's
driver 52DC3, routed in the Engine; then (added mid-round) intro.c's
new-game routine 3A3CE.

## Done: generate.c, bit-exact and pixel-exact (`src/generate.rs`)

- 9063D the driver: skills seeded and the class's 12 bonused (190CEE kept),
  level 1, tamriel.img, the points cleared, the name blanked, attributes
  down 5; the name screen until a name is given; face (char01i0, the
  sex/race's faceNNi0.cif through the sprintf at 75h / 9Bh); the roll
  (custom.rs 91A99) and the attribute screen (char02i0, cust09i0); the
  skill screen (char03i0/i1, six points a group, slots 2, 5, 8); the
  reflexes (char05i0/i1); the summary (every part, char04i0; maxima from
  the attributes, A1h; the level sum 3D113 at +58h); 90E79. Its result:
  1 when the summary's roll ends the loop (3A3CE then starts creation
  over), 0 when OK is taken with no points left.
- 90C3A the frame: the backdrop (B5h), the face 9117A, the attribute
  screen 91247 (the cursor, the eight values and the points centred, 50344,
  the derived figures %dam %enc %spt %mad %thd %hea but on the summary -
  the last drawn twice, at 65h,6Eh and 7Ah,78h), the skill screen 914C8,
  the reflexes' highlight (77h right, 35h up on the summary), the notice
  133h, the name on the summary, 425F2 but on the name screen, the
  cursor; the "done" corner (107h..12Dh, ACh..C1h, strict).
- 90FA1 the button loop, the table at 18801C: OK (button 0) with no point
  left anywhere returns 0, else message 0Eh; the summary's button 23h hit
  77h left / 35h down; the handlers 91657 (nothing), 9166F (the name
  again), 9169B (a skill slot: the group's row, its two buttons' rows),
  91817 (a skill point back / spent, every 6 ticks, not below the value
  before the points), 917F0 / 91C91 / 91BFB / 9190C / 91A99 (custom.rs),
  919FE / 91A4B (the face back / on, 0..9, a byte wrapping past 10 to 9),
  9114E (the reflex).
- 53A89 (custom.c) the name entry: the field at (100, 5), 90C3A each frame
  (its "done" ends it with the mouse left hidden), 8C5C9, the flip (16Ch).
- custom.rs: `roll_attributes_with` takes the sound as a closure (the
  rules shared with the custom-class screens).

Hooks (`GenerateHooks`): the file loads, the flips, the mouse, cursor,
hide/show, 425F2, 3F358, 3F09F, 3F181, the text field 8C566/8C5C9, sound.

### Test

`harness/gen_generate.py` / `tests/generate.rs`: 900 cases on a booted
machine, the real art and fonts, 6CB53 for real. Kinds: face, attrs,
skills, frame, select, step, buttons (each screen's loop, scripted
mouse; on the summary, clicks aimed at the shifted reflex buttons),
name, close (90E79 on 0 / freed pointers), run (9063D; 60% a guided
script through every screen: about half reach the summary's OK). Compared:
every hook call, the result, the screen, DGROUP, the heap, the player
and class records, the text colours 12B500.. and the flags at 147960.
Set-up note: the player's equipped items (+16Fh, 1Bh dwords) are zeroed -
%enc (801A4) follows them.

### Mutants (src/generate.rs)

92 in the first sweep: 79 caught, 9 missed, 4 didn't build (mutants
holding `=>`; rewritten with `@@`). Gaps closed: 12B508 / 147964 were
outside the digests; face 11 wasn't generated (919FE's `> 10`); the
summary's shifted reflex buttons weren't aimed at; 90E79 never saw a
freed pointer; the shifted buttons' edges (x 127 / 191 + 77h). Re-sweep
of the 10 (and the two offsets again on the edge cases): all caught. Left,
equivalent: 9117A's `< 3Fh` (at
3Fh both give 10h); 91247's `>> 1` (the table's x's are positive); the
first free's line in 90E79 (the next free's site overwrites it).

## The Engine

`Creation::screens` (enginequiz.rs `Gen`): after the background
questionnaire, 9063D runs on a mouse script or the front end's feed;
the field takes `Options::name` whole (the field's typing isn't wired to
the front end here); 425F2, 3F358, 3F09F, 3F181 and sound go to
`Defaults` by address. With screens set, the Engine skips its own name
write and `finish_generation` (9063D does both). `tests/engine_generate.rs`:
the guided run names the character, takes the next face and the third
reflex, spends every point, makes the maxima and the level sum, closes
the screens, the same script gives the same player record; a script that
runs out stops creation. Not compared with the original's character
block end to end: that needs 3A3CE.

## Not done

- 3A3CE (intro.c's new game, ~3 KB): the main menu (7CF6D, 8D800), the
  race map (map100i0, tamriel2 hit test), gender, class list (7D3CA /
  7D5D9), 51026 / 52DC3, butn02i0's two-button choice, 245EF, 9063D, then
  50220, 4F4B7, 4BCFA. Its callees 7CF6D, 8D800, 7B222, 7B0FC, A1004 aren't
  ported.
- 3B0B4 (the yes/no box): a modal loop over 3F09F and 425F2 whose answer
  ([196271]) is set by 425F2's handling - hooked.
- custom.c's driver 52DC3 and 53494 / 537B6 (the rules are in custom.rs).
- generate.rs's Engine routes (enginequiz.rs `Gen`) were not
  mutation-swept.
