# Pictures, round 2 (R45)

## 135D00, the picture-record lookup: already ported

The task named 135D00 as a hook everywhere. It isn't unported: the
pictures round ported it (`picture::fetch`, with 135DE4 `header`, the
loader 135EAB and the frame atlas) and tests/picture.rs checks it. What
the render paths have is a *trait method* (`TerrainHooks::picture`,
`PolyHooks::picture`, `RenderHooks::picture`, `FlatPolyHooks::picture`)
that only tests implement, plus by-address `call(0x135D00, ..)` in the
screens and builders. The single by-address default is the Engine's
answer in src/engine.rs (135D00 -> the zeroed stand-in record PICD,
135DE4 -> PICREC). Routing that to `picture::fetch` needs the Engine to
hold XnGine's texture state (texture heap, drawer pool 15C200, the
record table 132F6C) - the 3D back-end wiring the engine3d round owns -
so this round left engine.rs alone.

For whoever wires it: 135D00 returns EAX the record and CF clear, or
EAX 0 and CF set (135DDF) where the load failed or had failed before
([132F58]). `fetch` gives `Some(0)` for that; a `(u32, bool)` hook
(terrain) is `(r, r == 0)`, an `Option<u32>` one (poly, flats) is
`(r != 0).then_some(r)`. `None` from `fetch` is the game having ended.

## The magic-item list (icons.c): src/icons.rs

Ported bit-exact from the disassembly:

| routine | what | port |
|---|---|---|
| 5D74A | open: the pick list 1A9AB8 set up (8CA9A), the player's usable items listed; none: the list freed; else paused, [1940D4] bit 5, MAIN02I0.IMG, shown, the screen saved | `open` |
| 8E3F7 + 5D5A5 | the walk over the player's tree; an item (kind 2) not under an equipped container nor directly in [1959E8], a filled soul gem (+67h/+69h 1, child kind 1Fh: "%po") or with a use at 0 among its ten (+8Ah, to an FFFFh: "%it"), named (4633F) into the list and noted at 190DE4 | `walk`, `visit` |
| 5D876 | the frame: the saved screen back (A1023), the picture (144F68); escape or the right button: once let go, closed; else 8CFE6: a choice closes and uses the item (94FA8), anything else draws the list (8D497) | `frame` |
| 5D97C | close | `close` |

Hooks: 6CB53, 94FA8, 12B136 (the mouse polled while a button is held),
the escape spin at 5D911, 144E84 (never reached: the list isn't drawn).
The two waits take the hook to let go; a hook that leaves the key or
button down is the original's endless wait: `bound_stop`.

harness/gen_icons.py -> tests/vectors/icons.txt, tests/icons.rs: 720
cases, all exact (open: 674 ok, 46 fault; frame: 561 run, 558 ok, 3
fault). Random trees of up to 19 objects (containers, soul gems, the
slots and [1959E8] holding containers, names with %, groups/kinds/flags
around the template lookup), then the input (mouse on the list or its
arrows, buttons, held, arrow/enter keys, escape, tick, scroll). 120
aimed cases on their own stream: the picture at the top of memory, a
link (+37h, +3Fh, +43h) or the player past it, the picture's x, y or
height past 7FFFh. Compared: the screen, DGROUP, the colours, the scan
codes, the heap, the font's state, the objects. Byte-identical with
LEAKCHECK=1; the leak-checked test passes.

Mutants: 52, 46 caught; the first pass missed the count reset (now
seeded) and six equivalents:
- the file/line tags of A00AF, A0024 and A1023 (0x166, 0x18C, 0x170):
  they only reach a message when the heap fails;
- `p != FREED` / `s != FREED` in close: after a successful open the
  picture and the saved screen are real blocks (6CB53 returning the
  freed mark faults in the frame's blit before any close);
- `k as i16` vs `as i32` on 8CFE6's answer less one: the high word is
  the entries' address (positive) and the low word past 7FFFh needs
  32K entries (the list holds 200).

Not wired: frame.rs still reaches 5D876 by address (the routing round's
file); the Engine's input feed for a modal list is routing-2's.

## Spell effects 8B080 (spfx.c): not a screen

8B080 draws nothing: it is the pending-action dispatcher. With
[195B2C] = 1 (and mode not 8) it saves (7E0FB) or loads (876AD,
7E14E) per [196271]; otherwise, with bit 2 of [1940D4] and 392AD
non-negative, it calls the routine at [195B2C] and clears it. Left for a
logic round.
