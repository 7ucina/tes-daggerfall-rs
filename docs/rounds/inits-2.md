# inits-2: the game's init 4ED36, whole, and the Engine on it

## Ported

- `src/gameinit.rs`: init.c's 4ED36 as one routine, calling the ported
  pieces in the original's order (srand, XnGine's fonts, the 6CB53 file
  loads into their fixed pointers, the temporary rumor.dat removed,
  the A00AF allocations, texture memory 136026, the archive opens 12E04,
  the controls 4F07D.., XnGine's stars/jitter/shade map and row/noise,
  the hard-disk check 6CE7E for dagger.grd, the fatal "no sound" box) and
  153500's driver wrapper. Hooks (`GameInitHooks`): `game_call` for the 22
  game set-ups not ported (listed in the module doc), XnGine's timer
  start-ups 152B00/152C40 and the sound start-up 68A1D; `driver` for
  153500's `call [edx + 153419]`. `set_clip` is 5A661.
- `disk::load_file`: a destination that runs past the top of memory now
  memsets (and faults) as the original does instead of returning early.
- `xninit::mouse_get` (CE8A0 for 4ED36's callers).

## Cases

`harness/gen_gameinit.py` / `tests/gameinit.rs`, 80 cases (40 random +
40 aimed), each from main's session before 4ED36 (Z.CFG 827C3, 5A661,
4FDB8): whole memory in 1 MB blocks + the log of everything reached by
address. Outcomes: 48 ok, 22 exit 10 (missing file/font boxes, the
sound box), 7 exit 0 (texture memory's failed malloc), 3 garbage (the
original's zero-fill from a failed malloc's 0 over its own code: result
only). Planted: the clock, texture memory's size, XnGine's driver number,
the error flag; aimed: a missing file per name, the controls file
missing (CE8A0's path), dagger.grd present. The log ends with "f rumor"
when ARENA2\RUMOR.DAT is still there after (4ED36 removes it).
Same under LEAKCHECK=1 (each case resets through leakcheck.fresh).

## Mutations

43 + 2 on src/gameinit.rs. Missed, equivalent as reached:
- the site lines of `mc_site(.., 0x55)` and `alloc(0x6031, .., 0x60)`:
  overwritten by the next site before anything reads them (only a failed
  allocation's box shows one, and no reached case fails that allocation);
- `align(p, 0x80)` for 0x100 on the 200h block: the heap hands it out
  256-aligned in every reached layout.
- the rumor.dat remove was missed by the first sweep (removal isn't in
  memory); the "f rumor" log line now catches it.

## Engine wiring

`Engine::new_game`'s setup now calls `Engine::init_game` (src/engine.rs)
after Z.CFG and the disk tables: 5A661, `xninit::init_default` (4FDB8),
`gameinit::init` (4ED36) with `Defaults` as the hooks (by-address calls
to `Defaults::answer`; 1FE74 runs `map::load_tables`; 68A1D answers 1 as
scene.py's does; the driver call takes). It replaces the Engine's own
controls load, MAPS.BSA/MONSTER.BSA opens and region tables load, which
4ED36 does. tests/engine*.rs pass on it. Mutants on the wiring: the
68A1D answer and the 1FE74 route are caught by tests/engine.rs; leaving
out set_clip isn't (nothing the Engine tests check draws through the
clip window yet).

## Engine vs scene.py after 4ED36

Original: scene.py's steps to the end of 4ED36 (827C3, 9DC59 = -1, 5A661,
4FDB8, 44D03, 4ED36 with 152B00 and 68A1D stubbed); port: the state at
the end of `init_game`. Each diff run attributed against the original's
pre-4ED36 memory.

Match:
- [46C] and [195C40] (the clock 4ED36 stamps);
- all 28 loaded blocks by content (fonts' and data files' pointers, the
  shade map 136925, the 0x100-aligned loads at 13695D/195CF4/195D18,
  195D20's row), compared over each block's length; some land at the
  same heap address too;
- the four archive records (ARCH3D, MAPS, DAGGER.SND, MONSTER) by
  content; texture memory's size (36B000h).

Differ, and why:
- written by the original only (unported set-ups reached by address,
  answered 0 by `Defaults`): 191xxx..193A35 (~6 KB of tables), C547A..
  C7DE1 (10 KB in the code segment's data), 12AE10 (152 bytes),
  17A294, 18E046 (361 bytes), 1959A8..1A9B3B scattered globals,
  15C14C;
- RNG-dependent: the C rand stream is consumed by those unported
  set-ups (3522C is called 21 times) before the ported range() and
  XnGine table fills, so 18F092's 3Eh stride-50h words and 12DE18..
  12EF75 (the ±1 tables) differ;
- heap addresses: the unported set-ups allocate ~208 KB before texture
  memory (texture heap 1180038h vs 114C038h), so 1343D1.., 136926,
  13695E, 195Bxx/195Dxx pointers and the arena byte layout differ;
- DOS handles one lower in the port (archive handles 6..9 vs 7..A: the
  original's 44D03/9DC59 open one more);
- Engine-only: its disk tables at 360000/368000, MAPSAVE.SAV at 1A5B88,
  1B53D8.. (the C start-up area the vectors skip).

## Remains

The 22 game set-ups 4ED36 reaches by address (3F5EF, 3D39D, 50A90,
503AD, 60FC3, 50F81, 5F81F, 802B2, 850EF, 8036E, 99689, 7EEAF, 4F47C,
346C4, 3522C, 1B69D, 7E066, 77B03, 7B0FC, 277FC, 50FFD; 1FE74 is
map::load_tables in the Engine), main's 44D03 and 9DC59; until they are
ported the Engine's post-init state differs from scene.py's as above.
