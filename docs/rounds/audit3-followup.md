# Audit-3 follow-up: STATUS rounds 1 and 2

## Round 1: the 93 exercised game routines

audit-3's `coverage.py --classes -v --why --traces DIR` listed 93 game
routines (libraries and XnGine apart) that the original runs under a
generator whose test compares the port, but that no doc comment or note
cites. For each I found where the port does its work (src citations of
the routine, else of its caller found from the decompilation: most are
tree-walk callbacks of 8E3F7, button-table entries, empty routines or
one-line wrappers) and checked, against audit-3's stub-aware traces
(`target/audit3/trace2`, copied from the audit's worktree), that the
note's TEST runs it. 90 are now `inline` (89) or `modelled` (10010, main's
start-up, run by dos.boot) notes in `tools/coverage_notes.tsv`, each with
the port function and the test; coverage.py checks both exist.

Game code tested (libraries included) goes from 82.8% to 83.7% of bytes.

Kinds of note, by the evidence:

- tree-walk callbacks inlined in their walk's port: 20C55, 275F7, 28DDB,
  28ED1, 2EBDE, 2EC79, 4B54F, 4B595, 5B206, 7A3D0, 7A42B, 7F2E6, 7F5D9,
  9219A, 99CB9 (read in the decompilation, matched in the port: e.g.
  keep::mark_seen's kind 6/22h check at +847h, calendar::lock_shop's
  +15h bit 800h / +26h tests, keep::lights's 0Fh/10h subtypes)
- button-table entries in a dispatch: optscreens::run (8), customclass::
  handler (8 by ATTRS/GROUPS), generate::button (6), spellbook::press (3,
  test shelf), walk::steer (the CAE00 direction handlers 807AD..80A22)
- empty or one-call routines inside their caller's port: 10AF6, 164AB,
  164EF, 252C7, 252E2, 7606C, 7F87E, 91657, 93ECD, 4C874, 4C8CF, 9C27F,
  7F558
- small helpers inside a ported caller: the rest (each note's WHY says
  which)

### Not cited (3)

- **37856** (spells.c, the spellmaker's name entry `%sp`): text.rs and
  spellmaker.rs both say the port doesn't have it, though gen_text's
  original runs it. Port it (with 8C566's field and 3EC2A).
- **49DD4** (parse.c, table-reached: the player's name copied to 190FE4,
  or 4A07F's name of [190CD4]): runs under gen_textrsc, but I didn't find
  the port's equivalent; check whether text_record_into's codes reach it.
- **7EF20** (support.c: frees the DOS block [1A5A54] through int 31h 0101h
  when [196281] is set): the port calls it by address (shutdown.rs); under
  gen_click the original runs it. With [196281] clear it does nothing;
  confirm that, or port the flag clear.

## Round 2: Engine routes for ported code

In `src/enginelast.rs` (one block) and `src/engineui.rs`:

- **7DDC9**, the yes/no question: damage::question (the box's state),
  then 3F09F(id, 5). With no front end feeding the box, answered yes, as
  the travel map's hook already did.
- **6BA50**, the bank's screen: bankscreen::draw, under a guard.
- **922F6**, an item window opened over a pile: invwin::open_over.
- **7EC8F's four-argument call**: its only caller (37014 at 3763B, the
  spellmaker's tips through frame.rs's `tips`) pushes the texts 1845D0 on
  the stack; the port's call passes the four register arguments, so the
  route supplies 1845D0 when the boxes are 17B23F.
- **A2504** (SOS's digital start-sample) stays a default with sound off:
  it is the digital driver's entry, not ported (defaults-3 decided the
  front end mixes); with sound on engineaudio.rs answers it.
- **4FF11's wrapper**: already routed in enginestart.rs (to 4FF2E).

`engine_routes::audit3_routes_run` checks each by its effect: the
question's state and the yes; the bank's saved screen copied back; the
pile noted; the spellmaker's tip drawn on screen, the same as the
five-argument call with 1845D0.

7DDC9 now really shows its box: under a feed, `services::yes_no`'s
question is a modal kind-5 box (3F09F runs it), answered by its buttons'
keys (Y 15h, N 31h; [196033]/[196034]). `services_routines_run` had set
[196271] beforehand and fed nothing, which only worked while 7DDC9 was a
default; it now feeds Y, then N.

Mutation check: enginelast.rs's routes 5 of 5 caught; engineui.rs's
7EC8F route 2 of 2 (the first sweep missed a wrong texts pointer: the test
now compares the drawn tip with the five-argument call's).
