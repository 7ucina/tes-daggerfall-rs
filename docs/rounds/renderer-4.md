# Renderer round 4: the object pass, both queues wired, frames

## Ported

- **140284**, the object pass (src/objpass.rs): the S-buffer occlusion
  test 140910 (the screen square 140981, 1/z against the spans there),
  the object's matrix (137000 headings, 137804 multiply), its frame and
  planes (14037A, 140790), the polygon loop 1403AF (poly.rs), the lights
  140606 and the scaled matrix 1406D6. An object found hidden gets bit 0
  of +39h and is skipped.
- **12A814**, the flats' queue (src/flats.rs): the view set-up 155415
  (the camera heading's matrix, 137725's view scaling, the flats' scales,
  13758A for the patched immediates 155110.. and 15514C..), the lights
  into view space 136BD8 (min([13690D], 20h) records), the sort 15810E
  and the walk. The flat drawer **154E20 stays a hook** (`FlatHooks`;
  through render.rs, `RenderHooks::call(154E20, [entry, flat])`).

## Wired (src/render.rs)

12A870 runs both queues for real: 12A7D0 is poly.rs's `queue_carry` (the
walk's carry: an object refusing stops the frame) over objpass.rs's
140284, with 135D00 behind the new `RenderHooks::picture`; 12A814 is
`flats::queue` after the span loop. render.txt is unchanged (its boot
session never turns either queue on).

## Cases

- **objpass.txt** (harness/gen_objpass.py = gen_poly's PART 'obj', the
  xninit session): 300 random objects, 240 aimed at the occlusion test's
  edges, 160 placed in view (all as in round 3's layout), and **block 4,
  200 whole frames** (own stream; the earlier 701 lines byte-identical):
  one to four queued objects (the case's and a moved copy) and 0..3 flats,
  12A870 run for real - the queue walk, 140284 and the polygon pass, the
  background fill, the span loop, the flats - and the screen digested.
  The drawer table is solid colours and span ends (12A700 was stubbed
  here until the set-up drawers ran for real in the port; they need
  surfaces this set-up doesn't build, so it's out); the surface pool's shade tables point at
  one table (the polygon pass leaves +14h to the set-up drawers, R25's).
  Most polygons are turned to face the eye. Outcomes: 171 ok 0, 6 ok 1
  (refused), 22 faults, 1 hang (the original never leaves the span loop;
  the port's loop has no budget, so the test skips that line); 42 frames
  reach the picture lookup, 104 run the flats' walk.
- **flats.txt** (harness/gen_flats.py, boot session, 1000 cases): 12A814
  with random heading, scales, camera, view matrix, 0..FFh lights, and
  0..60 entries (an empty queue walks 2^29 entries until a scripted stop).
  699 ok:0, 301 ok:1. No fault lines: the routine's only faults would come
  from a queue running off memory.

## Mutation checks

- objpass.rs: 74 mutants, 71 caught. The 3 missed can't change behaviour:
  the span offset's `<0` vs `<=0` (only run when it isn't 0), EAX's high
  half masked (the left edge is inside the clip after the clamp), the
  frame clamp's `>=` vs `>` (both give the last frame).
- the wiring (render.rs, 6 mutants): 5 caught; missed `queue_carry(..)?`
  -> `.unwrap_or(false)`. That's equivalent: queue_carry is None only
  after a fault latched, and from there every write is rolled back, every
  call dropped and `common::run` returns None. poly.rs's walk: a
  `m.stopped()` check I had added was dead code: the only stops below
  140284 are the span insert's and the sort's bound stops, and
  `Machine::bound_stop` sets the fault flag too, so `faulted()` already
  sees them. The check is gone; the walk tests `faulted()` as the
  queue always did.
- poly.rs's end-of-walk `Some(false)` (rewritten with more context): caught.
- flats.rs: 33 mutants, 27 caught. The 6 missed are equivalent.
  155415 calls 137000 with pitch and roll 0, and the matrix then has row
  0 and column 0 both (1, 0, 0) (checked on the original: entries 1, 2,
  3 and 6 are 0). Both 13758A calls also have z = 0. So:
  - the x column's y and z come out 0 (`eighths` dropped, b vs d);
  - z = 1 adds `shld(1, 0)`, which is 0;
  - r2's e(7)/e(8) swap only touches a z term, which is 0;
  - r0's e(1) vs e(3): both are 0;
  - 137725's third-row copy is in place (src = dst).

## The whole frame

Not done against the game: scene.txt's screen digest is not a rendered
3D frame (frame 1025B only writes the HUD rows there; the view setup 3A3CE
never ran - docs/rounds/pictures.md), so it isn't a target. Block 4's
frames are the closest so far: 12A870 end to end on synthetic queues,
bit-exact. What a real game frame still needs: the scene session's view
set up (a separate round), the set-up drawers (12A700, 15BB8C, 12A740 -
R25), 154E20 (the flat drawer) and its pieces (158360, 15830C, 1553D8,
1550E0, 155200, 15526C), and the textured drawers on real picture
records.
