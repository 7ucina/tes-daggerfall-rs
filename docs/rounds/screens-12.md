# Screens 12: kludge.c's live routines and the screens' table-reached leftovers

STATUS round 3 (kludge.c) and round 4 (the screens' leftovers from
`coverage --classes`, the "hooked" and "none-table" rows). Every routine
below has a port, a generator against the original and a bit-exact test
(1200 cases each, faults included), and the Engine routes it.

## kludge.c (src/kludge.rs, gen_kludge, tests/kludge.rs)

- 3B1D6 / 4579D, the new game's kit. While it runs, [1940D9] bit 8 is
  set. The class's group goes in at 0Ch or 6 (the player's +40h bit 0),
  with its weapon and armour 45A1D(.., 8/0Ah, 1) and (.., 18h, 1). Then
  the race's pair at 17BABC: an item and its count, with +7F = +7D + 10h
  and +6B = 0Fh. A pair of FEh gives arrows instead (973B3) and FFh gives
  nothing. Last come the spellbook (45A1D 1Bh) and the race's spells.
- 45FFB, the race's spells: races 0..6 use their own row of 17BB3F, and
  race 12h uses row 1 when 45EB1 finds a spell. Each spell becomes a
  kind-9 object that copies its record from [195B04] (checked memcpy,
  kludge.c 246h). 45EB1 tests the 12 bytes at +10h against the 6 ids at
  17BB39.
- CAE1C, the debug pick list's dispatch through table CB00C, and its
  handlers: 44EE0 (1D739), 44EFD (reputation 10..59), 44F3A (the clock
  + A8C0h), 44F5C (the sheet), 45B41 / 45B60 (the [1940D6] toggles),
  45B7F (a random monster, "Picking from %s.") and 45C6B (quest
  debugging). Entries 4..7 and 11 go by address; 13 and up are a bound
  stop.
- Engine: src/enginekludge.rs. 45A1D runs invuse's make_carried, or
  make_equipped when ECX is nonzero. 973B3 runs invwin's add_arrows,
  8E6C5 runs object::find_item, and 8DCE3 / 8EB88 run object's ports.
  tests/creation.rs stubs 3B1D6 on the Engine's side because
  gen_creation stubs it on the original's.
- 45F25 / 45F8F (the reputation and skills cheats) are dead (audit 3).

## sheet.c (src/sheetbuttons.rs, gen_sheetbuttons)

- 3BAD0: the name box.
- 3BB48 / 3BD06 / 3C4A0: inventory, spellbook and logbook. Each waits
  for the button's release, closes the sheet (3B436) and then sets
  [1940D8] bit 20h.
- 3BC48: the factions' list.
  - The walk 8E3F7 and the line 3BB8D run for real.
  - The faction's name comes from 192EE + 3 and the rank's from the
    17CEF2 tables.
  - If there are no lines, message 13h is shown.
  - The box's width [178A08] is FAh while the list shows and 136h after.
- 3BD44 / 3BD65 / 3BD89: the skill lists, 3BDB0 with (0,0), (3,0) and
  (6,1).
- 3C400: the class's help, then the biography (255B7), then
  info00i0.img reloaded.
- 3C522 is an empty routine. The left-behind notice is 3C4DE, already in
  smallbits.rs.
- 3C53A: an attribute's button. Its message id is a zero-extended byte
  (cwde of AX after `xor eax,eax; mov al`).
- 3C9C1: a trainer's offer. Within 2D0h minutes of the last one,
  message FB7h is shown. The price is level × 100, times 4 outside a
  guild.
- 3D3F0 closes TEXT.RSC.

## career.c (src/biography.rs, gen_biography)

- 255B7, the biography viewer: lgbk00i0.img and BIO.DAT are drawn 21
  lines a page. A fresh left click strictly inside a button of the table
  at 17A002 acts: the first two buttons are page up 25539 and page down
  254E2, and the third closes the viewer.
- 2576B draws the page. It copies the picture (checked memcpy career.c
  203h), draws the lines with 7CA1F and reads the mouse.
- 2581C counts the lines.
- 24BD9 is the background's random answer (7D6AE).
- The generator's mouse plays a script. After the script ends, it lets
  the button go and clicks the third button, so every screen ends.
- The Engine runs 255B7 only with a feed, as with the other modal
  screens. Without one, nothing could close it.
- Not ported: 252C7 / 252E2, two empty one-argument routines nothing
  reaches.

## Small routines (src/screenbits.rs, gen_screenbits)

- icons.c 5D3DB .. 5D583: nine one-call buttons.
- logbook.c 6AB2B / 6AB67: page back and on, with sound CDh.
- logbook.c 6B072: an entry's word cleared.
- pickbook.c 420AF / 420CE / 420F0: 4204E(0/1/2). The Engine already
  reaches these through spellbook.rs, so they are not routed again.
- click.c 75AE9 / 75B18 / 75B3F / 75D73 / 75D9A / 75DC1 are routed
  here.
- click.c 75E7B / 7606C are tested here, but engineui.rs already routes
  them.
- book.c 5A54A: 12DBCC with words.

## Mutation

- kludge.rs: 61 mutants, all caught but two equivalent ones. 45B7F's
  progress byte [190CE4] runs through steps 2..6 before the final 7, and
  no stub faults after step 2, so only the 7 can be seen. A first miss,
  the kit's closing [1940D9] & F7h, was caught once gen_kludge
  randomized [1940D9].
- sheetbuttons.rs: 59 mutants, all caught but three equivalent ones:
  - 3BB8D's sign extension of the faction id (192EE truncates to a word
    either way).
  - [178A08] FAh, always overwritten with 136h after the stubbed box.
  - 3C400's 97979797h mark, always overwritten by the reload.
- biography.rs: 41 mutants plus 4 rerun after the generator gained
  boundary clicks and a top line below the text's start. All caught but
  two equivalent ones: signed and unsigned address compares are the same
  under 2 GB.
- screenbits.rs: 37 mutants plus 3 rerun (the bytes after [1A4C9D] are
  now randomized). All caught.

## Left

- book.c 5A1C8 (hooked) and 5A3BC (none-table): the book's text pages.
  Both are larger, with a sprintf and the work buffer.
- question.c+ 51B3E: the film, 443 bytes.
- automap.c+ 28DFD .. 297BA (hooked): left to the helpers round.
- click.c's other hooked rows (75B3F's kin are done; 75E7B / 7606C were
  already routed).
