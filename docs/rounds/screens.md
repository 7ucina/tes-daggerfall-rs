# Screens: XnGine's 2D drawing and text, frames compared pixel-exact

The first round of the presentation phase. Approach: not a save game (the
game has none, and running the original's new-game path to a screen means
the boot and video init, unported) but the method the core uses, one level
up: the screen-drawing routines run on both sides with XnGine's 2D
primitives REAL - in the emulator the original's, in the port
src/screen.rs - onto a 320 x 200 palette-index screen buffer, and the
frame's digest is compared. Game state comes from the existing sessions
(booted, pool world) and the real game files (FONT000n.FNT loaded on both
sides where XnGine's loader puts them).

## The screen (src/screen.rs)

[143550] the buffer, 142950 the rows' offsets (a dword a row), [142930]
the pitch, the clip rectangle [142940] x0, [142944] y0, [142948] x1,
[14294C] y1 (exclusive), signed coordinates. Palette indices only (the
palette, VGA ports, is presentation: compare indices, as Arena did).

Ported: the clip 144E00; the fill 144D00 (unclipped, [12B508]); the opaque
copies 144F68 / 144ED8 (source stride) / 144F28 (record); the read-back
144E84; the transparent copies 144FB4 / 144F48 (record) with the unrolled
self-patching loop 14501C (a `ret` written at the row's width); the clear
143914 (driver 0: 143924, whole rows of the clip's height with the fill
dword [149980 + colour x 4]); text: the font select 12DB50 and reset
12DB00, the string 12DBCC, the glyph 12DC44 (self-patching: shift count
and row step in its own code, which the port writes too), the character
12DBA0, and the game's wrappers 5A577 (shadowed), 5A5D2 (centred), 7CA1F
(two colours), 7CA85 (centred, two colours). HudHooks' drawing defaults to
these.

Kept bugs: a left-clipped glyph's shift is 16 plus the width LEFT, made by
adding 16 to the width's low byte, which also widens the glyph by 16
pixels of shifted bits; EAX's high half reaches the pixels when that shift
is under 16; a glyph's pixel count is its width's low byte; only 21h..7Fh
draw (a signed byte compare leaves 80h up out); a height-0 glyph or
0-height fill counts 2^32 rows.

Modelled environment: a dword store over the top of the address space
writes its bytes below the top first (unicorn's store). Not modelled: a
transparent row wider than 640 (only with a clip rectangle wider than 640:
its `ret` would land past the unrolled block), another video driver
(143914 with [142923] != 0), a missing font (12DB50 exits to DOS).

## Tests and frames

- screen (gen_screen, 3040 lines): each primitive alone - random
  rectangles about the clip edges, odd pitches, narrow/negative clips,
  pictures a quarter 0, screens under the top of memory (faults),
  zero-height fills (hangs); aim block 1: rows 639..641 wide.
- glyphs (gen_glyphs, 3060): the five real fonts and a synthetic one
  (widths 0, 16, 17, 255, 256, 300; heights 0..40), strings with spaces,
  CR/LF, bytes 80h up; height-0 glyphs bound at the 20001st row of a call
  on both sides (bound.count 12DCF8 / Machine::count_bound); aim block 1:
  a glyph exactly at the clip's right edge, an empty-width clip.
- hudscreen (gen_hudscreen = gen_hud PART 'screen', 2200): the HUD
  (5CE17: view copy, weapon hand, hand icon, face, compass with needles,
  three bars) drawn for real on a screen that starts as a random picture -
  the WHOLE frame pixel-exact, 4 fault frames.
- restscreen (gen_restscreen = gen_restloop PART 'screen', 800 frames:
  673 ok, 119 faults, 8 bound): the rest screen's frames (7193D: the
  clear, the HUD, the rest image, the hours in font 4) drawn for real on
  the game's full-screen clip (0, 0, 319, 199 - the game writes C7h:
  269F1, 9B667), the frame's digest compared; restloop.txt unchanged.

Port fix: a drawing call that faults inside its own guard stopped the
original; hud::draw now gives None once the machine has stopped, and the
rest frame stops after each drawing call that stopped it (the port had run
on into the rest loop, endlessly, after a bar picture near 4 GB faulted).

Harness findings: a transparent copy that faults mid-row leaves its `ret`
patched in the code, and a host-side restore doesn't invalidate unicorn's
translations of it (gen_screen restores the block and flushes TBs each
case); the glyph routine's code bytes carried over between cases on both
sides (each case now starts from the image's).

## Mutations

screen.rs primitives 15/28 (13 equivalent: the clip's edge tests only
decide whether a zero-size rectangle passes, which copies nothing; the
transparent loop's fault stop only skips rolled-back writes); text 25/29
(4 equivalent: a glyph at y1 is rejected before any write; the start x
always equals x; EAX's argument matters only after a left clip reloads
it; the doubled row limit only moves rolled-back writes); HUD defaults
3/4 (the stride argument: its only caller passes 0, gen_screen covers it);
clear 2/3 (the driver test: only drivers other than 0 differ, not
modelled); 7CA85 2/3 (its colour restore: the rest screen sets 92h and
draws in 92h). A first rest setup with a 200-row clip read rows[200], past
the table, so the clear counted 0 rows and its mutants survived - with the
game's clip they're caught.

## Feasible next, and the plan for the remaining screens

1. Real art: the image loaders (CIF/IMG/RCI files, 6CB53 and XnGine's
   C0E24) so pictures come from the game files on both sides, not random
   bytes - then the frames are the game's screens, not just its drawing.
2. Screens whose state is already ported and whose drawing is now these
   primitives: the inventory window 92ED8 (needs the item pictures
   93A6A/93BD9 and marks 93DCB - small game-side routines over 144FB4),
   the spellbook, the character sheet, the custom-class screens (custom.rs
   routes 144FB4 already), text boxes (7CD98 draws through CD0F1 and
   5A54A), the tavern - each a PART of its existing generator, the drawn
   callees routed to src/screen.rs as tests/restloop.rs does.
3. The video init (palette, driver selection, the present/flip 143914's
   siblings) once a frame is to reach a window: the front end shows the
   palette-index buffer through the game's palette.
