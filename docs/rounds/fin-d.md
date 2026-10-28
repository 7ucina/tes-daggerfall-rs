# fin-D: engine.rs's route arms, second half, and frame.rs's two

audit-6's row D: the open arms of docs/rounds/last-4-routes.txt from
880F8 to 7DDC9 (34 renames: the 7CBA1 group's five addresses each) and
frame.rs's 40C87 and 2F490. The new route tests are tests/engine_routes2.rs
(its own file, off round C's tests/engine_routes.rs).

## The sweep

Each arm's address renamed away (`0xADDR` -> `0xADDR_0`, so the call falls
to what answers it otherwise), built with the `mutate` profile and run
against engine_routes2 alone (frame.rs's also against frame and
framemisc), by line (the 6CB53 arms are the same text in several places;
mutate.py needs OLD unique, so a line-numbered rename did them).

| file | arms | caught | not catchable |
|---|---|---|---|
| engine.rs | 34 | 25 | 9: 5 equivalent, 4 unreachable |
| frame.rs | 2 | 2 | 0 |

Caught (by engine_routes2): 880F8, 3EEE0, 9D8BD, 50069, the group's 3F09F,
3EC2A and 7CA1F, 12FCE (pictures_call), 8F31F and 9AC43
(FrameHooks::screen), Vid's 994F0, 9957D, 69B0E and 69B53, the town map's
27A10, 2814E and 28547, the save screen's 9DC59, the bank's 6B987, the
travel buttons' 7F2A8, 7F1E3, 1DD39, 1DF08, 1DFA2 and 7DDC9; frame.rs's
40C87 and 2F490.

## Not catchable

**Unreachable (another route answers the address first, always):**

- 1203, the group's **7CBA1**: `enginedraw::answer` returns Some for 7CBA1
  (src/enginedraw.rs: `0x7_CBA1 => Some(msgline::line(..))`), and it runs
  in `Defaults::answer` before the second match; the message is kept by
  the `if addr == 0x7_CBA1` push above it, not by this arm.
- 1203, the group's **7CB4F**: `engineui::route` answers it (and keeps its
  text) before (src/engineui.rs).
- 1213, **C2D81**: `view::route` (the first route in `answer`, no guard)
  answers it as `xnworld::cell` (src/view.rs). `location_at` behind this arm
  is never reached.
- 2752, **392AD** in Screens' MakerHooks: no MakerHooks caller passes 392AD.
  The item maker's frame runs the pick list as `clickscreen::run`
  (itemmaker.rs frame_body), and the only `call(m, 0x3_92AD, ..)` sites are
  turnmisc.rs (BuildingHooks), potionmaker.rs (PotionHooks) and frame.rs
  (spellmaker's poll_list): none through MakerHooks.

**Equivalent (the fall-through runs the same port with the same
arguments):** each falls to `Defaults::answer`, where no route before the
generic arms answers these addresses (checked: view, enginemove,
enginerare, engineaudio, enginetime, engineturn, engineui, enginequest,
enginelast, engineequip, enginestart, engineservices, engineworld,
enginekludge, enginesheet, enginedraw, sky - engineequip's 6CB53 is its
own By adapter's, not its route), and then:

- 1305 (Dolling), 2526 (SaveScreenHooks), 2899 (ButtonHooks): **6CB53** ->
  `if addr == 0x6_CB53 { disk::load_file(m, self, a(0), a(1)) }`, the same
  load. The callers pass (name, 0) or (name, dest), the same two words.
- 2529 **A00CB** and 2530 **9DEA7** (SaveScreenHooks) -> answer's own
  `0xA_00CB => clib::read(a(0), a(1), a(2))` and `0x9_DEA7 | 0xA_3917 =>
  clib::close(a(0))`, the same calls.

They differ only where `answer` returns 0 before the port: a caller's
`stop_at` or `stubbed` naming the address (test conventions; no test does
this for these addresses), or a machine already stopped (after a fault,
where nothing more is compared).

## The travel test's checks (against the original)

Two of fin_d_travel_buttons_run's first checks failed. Neither was a port
bug: in both, the test's setup didn't reach the path it meant to test.

- **The question answered yes ([196271] 1):** the test wrote [1962A2] 1 to
  have begin (9C3E7) ask. But 3C6F1 (leftbehind.rs, run for real) clears
  [1962A2] first and sets it only for something left behind. So the
  question was never asked, and [196271] stayed 0 in the port (probed:
  3C6F1 answered 0, [1962A2] 0 at the test; nothing wrote [196271]).
  - The original does the same. In tests/vectors/leftbehind.txt
    (gen_leftbehind, unicorn), 563 cases poke [1962A2] nonzero, and in the
    118 with nothing left behind the original leaves it 0 (case 1: F3h -> 0,
    3C6F1 answering 0).
  - Once asked, the original travels only on answer 1. Of
    tests/vectors/travelbuttons.txt's begin cases, all 11 asked with 1
    travel (9CEC4), and the 3 asked with 0 or 2 don't.
  - The test now puts an item (kind 0Bh, block byte 5) in the world's
    list, so 3C6F1 finds it and the question is asked. It checks
    [1962A2] 1, then with 7DDC9 stubbed (no box) [196271] 1 and the map
    closed.
- **The fare paid:** with the scene's options 229h (no inns bit 10h, no
  sea), 9D61E's fare is 0, so the gold doesn't change.
  - The original does the same: 18 of travelbuttons.txt's begin cases pay
    `7f1e3 0`, with the fare from 9D61E, which runs for real there.
  - The test now sets the inns bit (a fare above 0) and checks the gold
    is 1,000,000 less that fare.

## Found on the way (outside row D)

**The town map's note editor hangs under a feed.** A click on an empty
town-map cell (28547) edits a new note: 8C2D7, which enginelast.rs routes
under a feed to `textfield::editor(m, d, ..)` with `Defaults` itself as
the hooks. The editor's loop waits for a key, showing each frame with
CDD81 (src/textfield.rs editor). But `Defaults::answer` gives CDD81 only
its default 0 and presents no frame (only the Screens/By adapters
present there). So no new input ever arrives, and the loop never ends.
fin_d_town_map_runs, run with 8C2D7 not stubbed, hung until its
900-second timeout killed it (exit 143). The fix belongs to whoever owns
enginelast.rs's 8C2D7: give the editor hooks that present on CDD81, as
Screens' ModalHooks does. Until then the test stubs 8C2D7 (the editor
has its own test, tests/textfield.rs).

## Checks

After merging master (d8786f3; its only engine.rs change, fin-A's talk key
hook, moves no line):
- quick.sh engine_routes2 engine_routes travel townmap: exit 0.
- LEAKCHECK=1 test_all.sh on engine_routes2, engine_routes, engine_travel
  and townmap: 4 binaries, 0 failed, exit 0.
- cargo clippy --release --all-targets: exit 0, no warnings.
