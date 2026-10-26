# Engine 3D round: the Engine draws the real 3D world

## What the Engine now draws exactly

**The dungeon view, pixel-exact.** `Engine::scene` (src/engine.rs) builds
harness/scene.py's session in the port: Z.CFG, main's start-up
(`init_game`), 50220, 4F4B7, with the booted character. In that session,
frame.rs's `camera` (10B11) runs every XnGine step through ported code.
`harness/gen_view.py` and `tests/view.rs` compare the full 320x200 screen
after 10B11 in 12 cases (case 0 as set up, 11 with the camera moved ±160
and turned): all 12 match.

The Engine's own turns run the same path, because `Defaults::answer`
routes through `view::route` first. A new game therefore loads the
dungeon's models and textures for real and draws them.

- **Routed** (src/view.rs `route`):
  - pictures: 135D00 (`picture::fetch`; record = success, 0 = the carry), 135DE4, 135E39, 135E90
  - path resolver: 6D13E
  - view set-up: 12A4F0, 136AB4, 137000, 137725
  - the frame: 12A870 (render.rs and its queues and drawers)
  - the ground: 13E600 (terrain.rs, merged from master)
  - C7F07, CE808, C2D81, C2FF5, C2E05, C3A60
- **New ports:**
  - `view.rs`:
    - 82DF6 and 830C7: the world's objects into XnGine's queues, every kind
    - 1401E0, the object queue
    - 154D20, the flats queue
    - 136AF0, lights
    - 15CF18, the frustum sphere test, with 15D03C and 15D05C
    - C5280, noise
    - C7F14, C7F98, C2173 and 1371D5: model headings
    - CE808, a model's bottom
  - `xnworld.rs`: XnGine's outdoor world maps C2D8F, C2DB8, C2FF5, C2E05,
    C3301, C343E, C355D, C3B87, C3C3C, C3D14, C3A60, C3EFE and C3FCB.
    C3DA8 and C3E69 are bare `ret`s.
    - After set-up the scene's four maps (C28BC.., 10AB000..10DC000) match
      the original's.
    - Not yet covered by a vector of their own.

## Port bugs found and fixed

- arrive.rs: 86794 clears [136911] as a dword. The port cleared a byte,
  which left XnGine's 800h and made every surface eight shade rows off.
- rendertex.rs, 15BC42: the shade base is the immediate at 15BC61, which
  12A4F0 patches every frame. The port hardcoded 186A0h.
- rendertex.rs, 15BB8C: the two `imul` factors are immediates
  (15BBDE/15BBE5) that XnGine's init patches to the view's centre (A0h,
  4Dh). The port hardcoded 186A0h. rendertex's vectors never caught either
  bug, because those sessions don't patch the immediates.
- C7F07 (a model's own headings) had been defaulted, 365 calls a new game.
  Every model drew unrotated.

## Engine changes

- `Engine::scene` and `Engine::scene_at(start)`.
- The zeroed picture-record stand-ins (PICREC/PICD) are gone.
- CE808 is now ported (it had answered 100h).
- C2D81 is now the real cell index (it had been a rectangle stand-in).
- tests/engine.rs `walking_into_a_wall_stops` now walks into Privateer's
  Hold's own walls. It stops after about 194 units. The synthetic room
  helper is gone: 830C7 overwrote it with the real model every frame.

## In progress: outdoors / town

`scene.py` accepts `start=(region, location, 'd'|'t')` and
`Engine::scene_at` mirrors it. At (17, 179, 't'), outside Privateer's
Hold:

- the original draws the ground in rows 85..153;
- the port draws the horizon models but leaves the ground black, with
  21363 pixels differing.

Next: find why 13E600 draws nothing in the port. Candidates are the
ground texture file [C287F] through 135D00 (its carry ends the pass),
[C287D] and the flats, and the set-up's tile maps. Then add town cases to
gen_view.

## Remaining blockers for a pixel-exact Engine frame

- Outdoors: the ground (above). 34EC1 (outdoors in 82DF6) and 12F79C (the
  water surface) are unported. 99A37 (door animation) is unported in every
  area; it does nothing while no door moves.
- 830C7's rarer kinds go by address: 73B3E/73ADF (record 3E6h), 85DE4,
  C013B (creature animation), 5C6A2, 7E1A7, 7E246, 7D6EA. So does 86149
  (the player's +89h bit 10h light).
- 6A319 (the renderer's profiling marker) is defaulted. It draws nothing.
- The whole-frame scene.txt match also needs the HUD and message drawing
  (stage 6Dh/75h callees).
- Set-up differences from the original remain:
  - 25BDD: the encounter table builder (arrive.rs calls it "lights"); the
    Engine answers 40h for it.
  - the start's messages (7CBA1).
  - 1A4CA0's table.
  - sound-driver structures.
  - the stale fractal scratch at C28DC.
  - XnGine's 14A105/14BB0A.
  None of these affects the dungeon view.
