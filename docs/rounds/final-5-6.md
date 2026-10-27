# Final rounds 5 and 6: XnGine's leftovers, the extender and abort paths

STATUS.md's final round 5 (the 17 XnGine leftovers, ~0.9 KB) and round 6
(the extender and abort paths, ~0.9 KB; profile.c's two). Each routine is
now ported and tested, or noted in tools/coverage_notes.tsv with its
evidence: `stubbed` (the same stand-in on both sides, a test whose
generator stubs or skips it) or `dead`.

## Ported (tests/xnleft.rs, harness/gen_xnleft.py, 600 cases)

| routine | port | what |
|---|---|---|
| C9F08 | xninit::bios_clock | [46Ch], the BIOS clock (crime.c's waits) |
| CD367 | enginedraw::quarter | the 8-bit palette's 300h bytes shifted to 6 bits in place, then its tail jump to 12D851 (`to_dac`); was a match arm in `answer` |
| CE8D5 | xninit::vectors_check | the 256 interrupt vectors at 0 against XnGine's copy at CDE4F, vectors 0, 1, 8 let differ; another changed: its offset at [CDE2F], the copy put back, the fatal box CDE12 |

Vectors: the clock over edge values; the palette at random places and
near the top of memory (the shift faults part way: fault lines compare the
memory as it stood); the vectors the same, only 0/1/8 changed, or others
changed too (the box). The 12D851 tail call and the box are logged and
compared. Mutation check: 10 mutants, all 10 caught. One of them, the scan stopping before
vector FFh, was missed at first; the generator now also changes the last
vector alone. The vectors are byte-identical under LEAKCHECK=1. CE8D5 stays answered by address where jmem.rs's check calls it
(the Engine's routing is final round 4's).

## Stubbed, with evidence (tools/coverage_notes.tsv)

Hardware, a hook on both sides:

- 12B49E (int 33h 4, the cursor put): spellmaker's `cursor` hook; gen_spellmaker stubs it.
- 12D887 (the DAC read through ports 3C7h/3C9h): pflc's `dac_read`; gen_flc logs it.
- 14395C (the video driver's present): vid.rs calls it by address; gen_vid logs it.
- CE918 (a busy wait on the BIOS clock): xninit's `wait` and harness/xninit.py both move the clock.
- CE92C (a spin while the keyboard handler holds a key): pflc's `keys_up`; gen_flc logs it.

Reached only through a stubbed caller:

- 12B196 (int 33h 3/0Bh), only from the mouse read 12B136 (stubbed everywhere).
- CE758 (the DAC read), only from the screenshot writer 13AB6 (stubbed).
- 15FC93 (DPMI 0101h), only from XnGine's video shut-down 143700 (stubbed).
- C32E6 (the world table freed), only from C2D62 when [C28CC] is set, inside 12A230 (stubbed).
- 2BBBC (a page of qcom's debug window), only from 2B5EF (stubbed).

Main's extender prefix (10051..10071, before 10076's lock). Both
harness/scene.py (the session generators' main, gen_turns) and the Engine's
`prepare` start after it:

- 69E3C, sound.c+: free DPMI memory turned into the sizes at 1A3F90..1A3F9C.
- 99490, int.c: DPMI 0500h. Its callers are 69E3C and the dead 4ECAE.
- 9960A, int.c+: int 31h AX=FF30h, an extender-specific call.
- C0520: the int 24h handler installed. Its undo, C0580, is already noted as stubbed.
- 6A606, jmem.c: the break handler main installs (9DB3F). Only a Ctrl-C runs it.

The shut-down's remaining calls (12A230, 142764, 143700, 149EF8, 152BA8,
C0580) were already noted `stubbed` with tests/shutdown.rs (gen_shutdown
stubs each); nothing more to do there.

## Dead

Evidence comes from three checks:

- `tools/rawrefs.py`, a raw scan for E8/E9 rel32 calls and absolute dwords;
- the new `tools/fixrefs.py`, which reports every LE fixup that targets the address. It scanned 37553 fixup records; as a control, 6A606, which main's `mov eax, 6A606` does load, shows its fixup;
- the 496 audit-4 traces, grepped.

- **CDCB8:** only called from 41455, which has no reference and no fixup targeting it (already noted dead).
- **CE790:** only called from 209F3 (dead song.c, the same).
- **profile.c 12640:** `tools/rawrefs.py` finds one hit, 65E37, inside tested 65C38. That hit is not an address:
  - 65E35 is `mov word [eax+26h], 1` (66 C7 40 26 01 00), and the dword at 65E37 is its bytes 40 26 01 00;
  - no fixup targets 12640;
  - there is no call to it;
  - it is in no trace.
- **profile.c 12768:** the one hit, 6D4A2, is `push 127h` (68 27 01 00 00), the opcode and the immediate. As with 12640:
  - no fixup targets 12768;
  - there is no call to it;
  - it is in no trace.

Dead confirmed.

## Not taken

12B2D3 and 12B2EB are in round 5's list but also in round 3's (the
automap helpers round, in flight). They are left to round 3.
