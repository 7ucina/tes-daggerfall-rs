# Defaults part 4

The Engine's remaining default answers left by defaults-1/-2/-3, and
frame.rs's spellmaker / court / quest-start routing survivors.

## Ported bit-exact and routed

| Routine | Port | Generator, cases |
|---|---|---|
| 152D00 XnGine's joystick axes (every frame) | `joystick::axes` | gen_joystick, 1200 |
| 4F3F6 init.c's info screen (INFO00I0.IMG, the doll) | `charsheet::info_screen` | gen_infoscreen, 300 |
| 7EE38 the save's 80 x 50 screen thumbnail | `options::thumbnail` | gen_thumb, 600 (207 faults) |
| 9D986 the journey's "Days left" | `travel::days_left` | gen_daysleft, 300 (73 faults) |
| 12B3ED the mouse pointer shown (with 12B326) | `xninit::show_pointer` | gen_pointer, 1149 |
| 78C79 / 78B8A the creatures' pictures reloaded after a load | `moninit::reload`, `reload_one` | gen_moninit, 600 (176 faults) |

Routed only: 7CA1F when its caller passes all five arguments (the frame's
callers): drawn with its shadow (`screen::text_in`) and still kept as
text. The character story's three-argument calls (their colours the
original's stale registers) stay text only.

Each route is checked in `tests/engine_routes.rs` `defaults4_routines_run`.

Notes:
- 4F3F6 in the Engine's `scene` set-up stays unshown (`skip_info`), as
  harness/scene.py stubs it; the new game and the other callers run it.
- 152D00: the divide follows the game's handler (an empty range or a
  quotient past 32 bits gives 0).
- 12B326 kept: the y clip takes the hot spot's x ([12AF18]) as the
  original does. gen_pointer leaves out clipped sizes below 0 or past 10h:
  12B326's copy or 144E9C (zero-extending them) then runs over XnGine's
  own code from 12B3DE on, which runs as garbage.
- gen_moninit resets the checker's call site (188A9B..) each case on both
  sides (it leaked from case to case).

## Mutants

| File | Mutants | Missed | Why |
|---|---|---|---|
| joystick.rs | 22 | 5 | equivalent: the range widened on a tie (both), a reading on the centre (0 either way), |edx| of 0, the deflection added to the 0 it was just zeroed to. The quotient-overflow guard (only n = -2^31, d = -1) didn't build in two rewrites: unchecked |
| moninit.rs | 15 | 0 | |
| xninit.rs (pointer) | 15 | 7 | equivalent: x 0 negated, a reading 10h from the edge (w = 10h either way); outside the generated domain: the size sign tests (sizes outside 0..10h are left out, the original overwrites its own code) |
| charsheet.rs info_screen | 6 | 1 | equivalent: CB552 passed [195BE8] or the value just written there |
| options.rs thumbnail | 5 | 1 | equivalent: the read's fault check (the write after it faults too; writes after a fault roll back) |
| travel.rs days_left | 5 | 0 | |
| engine.rs routes | 10 | 0 | the first sweep missed 78C79's reload and 9D986's draw: the test now clears the slot and the map's region first; 3 mutants didn't build |

## Not done

- **frame.rs's spellmaker / court / quest-start survivors** (the three
  guards; EC2A, 7D24F, 39C09, 12B49E, 7D62B): not closed. The modes
  block's spellmaker cases still end in the frame's earlier stages: the
  faults at 67C62 (in 67C04, the effects), 2FA1D (in 2F9EE) and 2D7ED (in
  the hit 2D62F) come from the player's objects on the pool's random
  state; those stages need sane objects set in `modes_writes` before a
  click reaches 37014.
- Not started: 4BC43 (with 2B26B), 6ABA8, 5A91A, 95D2C, 3A3CE (the
  new-game screens, 2929 bytes), 3C6F1 (with 3C610, 3D412), 28940.
- 4F3F6 still counts as a default in the scene-based tests (the set-up
  skips it, as scene.py does); 7CA1F's three-argument callers stay text.

## Inventory (ENGINE_DEFAULTS over turns.rs and every engine_* test, --no-fail-fast)

Before (master with defaults-1/-2): **56** addresses. After, with
master merged (defaults-3's A2460/A2687 gone there): **49**. Gone here:
12B3ED, 152D00, 78C79, 7EE38, 9D986; 4F3F6 and 7CA1F now run for real
except from the scene set-up and the story's three-argument calls.
