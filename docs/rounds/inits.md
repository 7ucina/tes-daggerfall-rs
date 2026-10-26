# Inits round: XnGine's init 4FDB8 (and the game's init 4ED36)

## 4FDB8, XnGine's init: ported (src/xninit.rs)

Everything it writes to memory, bit-exact: the reciprocal tables
147980/148980 and colour dwords 149980 (149E00), the screen 143600 (VESA
probe 15FC00/15FCA7/15FDAA/15FE6F, mode 13h 143870, row offsets 1438DC,
clip window 1438FC, the heap screen buffer), the int 9 handler 142700
(with the runtime's A1272/A970F/A9763), the divide handler 149F4C, the
mouse ranges, 12DB00, the renderer's init 12A100 (squares 121EC0,
power-of-two masks 129EC0, the 40004h reciprocal buffer patched into the
drawers), the view 12A2D0 / focal lengths 12A274 / derived values 12A3AC
(normalised vectors via 14BDF7 and the isqrt 14BC34; slope tables
1202C0/1212C0; every self-patched code immediate), the drawer set
12A254, the shaders' memory 136A00/136AB4 with LIGHT.DAT, SHADE.000 via
136B88/153900, CB300, the palette PAL.RAW (disk.c's 6CB53, already
ported), the world block C2D00 and WOODS.WLD's header/table
(C310F/C322D/C31AE), and XnGine's file loader C0E24 (C0ED0 path,
C0C8C open through the resolver [1A4A04], C0DC4 reads, C0CCC close).

The machine's side goes through `XnHooks`: interrupts (21h, 31h, 33h,
10h, 16h) and the timer wait CE918. Defaults answer as harness/dos.py's
model does (the reference the vectors were made under). Environment
answers that land in memory are listed in the module doc.
src/dos.rs's seek now refuses an origin above 2 (DOS error 1), as
harness/dos.py does; C31AE's seek meets it (AL = the name's low byte).

`xninit::init_default(&mut m)` (ModelHooks) builds what
harness/xninit.py gives generators, on a machine from crate::boot::boot
with Z.CFG - checked against the plain init line (tests/xninit.rs
`default_init_matches_plain`). Renderer tests can build the real tables
themselves instead of taking them from vectors.

### Vectors (harness/gen_xninit.py, ~40-60 s; tests/xninit.rs)

- 40 whole inits with plants (entry EBX/ECX, the view's centre and size,
  the world header's size, the data directory - including one whose
  files aren't found (the loader's fatal box, exit 10) - BIOS bytes,
  already-installed handler flags 1/2/FFh): all of memory compared as 32
  1 MB-block digests. Left out: the emulator's stack (3E0000..400000) and
  the C start-up's stack leftovers at 1B5000h (the port's boot doesn't
  reproduce them; the init doesn't touch them - checked by diffing the
  two boots). The interrupts XnGine made (with the registers each
  function reads) and the timer waits, as count + fnv.
- Unit ops: view, focal, digits, drawers (faults compared as faults),
  path (C0ED0 with long data directories), normal (14BDF7), kbd (142700
  under every extender type [1893D6] - planting it for a whole init
  sends the runtime's own allocations elsewhere), load (C0E24 alone).
- Aim block 1 (own stream, after the 600 random lines, which stay
  byte-identical): loadsyn (files made in both DOS models with sizes at
  the reads' FFFFh step), roots where 14BC34's candidate square is
  exactly 2^32 above the sum (10000h, 10000h, 10000h).
- The plain init (no plants, EBX = ECX = 0).

### Mutations: 99 of 110 caught (tools/mutate.py, final vectors)

- Unobservable: 149E00's size test and its +20h (the only caller passes
  19000h; malloc rounds both to one block); mode 13h's screen size and
  window (recomputed at 14367E/1436CD); 14BC34's BSR-of-0 operand (a
  zero sum means ECX is 0) and a start bit one higher (only rejected
  first); the 13B8Ch alloc's checker line (overwritten); the test
  model's seek-origin bound (only AL 1Ch is met).
- Unreached here: the heap screen buffer's and the shade block's
  alignments (the malloc'd address is fixed by the session's heap).
- Not settled: C322D's signed size test (a negative world header size
  makes malloc fail - an out-of-memory exit through clean-ups the port
  calls by address).

### Unchecked

The out-of-memory exits (149E00, 136A00, C2D00, C322D, 149F0C's lock
failure): the port calls the original's clean-ups (142764, 152BA8,
143700, 12A230, 149EF8) through `XnHooks::call` and ends with exit 0;
nothing in the vectors reaches them (a malloc failing). The VESA path
of 143600 (DPMI 0100h always fails under the model).

## 4ED36, the game's init: not ported yet (plan)

Out of this round's budget. Its XnGine callees, smallest first, each a
unit op for gen_xninit.py (a new aim block on its own stream, so the
lines above stay byte-identical):

- CE66C align `(eax + edx - 1) & ~(edx - 1)`; CE88D (int 33h 1Ah,
  EBX = EAX, ECX = EDX, EDX = 32h); C9EA7 ([136915] + 3F00h).
- 153990 rng: [153800] = ([153800] * 31Dh, a 16-bit mul) % 1003h.
- C9EB2 shade rows (40h rows: 8 dwords -1, byte FFh = AL, byte 0 = 0;
  then [195D18]'s rows byte FFh = 77h); CDC4B (identity 256 bytes,
  0Dh x 40h dwords from [136915]+3200h stepping -300h, 2 x 40h dwords
  F5F5F5F5); C9BF7 (100 stars at C7B8B via 153990 in window 142940).
- C5200/C524A (tables C4100/C4500/C4D04), 12F500 (12DE18/12E938/12EC58/
  12E618 from 153990), 152BDC constants, 153500 ([edx+153419]).
- 12DB28 (153900 digits into 12DA04, width 4; C0E24 loads 12DA00's name
  into [edx*4+12DA54]), 12DB50 (font/table select, exit on failure).
- Hooks: 152B00/152C40 (joystick/timer waits on [46C], vector 1Ch),
  68A1D (sound start-up), CE918.

Then the orchestrator with the game routines already ported called for
real (6CB53, A00AF, A0ED9, A0F5C, A1004, A1023, 136026 texture::init,
12E04 archive::open, 4F47C, 1FE74, 3522C, 1B69D, 7D6AE, 77B03, 7B0FC,
6CD6E/6CE7E, A00CB, CE8A0) and the rest by address through a hook
(3F5EF, 3D39D, 50A90, 503AD, 60FC3, 50F81, 5F81F, 802B2, 850EF, 8036E,
99689, 7EEAF, 346C4, 7E066, 277FC, 50FFD), compared as whole memory the
way the init lines are.
