# Whole turns part 5: the defaults' inventory, weather and the compass

Goal: list what the Engine still answers by default, add turns.rs
blocks that reach more, and remove the defaults that are hit.

## Result

- **288 turns** match the original's screen and DGROUP (tests/turns.rs,
  ratchet `[64, 64, 64, 32, 32, 32]`): the three 64-turn blocks as
  before, then 32 turns each of **rain** outdoors at (17, 179), **snow**
  in the town at (23, 0) and the dungeon with **the view the whole
  screen** (the compass drawn every turn, the weapon lower). A block's
  conditions are `poke ADDR SIZE VALUE` lines after its set-up, written
  on both sides: a region's forced weather [18F08C + 50h * region] (the
  kind + 1), bit 0 of the settings word [195BF8].
- **Defaults hit** by turns.rs and all engine_* tests: **91 -> 76**
  routines (19 now run their ports; 4 callees those ports reach are new
  in the list: 2F3FA, 40AFD, 3EC2A, 7E31C).

## The inventory (ENGINE_DEFAULTS)

`ENGINE_DEFAULTS=FILE` makes `Defaults::answer` append, for each
address's first four default answers per Engine, the address, the test
and the first three of the crate's routines (outside engine.rs) on the
stack that reached it (a backtrace). Run turns.rs and every engine_*
test with it (one `cargo test` with each `--test`) and group by address.

