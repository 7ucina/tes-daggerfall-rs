# Final round 7: the libraries

STATUS.md's round 7: every library routine (the C runtime, SOS; 758
routines, 98.5 KB) tested, or noted with evidence: stubbed, dead, or
unreachable in play.

## Result

`tools/coverage.py --classes --traces DIR` over audit-4's traces united
with this round's (below), library row:

| | tested | ported | modelled | stubbed | exercised | hooked | none-* | dead | unreachable |
|---|---|---|---|---|---|---|---|---|---|
| audit-4 | 190 / 32,119 B | 27 / 4,831 | 25 / 2,935 | 17 / 3,703 | 65 / 7,042 | 11 / 2,487 | 424 / 45,407 | 0 | - |
| final-7 | 217 / 36,950 B | 0 | 25 / 2,935 | 62 / 9,468 | 67 / 7,070 | 0 | 5 / 176 | 73 / 9,695 | 309 / 32,230 |

Accounted (tested, modelled, stubbed, dead, unreachable): 686 routines,
91.3 KB of 98.5 KB (audit-4: 232, 39 KB). No new ports were needed:
every library path the game reaches in play already runs under a test.

## Ported routines cited (27)

`inline` notes in tools/coverage_notes.tsv, each naming its port function
and a test whose generator runs the original routine (the trace shows
it): SOS's timer interrupt 9E81D, tick A07FC and fade A8661 (`sos::irq`,
`tick`, `fade`) under audioseq; the stdio stream helpers A2EFC, A2FB0,
A3280, AC7F6, AC89E, ACD0E and the time helpers AB48F, B8C2E, BA26B under
crt; the float formatter B3913 and its eight helpers (`fcvt::*`) under
printf; pow's integer power A1649 under progress; argv's splitter A3AF4
under boot; B3141/B3180 under heap; strncpy B37B7 under qinit; A9763
under xninit.

### The tracer missed routines entered mid-block

tools/trace_reach.py recorded a routine only when a basic block started
at its listed address. Watcom routines are often entered a few bytes
early, at their register pushes: SOS's timer callback A07F7 falls into
A07FC within one block, so the timer interrupt and the tick never showed
as run although gen_audioseq runs them every interrupt. The tracer now
records every routine start inside a block. That only adds routines, so
the old traces stay valid; this round unites them with the new ones
(`target/final7/union`, built from target/audit4/traces and
target/final7/traces*).

## Dead (73)

`tools/rawrefs.py --lib` lists the libraries' never-reached routines and
finds dead ones to a fixpoint: no reference anywhere in the image, or
references only from routines already found dead. Listing:
docs/rounds/final-7-dead.txt.

A routine's references count at its register-push entries too.
Watcom routines are often entered at the one-byte pushes (50h-57h) just
before their listed start, and their callers and SOS's lock ranges name
that address: 9E8BB for 9E8C0, which runs under audioseq. Without this,
168 routines looked dead. A check of every dead note in
coverage_notes.tsv for references at such entries finds none besides
9FFF5, whose one referrer 9FF27 is dead. So audit-3's game notes hold.
The other 141 never-reached routines are decided below.

## Unreachable in play (309) and stubbed with their callers (45)

New tool: tools/libguards.py. It recomputes reachability from main 10010
and from every routine a trace shows running. It follows direct calls
and jumps and data tables of routine pointers, as coverage.py does. It
cuts:

- the call sites listed in tools/lib_guards.tsv;
- every edge out of a dead or stubbed routine.

Each guard names a branch the shipped game never takes, with its
evidence. A routine that loses every path is listed with the cuts its
paths cross (docs/rounds/final-7-unreachable.txt, the guards' evidence
at its end):

- cut only inside a stubbed routine (or handed out by one): noted
  `stubbed`, with that routine's port and test;
- otherwise: noted `unreachable`, a new note kind in coverage.py.

It counts a register-push entry as its routine, as rawrefs does. It also
cuts the addresses a `>ROUTINE` guard only takes: SOS's DPMI memory
locks (A3E97, A4209 and the unlocks A45C4, A4873) load each code
region's start and end for A64D9 but never call them. 9E9C2's far
pointers (18BB2C on) are callbacks for the loaded sample driver, which
is stubbed.

