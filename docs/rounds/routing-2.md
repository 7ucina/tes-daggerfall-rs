# Routing, round 2: the Engine shows the ported screens (R43)

On top of routing.md (the frame runs the sheet, logbook, bank and book
reader as their ports).

## The character on the sheet

dagger-view's sheet showed a black doll panel and every attribute against
a maximum of 0. Two causes:

- **The maxima.** generate.c's 9063D, the creation screens' sequence,
  ends by copying the attributes made into the maxima (player +30h from
  +20h, A1023 line A1h) and noting the skill sum levels count from (+58h,
  3D113). The Engine's fixed `Character` and its scripted `Creation` both
  skipped it. `engine::finish_generation` does it now for both, before
  4F3F6's finishing. (kludge.c 4504D, the debug "Deathstroke Bunwun"
  character, does the same copy, but nothing calls it.) `Options::name`
  fills the name (+0); the name screen isn't ported.
- **The doll.** 58E15 was a default. `Defaults::answer` runs
  `doll::paper_doll` now: its pictures (SCBG, BODY, FACE ...) load through
  `disk::load_file` and are freed for real (A0024); the texture cache
  (135D00/135E39) and 4D195 stay defaults. Its frame for the hood copy is
  engine scratch (3F1000h).

`dagger-view --class 3 --name Ysolde --press 3F --shot ...` shows the real
sheet: name, race, class (Sorcerer), the rolled attributes, the doll.

## Screens run as their ports in the Engine (`Defaults::answer`)

| Address | What | Port |
| --- | --- | --- |
| 58E15 | paper doll | doll::paper_doll |
| 417C8 / 4193C | spellbook open / frame | spellbook::open / frame |
| 4330A / 433DA / 434F2 | options open / frame / close | options::* |
| 55E35 / 56004 / 561D8 | item maker open / frame / close | itemmaker::* |
| 6B376 / 6B510 | bank open / close (new, below) | bankscreen::open / close |
| 59B7B / 59E2B | book open / close (new, below) | book::open / close |
| 3EC2A | message box (with a feed) | msgbox::open (and its loop) |

frame.rs still reaches 4193C, 433DA and 56004 by address (gen_frame stubs
them; changing that means regenerating frame/frame2/mainloop); the Engine
answers those addresses with the ports, so the effect in the Engine is
the same. One adapter, `Screens`, gives them their hooks: drawing through
screen.rs (144FB4's record at its own x, y; 7CA1F as text_in; font
select), the pick list 7D53F and the spell page for real, files loaded
for real, the bank's ships 6B987 for real (bank::offer_ships), the rest
to `Defaults::answer` (counted). The item maker's pick list 392AD isn't
ported: it answers -1 (still browsing).

## Input inside a turn: the feed

The message box's loop (3F25E) is a modal loop: it runs frames until the
box is answered, inside whatever turn opened it. The Engine runs it as
the original does - inside the turn - and hands each frame it shows
(CDD81) to `Defaults::feed`, a front end's callback that sees the frame
and answers the next frame's input (written as a turn writes it, a BIOS
tick passing). The waits on a key or the mouse being let go (the spins
4333B, 43500, 56073, 560F0, 561E6, 6B51E, 59E39; 41D27's; 12B136 while
[12AC00] is set) take fed input until they are let go.

With no feed, a front end that only calls `turn` sees what it saw before:
boxes are text only (`messages`) and the waits take the key or button as
let go at once.

`Input` gained `at` (the cursor on the 320x200 screen), and every turn now
writes XnGine's mouse [12AC00] (bit 0 left, bit 1 right) and its x, y
words at +4, +6: the screens' buttons hit-test there, and the bindings
CAh/CBh (input::down) read it. Before, [12AC00] was never written.

dagger-view runs the game on its own thread, a turn a tick, and its feed
publishes the frame and waits for the next tick's input, so a box waits
for the player. The cursor is passed on. `--class N`, `--name`, and
`--press A,B,...` (one key per turn) for headless shots.

## Bank and book opening and closing (new ports, differential)

