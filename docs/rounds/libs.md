# The libraries the original runs in play (STATUS.md round 8)

audit-2's trace of the original's play (12 turn blocks, whole creations,
init, new game, the frame tests) ran 60 library routines (Watcom C runtime
and HMI SOS, 5.6 KB) that `tools/coverage.py` lists as not ported. This
round decided each one.

## Method

- **The 60:** the library routines in audit-2's `ran.txt` whose coverage
  class isn't tested or ported.
- **Who calls them:** a static scan of the image (E8/E9 targets and dword
  references), each caller with its own coverage class.
- **Where they run under a differential test:** `tools/trace_reach.py`
  over the library-facing generators: boot, heap, fileio, config, save,
  printf, cstring, crt, saveload, mainchecks, progress, gameinit, xninit,
  charsheet, turnmisc and textrsc.

**59 of the 60 run inside a generator whose test compares the port with
the original.** The 60th, A988B, is the checker step of the checked
strncpy A14E8, which its own callers' generators test. None of the 60 is
an Engine stand-in in the defaults inventory; that inventory's library
stand-ins are A0024, A0040 and A2504, owned by STATUS round 1 and the VGA
clear.

**What was really missing:**

- **sscanf and its integer conversion:** now ported.
- **The file routines:** the Engine answered nothing when hooks reached
  them by address (9DEA7 among them). Now routed.

## Ported this round: sscanf and %n

44D03 (kludge.c, from main) scans the build number from verstr.dat with
`sscanf(line, "%d", &local)`. That reaches:

- sscanf A16F8 and vsscanf A16D1;
- the string callbacks A16A4 and A16CD;
- the scanf engine AA307, already ported for streams in `stdio.rs`;
- its integer conversion AAC0F, with the digit value AAE07.

The port's engine answered None for every numeric conversion and for %n.
`stdio::scan` now takes a stream or a string. `Scan::integer` is AAC0F:

| Conversion | Base | Signed |
|---|---|---|
| %d | 10 | yes |
| %i | by prefix: 0x is 16, 0 is 8, else 10 | yes |
| %o | 8 | yes |
| %u | 10 | no |
| %x %X %p | 16, an optional 0x | yes |

- **Blanks** are skipped outside the width. The first character spends
  the width; the rest go through AAE2E.
- **A 0x prefix** counts two characters and no digit, so "0x" alone fails.
  The digits wrap.
- **Put back:** the character that ends the field, or the first one with
  a width of 0. Never the end of input or of the width: the digit loop
  jumps back to a -1 test that skips the unget.
- **Stored:** `h` stores 16 bits, anything else 32.
- **Not ported:** the ':' branch. It needs flag 80h, which the format
  parser never leaves set.

`Scan::count` is %n (AA7AA). It stores the characters read so far, at a
conversion or right after the end of input, and doesn't count as
assigned.

A string's end of input is its NUL. The pointer stays on the NUL, and
A16CD steps back one character whatever it's given; the engine never
puts back EOF.

**A real bug fixed in the existing %s (AA6BC).** The port spent a width
twice per character; the original spends it once for the first character
and through AAE2E for each later one. config's `"%s %s"` has no width, so
nothing had caught it.

**Tests:** `harness/gen_sscanf.py` / `tests/sscanf.rs`, 3000 cases, all
exact.

- **Inputs:** digits, signs, 0x prefixes, hex letters, blanks,
  punctuation and 32-bit edges.
- **Formats:** %d %i %o %u %x %X %p %s %n %% with widths, `*`,
  h/l/w/N/L, blanks and literals.
- **Compared:** the result and the whole 800h-byte region (inputs,
  outputs, pointer table). Results range over -1 to 4.