Still answered by default (address, tests reaching it, the port's caller):

| addr | tests | reached from |
|---|---|---|
| 13A52 | 35 | mainloop::iteration |
| 1DF7F | 1 | enter::relocate < save::load_trees_inner |
| 20057 | 1 | save::load_trees_inner |
| 234EB | 21 | walk::rise < walk::frame < mainloop::iteration |
| 25BDD | 37 | arrive::lights < arrive::load_dungeon < newgame::start_position |
| 26476 | 35 | frame::frame < mainloop::iteration |
| 26565 | 36 | time::pass_time < mainloop::restart |
| 278E4 | 1 | time::pass_minutes < travel::travel_time < travelbuttons::travel |
| 28940 | 1 | time::pass_minutes < travel::travel_time < travelbuttons::travel |
| 2B5EF | 35 | mainloop::iteration |
| 2F3FA | 4 | damage::apply_damage < walk::frame < mainloop::iteration |
| 31843 | 1 | building::person_body |
| 34F3F | 36 | time::pass_time < mainloop::restart |
| 3A3CE | 35 | mainloop::restart |
| 3C6F1 | 1 | travelbuttons::button < travelmap::buttons < frame::frame |
| 3CCA3 | 1 | travelbuttons::button < travelmap::buttons < frame::frame |
| 3EC2A | 1 |  |
| 3F09F | 1 | character::questionnaire_inner |
| 3FC4B | 35 | frame::frame < mainloop::iteration |
| 3FCBD | 35 | frame::frame < mainloop::iteration |
| 40AFD | 4 | damage::apply_damage < walk::frame < mainloop::iteration |
| 4259C | 35 | frame::frame < mainloop::iteration |
| 44E89 | 35 | frame::frame < mainloop::iteration |
| 4B9A1 | 36 | time::pass_time < mainloop::restart |
| 4BA0F | 36 | time::pass_time < mainloop::restart |
| 4BAE2 | 37 | frame::frame < mainloop::iteration |
| 4BC43 | 5 | spellbook::ready < spellbook::frame < frame::frame |
| 4D195 | 4 | doll::paper_doll < charsheet::frame < frame::frame |
| 4F3F6 | 38 | newgame::finish_character |
| 59973 | 1 | building::person_body |
| 5A72F | 36 | time::pass_time < mainloop::restart |
| 5A91A | 1 | invuse::use_inner |
| 5DA1D | 35 | walk::frame < mainloop::iteration |
| 614FB | 3 | creature::treasure < creature::create < sweep::visit |
| 676A4 | 36 | time::pass_time < mainloop::restart |
| 685EC | 35 | frame::frame < mainloop::iteration |
| 69938 | 18 | ambient::footstep < frame::frame < mainloop::iteration |
| 6A319 | 35 | render::draw < view::route < frame::frame |
| 6A54B | 35 | frame::frame < mainloop::iteration |
| 6A654 | 1 | save::save_game |
| 6ABA8 | 2 | logbook::open < logbook::frame < frame::frame |
| 72360 | 35 | time::pass_time < mainloop::restart |
| 72AA0 | 1 | save::load_game |
| 78C79 | 1 | save::load_game |
| 7CA1F | 1 | character::lines < character::questionnaire_inner |
| 7E31C | 3 | missile::flash_ |
| 7EE38 | 2 | options::open < options::frame_body |
| 7EED8 | 35 | walk::frame < mainloop::iteration |
| 82609 | 3 | walk::frame < mainloop::iteration |
| 86D37 | 1 | save::load_game |
| 8A9A3 | 37 | time::pass_time < mainloop::restart |
| 8B080 | 35 | frame::frame < mainloop::iteration |
| 8B3EA | 36 | time::pass_time < mainloop::restart |
| 8E3F7 | 1 | bankscreen::open |
| 8F31F | 35 | frame::frame < mainloop::iteration |
| 92903 | 35 | frame::frame < mainloop::iteration |
| 95D2C | 1 | itemmaker::frame_body |
| 96F95 | 1 | inventory::wear < invuse::use_inner |
| 99922 | 4 | collide::walls < collide::fall |
| 9D986 | 1 | time::pass_minutes < travel::travel_time < travelbuttons::travel |
| A0040 | 1 | travelbuttons::button < travelmap::buttons < frame::frame |
| A2460 | 38 | ambient::release < ambient::all_off < arrive::enter_town |
| A2687 | 38 | ambient::release < ambient::all_off < arrive::enter_town |
| C7F00 | 35 | mainloop::iteration |
| CDC99 | 35 | frame::player_frame < frame::frame < mainloop::iteration |
| CDD81 | 35 | mainloop::iteration |
| CE88D | 38 | controls::load < gameinit::init |
| CE8B2 | 38 | setups::timer_start < gameinit::init |
| CE8C4 | 35 | mainloop::restart |
| 12B136 | 35 | walk::frame < mainloop::iteration |
| 12B3ED | 1 | textfield::frame |
| 12B47E | 35 | mainloop::iteration |
| 12F79C | 1 | frame::frame < mainloop::iteration |
| 152B00 | 38 | gameinit::init |
| 152C40 | 38 | gameinit::init |
| 152D00 | 35 | walk::frame < mainloop::iteration |

By kind:
- **Hardware and drivers, stubbed on both sides in gen_turns** (no port
  wanted): 13A52 (screenshot), 2B5EF (qcom's debug window), C7F00 (a DOS
  time slice), CDD81 (palette to the DAC), 12B136/12B47E (the mouse
  driver), 152B00/152C40/152D00 (XnGine's timer/sound driver), CE88D,
  CE8B2, CE8C4, 12B3ED.
- **Sound (SOS) and samples**: 69938 (a sound), A2460/A2687 (samples
  released), 7EE38. The channels and music (sound.rs) now run; the
  driver calls under them stay defaults.
- **Per-turn frame routines with no trace in these turns** (the screens
  and DGROUP still match): 26476, 3FC4B (arrive::people exists: not
  routed - not yet checked against these turns), 3FCBD, 4259C, 44E89,
  4BAE2, 5DA1D, 685EC (trade), 6A319 (a profiling marker), 6A54B, 7EED8,
  82609, 8B080 (the deferred-action dispatcher), 8F31F, 92903 (invwin's
  frame body), CDC99, 12F79C (the water: engine3d-4's port, not merged
  here).
- **Time passing** (mainloop::restart's pass_time, travel's
  pass_minutes): 26565, 278E4, 28940, 34F3F, 4B9A1, 4BA0F, 5A72F
  (effect::tick_effects exists), 676A4 (disease::curse_takes_hold
  exists), 72360, 8A9A3, 8B3EA, 9D986.
  - **72360** (a moment's fatigue, rest::tick_fatigue) was routed and
    taken back out: engine_travel's journey then exhausts the player and
    the Engine's turn faults. The original's journey doesn't (its mode is
    0x13 or the pause is set while time passes, so 72360 returns at
    once): the Engine's journey differs there. Worth a round.
- **Combat and objects reached by the engine_* tests only**: 2F3FA,
  40AFD (from damage::apply_damage, now routed), 7E31C (from
  missile::flash), 614FB, 4D195, 96F95, 99922, 234EB/25BDD (these two
  run their ports but are counted after the route, as before).
- **Saves, travel, screens**: 1DF7F, 20057, 6A654, 72AA0, 78C79, 86D37
  (save::load_game's), 3C6F1, 3CCA3, A0040 (travel buttons'), 31843,
  59973 (building::person_body), 3EC2A, 3F09F, 7CA1F (the
  questionnaire's box and text), 4BC43, 5A91A, 6ABA8, 8E3F7, 95D2C,
  4F3F6, 3A3CE.

## Ported

- **XnGine's rain C9A89 and snow C9CB9** (src/weather.rs), routed through
  sky::route, so 3533F draws them in the Engine. The rain's 100 drops
  (C9BF7's scatter, xninit::stars) fall, drift, wrap 8 inside the far
  side and start over at the top; a drop started over judges its size by
  the window's width left in ECX (kept). The snow's 50 flakes a frame are
  drawn by the unrolled loop C9D89 with `ret` patched over the entry
  past the count (written here too, so a fault leaves it). A drop going
  round for ever is `bound_stop` after 10000h turns.
  - **gen_weather / tests/weather.rs: 1200 cases, all exact** (rain 467
    ok, 80 hang, 53 fault; snow 572 ok, 28 fault). A hang's drops and
    seed aren't compared (where the budget ran out isn't the port's
    bound). Windows of no width, or of a height that divides by 0, are
    left out: the game's handler resumes those 16-bit divides on the
    ICEBP their 66h prefix leaves (as xninit::stars's urem0 doesn't
    model).
- **The compass 5DB95** (src/compass.rs): with the view the whole screen
  the box, 13 rows of the strip from the heading and a quest target's
  marker; the automap's from XnGine's camera heading. Routed in the
  Engine. **gen_compass / tests/compass.rs: 1200 cases, all exact.**
- **C808D** (XnGine's heading) is now answered by text::heading, not 0.

## Routed (ports that existed)

XnGine's 12A2D0 / 12A274 / 12A254 (xninit::set_view, set_focal,
set_drawers), 6B2E2 (qinit::logbook_tidy), 8B48B (names::person_name),
CDB7A (image::cif_mirror), 657B2 / 64589 (links::movement, start),
5F75B (magicitem::book), and through frame::ByCall: 2E914
(damage::apply_damage), 2F490 (missile::flash), 68C06, 6974E, 696A3,
6987B, 698AF, 698EC (sound.rs). tests/engine_routes.rs checks each runs
(not counted as defaulted) and C808D's answers.

## Mutants

- **weather.rs: 50, all caught** after aiming gen_weather (short and wide
  windows, a left past 7FFFh or negative, a bottom below 4 or of the
  sign bit, a top past FFFFh, a drop of no direction); one rewritten
  (`x as i32 < left` parses as a generic).
- **compass.rs: 32, 5 missed, all equivalent:**
  - `/ 256` towards zero vs unsigned, vs `>> 3` (twice): every input is
    masked to 7FFh or a turn of at most 400h;
  - `t > 20h` vs `>= 20h`: the tie assigns 20h;
  - the marker's first row written left to right: the strip (rows
    B9h..C5h, below the marker) faults first at the top of memory;
  - dropping the strip's fault check: writes after a fault are undone
    and the run is latched.
  The checker's value (A1023's 4) was caught once gen_compass turned
  the memory checker on ([188AAD]).
- **Engine routes: 18** (the 17 above and C808D), all caught by
  tests/engine_routes.rs but **CDB7A** (cif_mirror needs a real CIF
  picture to be called safely; reached by missile::picture_frame).

## Not done

- Blocks for entering a building, a fight to the death, resting and save
  and load: each needs a modal or scripted interaction the turns harness
  doesn't drive yet (the rest prompt's text field, the door's click).
- 72360 (above).

## Checks

- quick.sh on weather, compass, turns, sky, view, engine_routes and
  every engine_* test: vectors reproduce, all pass. gen_turns now frees
  each block's session (Emu.close) before the next: six sessions in one
  process passed regen's 3 GB cap.
- LEAKCHECK: gen_weather and gen_compass byte-identical with it on (it
  caught one leak first: a compass strip based near the top of memory
  read what neither side had set; both sides clear the top 2000h per
  case); weather, compass, turns and engine_routes under it: 0 failed.
- cargo clippy --release --all-targets: clean.
