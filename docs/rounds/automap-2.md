# Round: automap part 2 (the town map, the automap's survivors)

## Ported (src/townmap.rs)

- **27A10** the town map: outdoors only; off the town's area (8661C) or
  in a location of kind 4, 7 or 9 up, "Automap not available here."
  (7CBA1). Else the pan and pick cleared, the 50000-byte notes buffer
  [195C44] cleared, the notes file at%05d.atf (the world root's id kind,
  under the hard-disk root: 6CDAB) read into it, its clock set to now and
  its first 4 bytes written back; AMAP00I0/TOWN00I0 loaded; frames until
  escape or a button answers nonzero (the six buttons at 17A0BC are the
  automap's pans, exit and click, run through `automap::button`, every
  button under the mouse in turn, the last answer kept; the sound CBh on
  a newly pressed left button); after escape is let go the pictures
  freed and, with the notes changed, the file written (6CD10, 281AF).
- **27E4F** a frame: the background copied; the top-left cell at the
  player's less (25h, 14h) plus the pan, clamped by moving the pan back
  (left/top to 0; right/bottom only the pan, for the next frame); the
  cells drawn 2x2 from (10, 10) to (136h, AAh), 0/FAh/FBh left out, the
  rest in their colours (17A103); the labels; the player a 2x2 square in
  91h with the clock's bit 3 (A134C, `travelbuttons::pixel`, now
  `pub(crate)`).
- **2814E** the pan, **28547** a click (a new note edited and added, a
  label edited, picked with the right button, the picked note moved),
  **2830F**/**2839E**/**283FD**/**28210**/**286F6** the notes' helpers
  (keep.rs already had 281AF, 284DA, 2829B and 287BD).
- **28940** the old map files pruned: per at*.atf / at*.amf under the
  hard-disk root, its clock dword read and, when older than 1FA40h,
  A1004 of **the pattern** (1903A4) - the original's slip: a wildcard
  name removes nothing. Kept.
- Engine: the automap's hooks (`Screens`) run 27A10, 2814E and 28547 as
  the ports; `Defaults::answer` runs 28940 (time passing calls it by
  address).

## Tests

- **townmap** (harness/gen_townmap.py, tests/townmap.rs): 120 cases of
  27A10 whole - 60 in the small town (region 23 location 0), 60 in
  Daggerfall city (wider and taller than the window) - and 15 of 28940;
  all exact. Each case places the camera (in the area, at the window's
  edges, or off it), sets the location's kind, the clocks, a stale mouse
  and pick, and plants a notes file on both sides' DOS models (notes
  about the player's cell, some words with a 0 low byte). Every frame's
  screen digest, the stubs' calls (the editor's every argument), DGROUP,
  the notes buffer, the notes file written, [12B508] and the memory
  checker's call site (147960..147970) compared. 21 cases end at the
  "not available" message.
- **automap** (harness/gen_automap.py, the parked draft finished): every
  world object's header (47h bytes, pre-order) digested; 40 aimed cases
  with two new aims - the arrow ([195CB8] set, so the screen makes and
  deletes its arrow; no earlier case had one) and the slice's reach
  (objects at the camera's y +- 2BCh); the slice at exactly +-C00h; a
  stale [190DE8]; the objects' cached +2Fh and kind 6's +24h perturbed
  (fill seed). All 68 cases exact.

## Mutation check

**townmap.rs**: 64 mutants (60, plus the 4 pan arms rewritten with
`@@`): 51 caught, 13 missed:

- Equivalent: the four clamps at equality (`< 0` vs `<= 0` and the like:
  at equality the pan moves by 0); the blink's `row < 0A9h` and the
  labels' `y < 0ADh` (both values are even, the limits odd); the cells'
  outer `row < 0AAh` vs 0A9h (rows go by two from 10); the memmove count
  49999 vs 50000 (the byte past the buffer is 0 on this data); the
  strcpy's line number (the checker's call site is overwritten before
  it can be seen); 28940's removal (`>=` and the found name: the original
  removes the pattern, which never names a file - unobservable).
