# Working method

How a routine gets ported and checked. Read this before starting a round.

## Finding your way

- `re/decomp/fall.c` — Ghidra's C for every function (`// 0002f02c FUN_...`
  headers), with `re/decomp/functions.tsv` (address, size, name). The
  decompiler mislabels Watcom arguments: it names the 2nd-4th
  `unaff_EDX`/`unaff_EBX`/`unaff_ECX`; they are EDX, EBX, ECX in order.
- Always confirm against the disassembly (capstone over the image, see
  harness/le.py). Capstone drops `F2` on `repne movsd` (F2 A5): check raw
  bytes before believing a copy is short.
- `re/modules.txt` (tools/modules.py) maps address ranges to the original
  source files by the `"name.c"` strings their asserts cite.
- `tools/coverage.py` lists ported routines: a port's doc comment starts
  with its address (`/// 2F02C: ...`). Routines named in a hooks trait
  are callees, not ports.
- Daggerfall Unity (DFU) is a useful source of names and meanings
  (monster careers, formulas), never of exact behaviour.

## Memory and calls

- Objects at their LE bases: game C code 10000h, XnGine (assembly) C0000h,
  DGROUP 170000h; heap in a DPMI arena from 1000000h. `Machine` (src) and
  `emu.Emu` (harness) share this flat layout, so addresses in vectors mean
  the same on both sides.
