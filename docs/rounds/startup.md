# Start-up and saves (STATUS.md round 4)

## What the round's addresses turned out to be

- **main.c 10010**: main itself. Its loop (10178 on) was already ported
  (mainloop.rs); its set-up before the loop is, in order: the C runtime's
  and the extender's calls (9DA1C/9DAEE/9DB11 on a bad argument, 69E3C
  (DPMI, 99490), 9DB3F/9DBFE (signal handlers), 9960A (DPMI), C0520 and
  994F0 (DPMI interrupt hooks)), srand(ticks), the configuration 827C3
  (config.rs), the open/close check 9DC59/A3917, the clip window 5A661,
  XnGine's init 4FDB8 (xninit.rs), the version 44D03(0), the game's init
  4ED36 (gameinit.rs), the palette step 4FF11, the tables 4BA70, the
  intro 3A325 (vid.rs) and twelve world updates. All of it was ported but
  the hardware/extender calls, 4FF11 and 4BA70: those two now are (the
  Engine's new game runs them after 4ED36, as main does). The extender's
  calls stay out by design (hardware on both sides).
- **init.c 4F5F3** is the game's shut-down, not a start-up: it frees what
  the start-up made. Ported with its callers 5003D and the clean exit
  4FF57 (below).
- **loadsave.c**: the save screen 7B222..7B9A0 is wholeframe-12's
  (savescreen.rs, merging); 7A3D0/7A42B are 7A4B3's walk callbacks, which
  save.rs's `drop_doubles` already runs inline. Nothing left here.
- **jmem.c**: 69F39 (a pool's release) and the check 6A319 with its walk
  callbacks 6A1FD/6A28A, ported (below). 6A606 (the extender's abort:
  143700, the console, a spin on [142324], 68B1B, A2D9E) stays by address.

## Ported

**src/shutdown.rs** (tests/shutdown.rs, harness/gen_shutdown.py):
- 4F5F3: the archives closed (12F27), the 7Fh creature pictures, the 29
  start-up blocks and the five at 195D04 freed and left at 97979797h, the
  region tables 1FEBD, the model pool 85141, the object pool 8D9B9 and the sky's 3503D
  (worldbits.rs's, world-2's ports), the interface's blocks 80446, the
  hands' pictures 73EDB, the casting animations 50B02, text.c's 3F699, the factions
  1BB95, objlib's sample slots 85CFC and the disk tables 6D622. By
  address: XnGine's shut-downs 152BA8/12A230, the mouse CE88D, the region
  leave 86314, the DPMI calls 7EF20/9957D, the sound's 68B1B.
- 5003D: TEXT.RSC's handle closed (3D3F0), 4F5F3, XnGine's 4FEEA
  (143700, 142764, C0580 by address) and 149EF8.
- 4FF57(msg), the clean exit: the debug print, [18DC24]/[187CAD] cleared,
  [1962AA] set, 5003D, the console (9DA1C/9DAEE by address, with
  "TES: Daggerfall v1.07." or `msg`), 44D03(1) (verstr.dat read again and
  its build number scanned - sscanf "%d" from 1903BA - and printed
  through the console), bethesda.inf removed, exit(0) (9DB11 by address;
  `m.exit_code` = 0).
- 4BA70: main's ten table words at 199788.

Generator: gen_gameinit's session plus the game's init 4ED36 once (the
clock at 12345678h, sound 1); 300 cases of 4F5F3/5003D with planted
pointers (0, 97979797h, blocks moved into objlib's sample slots, every
tenth one a pointer at the top of memory the free faults on) and 60 of
4FF57 (its message, verstr.dat found or not). All 360 match: all of memory
in 1 MB blocks, the by-address log, the outcome.

**src/jmem.rs** (tests/jmem.rs, harness/gen_jmem.py): 6A319(code): the
mark [18DBFC] = code; with the checks on ([187CAD]) the video buffer
check A29BA (by address), XnGine's mark CE8D5 when [18DC24], the quest
maps' objects 6A1FD (a linked quest object found in the world, the id
not found twice), the quests' links 6A28A (each entry's object carries
the quest's id) and the pool chain from [195E1C] (header 69696969h, the
size reaching the next block, a size neither 0 nor past the pool, the
block in the pool, the back link), each fault a fatal box. A chain that
cycles makes the original walk for good: `bound_stop` after
CHAIN_STEPS.

**Engine (src/enginestart.rs)**: 4F5F3, 5003D, 4FF57 (ends the game),
4BA70, 4FF11 (to 4FF2E) and 6A319 run their ports (69F39 is
engineworld.rs's since master's world-2); the Engine's new game
runs 4FF11 and 4BA70 after 4ED36 (`setup`).

## Mutation check

- **shutdown.rs**: 48 mutants. The first sweep missed 13; aimed plants
  (live blocks moved into the creature pictures - the last entry and the
  one past it - and the hands' pictures, a sample slot already freed, the
  sample count, the mouse's saved sensitivities, the flags 4FF57 clears,
  bethesda.inf there or not) catch 9 of them. The 4 left are equivalent:
  - the picture loop's free line 13Ah vs 13Bh and the clean exit's site
    note 1B8h: the checker's site words are written again by the next
    note before anything reads them;
  - dropping 4FF57's debug print A148C: off in the shipped checker
    (object.rs `debug_print`, nothing written);
  - the region tables freed after 86314 instead of before: 86314 is by
    address, and leaving the region's area doesn't touch POLITIC/CLIMATE.
  One (9DAEE's build number as 0) wasn't applied: its text repeats.
  fin2-c applied it with its whole call (shutdown.rs `version_shown`):
  caught.
- **jmem.rs**: 30 mutants. The first sweep missed 4; the checks flag at
  100h/10000h (a dword, not a byte), a block size exactly the pool's and
  a next block exactly at the pool's end now catch 3. The one left is
  equivalent: the pool's end compared unsigned instead of signed - the
  game's addresses are below 2^31.
- The Engine routes (enginestart.rs) are covered by
  `engine_routes::startup_routines_run` (4BA70, 69F39, 4FF57); not swept.

## Left

- main's extender/runtime calls (69E3C/99490, 9DB3F, 9DBFE, 9960A,
  C0520, 994F0, the signal and DPMI set-ups) stay by address: hardware on
  both sides, nothing the game reads.
- jmem.c's abort 6A606 (143700, the console, a spin on [142324], 68B1B,
  A2D9E): by address.
- 7EF20 (DPMI int 31h) and 9957D (DPMI unlock) inside the shut-down: by
  address.