- **6B376 `bankscreen::open`**: 1 at once with a box over the bank;
  with `forced` (a dword): the mouse waited out (12B136), [1A41E4] 0,
  BANK00I0, BANK01I0, BANK01I1, BANK01I2.IMG loaded, the view (33h, 2Dh)
  D8h x 48h (12A2D0, xninit::set_view), shown 1, mode 0Fh, not paused,
  the page/offers/first row bytes cleared, [1A413C] 0, [1A41E0] 5DCh, the
  screen saved into a new block, the region's record noted, the targets
  walked (8E3F7 with 6B7EE, a hook) and the ships offered (6B987, a hook).
- **6B510 `bankscreen::close`**: the key waited out, the view back to
  (A0h, 64h) or (A0h, 4Dh) by [195BF8] bit 0, five blocks freed (lines
  6Eh..72h), the numbers' buffer cleared, 6CB02 (`restore_targets`, the
  targets' objects' +34h put back), mode 0, shown 0, paused.
- **59B7B `book::open`**: "books\bok%05u.txt" (the number a signed word)
  opened through 6CD6E, its EAh-byte header, page count and offsets read
  (A00CB) into a new block, BOOK00I0.IMG loaded, 5A230
  (`free_pictures`), the first page, mode 0Bh, shown 1, sound EDh.
- **59E2B `book::close`**: the key waited out; with a book open, [1940D8]
  bit 10h cleared, the file closed (9DEA7 = A3917), the background and
  offsets freed, 5A230, no book, mode 0, shown 0, paused; from the
  inventory ([1940D8] bit 80h) back to it (926AD, a hook).

harness/gen_bankbook.py -> tests/vectors/bankbook.txt, tests/bankbook.rs:
640 cases (600 random over bankopen, bankclose, bookopen, bookclose,
bookcycle; 40 aimed at faults: the screen by the top of memory, stray
targets, the pictures' list). The disk tables are built as XnGine's init
builds them (6D4DD over c:\dagger\arena2\), so the install's books open
for real through the DOS model; a handle a case leaves open is closed
outside the case on both sides. Compared: calls, results, DGROUP, the
heap, C0000..160000 (the view's variables and the code 12A2D0 patches),
the buffers. All 640 exact.

Mutants: bankscreen.rs 32, book.rs 33. The first sweep missed 11; 8 were
state the cases never set (the cleared [1A41E4], the dword [1A413C] and
[1A41E0], the region's and 926AD's high bytes, the numbers' buffer's
last byte, a negative page count, [190D68]); the generator now seeds
them and they are caught. 3 are equivalent:
- `while` -> `if` on the mouse in 6B376: 12B136 always lets the buttons
  go (the hook's contract), so the loop runs once. Not so in the Engine
  under a feed (its 12B136 presents a frame and the front end may still
  hold the button): fin2-c's
  `engine_routes::fin2c_the_bank_waits_for_the_button_let_go` catches it.
- The checker's site line in 6B376's A00AF (59h -> 5Ah) and 59B7B's
  A0ED9 (25h -> 26h): the site is noted for a failure report only, and
  neither allocation nor sprintf fails in these cases.

Engine: tests/engine_modal.rs opens the bank (6B376 forced) and book 0
(59B7B) as a banker or a book's use would, checks their backgrounds on
the screen, and closes them with Escape.

## Tests

tests/engine_modal.rs (6): the doll and maxima; the spellbook by its
binding with a planted spell; the options on Escape; the item maker; the
bank and a book; a box on fed frames until Enter (its last frame shown
is the one that closed it: 3F25E's CDD81 follows the box's frame).

## Left

- frame.rs still calls 4193C, 433DA and 56004 by address (Engine-only
  routing; gen_frame stubs them).
- The bank's 3D view 6C29B, its buttons' handlers, the targets' walk
  6B7EE, the item maker's lists and pick list, the spellbook's casting
  (5ABE6) and help boxes (3F09F) are defaults in the Engine.
- The other message-box openers (3EDF4, 3EEE0, 3F09F) are not routed
  (screens-8 owns them).
- No game key opens the bank or a book: a banker's talk and a book's use
  reach them (building.rs, invuse.rs), and those paths are themselves
  partly defaults in the Engine.