The guards, by group:

- **The memory checker** (most of the 309). It is on only when
  `getenv("MEMCHECK")` finds the variable:
  - B7455 calls A12D1 on "MEMCHECK" (17828C) and only then sets
    [188A42] bit 0;
  - AD028 copies that bit to [188ACB], the only other writes clear it.

  Every report site tests [188ACB], or [188AAC] (written only while
  [188ACB] is set), first: A33C9, A3477, A3440, AC3EC or inline. The
  hooks at 18D7C4/18D814/18D858/18D9B0/18DA90 are called only from the
  checker's own routines. The lock hook [18D754] is set only by A8E12,
  which is dead.
- **Termination paths:**
  - main installs jmem.c's abort 6A606 over the break handler [18929C]
    (1005C), so the default A2D9E runs only from 6A606 (round 6's abort);
  - the processor-exception and break dispatcher BAF00-BAF3E, installed
    through DPMI 0203h by BAF6D, runs only on an exception;
  - the stack-overflow check A0B42 → A8D5F;
  - DPMI 0202h/0203h failing.
- **The x87 emulator** (B3D00-B6D00, and AA1AD's teardown): the
  start-up's FPU probe (AA02C) installs it only when it finds no
  coprocessor. The game runs on an x87, and so does the harness on both
  sides.
- **Floating point the game never asks for:**
  - scanf's %e/%f/%g, %[ and %c, and the strtod cluster B8849-BAA60
    behind [18D8C4]: the game's scanf calls use "%d" and "%s %s"
    (hwlibs.md);
  - pow's base-0 arm, negative exponent and exp overflow, with A9A77's
    helper table: the game's only pow is 1.04^level (libs.md);
  - the not-linked default B3A46 behind [18D8C0], which the start-up
    replaces with B3913.
- **stdio arms:**
  - append mode: the image's only append string "at" is the abort
    handler's;
  - temporary files: nothing sets +0Dh bit 3;
  - reads from a device: stdin is named only by the runtime's own
    stream-table walks;
  - fflush(NULL): B704C is reached only from AB574, which tests its
    stream non-null.
- **SOS:** device type A005h, which the OPL setup never configures, and
  the FEh song-jump marker no song uses (hwlibs.md). The callees of the
  stubbed driver load and unload (9F4DE, 9F9A7) and of the mouse poll
  7EF86 are noted `stubbed` with them.
- **A526A:** its one raw "reference" is the bytes of `push 0xA52` and
  the call after it, at its register-push entry.

## Retrace check

The full retrace with the fixed tracer (`target/final7/trace_all.sh`)
ran all 248 generators, with cases capped at 100 as at audit-4. Nine hit
their time cap with partial traces: effect, diseaseday, qinit, frame,
model, vid, creation, view, turns. Their audit-4 traces count too.
Neither the new traces nor audit-4's run any of the 521 routines noted
dead or unreachable in tools/coverage_notes.tsv. None of the five open
routines below runs either.

## Left

- **Five routines (176 bytes)** that no trace runs, even after the full
  retrace and the audio one (`target/final7/trace_audio.sh`):
  - A6CB3 (`mov ax, ds; ret`, called by SOS's event handler A77EB);
  - the one-byte `ret` hooks A367D and A3A36;
  - the SOS mixer entries B131D and B0A5B, which are reached through
    mixer tables.

  Each either shows as run (then cite or note it) or gets a guard.
- **66 exercised routines (7.0 KB):** the original runs them under a
  generator whose test compares the port's effects. Citing each needs
  its port function named in an `inline` note: SOS's digital mixers
  under audiodrv/soundinit, the checker's off-path tests, printf's
  helpers. This is citation work, with no new ports.
- **The unreachable notes depend on the traces:** a routine noted
  unreachable must never appear in a trace. Re-run libguards over the
  final traces: libguards skips any routine a trace runs, so an
  unreachable note on one would show a wrong guard.
