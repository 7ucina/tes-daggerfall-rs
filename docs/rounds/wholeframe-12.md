# Whole turns part 12: a house entered and left; the save screen

## Done

- **turns block 13 (`house`, 48 turns, town 23, 0).** The camera, the
  player's object and the vehicle turned to heading 200h, the camera
  and player's object 300h east and 280h north of the start: before
  house 16E0934's front door (building record 1099C52, archive 4Ah).
  The player's +89h bit 40h set (the open spell: 86F50 lets a locked
  door in; without it the door is locked and the lock judged, 138E4).
  The door clicked (cursor 224, 68: the pick 6 right and down), the
  house entered (7461D, keep 87281), waited, turned left 20 turns to
  the inside of the front door, it clicked (cursor 2, 22: its face,
  archive 176h, `% 100 == 74`), 873DE leaves, then walked on.
  Found with an Engine-side scan over placements and the view's picks
  (13F4B, the click distance [120290] within 80h).
- **New routes / ports the block needed:**
  - 3D01C (a skill's uses counted: walk.rs's climbing 12h and running 3
    reach it by address): `character::add_skill_uses`.
  - 824C1 (climbing tried to end: a 400h step along the heading in
    32ths, the carried fractions, the move 187C86 with its box, 234EB):
    `walk::climb_end`.
  - 873DE (leaving a house by its front door): `building::leave_house`,
    with C810C (XnGine: the camera stepped back out of the door through
    the door object's heading matrix, 137000/13749E) as
    `building::door_step`.
  All three are in `src/enginelast.rs`'s route.
- **The save and load screen (loadsave.c 7B222..7B9A0)** ported as
  `src/savescreen.rs`: the screen 7B222, its drawing 7B75C, a slot's
  button 7B5AF, the act 7B624 (load 7A983; or the name copied, the
  box's "%s : \xF8" text, the field opened, the box 3EC2A, the save
  7A638), cancel 7B72D. `harness/gen_savescreen.py` /
  `tests/savescreen.rs`: 600 cases (7B222 with scripted slots, mouse,
  keys and box answer; and each part alone), all exact. Byte-identical
  under LEAKCHECK=1.

## Ratchet

`MATCHING = [64, 64, 64, 32, 32, 32, 64, 32, 64, 39, 64, 32, 48]`.

## Left

- **Save then load block: not done.** A fed block (escape, the options
  screen's save button, 7B222 with 1, enter to act and to take the name
  box, then escape, load, enter) hangs in the original at turn 3: after
  two of 7B222's frames (7B75C returns twice) the third frame never
  returns (EIP sampled in 144FC8, the cursor's unrolled copy) - not
  explained yet. gen_turns's fed frames also have to take 7B222's CDD81
  (its loop is outside the message box's code, BOX_CODE). The Engine
  route of 7B222 (Screens: CDD81 `present`, 12B136 `mouse_read`, the
  DOS model's open/read/close, save_game / load_game) was written and
  removed again as unverified.
- **Shop interaction inside:** not attempted.
- The scan used to find the door (an ignored test) was scratch and is
  not committed.

## Mutants

- `src/savescreen.rs`: 47 mutants. The first sweep missed 7; two (the
  act flag [12AC02] left set after a cancelled box, the mouse byte
  cleared before the box) were state no digest covered - 12AC00..8 is
  digested now and both are caught. The 5 left: an open answering
  handle 0 (the stub never does: not reached); a slot's name cleared
  before its open (the 100h-byte clear before already did:
  equivalent); the free's line 39Ch vs 39Dh (not observed: equivalent);
  the save picture freed when 0 (6CB53 always finds it here: not
  reached); the pen's starting x (the frame's last line ends on that
  pixel: equivalent).
- The new Engine routes (3D01C, 824C1, 873DE) are covered by the turns
  block only; not swept.