- The VGA page A0000h lies inside the game code object in this flat
  layout: a write there (a screen flip, a clear) overwrites code. Stub
  such copies in the generator and make them a hook in the port (see
  custom.rs `flip`, gen_qcom's VGA memset).
- **The VGA status port.** XnGine's palette routines (12D851, the fade
  12D8BD) wait on IN 3DAh's vertical-retrace bit 3, first for it to go,
  then to come. Unicorn answers an unhooked IN with 0, so they spin for
  ever. A generator that runs them hooks IN (UC_HOOK_INSN) and toggles
  the bit on each read of 3DAh (gen_turns.py's `vga_in`, gen_fade.py):
  every wait passes on its next read. The port never waits (the
  retrace is the hardware's), and keeps only the DAC's final palette
  (`Defaults::dac`).
- **Self-modifying code.** XnGine patches its own instructions (loop
  bounds, drawer immediates) and generates drawers into the arena.
  Unicorn runs a *guest* store to translated code exactly: QEMU's precise
  SMC handling drops the translation, even mid-block (the store's own
  block included). A *host* write (`e.write`, a stub, dos.py's file
  reads, a snapshot restore) drops nothing by itself, so a later run
  would execute the old bytes. `Emu.write` therefore drops the
  translations covering what it writes; code that writes `e.ram`
  directly must call `e.dropped(a, n)` (leakcheck.py, Snapshot's
  LEAKCHECK path and fastcopy.py do). Never drop translations from a
  UC_HOOK_MEM_WRITE hook: removing the running block mid-way defeats
  QEMU's restart, and the rest of the block runs the old bytes
  (rendertex case 0 hung that way; scene round 2's harness/smc.py,
  removed). Ground truth when in doubt: `harness/steprun.py
  harness/gen_X.py ARGS` single-steps everything after the boot (render,
  rendertex and the scene's first two frames reproduce exactly; see
  docs/rounds/smc.md).
- Watcom register convention: EAX, EDX, EBX, ECX, then the stack (callee
  pops). `e.call(addr, eax=, edx=, ebx=, ecx=, stack=[...])`.
- Routines that create, give or delete objects: run the generator on
  `harness/poolworld.py` (a booted session with the object system
  started, restored per case; the player, its containers and items made
  by the original's 8DCE3/5E540) and the test on `common::PoolWorld`,
  making the same objects in the same order so addresses match; digest
  with `digests()` (DGROUP, the arena, its top). Objects in plain
  buffers can't be deleted or moved for real.
- Routines that need the C runtime (heap, files, stdio): start from
  `dos.boot(exe, game_dir, args)` — the original's start-up run to main()
  in 0.07 s. The port side is `boot::boot(image, args, env)`; the heap is
  `heap::{alloc, release}` (A00AF/A0024, the game's tagged malloc/free).
- `harness/dos.py`: C:\ (and D:\) = ESdagger, current directory \DAGGER;
  case-insensitive; never writes the game directory (written files stay
  in memory, and show in directory searches; a removed host file is gone
  for the run). Host directories are read once per process. The port's
  twin is `src/dos.rs` (`Machine.dos`).
- The fatal error box 50069 ends the game (exit code 10) unless an
  error is already being reported ([1962AA] set). Ports go through
  `Machine::fatal_box(|m| hooks.error(m, msg))` and return None when it
  answers true (`m.exit_code` is then `Some(10)`); generators stub it
  with `e.fatal_box(tag, log)`, and `e.call` then raises `emu.GameExit` —
  record the case as `exit` and still compare the state where the game
  stopped. A one-session generator ends its session at the first exit.

## Shared ports: use them, don't re-port

- `cstring`: strlen, strcpy, strcat, memcpy (dwords then bytes), memmove,
  memset, stricmp, strnicmp, strchr, toupper, tolower, and the checker
  wrappers the game calls (memcpy A1023, memset A0040, memmove A0E0D,
  strcpy A0AD9, strcat A1054; `_mc` = bracketed without the call site).
- `clib`: open/_sopen, read, lseek, close, errno (on `Machine.dos`).
- `printf`: sprintf A0F5C / vsprintf (va_list in memory; floats -> None).
- `heap`: alloc/release (A00AF/A0024), malloc/free, `mc_call` (A0F39).
- `random`: rand, srand, `range` (the dice 7D6AE).
- `character`: atoi, memchr, integer pow.
- `stdio`: fopen, fscanf (%s), fgetc, ungetc, fclose; `config::load`
  (args.c 827C3) reads a Z.CFG into the game's variables - generators and
  tests that set the config roots (1917E4, 191834, 191884, mapfile) by
  hand may load a config instead (the harness: call 827C3 with print
  9DAEE / exit 9DB11 stubbed; see harness/gen_config.py).
- The memory checker is off: its wrappers only record the call site and
  an operation byte; port that bookkeeping, it is compared.
  Its pointer test A88CD still runs: a pointer below 10h is reported
  (crt::check_pointer: MEMCHECK.LOG created with its header and
  appended, then the handler [189330]) and the routine carries on.
  Booting to main leaves [189330] at the runtime's ADE60, which prints
  the message to stdout; the game's main installs the empty 9DBF9 there.
- The DOS model's clock (int 21h 2Ah/2Ch) stands still at Sunday
  1 September 1996, noon, unless a case sets it: `Dos.clock` in the port,
  `d.clock` in harness/dos.py (same layout, src/dos.rs CLOCK).
- Run `tools/regen_check.sh DIR` and the full suite after any merge.
  The full suite is `tools/test_all.sh`: it runs the test binaries in
  parallel (JOBS, default 4) - plain `cargo test` runs them one after
  another, 494 s against 118 s. regen_check skips a generator whose
  inputs (tools/regen_key.py: the generator, every harness module it
  imports, FALL.EXE, functions.tsv) and vector file both match a run that
  reproduced it; the cache is shared by all worktrees (git's common
  dir). FULL=1 runs every generator.
- Memory caps: every test binary runs under tools/capped.sh (cargo
  runner, 4 GB resident) and regen_check runs each generator under it
  (3 GB). Run any generator or heavy command by hand the same way:
  `MEMCAP=3G tools/capped.sh .venv/bin/python -I harness/gen_x.py ...`.
  A runaway is then killed alone, not the machine (a quest-loader test
  once grew to 27.7 GB).
- Stubs dispatch through one native hook (harness/stubhook.py). A
  `record` without `ret`/`unless` (and `log_stub`, the time stubs) runs
  entirely in C: its lines reach the log when a run ends or before any
  Python stub runs, so read logs after `call`, not from a hook you added
  with `uc.hook_add` yourself. A generator that makes many machines
  calls `e.close()` on each (gen_boot); the division sites are cached in
  harness/__pycache__. A log that goes into the line only as its length
  and digest (time passing's) should be a `timestubs.TimeLog`: native
  stubs hash their lines into it in C and never build them.
- The guest memory is a host mapping (`e.ram`, `e.ram_base`), so C
  helpers can work on it directly. harness/fastobj.py runs the object
  system's two quadratic leaves natively - the pool allocator 69F8A and
  find-by-id 8E925 (8EB88 uses it for every new object's id) - as the
  exact algorithm of object.rs's, falling back to emulation on anything
  unusual. Same results and digests, but no instruction budget used and
  no stack left behind, so it is opt-in (`fastobj.install(e)`): a
  generator that reads stale stack (gen_frame) must not use it. Inside
  a fastobj generator the allocator and id search are the port's own
  algorithm in C, so those calls are no longer checked against the
  original there: never install it in a generator whose routines under
  test are the object system itself (gen_object and the pool tests stay
  emulated - they are what keeps object.rs honest). Before
  making a generator faster, profile it: a UC_HOOK_BLOCK counting bytes
  per function (functions.tsv) - added at session start or followed by
  `uc.ctl_flush_tb()`, since already translated blocks miss a new hook.
- Tests read vectors with `common::vectors("name.txt")` at run time;
  never `include_str!` them (a 22 MB vector made rustc take 1.1 GB, and
  parallel builds across worktrees ran the machine out of memory).

## Vectors

- One generator per routine group: `harness/gen_<name>.py FALL.EXE ...`
  printing one line per case to `tests/vectors/<name>.txt`; a test
  `tests/<name>.rs` replays them.
- The CD's files: the VID movies are only in `ESdagger/arena2` (the
  CD's ARENA2, beside the game's DAGGER directory), not in DAGGER's
  ARENA2. Both DOS models reach them as `C:\ARENA2\...` (C:\ is the
  install's parent). gen_vid exits without them; tests/vid.rs and
  tests/engine_vid.rs skip.
- Never store game bytes in vectors: numbers, digests (FNV-1a,
  `fill.fnv` = `common::fnv`), and seeds. Case memory is rebuilt from
  `fill(seed, n)` (splitmix64, = `common::fill`) plus overrides written
  into the line.
- Stub callees outside the routine's system with `e.record(addr, tag, log,
  regs=(...), ret=...)`; the port takes them through a hooks trait and the
  test records the same calls.
- Digest every buffer the routine may touch to catch stray writes.
- Mutation-check: break one condition in the port and see the test fail.
  Use `tools/mutate.py FILE TESTS -f LIST` (one shared driver; don't
  write a private copy). It builds with the `mutate` profile (release +
  incremental: ~3 s per mutant rebuild instead of ~15 s) and refuses to
  sweep when the tests fail unmutated (a failing baseline makes every
  mutant look caught). Keep the LIST files: a later sweep re-runs only
  the lines that matter (below).
- Aimed cases go in their own block AFTER the generator's random cases,
  drawn from their own stream (`random.Random(seed * 1000 + k)` for aim
  block k), never by changing what the main loop draws. Then adding an
  aim leaves every earlier line of the vector file byte-identical, so
  mutants already caught stay caught (the test stops at the first
  differing line, and those lines haven't changed): re-sweep only the
  misses. Changing the main loop, the set-up or a stub's answers shifts
  the whole stream and needs a full re-sweep; say so in the commit.
- Where the original faults (bad pointer, runaway walk), the port
  returns `None`; keep the original's bugs.
- Check that a test compares state on its fault lines with
  `python3 -I tools/faultcheck.py [name ...]`: it changes every digest on
  every fault line of the vector file and runs the test; a test that
  still passes doesn't compare state there. A generator writes a fault
  line like an ok line (the calls before the fault, `fault`, the digests
  at it) and a spent budget as `hang`, never `fault`.
- A fault line compares the state and calls up to the fault, not just the
  result. The original stops at its faulting instruction; the port stops
  where its guarded access past MEM_TOP latches. From the first fault in
  any guard until the outermost guard ends, `Machine` journals every write
  (w8/w16/w32, and `note_write` before a direct `mem` write) and the
  outermost guard's end undoes them with the arena top - the memory left
  is the original's at its fault, while the port's own loops still run on
  as written (dropping the writes instead made loops that count in memory
  spin forever). A recorder skips calls once `m.stopped()` (the original
  made none after its fault). So a fault line compares the generator's
  digests and call log like an ok line; the port must reach the fault
  with the same writes and calls. Exceptions: a hang ran out the budget
  anywhere (result only - generators label it `hang`, not `fault`); a
  `garbage` line ran unrelated code; and a None that isn't a latched fault
  (`!m.latched()`: a modelled stop such as text's unported code or
  config's token overrunning the stack frame) need not be where the
  original faults - those lines compare the result only. The fatal box
  doesn't end the game once stopped. Not converted yet (fault lines
  result-only): see ROUNDS.md audit 6 §17.
  - Helpers: `common::run(m, f)` puts one guard around a test's call, so
    a fault inside a nested guard the port's caller steps past still
    stops the machine and gives None (the original never returns from a
    fault); `common::log(m, calls, s)` drops a call line once stopped
    (the damage-hooks macro and MissileAnswers log through it).
  - A latched fault must be where the original's access faults: a bound
    the port checks before touching memory (a span compared with MEM_TOP)
    stops in the same place but doesn't latch - and if the original
    writes before its fault, the check stops too early. Let the access
    itself latch (rumour's header reads, effect's spellbook searches,
    96CCF's search in inventory::equip_effects), make a bound helper
    touch the first byte past the top before giving None (text::ok), or
    model the routine's order of accesses up to the top: memset past the
    address space follows AB6C0's fill (probe, alignment, 20h blocks with
    the look-ahead read at B722E where it faults), memcpy copies dwords
    up to its first access there (rep movsd).
  - Generators label a spent budget `hang` and an invalid instruction
    (the original returning into smashed memory) `garbage`, never
    `fault`: neither stops where the port does.
  - Hang lines (ROUNDS.md audit 7 §14). A spent budget is one of three
    things; find out which before keeping a `hang` line:
    (a) an endless loop of the original's on that input (a kept bug: an
    endless recursion, a walk round a cycle, a 16-bit index wrapping).
    The port bounds it - so stop the original at the SAME point and
    compare: harness/bound.py stops the run where the port gives up
    (`install(e, addr, limit)`: `addr` reached with `limit` nested visits
    active, by ESP; `revisit(e, addr, key, reset_at)`: `addr` reached with
    a key value met before in this run; `count(e, addr, limit)`: `addr`'s
    limit+1-th visit in the run, the port's `Machine::count_bound(addr, limit)`, which counts each site on its own as the hooks do;
    `text(e)`: the text routines' bounds, for every generator running
    them), Emu.call raises emu.Bound and
    the line is `bound`; the port calls `Machine::bound_stop()` there,
    which stops the run as a fault does (guard None, later writes undone,
    recorders drop calls) but reports `bounded()`, not `latched()`. A
    `bound` line compares state and calls like a fault line. The port's
    bound must count what the generator counts (the pass-out recursion
    nests across chains: `Machine::nest_enter`/`nest_exit`), and no
    adapter may swallow its None and carry on (the original never got
    past it).
    A loop that only reads and calls nothing may be stopped anywhere in
    it (the first repeated node, per activation) against the port's
    step limit: the compared state and calls are the same. A loop that
    writes or calls must stop at the port's exact visit, counted where
    the port counts it (per call: key the counter by frame).
    (b) a finite run longer than the budget: raise the budget for it. But
    check the run is game state, not the emulator's: a recursion that
    ran 29,000 deep and returned only after its stack had run down
    through the game's own memory is (a), not (b).
    (c) a harness artefact - the original spinning on a byte the
    keyboard interrupt would clear ([142309]/[142324]; the emulator has
    no interrupts): a code hook at the spin clears the byte and logs the
    address (Emu.flush_logs() first, so the native stubs' buffered lines
    stay in order) and the port makes the matching hook call - as
    tavern (1F107, 1F1AA), rest (71B62, 71D59), spellmaker (37740) and
    the spellbook (41D4F) do.
    `HANGPROBE=1` (harness/hangprobe.py) classifies every spent budget of
    a generator run on stderr - `loop` (an exact repeat: registers equal
    at the loop's head with no byte changed between; `stubs=` names
    stubs in the cycle), `budget n=` (it finished within n x 50M more),
    `open` (neither) - tagged with the vector line, and restores memory
    and registers so the run goes on (outputs need not stay identical:
    host-side state such as stub queues and file positions isn't put
    back).
- Every line's outcome is compared, whatever the op returns: ok
  (the port gave Some), fault (None, `exit_code` still None), exit (None,
  `exit_code` Some(10)) or hang. A unit op, or one whose result isn't
  compared, must still fail when the port carries on where the original
  faulted (`assert_ne!(outcome, "fault")` on the Some path), and a fault
  line must fail when the port showed the fatal box instead. Branch on the
  vector's outcome first, or map the port's into the same words and
  compare strings. (tests/click.rs once passed lines where the port ran on
  past the original's fault, and career passed a port fatal box after a
  latched fault; `Machine::fatal_box` now stops without ending the game
  when the guard's fault latch is already set.)
- A fault line's memory isn't compared, so the port's runaway and the
  original's may leave different bytes where the per-case restore doesn't
  reach (outside 0..1B6000h, 3E0000h..400000h and the arena below its
  snapshot top). A later case that reads such memory - typically heap
  blocks allocated above the old top - then diverges for no fault of its
  own. After a fault or exit line, wipe what the restore leaves on both
  sides (gen_talk.restore / tests/talk.rs: 1B6000h..3E0000h,
  400000h..1000000h, arena top..2000000h). A case that passes alone but
  fails in the file is this, until proven otherwise: bisect the prefix.
- The restore contract. `dos.Snapshot.restore` (harness) and
  `common::PoolWorld::restore` (tests) put back low memory 0..10000h
  (null-pointer writes land there: tavern's unset record at 0 was read
  back by later cases as a stay's end), the image 10000h..1B6000h, the
  stack page 3E0000h..400000h and the arena below the snapshot's top
  (zeroing what grew above it), plus the DOS model. Everything else -
  the case buffers at 300000h.., 600000h.., 1F00000h.. and so on - is
  the case's: every buffer a case writes, reads or digests must be set
  by that case on both sides, to the session's own bytes where it isn't
  filled (restloop's prompt buffer at 31D6D8h, digested but never reset,
  carried one case's prompt through the next 3000 lines). Tests that
  reset by hand (boot + copy_from_slice of the image and arena) must
  restore the same ranges as their generator's `Snapshot`, low memory
  included (qcom, quests do). Check a test with `LEAKCHECK=1`: the
  harness `Snapshot` and the tests' `PoolWorld` then put back ALL of
  memory before every case; `LEAKCHECK=1 tools/regen_check.sh` (FULL=1)
  changes no vector and `LEAKCHECK=1 tools/test_all.sh` fails no test
  when no case depends on an earlier one. `LEAKCHECK_LOG=file` (tests)
  appends, per case, the pages outside the restored ranges it changed.
  Both checks pass at the time of writing.
- Generators and tests that reset by hand (no `dos.Snapshot`/`PoolWorld`)
  call `leakcheck.case(e)` (harness/leakcheck.py) and
  `common::leak_case(&mut m)` first thing in each case's loop body: the
  same LEAKCHECK=1 full restore, keyed by call site and emulator/machine
  (a fresh session per case starts a new picture; code pages below
  170000h are left alone, low memory 0..10000h is put back - it is
  data, and null-pointer writes land there)). `LEAKCHECK_LOG` works on the harness side too.
  Pairs that had no complete per-case reset use `leakcheck.fresh(e[, d])`
  / `common::fresh_case(&mut m)` instead: they put back low memory, the
  image, the case buffers 300000h..3E0000h, the stack page and (with the
  DOS model) the arena below its top every case. That fixed printf (its
  format/string areas), spell, disease (objects piled up in the pool),
  progress, text, save, magicitem, quest, custom and region, whose
  vectors had depended on case order through stale stack, globals and
  partly filled buffers; and gen_diseaseday's wear cases, which digest six
  item blocks but filled only theirs (both sides now clear them).
  `case(e, d)` also puts back the DOS model. Both compare the guest
  memory in place (libc memcmp on `e.ram`, the host mapping unicorn runs
  on - a whole range first, then 4 KB pages only where it differs) and
  rewrite only differing pages; copying each range out through
  uc_mem_read every case was most of gen_progress's time (143 s alone,
  39 s now). gen_diseaseday's curse loops
  use `fresh(e, d)` too, through one call site for all three blocks
  (`fresh` keys its picture by caller), and tests/diseaseday's curse lines
  `fresh_case` their session: they had run each case on the pool the
  previous case's tree was built and deleted in (970 lines depended on
  case order), and LEAKCHECK, skipping low memory then, left a page-0
  record for a later 8DA91 to read back. Open: XnGine's data
  interleaved with its code below 170000h, which the full restore skips.
  Deliberate sequences are left out: gen_maps and
  gen_area (a region case loads what later cases use), gen_names (the
  name table loaded by the first case stays cached; a restore only after
  a fault), gen_effect's strike3 block (its search past the spellbook
  reads what earlier cases left there, by design), and region's first
  (load) and last (free, missing) lines.
  The frame pairs (frame, frame2, mainloop - all gen_frame.py - and
  sweep) restore through PoolWorld on both sides and pass both checks
  (vectors byte-identical, tests pass).
- A word or dword store that straddles the top of memory writes its
  bytes below the top, then faults: that's what unicorn (the reference
  the vectors come from) does - it splits such a store - though real
  hardware would write neither part. `Machine::w16`/`w32` do the same
  inside a guard, so every module matches without its own byte stores.
- Division by zero never faults: the game installs a divide-error handler
  (XnGine 149FC8) that skips the div/idiv and leaves EAX = EDX = 0.
  harness/emu.py applies it to every div/idiv before it executes (native
  hook, harness/divhook.py); the port divides with `random::div0`,
  `rem0`, `udiv0`, `urem0`, and `range` gives `lo` for an empty range.
  `tools/divsites.py` lists the ported routines' divisions and flags any
  the handler would resume mid-instruction (none so far). For walks that can run past
  the address space, wrap them in `Machine::guard` (an access past
  MEM_TOP then gives None; outside a guard it panics). Never catch_unwind.
  Inside a guard a read past MEM_TOP returns 0 and the code KEEPS
  RUNNING until the guard ends, where the original stops at the fault:
  any loop that such reads can drive must check `m.faulted()` and stop.
  (A place loop that didn't drew locations forever, growing its test's
  call log to 27.7 GB.)

## Running

- `.venv/bin/python -I harness/gen_x.py re/game/FALL.EXE ...` (unicorn and
  capstone live in the project venv; `-I` keeps the cwd off sys.path, so
  generators add their own directory).
- `tools/test_all.sh` (or one test: `cargo test --release --test X`);
  tests fail without FALL.EXE (set DAGGER_EXE in
  worktrees) unless DAGGER_SKIP is set.
- In a worktree: `ln -s <main checkout>/re re`.


## Workflow: fast loop in forks, full gate at merge

Up to ~8 rounds run at once, each in its own worktree. Inside a round,
check only what the change touches:

- `tools/quick.sh [NAME ...]` regenerates those generators (regen_check's
  cache skips unchanged ones, `ONLY=` restricts it) and runs those tests
  with the incremental `mutate` profile and 2 build jobs. With no names it
  takes them from the files changed since master; changes to src/ or a
  shared harness module need the names passed.
- Mutation checks as before (`python3 -I tools/mutate.py`).
- Builds: `export CARGO_BUILD_JOBS=2` (8 rounds share 8 cores).
- Don't run the full suite, the full regen, the leak check or clippy in a
  round: `tools/gate.sh` runs all of them once, on the merged tree, inside
  tools/merge_round.sh (regen_check, test_all, LEAKCHECK=1 on the tests
  the merge touched (TESTS= filter; a generator tested from a differently
  named file, e.g. enterregion in tests/enter.rs, isn't matched), faultcheck
  on the vector files the merge changed, clippy). The full LEAKCHECK=1
  suite takes ~25 min (full restores before every case): run it at each
  audit. A gate
  failure leaves the merge commit and the worktree for a fix.
- Status goes to `docs/rounds/<short-name>.md`, not docs/ROUNDS.md.
- Before finishing a round, run the leak check on the tests it touched:
  `TESTS="name ..." LEAKCHECK=1 tools/test_all.sh` (seconds to a minute;
  a new test that leaks fails the gate after the merge commit has landed).
- Before finishing a round, run `cargo clippy --release --all-targets` once
  (and on game/ if touched): a clippy warning fails the gate after the merge
  commit has landed, which costs a fix and a second gate run.
