# Item maker and options remainder (round itemmaker-2)

Scope: the reachable-but-unported routines of options.c and itemmakr.c
(`tools/coverage.py --classes -v`): 31 options.c routines (5.4 KB) and 28
itemmakr.c routines (6.6 KB), nearly all reached only through button
tables. This round did options.c; itemmakr.c is left (below).

## options.c: the options screen's buttons and sub-screens (src/optscreens.rs)

Every options.c routine but 43978's twin (none-unreached, a bare `ret`)
is ported:

- **The options screen's ten handlers** (table 17B790, called from 433DA
  with no arguments):
  - 4374C / 43783: the screen closed (434F2), 7B222(1) or 7B222(0) (save
    and load), the mouse let go (12B136 until [12AC00] is 0);
  - 437B7: the quit box (7DDC9, record 42Dh); answered 1 ([196271]), the
    screen closed and 4FF57(0);
  - 437F1 / 43818 / 4384D: the sliders from 43883 ((x * 80h - 2D80h) /
    6Ch toward 0, held to 0..7Fh): the settings' word +2; +4 then 698AF
    with it sign-extended (the volume); the high byte of +0;
  - 438DF: check box bit 0 toggled; 12A2D0(A0h, 64h | 4Dh, A0h, 64h |
    4Dh) by the new bit, then 12A274(C8h, B4h);
  - 43958: check box bit 1 toggled; 43978: nothing;
  - 43CD6: the controls screen; 434F2 (the table's own close) stays by
    address.
- **The controls screen 43CD6**: CNFG00I0.IMG (a whole screen) and
  CNFG00I1.IMG loaded; each frame, unless a handler answered or escape is
  down with 43EDA finding no binding twice: the held buttons noted, the
  mouse read, 43B55 draws, 8059B; a click with nothing held runs **every**
  one of the 42 buttons (17B808) whose rectangle holds the mouse strictly
  (no break: overlapping hits all run, the last answer kept), each with
  its number in EAX and the picture in EDX; CDD81. Then escape waited out
  (43E0F), both pictures freed (lines 191h, 192h), XnGine's 152A04..
  (2Eh bytes) copied into the block, and the controls file written:
  6CE0D([1788E4]), A0B42(file, 195E7A, 36h), A0B42(file, 195EB0, 26h),
  9DEA7 (its result returned).
  - 43B55 draws: the picture copied whole (A1023, line 163h), CNFG00I1.IMG
    with free look ([195E7A] = 1), then each binding but the one being
    set centred in its button at y0 + 2 (5A5D2): F4h when another binding
    has the same key (44CA0), 92h otherwise; the name from 1846FC for a
    key under C8h, 17B41C above (the mouse and joystick inputs).
  - 43990 assigns binding EAX: the keys cleared (A0040, 80h bytes, line
    114h), the mouse let go, then each frame: the first key down (CE87B's
    scan; escape leaves the binding, 0 and 44h are skipped); with no key
    and the joystick on ([152A02] = 1) 152D00 then its buttons (C8h, C9h)
    or, for the first six bindings, an axis past 800h (CCh..CFh); else
    the mouse's buttons (1: CAh, 2: CBh, 4: D4h); the screen drawn
    without the binding; CDD81. Returns 0.
  - 43EDA: done unless two bindings match (then the box 3EC2A, "You have
    multiple assignments", and 0); 43F64: the default bindings (18484C)
    copied back; the copy's result is returned, which is nonzero, so the
    defaults button also leaves the screen.
- **The details screen 43F9C**: CNFG01I0..03I0 loaded, XnGine's two
  sensitivities read (CE8A0) and divided by 6, then the loop over its
  seven buttons (17BA0C, exclusive, all hits run; EAX the number, EDX
  the number times 0Ch as the original leaves it) until one answers
  (only 44593 does), the pictures freed (1D4h..1D6h). Returns 0.
  - 441B6 draws over the options screen's saved screen: the picture, the
    free-look mark (5 x 5 in F6h at 86h or DCh, 2Fh), the sensitivities'
    and the detail's ticks (CNFG02I0.IMG every 7 from 8Bh, at y 6Ch, 79h,
    86h), and CNFG03I0.IMG with the detail's high bit.
  - 443C9 / 443F2: free look off / on; 4441B / 4449C: a sensitivity from
    the mouse's x ((x - 8Bh) / 6 + 1 as a byte, held to 1..0Fh) then
    CE88D(both times 6); 4451D: the detail (x - 8Bh) / 7 keeping the high
    bit; 4456A: the high bit toggled; 44593: 1 (done).
- **The joystick screen 445B5**: CNFG04I0.IMG, CNFG05I0.CIF, CNFG06I0.IMG
  loaded, the loop over its six buttons (17BA60, EDX the picture), the
  pictures freed (244h..246h). Returns 0.
  - 4478B draws over the saved screen: the picture, the on mark (5 x 5 at
    8Ah, 2Ah when [195E7E] = 2), the chosen speed's button (0Ah, 14h,
    else the third) copied lit from CNFG06I0.IMG (CB34E, ported inline:
    rows of the button's width from picture + 0Ch + x0 - 71h, the
    picture's width apart), and while calibrating with the stick off
    centre its direction's frame of the CIF (44B8A, 0..7) drawn
    transparent (144FB4).
  - 44990: on/off (1 <-> 2) into [152A02]; 44AE5 / 44B1C / 44B53: the
    speed 0Ah, 14h, 28h into the word [195E80] and [152A0C].
  - 449D8: calibration unless off (2): XnGine's limits reset (152A10 and
    152A18 to 7D00h, 152A14 and 152A1C to 0), 152C40, then each frame
    152D00, the mouse, 4478B live, 8059B, until a click with nothing held
    strictly inside the calibration button; CDD81. Returns 0.

**harness/gen_optscreens.py** produces tests/vectors/optscreens.txt,
checked by tests/optscreens.rs. Each case calls one routine.
- **Pictures:** the real CNFG*.IMG/CIF sit at fixed addresses; the 6CB53
  stub hands them out by name.
- **Scripts:**
  - the mouse: each 12B136 takes the next (buttons, x, y); spent, the
    buttons read 0;
  - the keys: each CDD81 sets the next key;
  - the 13th frame stops the run, as a compared bound line (the screens
    run on until a handler answers).
- **Stubbed and logged:** 434F2, 7B222, 7DDC9, 4FF57, 698AF, 12A2D0,
  12A274, 6CB53, 12B136, 8059B, 69938, CDD81, 152D00, 152C40, CE88D,
  CE8A0 (writing the case's two sensitivities), 6CE0D, A0B42, 9DEA7,
  3EC2A. The spin 43E0F lets escape go.
- **Real on both sides:** the checked memcpy/memset, free, the picture
  copies, fills, the centred text (font 4 selected, as 433DA leaves it).
- **Cases:** 900 random, then 300 aimed: the settings, the saved screen,
  the screen or a picture pointer at the top of memory, keys past the
  names' table (the name pointer is garbage), the mouse's x at 0, 7FFFh,
  8000h, FFFFh.
- **Result:** 1200 cases, all exact (62 bound, 40 fault). Compared: the
  calls, the result (the routines that return nothing compare `ok`
  alone: EAX is left over), the screen, DGROUP, the colours, the scan
  codes, the heap, the font's state, XnGine's 152A00..40.
