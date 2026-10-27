# Services part 2: the bank's 3D view, the spell shop's pixels, merge_gens

## merge_gens listed `services` twice

The duplicate wasn't made by a merge: the services round's own first
commit (`30efecf`) already had `services:$G:1:1500` twice in GENS (a hand
edit), and `tools/merge_gens.py` carried it through each merge after it,
because it never deduplicated a side. Now:

- `merged()` keeps each name's first on either side, then takes the
  argument rules as before (the side that changed it since the base);
- a diff3-style base section (`|||||||`) inside our side is dropped;
- `python3 tools/merge_gens.py --selftest` checks seven cases: each side
  adding its own, both adding one with different arguments, only ours or
  only theirs changing one, a side listing a name twice, and diff3
  markers;
- `tools/regen_check.sh` refuses a GENS list that names a generator twice
  ("GENS lists these twice: ...", exit 1).

## The bank's 3D view 6C29B (`src/bankview.rs`)

Drawn by both offer pages after their text:

- the far plane [CEA24] 100000h, the fog off (14D23C(-1), fog.rs), the
  light scale 3F00h;
- XnGine's camera: no turn, the eye at (0, -64h, -distance); the distance
  [1A41E0] moves 8 with the zoom keys [142314] (in) or [142315] (out),
  kept in 64h..7D0h (signed);
- the view set up (135E90, 12A4F0, 136AB4, 137000, 137725 through
  view.rs's routes);
- the records (42h bytes: word kind, byte number, +4 the model, +24h..
  the place, +34h the time drawn) moved round the place of the *last*
  house (kind <= Ah) or ship (19Fh); with none, the original's three
  locals hold what the stack left;
- the first record whose model loads (8523E(kind, number, region x 4 +
  the climate's weather byte), by address: the Engine's model cache)
  stamped with (clock & 7FFh) << 4 & 7FFh and queued (1401D4,
  `view::queue_model`); only that one;
- XnGine's frame 12A870(2); refused ([132F58] or a nonzero answer) the
  flag cleared and the textures reset (135E39);
- the records moved back.

A model the archive hasn't ("Code: %d not found in arch3d.bsa") ends the
game through the fatal box; `exit_code` doesn't set `stopped()`, so the
view checks it after each outside call (`done`) and stops there, as the
original does.

The Engine routes 6C29B in `engineservices.rs`, with a stale centre of 0.

**Tests** (`harness/gen_bankview.py`, `tests/bankview.rs`, `bankview:$G:1:60`):
60 cases on Privateer's Hold, 24 in the town (23, 0), all exact on the
screen, DGROUP, XnGine's state C0000..160000 (masked as automap's) and
the records. Real models: ids from ARCH3D.BSA's index (houses kind
0..Ah, ships 19Fh), numbers naming none, other kinds; half the cases put
a loadable house or ship first with the rest of other kinds, so it is
drawn at the centre; distances mostly 200h..7D0h, the clamps' edges now
and then; the refused flag in a fifth. 49 of the 84 frames draw a model;
the rest end at the fatal box (11) or draw nothing in view. The stale
centre is logged at 6C39A (before the first loop) and fed to the port.

**Mutants** (`src/bankview.rs`): 45; 39 caught.
- The first sweep missed 8; one was a generator gap: the stale centre
  was logged after the first loop (already the centre), so a port that
  never took a centre matched. Logged before the loop now, caught. The
  refused path wasn't reached; with [132F58] set, the textures' reset is
  caught.
- Equivalent (6): the clamps `<` vs `<=` 64h and `>` vs `>=` 7D0h (they
  only write the value already there); the upper clamp unsigned (a
  negative distance takes the lower clamp first); clearing [132F58]
  (135E39 clears it itself); `r != 0` alone (12A870 answers nonzero
  whenever [132F58] is set); dropping 136AB4 (the scene session's shader
  slots are already as it sets them).

## The spell shop pixel-exact

The shop's drawing was stubbed and logged; it now runs for real on both
sides: the picture copy 144F68, the font 12DB50, the texts 7CA1F and
7CA85, the spell icons CD20E and the icon strips CE31C (screen.rs,
spellbook.rs, image.rs on the port's side). The generator sets the
screen's row table 142950 and clip 142940, resets the font state
(12DB00), loads FONT0000..4 at 1E40000, a random icon sheet [195B88] at
1E60000, and fills the pictures with random pixels (at 1E80000, 10000h
apart; a `fill:addr:len:seed` write both sides make alike). The whole
screen is in the digests already.

- A glyph of height 0 draws rows on down memory; the original is now
  stopped at 20000 rows of a call (`bound.count`, as gen_glyphs and
  gen_frame do; screen.rs ROW_LIMIT): 142 bound lines.
- The freed and absent pictures are rarer (1 in 5, from 2 in 3), so more
  cases draw to the end.
- 1050 cases: 766 ok, 142 bound, 142 fault, all exact.

## Tavern and inventory leftovers: dead

`tools/coverage.py` lists tavern.c 1F7B3, 1F89F, 1F958, 1FA3A, 1FAB2,
1FB3F and inven.c 95EDB, 98573 as unreached; `tools/rawrefs.py` over
them: four have no reference anywhere in the image (as a dword or an
E8/E9 call), the other four are referenced only from among these eight.
Dead code; not ported.
