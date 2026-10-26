# Screens 3: the paper doll and the inventory screen's gold

## The paper doll 58E15 (src/doll.rs, gen_doll / tests/doll.rs)

char.c's paper doll, only when [1940D8] bit 8 is set (then cleared): the
background (SCBG%02dI0.IMG; WOLF00I0 / BOAR00I0.IMG for races 9 / 10) to
the screen and to the background buffer [147954] (cleared first; its
address to [CB24E], where CD291 takes its FFh pixels); the body
(BODY%d%dI%c.IMG: sex bit, race - a vampire's +1F2h -, '1' with [195BF8]
bit 4) drawn transparently; the face (FACE%d%dI0.CIF record [player
+80h]; VAMP00I0.CIF record (sex ? 0 : 8) + +1F2h; WERE0%dI0.IMG) drawn
for races under 9 and copied to [195B78]; for races up to 8 the worn
items of slots 0Ch..1Ah of kinds 6, 0Ch, 2, 3 (kind 3 through a copy at
199B54 + k x 6Bh) sorted by draw order +42h into the list at [199B50]
(slots at [199B4C]) by 5978F, the first hood / cloak back (kind 6 sub
0Dh/0Eh, kind 0Ch sub 9/0Ah) again from a stack copy (order 0, picture
stepped back by 5E7FC), drawn back to front by 59909 / 595DF: CD291, or
the sprite C0700 for an item with +43h = 1Ah and +45h = 6, then the
slot's colour (+40h) into the click mask [195B74] by CD262; the figure
read back into [195B64] (125 x 197 at x + C0h, y + 1); [195B80] reset;
4D195 on [195AA0].

XnGine's CD291 (unclipped; 0 clear, FFh the background's pixel, else
the shade table with its low byte the pixel; 140h a row) and CD262 (the
mask, 7Dh a row) are ported with it; image.rs exposes C0A36 as
unpack_rows.

Cases: gen_doll, 400 on a booted machine: random players (races 0..10,
sex, face, vampire race, body letter), 0..15 worn items of the kinds
above (hoods and cloak backs, kind-1Ah/6 sprites, orders at 0/80h/FFh),
one item picture from 135D00 (plain rows, about a fifth clear, some FFh),
an unaligned shade table in a quarter of the cases. 6CB53 is answered
with the named file from ARENA2 (the real SCBG/BODY/FACE/WERE/WOLF/BOAR/
VAMP), A0024, 135D00/135E39 and 4D195 logged. Compared: the screen, the
background, work, mask, face and doll buffers, the player, the items,
DGROUP and the stack copy. 60 fault lines (the doll buffer or mask at
the top of memory, picture rows far below the screen, a face walk off
memory) compare state up to the fault.

Mutations: 48/48 (the shade table's low byte needed the unaligned
tables).

Not wired: the inventory screen (gen_invscreen) still stubs 58E15 - its
file loads there would need 6CB53 real on both sides (the port's DOS
model with ARENA2's files) or the same answered-load hook routed through
invwin's ActionHooks.

## The gold's picture 93BD9 (invwin::gold_picture)

Record 3 of the CIF at [1AA440] fitted to its cell less 4, its rows
copied 100h apart into the work buffer and drawn by C0700 (flags 0);
then the carried weight (47F95, real) printed into [1903A4] and written
in 91h / 9Ch at the corner of the cell whose row is the picture's
HEIGHT - the copy loop's counter left over (kept bug). Runs for real in
the inventory screen (gen_invwin PART 'screen' no longer stubs it): the
50 invscreen lines that reach the gold changed (the stub's call gone,
the gold drawn), every other line byte-identical.

Mutations 12/15 caught; misses unobservable: the copy's and the call
site's checker line numbers (overwritten by the weight text's checked
calls before anything reads them); bh - 3 vs - 4 (the gold picture and
the cell table are fixed game data, never at that edge).

## Remaining

The spellbook screen, the text / message box, the character sheet; the
paper doll inside the inventory screen; the 4 open image.rs mutants
(screens-2.md); C0700's other callers.
