# Screens, round 4 (R30)

## The paper doll inside the inventory screen

gen_invwin PART 'screen' now runs the paper doll 58E15 for real on both
sides (src/doll.rs `paper_doll` through tests/invwin.rs `DollVia`): its
file loads 6CB53 go host-side into slots as gen_doll does, A0024 and
4D195 are recorded, the face [195B78] and the shading [1AA600] are filled,
and the original's ESP at the call is logged so the port's stack copy
lands where the original's did. The 93BD9 item pictures stay skipped.
tests/invwin.rs `screen_matches_original`: 400 cases, all exact (the full
320 x 200 frame with the doll drawn).

## The message box 3DCF4 (src/msgbox.rs)

3DCF4 lays out a TEXT.RSC-style record and draws it:
- **Measure:** font 4 first; F9h changes the font, FBh the tab, F8h /
  FAh / FCh / FDh are skipped. A line's height is its tallest font.
  When the height passes A0h with more text to come, [199650] marks
  where the box ends.
- **Size:** the box is padded by 10 (and by 14h more for the buttons,
  [199664] bit 4), then sized to whole tiles, at least 2 x 2, and
  centred on (A0h, 64h).
- **Draw:** the screen is kept in a block and cleared. The nine tile
  kinds are drawn by blit, or by the transparent copy when [1940D5]
  bit 80h is set (that copy clears the bit). Then the text, in the saved
  colour with shadow colours 9Ch / 91h: FAh changes colour, FBh tabs,
  FCh / FDh switch centring, F8h puts the cursor at [195F36].
- **Finish:** the buttons 3F71B and 5F50B are hooks. The box is read
  back into a new block at *out and the screen restored.

3F630 `style` makes a style current (its pictures [199648 + 4n] and its
tile size from 17B630).

harness/gen_msgbox.py -> tests/vectors/msgbox.txt, tests/msgbox.rs: 690
cases (600 random, 90 aimed: styles 2, 3 and -1; heights landing on A0h
exactly, or passing it on the last line). 624 ok, 66 fault. All exact:
the screen, DGROUP, the colours 12B500..12B510, the box's block, the heap.

## The spellbook's page 41E7D (src/spellbook.rs `page`, `icon`)

The browsed spell's page:
- the icon, via XnGine CD20E (`icon`: 16 x 16 from the sheet [195B88],
  20 across, 16-bit offsets);
- the element and target pictures from [195B58] (CE31C);
- the name at (94h, 14h) (7CA1F);
- each effect's name and its subtype's name, centred on DBh, 26h apart
  (7CA85; the tables 182686 and 182752).

harness/gen_spellpage.py -> tests/vectors/spellpage.txt,
tests/spellpage.rs: 800 cases (670 ok, 130 fault), all exact.

The book's frame 4193C itself (the pick list 7D53F with its input loop,
the background 144FB4) is still drawn through hooks in tests/spellbook.rs.

## image.rs's four open mutants (aimed in gen_sprite.py)

160 aimed lines come after the 2000 random ones, which are byte-identical.
A new CIF kind FEh is built from the line's own fields (one frame of
literal or run rows).

| Open mutant | Aimed at | Result |
| --- | --- | --- |
| The idiv quotient at exactly 7FFFh | w (or h) 32767 over 256, the wide one left of the clip; 128 over FFFFh gives -8000h | `..0x7FFF` and `-0x7FFF..` caught |
| CDB7A's literal end, `>` vs `>=` | x + n = 320 a row above the screen | caught |
| The counts' high half | frames of height 0 | caught, both the run and the literal |
| The fit's sar vs shr | the dividends' sign (`sar edx,1Fh`): negative sides | caught for both dividends |

The fit's final `sar eax,8` is equivalent: only bits 8..23 of the
product are stored, and sar and shr agree on them.

## The leak check (LEAKCHECK=1)

Three pairs gave different vectors under LEAKCHECK=1, so their cases
depended on what earlier cases left in memory. All are fixed on both
sides, and every vector set is now identical with and without it:
- **doll** (from screens-3): 135D00's record RECBUF got only its header
  and rows written each case. It is now cleared per case, and the faults'
  top of memory, 1FF0000..2000000, is filled per case.
- **msgbox:** the same top-of-memory fill.
- **sprite** (the aimed height-0 frames): they now start at dy 210..379.
  A skipped literal with the high half set steps ESI back 64K at a time
  through memory no case restores. From that dy, every row after the
  first copies forward instead, through gaps that are now filled.

`TESTS="msgbox spellpage sprite invwin doll" LEAKCHECK=1
tools/test_all.sh`: 0 failed.

## Mutations

- src/msgbox.rs: 59 mutants, 57 caught, 2 equivalent (`>` vs `>= +1`;
  `>> 1` vs `/ 2` on box sizes that are never negative).
- src/image.rs aims: 8 mutants, 7 caught, 1 equivalent (above).
- src/spellbook.rs `page` / `icon`: 22 mutants, 19 caught, 3 equivalent:
  - the icon's word offsets, where a byte frame keeps q at 12 or less
    (two mutants);
  - `name != 0` skipped, where a null subtype name (390 of them in the
    table) is the empty string at address 0.
- tests/spellpage.rs: after the subtypes FEh and 0 were added, 670 ok
  and 130 fault.

## Remaining

- The character sheet: 3B1F3's loop, with
  - the text pass 3B6CF (sprintf through A0F5C, 7F349, 4A3EC, 801A4,
    3C81C),
  - the attribute rows 3C010 / 3C3A8,
  - the background CB552, and the doll 58E15, which is now ported.
- The spellbook's frame 4193C (the pick list 7D53F).
- C0700's other callers.
- 93BD9 (the third item-picture routine).
