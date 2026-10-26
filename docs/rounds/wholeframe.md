# Whole-frame round: the Engine's whole turns against the original's

## The comparison: gen_turns / tests/turns

`harness/gen_turns.py` runs main's loop for real on the scene session
(harness/scene.py): 101BE back to 101BE, i.e. the frame 1025B with the
HUD, the 3D view and the messages, then the compass, CE7BB, the input
425F2 and the palette. It does this for 8 turns in a row on two starts:

- Privateer's Hold;
- outdoors at (17, 179).

Each turn's input is written first exactly as `Engine::turn`'s
apply_input writes it:

- the scan table;
- the mouse buttons and motion;
- a BIOS tick;
- 8 of XnGine's timer counts.

Only hardware is stubbed, and the Engine's defaults answer the same
addresses:

- 12B47E and 12B136, the mouse driver. Left real, 12B136 reads INT 33h
  and put the cursor at y 199.
- CDD81, the palette after the retrace.
- 13A52, the screenshot.
- C7F00, the DOS time slice.
- 2B5EF, qcom's debug window.

Lines are:

- `setup | dg` for DGROUP as the scene left it;
- `turn N | input | ok | screen .. dg ..`.

`tests/turns.rs` plays the same turns through `Engine::scene_at` and
`Engine::turn`. All divergences are printed. The assertion is a ratchet:
`MATCHING` holds each block's run of leading turns whose screens match,
and it must equal that exactly. A fix raises the number.
`TURN_PNG=prefix` dumps both sides' screens and DGROUP on either side,
for diffing. `TURN_DEFAULTS=1` lists what the Engine answered by default
in the set-up and in the turns.

## How many turns match

| Block | Screens matching | DGROUP matching |
|---|---|---|
| Privateer's Hold | turn 0 of 8 (from turn 1 the 3D view differs) | no turn |
| Outdoors (17, 179) | none (no sky) | no turn |

Before this round the dungeon's first turn already differed by 12374
pixels. The Engine drew no HUD, no messages, and none of the screens'
pictures reached by address.

## Fixed

These are routed in `src/enginedraw.rs` from `Defaults::answer`, and
before them in engine.rs:

- XnGine's picture copies 144ED8, 144F68 and 144FB4 go to the screen.rs
  ports. The HUD (hud.rs), the arrow and the screens' pictures were all
  defaulted to nothing.
- The font 12DB50 goes to `screen::font_select`.
- **The message lines are new, bit-exact, in `src/msgline.rs`:**
  - 7CBA1 puts a line into the first of 16 free slots, until 24h ticks
    from now.
  - 7CC66 draws the slots centred at A0h from y 2, then the extra line
    [195C3C]. It empties a slot once the clock passes its time, unless
    [1940DA] bit 0 is set.
  - Generator `gen_msgline.py` / `tests/msgline.rs`: 720 cases, all
    exact. Of these, 10 are bound lines where the glyph loop's row bound
    (screen::ROW_LIMIT) stops both sides, compared like a fault line.
- TEXT.RSC's records 4A6B5 go to `text::text_record`, for real. The
  start's "You pass a stack of firewood" was an empty string in the
  Engine.
- **The palette's way to the DAC** is new: `Defaults::dac` holds the 768
  6-bit values last sent.
  - 12D851: [12B500] set.
  - CD367: an 8-bit palette shifted to 6 bits in place, then 12D851.
  - 4FF2E: the game's palette [1997F4], [1940D7] bit 0.
  - The travel map's FMAP_PAL.COL now reaches the DAC, and the game's
    palette is back after the journey (`tests/engine_travel.rs` checks
    both).
  - `dagger-view` shows the frame in the DAC's colours once the game has
    sent a palette, and PAL.PAL before that.
- **The text field's set-up 8C566** (with XnGine's key flush 142790) is
  new, bit-exact, in `src/textfield.rs`:
  - Generator `gen_textfield.py` / `tests/textfield.rs`: 480 cases, all
    exact.
  - It is routed in the Engine. The field's frame 8C5C9 (the typing:
    8C462 keys, 8C6E9 the edit, 8C9D2 the width, 5A54A the text, 1531F0
    the cursor) is still by address. So the find prompt opens its field,
    but nothing can be typed into it in the Engine yet.

## What still differs

**Set-up.** DGROUP differs before any turn. These are the last writers in
the original (scene.py) that the Engine doesn't reproduce:

- 9DC3B: rand. The seed [1889F0] differs because the Engine's set-up
  draws fewer numbers through defaults.
- A9635: the heap's pointers [18D761], [1A4A58] (72A91 from 5033A).
- 76D61: the table at 1A4CA0, from 86BF6 and 869A1. The Engine
  defaults 76CF7.
- 69E1C / 69E28: the sound structures (12345678 marks at 1A3BD8..,
  FFFFFFFF at 1A5AD0). The Engine defaults 69D36, 86D37, 152B00 and
  152C40.
- 86D23 [19599C], 4635F [19972C], and 887E3 / 8673A / 1DE0D [196A81]
  and [196A9D].
- [1A5B88] is "MAPSAVE.SAV" in the Engine, where the original has
  "mapsave.sav". It is left: the save files are named from it.
- 1B53D8..1B551E is the C runtime's start-up stack, residue only.

**The turns.**

- Privateer's Hold, from turn 1: the 3D view (rows 0..153) differs.
  These also differ in DGROUP:
  - [196283], DF in the original: [12B504] takes it every turn.
  - [1A59D4].
  - [195B44].
- Outdoors: the sky 3478D / 3533F (sky.c, about 2.1K bytes) is
  defaulted, so the Engine's sky is black. The ground's colours differ
  too.
- Still answered by default in every turn:
  - 26476, 3478D, 3533F, 37014;
  - 3FC4B, 3FCBD;
  - 4259C, 44E89, 4BAE2, 50C23;
  - 5DA1D, 5DB95 (the compass's pictures from main's loop);
  - 64589 / 657B2 (in the dungeon);
  - 67D4F, 685EC, 68C06;
  - the sound: 6987B, 698EC, 69B7F, 6A54B, CDC99;
  - 6A319;
  - 76B50, 77B9E, 78235;
  - 7EED8, 80051, 8B080, 8F31F, 92903;
  - 99A37 (doors);
  - C9C70;
  - 152D00;
  - 234EB.

## Mutants

- **`msgline.rs`:** 25 mutants, all caught.
- **`textfield.rs`:** 14 mutants. The first sweep missed two, both real
  gaps in the cases, and both are now caught:
  - The checked copy's size is noted only with the memory checker on, so
    [188AAD] is now set in some cases.
  - The length's word written as a dword reaches the byte after the held
    key, which no case set. That byte is now random.
- **`enginedraw.rs` palette routes** (through `tests/engine_travel.rs`):
  6 mutants, 5 caught.
  - The DAC's `& 3Fh` is missed: every palette the Engine sends
    (FMAP_PAL.COL shifted, the game's) is already 6-bit, so it changes
    nothing here.
- **Not swept:** the picture copies and the font in `enginedraw.rs`.
  They call screen.rs's ports, which are checked by their own vectors,
  and tests/turns.rs's dungeon turn 0 screen covers the routing.

## Commits

See `git log` for the round's commits.
