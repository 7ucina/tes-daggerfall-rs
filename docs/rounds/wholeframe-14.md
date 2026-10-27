# Whole turns part 14: the scan table's width, talk's copy to the logbook

## The scan table's width (wholeframe-13's "left")

gen_xnpick, gen_equipmisc and gen_viewparts don't write XnGine's scan
table (142308) at all: their C8h values are the screen's height (200),
picked as rows (`r.randrange(0xC8)`, an object count, a clip). Nothing to
change; their vectors stand. (gen_turns's `spins` still searches
[142308, 142308 + C8h) for spin loops on a key byte: a search range, not
a write; narrowing it could change which spins are released, so it is
left.)

## Talk's copy to the logbook: 15F1E, 6B130, 6B24F (`src/logbook.rs`)

- **15F1E** (`copy_button`): talk's copy button; with copying on
  ([1966BB]) the conversation's text at [147954] + 95000 goes to 6B130.
- **6B130** (`copy_append`): copyfile.dat under the hard disk, opened if
  it's there (6CE7E, 6CDAB) else created (6CE0D), wound to its end
  (A006E). Each character goes out (A0B42) as it is, but a space once the
  line's summed width (5A442) is past F0h goes out as the local byte -
  still 0, so a NUL - and the width starts again. Then the text's NUL, a
  space and a NUL; closed (9DEA7); trimmed when the old length was past
  8000h.
- **6B24F** (`copy_trim`): loaded back through the data path (6CB53, into
  [147954], its length [C0BA8]); while the length is past 8000h the first
  string goes: the rest moved down by the checked memcpy (A1023,
  logbook.c 191h) - always A000h bytes, whatever is left - and the length
  drops by the string and its NUL; written back (6CD10).
- The port keeps 6B130's one-byte stack local at disk::SCRATCH + A100h.
- **Engine:** 15F1E and 6B130 routed in `enginelast.rs`;
  `engine_routes::copy_to_logbook_runs` (copying off writes nothing; on,
  the text, NUL, space, NUL appended to the install's copyfile.dat; 6B130
  directly appends again).
- **gen_copyline / tests/copyline.rs:** 900 cases, all exact (763 ok, 137
  faults compared; 209 reach the trim). Words and long runs, a synthetic
  font's widths (some negative, the space's and the spacing varied), the
  planted file round the trim's 8000h, the hard-disk and CD paths apart a
  fifth of the time, a fifth with the text running to the top of memory.
  Compared: the result, [C0BA8], each file written (name, length, fnv),
  the work buffer (A0000h) and DGROUP (less the C runtime's start-up
  stack).

### Mutants (`src/logbook.rs`'s copy code)

20 mutants, 17 caught. The 3 missed:
- `fd == u32::MAX` to `fd == 0`: unreachable here - the DOS model never
  refuses a create (only the C runtime's full handle table would).
- `old as i32 > 0x8000` to unsigned: equivalent (a file length never
  reaches 2^31).
- The memcpy's checker line 191h to 192h: equivalent - the site note is
  overwritten by write_hd's sprintf site (disk.c 6Bh) before anything
  reads it, and the checker is off.

## The shop block: not done

- **No shop-only door archive in town (23, 0).** building::door's 47h,
  48h and 51h never come up within 1000h of the start (16 headings, 80h
  steps). Shops are entered like houses: an archive-74 front door
  (keep::front_door) whose building record's kind (+18h) is a shop's.
- **A general store (kind 9) found:** its front door is picked within
  reach (the click distance [120290] under 80h) from heading 740h, 2D0h
  east and 1230h north of the start, at screen (208, 68) - distance 23h -
  and from placements round it (headings 740h-780h, 2D0h-300h east,
  1220h-1250h north).
- **But a turns block there climbs instead.** With `character`'s pokes,
  the open spell, that placement and the door clicked (cursor at (202,
  62) or (208, 68)), the original and the Engine agree for all 24 turns,
  but the click opens nothing: the player meets the store's wall and
  climbs ("Climbing mode." at turn 1). The scan (2 idle turns per
  placement, without `character`'s pokes) saw no climbing there, so
  `character`'s pokes or the setup turn move the player into the wall.
  Not found; the block was not added (gen_turns is unchanged).
- The scan (an ignored test over Engine placements and 13F4B's picks) is
  scratch, not committed. Next step: run it with `character`'s pokes
  applied and the click itself, keeping only placements that enter.
