# fin2-e: CE8A0 in the Engine (audit-7 Remaining 1)

## The item

`ControlsHooks::mouse_get` for `Defaults` and the details screen's call
both answered CE8A0 (XnGine's mouse sensitivities read, int 33h 1Bh) by
address, leaving the two bytes as they were. That was more than a missing
note. The details screen 43F9C reads the sensitivities through CE8A0 and
divides each by 6, so with the bytes left alone every visit divided
BETAPLYR.DAT's sensitivities again: 5 became 0 the first time.

## What changed (src/engine.rs)

- `Defaults::answer`: CE8A0 runs its port, `xninit::mouse_get`, which is
  tested against the original by gameinit and optscreens.
- CE88D (the speeds set, int 33h 1Ah) stays a stand-in, still counted and
  still under its `stubbed` note. `Defaults` now records the two speeds it
  was passed, as the mouse driver would (`mouse_speed`).
- `Defaults`' `XnHooks::int`: 1Bh answers BX and CX with the speeds last
  set, or the driver's power-on 32h each before any set. DX's threshold is
  left alone because CE8A0 pops EDX over it (`dis.py CE8A0 CE8B2`: `push
  edx; ... int 33h; pop edx; mov [edx], cl; pop edx; mov [edx], bl`).
  Every other call keeps harness/dos.py's model.

The two paths reaching CE8A0 are init.c's (controls.rs, only when the
controls file doesn't open, which the shipped Z.CFG's `betaplyr.dat`
never causes) and the details screen's. Both go through
`Defaults::answer`.

## Test (tests/engine_mouse.rs)

- `the_read_gives_back_the_speeds_set`: after CE88D(48h, 1Eh), CE8A0
  stores BX's byte (48h) at its first address and CX's (1Eh) at its
  second. CE8A0 isn't answered by default, and CE88D still is. A fresh
  `Defaults` reads 32h, 32h.
- `the_details_screen_keeps_the_files_sensitivities`: under a feed, 43F9C
  (stopped at its first arrow 8059B) leaves 195E7C/195E7D at
  BETAPLYR.DAT's values. Before this change they became 0.

## Mutation check

9 applied, 9 caught (`target/fin2e-mutants.txt`, against engine_mouse):

- the 1Bh test (1Ah instead, or never);
- each power-on speed;
- BX and CX swapped;
- CE88D's two speeds swapped, or not kept;
- CE8A0 answered by default instead;
- its arm renamed.

## Checks

Master was already merged into the branch, so the re-merge changed nothing.

- `tools/quick.sh engine_mouse engine_controls optscreens controls
  gameinit`: exit 0.
- `tools/defaults_inventory.sh`: exit 0, 43 addresses (7 noop only), down
  from audit-7's 44. CE8A0 is gone, and CE88D is still a default under its
  `stubbed` note. Every Engine test and the turn blocks passed.
- `TESTS="engine_mouse engine_controls optscreens controls" LEAKCHECK=1
  tools/test_all.sh`: 4 binaries, 0 failed, exit 0. No generator changed.
- `cargo clippy --release --all-targets`: exit 0, no warnings.
