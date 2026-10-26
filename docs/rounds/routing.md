# Routing the ported screens (R41)

## The game's frame runs four screens for real (src/frame.rs)

1025B used to reach every screen's frame by address. Four of them now run
as the ports:

- 3B59E, the character sheet: `charsheet::frame`;
- 59C84, the book reader: `book::frame`;
- 6A75C, the logbook: `logbook::frame`;
- 6B6BB, the bank: `bankscreen::frame`.

The frame's adapter `ByCall` gives them their hooks, each by address:

| Hook | Address and arguments |
| --- | --- |
| open | 3B1F3, 6A683, 6B376 (forced 0) |
| close / key | 3B436, 59E2B, 6A852, 6B510 |
| picture | 5A1C8 (name) |
| doll | 58E15 (x, y) |
| bank view | 6C29B (count, records) |
| palette, box | CDD81 (n), 3EC2A (text) |
| text expander | 2CE9E, 342E3 (TextHooks) |
| sound | 69938 |
| a button | its handler, no argument |

gen_frame.py no longer stubs the four frames; it stubs the routines they
reach outside the ports (3B1F3, 3B436, 59E2B, 5A1C8, 6A683, 6A852, 6B376,
6B510, 6C29B; 58E15, 2CE9E and 342E3 were already stubbed). Every open
stub answers 0, so in the frame's cases a screen stays shut and only the
opening call is compared ("3b1f3 0", "6a683 0", "6b376 0"). The book
reader needs no hook to open: its handle [199D5A] stays at boot's value,
which is below 1. frame.txt, frame2.txt and mainloop.txt were
regenerated; all three tests pass. The drawing itself is compared
pixel for pixel by tests/charsheet.rs, logbook.rs, bankscreen.rs and
bookread.rs.

**Not routed:**
- **The spellbook 4193C.** Its ShelfHooks set is large and includes
  behaviour in hooks (`release_key`, `mouse`). It stays reached by
  address, as do the spellmaker 37014, the court 2118B and 4C242.
- **Trade 685EC, the travel map 9AC43 and the other screens.** Not
  ported yet.

## Opening and closing: the sheet and the logbook (charsheet.rs, logbook.rs)

To let the Engine show a screen, its opening is ported too:

- **3B1F3 `charsheet::open`.** It returns 0 while creatures are about
  ([195D7C] > 0) and 1 at once from the inventory's view (the last mode
  3, the mode 8). It opens when `forced` (a word) is set, or in mode 0 on
  action 24h with no creatures. Opening:
  - sets mode 3 and loads INFO00I0, CUST08I0 and CUST09I0 (6CB53);
  - centres the points' frame;
  - while points are being spent, adds the level's health (endurance / 10
    + 7D6AE(die / 2, die) - 5, at least 1) with sound 16Ch;
  - `forced` 32h starts spending 30 points, otherwise 4..6 are drawn;
  - keeps the attributes at 190D8C (A1023) and places the points beside
    button 0Dh (3C5A4 `points_at`).
  It then answers whether the mode is 3.
- **3B436 `charsheet::close`.** It is refused (the box [184225]) while
  points are left and the eight attributes sum under 800. Otherwise it
  waits for the key to be let go, clears the raised-skill flags, ends the
  mode and frees the three pictures (A0024, lines 80h..82h; marked
  97979797h).
- **6A683 `logbook::open`.** It returns 1 at once from the inventory's
  view (the last mode 0Eh, the mode 8). It opens when `forced` (a dword)
  is set, or in mode 0 on action 18h. Opening sets mode 0Eh, loads
  LGBK00I0.IMG, sets the first entry and the copy page to 0, stops the
  creatures, gathers the entries (6ABA8, a hook) and plays sound EDh.
- **6A852 `logbook::key`.** Once the key is let go:
  - on the copy page it goes back (6B0ED, a hook);
  - otherwise it ends the mode and frees the background (line 50h). It
    reopens the sheet (3B1F3(1)) when the logbook came from it
    ([1940D8] bit 20h, cleared); otherwise it lets the creatures move
    again.

harness/gen_screenopen.py produces tests/vectors/screenopen.txt, checked
by tests/screenopen.rs. It has 640 cases, all exact: 600 random (open,
close, logopen, logkey) and 40 aimed at the top of memory.
- **Inputs:** the modes, `forced`, 42F0F's answer, the points, the
  attributes (some summing to exactly 800), the hit die and rand's seed.
- **The pictures' pointers:** real heap blocks, 0, 97979797h or a stray
  address. The stray frees fault.
- **Stubs:** 6CB53 answers a buffer and logs it, and the key waits
  (3B4AF, 6A86A) are answered by clearing [142309].
- **Run for real:** 7D6AE, A1023, 3C5A4 and A0024.

## The Engine and the view

`Defaults::answer` runs 3B1F3, 3B436, 6A683 and 6A852 as the ports:
- the key check is input.rs's `down`, for real;
- the pictures load through `disk::load_file`;
- the entries' gathering 6ABA8 and the copy page 6B0ED stay defaults.

So the character sheet opens on its own binding (action 24h) and the
frame draws it natively. dagger-view shows the game's own screen while
the mode byte [196274] is set, and the placeholder plot otherwise. F1..F10
are passed as scan codes, and `--press SCAN` holds a key for the first
turn of a `--shot` run.

## The scene's band (scene-2's "rows ~45–90")

The band is in the plain frame too; it was not the hook's doing. Frame 0
is 6b8a2245 and frame 1 0ef03b3f, the committed plain digests.
- **Frame 0 draws it; frame 1 leaves it.** Frame 1 writes only the HUD's
  rows (149, 154..199): the view is not redrawn.
- **The writer.** Sampling the band's bytes at every basic block puts
  each change in arena code at 15AD1E2. That is a drawer the span loop
  156BB8 calls, reached through 12A93C from DBE74 / DBED8.
- **The textures.** The source pointers on those calls' stacks are spread
  across the arena (142C049..1AEBBBB) and differ from span to span. That
  fits polygons textured from texture records the session never filled,
  i.e. state the scene's session lacks, as scene-2 suspected. It does not
  fit an emulator artifact.
- **The port.** Nothing in the port builds this session yet: XnGine's
  init and the game's init are ported, but the scene is not replayed by
  a test. So there is no port frame to compare. The drawers involved are
  checked by render, rendertex and flatpoly.
- **Harness note.** A UC_HOOK_MEM_WRITE hook over the band, even after
  flushing translations, saw none of these writes. Only the per-block
  sampling found them. Arena-generated drawer code seems to escape
  unicorn's write hooks, so a generator should not rely on a write hook
  to see what such code writes.