- Not reached: the stale mouse cleared at the start (matters only for
  the first frame's sound with a left click on a button), 2839E's word
  test vs a byte (a note with a 0 low byte that isn't the last, and a
  click on a later one).

**automap.rs** (a fresh list of 41 aimed at the round's survivor classes:
the arrow's fields and deletion, the exit's clears, 83EDF's filters and
+2Fh, the model's fields, the slices, turns, notes, grid): 38 caught, 3
missed:

- Equivalent: 83EDF's answer with [1A949D] set (the walk ignores it), the
  grid's colour [12B508] (overwritten before it is seen).
- Not reached: the slice up at exactly -C00h (the aimed slice cases
  press down there).
- A building's map (area 2: kinds 2Bh/38h, `slice_models`) is still not
  in the vectors: the scene session can't start inside a building.
  **Closed by fin2-a** (below).

## Left

- ~~A building's automap~~: fin2-a (below).
- The automap's town cases in gen_automap still stub 27A10 (the town map
  has its own test).
- tests/turns.rs fails here at block 9's turn 38 (DGROUP differs at the
  bound in 3A3CE, screen equal) with master's own src/engine.rs too - not
  this round's change; the fall block's ratchet is 39 on master.

## fin2-a: a building's automap (audit-7's R-a)

The area-2 mutants (the list given by automap.md's "not reached": 83EDF's
kinds 2Bh/38h, `slice_models` and its 42h step, 2Bh's fall-through, the
walk of the camera's parent's children, the notes and grid skipped), 12,
rerun against `turns` (block 18 opens a house's automap twice) and
`automap`: 8 caught, 4 missed - the slice's `<= 64h` (as 63h), the model
pointer's store at +4, 2Bh's own model after its list, kind 38h's list.
Block 18's house has no model at exactly 64h from the slice, and
turns compares the screen and DGROUP, not the objects' records.

gen_automap's new `building` block (16 cases, own stream, after the rest;
the first 79 lines are unchanged) runs the dungeon's scene with [1789FA]
2, so 27035 walks the camera's parent's children and 83EDF filters none
as unseen, and makes two children of the camera's parent at the camera
(8DCE3, as the port's `object::create_child`):

- a kind 38h with its models inline at +47h (+1Bh of them; in 3 cases
  over FFh, a word);
- a kind 2Bh with a list (count +47h, pointer +4Ch) and, half the time,
  its own model (+1Dh/+1Bh). The original's switch falls through to kind
  6's code, whose model record at +47h overwrites the list's count and
  pointer: the next frame walks garbage and faults at 84176, in the
  original as in the port (5 of the 16 cases end `fault`, matching).
- the models' y (+28h) at the slice's reach (64h, 63h, 65h either way) or
  inside, past the first 8 far out; their byte +3 (after the variant)
  random.

Each case logs the objects made and its writes (`| bld c PARENT SIZE OBJ
w ADDR HEX ...`, the test makes and writes the same and checks the
address) and digests those objects whole (`recs`).

Mutants (src/automap.rs, against `automap` alone): the 12 above plus 6
on the new path (2Bh's list pointer at +4 and its count as a word, 38h's
count as a byte and its list at +48h, the bound as `< 64h`, the
variant read as a word): **18 of 18 caught**. With turns as well (the
first 12): 12 of 12.

Whether a shipped building has a kind 2Bh with its own model (which
would fault the original's automap on its second frame) isn't checked
here: the vectors only need the port to do what the original does.
**Checked by audit-8: no, whatever the data.** 84A7C is the only code
that makes a kind 2Bh (a scan of every routine's `mov byte [reg], 2Bh`:
the others, 4A231 and the library's B84B0/B8625, write a '+' character),
over an object 8DB21 zeroes (8DCE3 with no template); 84A7C sets +3/+7/+0Bh/+0Fh/+13h/+1Fh and
the section from +47h, never +1Dh. The one +1Dh store on a 2Bh is
84F8F's on a building's outside (+1Dh = the section index, so nonzero
from the second building of a block on), and the outside is the
camera's parent inside the house (871FA moves the player into the object
with the record's id), which 27035 doesn't walk - it walks the parent's
children, where the only 2Bh is the inside, +1Dh 0, so 83EDF's kind-6
code returns at its `+1Dh == 0` test. In the original, turns block 18
(a house's automap, 13 frames) gives 83EDF exactly that: area 2, the
camera's parent kind 2Bh, one kind-2Bh child with +1Dh 0
(target/audit8/probe_2b.py, not committed).

Checks after merging master (9891601): `tools/quick.sh automap turns`
exit 0 (gen_automap regenerated byte-identical); `LEAKCHECK=1 FULL=1
tools/quick.sh automap` exit 0 (byte-identical under the leak check);
`TESTS="automap turns" LEAKCHECK=1 tools/test_all.sh` exit 0, 2 binaries,
0 failed; `cargo clippy --release --all-targets` exit 0, no warnings.
