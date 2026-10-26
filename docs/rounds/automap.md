# Round: the automap (automap.c)

## Ported (src/automap.rs)

- **26904** the automap screen: outdoors only a town has a map (27A10,
  by address); else the markers on, the first view 27781, the drawers 8
  (12A254) and [CEA24], the seen objects marked (keep.rs 28F56), the two
  pictures AMAP00I0/AMAP01I0 loaded, the centre at the camera, the view's
  window 12A2D0(A0h, 54h, A0h, 55h), the automap object (keep.rs 27515),
  the player's arrow (a kind-6 child, model 3E7h, of the camera's parent
  in a building or of the first kind-2Fh/1 ancestor of [195CB8] in a
  dungeon); then frames until escape or a button answers nonzero, the
  arrow keys panning; after escape is let go, the pictures freed, the
  arrow deleted, the window back, every object's seen flag (28F8B) and
  +16h bit 2 (28DFD/28DDB) cleared.
- **26D8D** a frame: the fog off, the background copied, the panel
  (144F68) unless the bob phase hides it, the 3D map, in a dungeon the
  picked note's text (7CA1F) and the grid of blocks (28A6E), the compass,
  the cursor.
- **27035** the 3D map: XnGine's eye at the centre plus the eye offset
  turned by the heading, the view set-up through view.rs's routes, one
  light down the view (136AD8, kind 8) with the camera's own light off,
  the objects through **83EDF** (over the world in a dungeon, else the
  camera's parent's children), the frame 12A870(2), redone with the
  textures loaded when refused.
- **83EDF** one object onto the map: hidden flags, off a building's map
  only seen kind-6/20h objects (or the cheat [195AE8] bit 10h, or a kind
  22h marker of +1Bh & 1Fh = 0Ah), the picked one blinking with the
  BIOS clock; within 2BCh of the slice and 800h across; kind 22h a marker
  flat (scale 3F0100h), 2Bh its models in the slice *and then on as kind
  6* (the original's switch falls through), 6/20h its model as 830C7
  does, 38h its models in the slice.
- The buttons (17A02C): the pans 271D8/27267/272F6/27385 (outdoors the
  town's 2814E), the turns 26F82/26FB6, the slices 27414/27449, the exit
  26FEA, a click on the map 2747E (the pick 13F4B; right button flags
  +16h bit 2, left picks the object and its note; outdoors 28547), a note
  26E87 (the editor 8C2D7 by address); the step bob 277FC is setups.rs's.
- The notes 27641 (find), 276B8 (drop), 27717 (add); 28A6E the grid.
- view.rs's `model_of` and `own_model` are `pub(crate)` for 83EDF.

## Engine

- 26904 runs as the port when the front end feeds frames
  (`Screens`' `AutomapHooks`, frames through `Defaults::present`);
  without a feed it stays a default (nothing could close it).
- **6A319** (the profiling marker) now runs: [18DBFC] = its code (its
  memory checks while [187CAD] is set stay a default). The automap's
  frames left [18DBFC] at 208h in the original and 0 in the Engine.
- tests/engine_automap.rs: the new game's dungeon map opens with a feed,
  draws the 3D map over the background, an arrow pans it, escape closes
  it and frees the pictures.

## Tests (harness/gen_automap.py, tests/automap.rs)

26904 run whole on the scene session (Privateer's Hold), 20 aimed cases
after them (the turn's wrap with the heading near 400h/7FFh, the slice
at its +-C00h edges with the camera's y there, a decoy note whose id
differs from the pick's above bit 11 and a nonzero last notes byte, a
note shown from before with [190DE8] cleared, hidden objects (+15h bits
200h/400h), the pick blinking with the clock's bit 3 clear), and a block
in a town (region 23): 24 + 20 + 4 cases, each up to 5 frames with every
frame's screen digest, the stubs' calls, DGROUP, XnGine's state and the
notes compared. Each case sets the camera offset, the first view or not
(eye, pitch, heading, bob), the cheat, the redraw flag, the automap
object made beforehand with random marks of the blocks seen (fill & a
mask) and notes, a picked object, the editor's text and the frames'
input (buttons, arrows, escape).

- Stubbed on both sides: the cursor (12B2EB/12B3ED/12B2D3), the
  screenshot key 13A52, sounds 69938, the note's text 7CA1F, the editor
  8C2D7, the town map 27A10/2814E/28547; 12B136 delivers the case's
  mouse; CDD81 the next frame's keys.
- Masked: the C runtime's start-up stack 1B53D8..1B5520 (as turns.rs),
  13F4B's pointer to its caller's buffer [196484] (a stack address),
  the DOS model's last read length and XnGine's 132F64, which
  Engine::scene_at's town set-up leaves differently (a frame of the view
  writes it; the automap's town path doesn't).
- Stale stack: 2747E reads its pick buffer even where 13F4B leaves it
  untouched (below the view's height); the generator logs the buffer as
  the stack left it ("B hex") and the port is fed it (`stale_pick`).

## Left

- **The town map** 27A10 (1087 bytes) with 27E4F (767), 281AF, 2814E,
  28547, 286F6 and its save file at%05d.atf (disk I/O through 6CDAB,
  A00CB, A0B42, 9DEA7): still by address.
- 28940 (the automap files pruned) is the defaults-4 round's.
- A building's map (area 2) isn't in the vectors: the scene session can't
  start inside a building.

## Mutation check (src/automap.rs)

120 mutants (target list in the round's scratch): 78 caught, 41 missed,
1 didn't build (0x38's arm, its old text holds `=>`; rewrite with @@).
The misses, by why:

- **State the test doesn't compare** (the real gap, most of them): the
  world's objects live on the heap, outside DGROUP - the arrow's fields
  (+1Dh 3E7h, +3, kind 6, +15h 80h, +0Bh - 28h) and its deletion, the
  exit's clears of +15h bit 7 and +16h bit 2, 83EDF's +2Fh = 0. A draft
  generator with an objects digest (each world object's first 47h bytes,
  pre-order) and sharper aimed cases is parked in the round's worktree
  (target/am/gen_automap.next.py), unverified.
- **Not reached by the vectors**: a building's map (area 2: 83EDF's
  kinds 2Bh/38h, `slice_models` and its 42h step, 2Bh's fall-through,
  the walk of the camera's parent's children, the notes' grid skipped);
  [195CB8]'s walk up to a kind-1 object; a frame XnGine refuses
  ([132F58]); kind-22h markers of type 0Ah within reach; objects with
  +23h != FFh or +24h != 0; the slice at exactly +-C00h with a click
  (the aimed slice cases don't land there); the note dropped twice in one
  case (276B8's count, the drop without [190DE8]); button 3's pan; the
  pick blinking while drawn.
- **Equivalent on this data**: the checked library calls' line numbers
  (C0h, D5h, 1FAh: only noted while the memory checker runs); a note id
  compared under FFFh (the dungeon's object serials are below 1000h);
  values restored at the exit to what they were ([196272], [1A5C25],
  [19629F] set then cleared, [196279] cleared then set by the first
  frame); [C5404]/[136911] restored to the values they held; the sound's
  newly-pressed test (the buttons are always newly pressed in the
  vectors: the mouse comes in at 12B136, after [196279] is taken).
