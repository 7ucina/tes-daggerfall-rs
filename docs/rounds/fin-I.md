# fin-I: the note editor under a feed

## The bug

Round fin-D found it. Under a front end's feed, a click on a town-map cell
(28547) opens the note editor 8C2D7 (`textfield::editor`). `enginelast::route`
ran it with the Engine's own `Defaults` as hooks. `Defaults::answer` answers
the editor's frame call CDD81 by default, which presents nothing. So the
front end's next input never arrived, no key reached the field, and the
editor looped forever. fin-D's unstubbed test hung until its 900 s timeout.
In dagger-view, clicking the town map or the automap's note button would
freeze the game.

## The fix

`src/enginelast.rs`:
- 8C2D7's calls now go through a new adapter, `Editing`. On CDD81 it
  presents the frame (`Defaults::present`, so the front end's next input is
  applied, keys included). Everything else goes to `Defaults::answer` as
  before.
- This is how the modal screens' adapters already treat CDD81:
  `ModalHooks for Screens`, `SaveScreenHooks`, `OptScreenHooks`,
  engineequip's and engineservices' `By`.
- Without a feed, 8C2D7 is still answered by default (the route's
  `d.feed.is_some()` guard), so non-fed runs are unchanged.

Both 8C2D7 callers reach the editor through this route: the town map's click
(townmap.rs's `edit`) and the dungeon automap's note (automap.rs's 8C2D7
call). Both are fixed by the one change.

## Other fed loops checked

I read every port loop that calls CDD81 and waits on input, and checked the
hooks the Engine runs it with:

| Loop | Hooks under the Engine | CDD81 / mouse read | Hang? |
|---|---|---|---|
| msgbox run/modal (3F25E, 3F09F) | `ModalHooks for Screens` | presents | no |
| automap / town map screens | `AutomapHooks for Screens` (to ModalHooks) | presents | no |
| save screen (with its text field 8C566) | `SaveScreenHooks for Screens` | presents | no |
| options sub-screens | `OptScreenHooks for Screens` | presents | no |
| equipment menus (equipmisc) | engineequip `By` | presents | no |
| services and spell shop lists | engineservices `By` | presents | no |
| biography's click answer 24AB1 | `Clicking` | its mouse read presents | no |
| creation's text field (8C566/8C5C9) | enginequiz's adapters (fin-B) | presents | no |
| quests::offer's box loop (mode 8) | `QcomHooks for Defaults` | the default | not entered: under a feed 3EDF4 runs the box to its close (`msgbox::open_quest`, `shown` runs `run`), so mode is no longer 8 |
| travel's days left, travelbuttons' close | Screens / call | the palette shown, not a loop | no |
| **the note editor 8C2D7** | **Defaults (before)** | **the default** | **yes, fixed** |

No other loop waits on input with `Defaults` answering its frame.

## Test

`tests/engine_noteedit.rs::a_town_map_note_is_typed_under_a_feed`:
1. Sets the scene outdoors (region 11h, place B3h).
2. Puts the camera inside the town's rectangle. The scene's place is kind 4,
   which has no town map, so the test takes it as a town (kind 0).
3. Opens the automap under a feed (26904, then 27A10). The left button is
   held at a cell until the editor has the note's buffer.
4. Types A, B and C (each one frame down and one frame up) and enter, then
   presses escape for three frames and lets it go.

It checks:
- the editor ran on [1903A4];
- every key was fed;
- the notes list holds exactly one note "abc" at the clicked cell, which
  28547 noted as (x - 10) / 2 from the map's left;
- the notes-changed flag is set;
- escape was let go;
- 27A10, 28547 and 8C2D7 all ran as ports.

## Mutation check

`tools/mutate.py src/enginelast.rs engine_noteedit`, 3 mutants (a hang counts
as caught):
- `Editing` without the present: caught
- `Editing`'s CDD81 test missing (CDD81 left to the default): caught
- 8C2D7 run on `Defaults` again (the old code): caught

## fin-D's stub

fin-D's `fin_d_town_map_runs` (tests/engine_routes2.rs) stubbed 8C2D7, because
the editor hung there. With fin-D now on master, I've removed the stub: the
click opens the editor for real, the escape fed next leaves it with the note
empty and closes the map, and the test now also checks that 8C2D7 is not
answered by default. It passes.

## Checks (after merging master af7b9ec, with fin-D)

- `tools/quick.sh engine_noteedit engine_routes2 engine_routes engine_automap townmap textfield`: exit 0.
- `LEAKCHECK=1 tools/test_all.sh` on those 6: 0 failed, exit 0.
- `cargo clippy --release --all-targets`: exit 0, no warnings.
- No generator changed.