The engine still answers None for %e %f %g (AA931), %[ (AA84B) and %c
(AA636). The game never runs them.

44D03's own port (`gameinit::version`) still skips the scan. Its result
goes only to a stack local and the debug print A148C, which is off.
mainchecks compares the state around it.

`printf.rs`'s `parse` is AD6E7 with its flags AD81A. Its doc had named
AD7E7, a label inside AD6E7, so coverage counted both as unported.

## Routed this round: the file routines in the Engine

Ported callers reach the file routines through their hooks by address:

- the controls file in optscreens (6CE0D, A0B42, 9DEA7);
- the enchanting dump;
- the stock files in equipmisc (6CD6E, A006E, A00CB, 9DEA7).

The Engine answered all of them with nothing. `Defaults::answer` now runs
their ports on the DOS model, whose writes stay in memory:

| Address | Port |
|---|---|
| 6CD6E | `disk::open` |
| 6CDAB | `disk::open_hd` |
| 6CE0D | `rumour::create_hd`, made `pub(crate)` |
| A00CB | `clib::read` |
| A0B42 | `clib::write` |
| A006E | `clib::lseek` |
| 9DEA7 / A3917 | `clib::close` |

`engine_routes::file_routines_run` creates, writes, seeks, reads, closes,
reopens and closes a file through them, and opens TEXT.RSC.

## The other 58, decided

**Start-up, modelled by `boot.rs`.** These are Watcom's start-up and the
routines its init table (XI) runs before main. `dos.boot` runs them in
every generator; `gen_boot` compares DGROUP's pages and the DPMI arena
after them. The descriptions come from reading the code.

| Address | Size | What |
|---|---|---|
| 9DEB4 / 9DF2C | 2 / 537 | _cstart_: DOS version, extender, PSP, stack |
| A394C, A8D1C, ADE7C | 79, 9, 11 | stack set-up, stack left, a default word |
| A399C | 75 | the file-handle table |
| A3A37 | 189 | argv (its splitter A3AF4 is `boot::split`) |
| 9DB3F, BAF6D, 9DBC8 | 82, 83, 6 | the break handler's vectors saved and set, their table at 1892F4 |
| 9DBFE | 27 | the message handler [189330] set |
| A35B4, BB1A0, B7207, B71D0 | 136, 15, 108, 49 | the memory checker's state cleared, DS/SS saved |
| AD028, ACE73, ACE37, B7455, A349C, BB27E | 563, 438, 60, 134, 20, 1 | the memory checker's start-up |
| A33C9, A3477, A34B0 | 55, 37, 8 | the checker's "on?" tests and a shared epilogue |
| B33A3, B3525 | 211, 324 | the near heap's DPMI blocks |
| B80BD, B81A5, B819D | 212, 230, 8 | the checker's malloc/free cores, behind `heap::malloc`/`free` (B8191/B828B) |

**Inside a ported, tested caller.** The caller's port does the work, and
its generator runs the original with this routine for real:

| Address | Size | Inside |
|---|---|---|
| A3078 | 27 | `stdio::fopen` (A3093) |
| A317F | 39 | `stdio::vfscanf`: fscanf's frame for AA307 |
| A31F6 | 21 | `stdio::fclose` (A31C7): close the stream, release its record |
| B73B9 | 31 | `stdio`'s _filbuf (ACB1C): the DOS read |
| B727C | 17 | `stdio`'s file position (ACD0E) |
| AD875 | 36 | `printf::convert` (AD9FF) |
| A3580, A3594 | 20, 16 | the checked memcpy/memset/memmove (`cstring::*_mc`): the checker's enter and leave |
| A988B | 75 | the checked strncpy A14E8 (`cstring`) |
| A3828, ADE76, ADE70 | 12, 6, 6 | `clib::set_errno` and `set_errno_dos` (A3805/A3847) |
| A9878 | 19 | `clib`'s DOS-error paths |
| 9DC1F | 6 | `random::rand`/`srand` (9DC25/9DC49): the seed's address |
| B36E0 | 3 | `heap`'s _nmalloc (A95CE): __nmemneed, always "no" |
| A1272, A12A6, A970F | 52, 17, 43 | `xninit`'s timer hook: _dos_getvect/_dos_setvect |

**No-ops in the game's environment.** A1416 and A1439 (35 bytes each) copy
the DTA in and out around _dos_findfirst/next, but only when the extender
type [1893D6] is 9. The game's is 1 (`boot_table.rs`), so they return at
once. `clib::dos_findfirst`/`findnext` leave them out.

**Floating point:**

- **A166C / A1516, pow (16 / 307):** the game's only pow is sheet.c's
  skill advance 3D2B6, 1.04^level. Its exponent is integral, so A1516
  goes to the integer power A1649 (`character::powi`). The general
  log/exp path is never reached from the game.
- **A167C, the chop (29):** x87 FISTP with truncation, ported inline
  where it's used (`turnmisc`, `guards`, `smallbits`).

**Program exit, by design:** 9DB11 exit(code), 24 bytes, runs the atexit
handlers and ends the program. The port reports it through its exit hooks
(`config`, `gameinit`), and the harness stops a run there.

## Mutation check

`src/stdio.rs`'s new and changed scanf code (`integer`, `count`,
`digit_value`, the string source, the %s width, the dispatch) against
`tests/sscanf`: 39 mutants, 36 caught, 3 missed.

- **Equivalent (2):** both are my own mutants that change nothing.
  `else if base == 0` → `base != 16` is the same test inside the
  "base 0 or 16" block. The other negated twice, which is the original.
- **Not reached (1):** a far pointer's 8-byte argument step (the `F`
  size), which the generator never draws: a far store goes through a
  selector the flat test can't build. %s's far step is the same and
  older.

Five mutants first came back BUILD or not applied because their match
arms contain `=>`. Rerun with `@@`, all five are caught.

The Engine's file routes are checked by
`engine_routes::file_routines_run`, which would fail on any of them
answering with a stand-in. They weren't swept.

## Not done

- **sscanf in the Engine:** 44D03's port doesn't call `stdio::sscanf`.
  Nothing observable depends on it.
- **The other scanf conversions:** %e %f %g, %[ and %c are reachable but
  never run.
- **The libraries' other ~235 reachable routines (24 KB):** none of them
  ran in traced play.
- **Citing:** the start-up and inside-a-caller routines aren't cited as
  ports in `src` docs, so `coverage.py` still counts them as hooked or
  unported. The tables above are the record. Citing them would claim
  each was ported on its own, when only `boot` or the caller as a whole
  is.
