# UI support, part 2

The rest of STATUS.md's "UI support" group after potions.md: support.c,
click.c, icons.c, intrface.c and kludge.c routines the ported code reached
by address.

## Ported (src/uisupport.rs, src/money.rs)

| Routine | Port | What |
|---|---|---|
| 7D3CA | `uisupport::popup` | the list popup set up: its picture (176A1A via 6CB53, once into [195AFC]) centred, the list window 195FF8 opened (8CA9A, 18 stack arguments) and filled (8CCC8) |
| 7D5D9 | `uisupport::popup_run` | the popup shown (144F68) and run (7D53F) |
| 7E350 | `uisupport::building_byte` | a building record's byte +8 when flagged and +2 is past [195BF4] (7DF35 for the camera's) |
| 7E441 | `uisupport::nearest_marker` | the nearest of a block's markers (C7FD9, C7FF4): its value's low or second byte |
| 7EC8F | `uisupport::hot_texts` | the hot boxes' texts under the pointer (7CA1F) |
| 5D2DE | `uisupport::icon_click` | the icons' press and let-go (11 boxes at 185C58; sound CBh, the box's routine) |
| 80727 | `uisupport::scale_view` | the view's scale ([1A5AF4], [178A01]) |
| 45E45 | `uisupport::find_entry` | a 6-byte table's entry by id |
| 46114 | `uisupport::nearer_20` | the nearest kind 20h object (a walk's visit) |
| 77960 | `uisupport::place` | the place dispatch by [1789FA] (76FF2 / 7716B / 77412 / 777B8); kinds 0 and past 3 return the stale slot |
| 7567B | `uisupport::open_container` | a container clicked (its object is EDX) |
| 757C9 | `uisupport::count_items` | kind 2 objects counted |
| 76503 | `uisupport::click_low_modes` | a click passed on (7653C) in modes up to 3 |
| 7F394 / 7F41F / 7F4DB | `money::covers` / `pay` / `letter_for` | the letters of credit's visits and the letter search, split out of `take_gold`, which now uses them |
| 7F558 | `money::wealth` (already) | routed |

`harness/gen_uisupport2.py` / `tests/uisupport2.rs`: 1800 cases, all exact
(about 100 faults). Each stub logs its registers and its stack arguments
(8CA9A's 18, 144F68's and 7CA1F's one); the stubs that answer take the
case's listed answers in turn; 77960's unset answer slot (ebp-14h) is
planted and passed as `stale`. 8E55F, 7D6EA, 7DF35, C7FD9 and C7FF4 run
for real. A sixth of the cases aim a pointer at the top of memory.

## Mutants

52 on the new code in `src/uisupport.rs` (against `uisupport2`), 51
caught. The first sweep missed 7; six were real gaps, now aimed in the
generator: the camera's own building record (7E350 with 0), two markers
at the same place and one exactly 100000 off (7E441's starting best and
strict compare, and its across arguments), a let-go on the box already
pressed with a press (5D2DE), near20's nearest so far exactly as near and
past 7FFFFFFFh. The one left is equivalent: dropping 5D2DE's `return`
after a let-go only lets the loop look at the later boxes, and the
shipped table's boxes don't overlap, so none of them holds the pointer.
(Mutants of 77960's dispatch arms need `@@`: the code holds `=>`.)

## Engine (src/engineui.rs)

All of the above are routed, plus click.c's and kludge.c's wrappers
75E7B (7653C), 7606C (nothing), 76A15 (75B3F) and 44EE0 (1D739), except:

- 77960 stays by address: its four placers aren't ported, and their
  default 0 would zero every placed object's position.
- 7EC8F only when the caller passes its fifth (stack) argument; frame.rs
  calls it with four.

`engine_routes::uisupport2_routines_run` checks the routes.

## Not done

- 7DE82 (a message through sprintf A0F5C and the box 3EC2A) and 7EF86
  (DPMI int 31h through A2EAC/A2EC5): left by address.
- 8F31F in frame.rs: routing it needs gen_frame to let it run and the
  frame, frame2 and mainloop vectors regenerated; the routing-6 round is
  rewriting gen_frame's modes block at the same time, so it is left for
  after that lands.

## Checks (after merging master, f7290f4)

- quick.sh: uisupport2, uisupport, money, potionmaker, turns,
  engine_routes, engine, engine_potion, engine_modal, engine_move pass;
  uisupport2 regenerates byte-identical.
- gen_uisupport2 is byte-identical with LEAKCHECK=1; `TESTS="uisupport2
  money engine_routes" LEAKCHECK=1 tools/test_all.sh`: 0 failed.
- `cargo clippy --release --all-targets`: clean.
