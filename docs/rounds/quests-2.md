# Round: quests-2 (quests, text and talk; the dos.py handle fix)

## The dos.py handle fix (c44b93b) — the merge gate's full regen is expected

`harness/dos.py` looked a file handle up in the whole of EBX; DOS (and
DOS/4G's int 21h) read only BX. The VID player's own int 21h calls leave
junk in EBX's upper half (video-2 masked it in gen_vid). The model now
uses BX. This changes every generator's regen key, so the gate
regenerates everything; the vectors are expected byte-identical. Checked
here: bookread, logbook, gather, passing, hmiset, question, options,
moninit (cached), leftbehind, quests, sfxcache, sosez, xnworld and
picture regenerated `same`, and their tests pass.

## Ported

`src/qacts.rs`: the quest actions qcom.c's interpreter (29958) handed to
routines by address, now run for real from `qcom::run`:

| Type | Routine | What |
|---|---|---|
| 0 | 340A2 | the object loses its twin, placed at slot 2's site |
| 16h, 21h | 33764 | placed (33EE7), then outfitted (78DDD by address) |
| — | 33EE7 | placing a quest object: near the player (77960) or at a site |
| 1Eh | 340F3 | the player sent to a place (876AD), or the object placed |
| 27h | 341E7 | a carried copy made under a place's twin, the object moved |
| 2Dh, 2Fh | 4C874, 4C8CF | nothing |
| 2Eh, 30h | 4C835, 4C890 | the object and its twin hidden / shown (+16h bits 1, 3) |
| 22h | 30275 | a random task of slots 1-4 set |
| 23h | 3009A | the tasks as a ring: the set one cleared, the next set |
| 44h | 30F63 | a person's flag (+88h bit 7) on the quest's world people (2FE4B) |
| 45h | 30FEF | a spell record cast (5ABE6) on the quest's world people (2FEBC) |
| 1Bh | 889DD | a location revealed (88213 by address, 8824A ported) |
| 6 | 4CE24 | the ending rumour (1D766) |
| — | 30F39 | the carried items' quest marks cleared (visitor 2FE02) |

Kept quirks are listed in the module's notes (33EE7's stale +33h and its
answer through the twin; 2FEBC's sign-extended word compare; 30FEF's
unbounded spell search; 30F63's unused record lookup).

`text::text_record_into` (4A82A): a TEXT.RSC record copied into a buffer.

The Engine routes 4A82A, 33EE7, 30F39 and 8824A (`src/enginequest.rs`,
one hook line in `Defaults::answer`).

## Tests

- **gen_qcom / tests/qcom.rs:** the handlers' stubs are gone; their own
  unported callees (77960, 78DDD, 5ABE6, 88213) are stubbed and logged.
  The first 1500 cases are the same cases, now running the handlers. A
  new aimed block (300 cases, its own stream) sets one action of those
  types up so their paths are reached: a site record whose object's id
  the quest maps' root carries, twins, world people of the quest, spell
  records of the action's number, locations of its id. 1800 cases, all
  pass.
- **gen_textrsc / tests/textrsc.rs:** aim block 2, 200 cases of 4A82A
  on real records without a % code (a missing record ends the game and
  the 'real' cases cover it; an expansion's handlers read state only the
  't' cases set, which under LEAKCHECK a case met from others). The
  first 1040 lines are unchanged.

## Mutation check

- `src/qacts.rs`: 49 mutants on qcom, 38 caught at first. Of the 11
  missed, three were real gaps (a placed object's children renamed,
  hide/show on +16h bit 1, the kind check against non-people of the
  quest) - the aimed block now covers them and they are caught. The
  other eight are equivalent here: the ring's n == 1 path ends the same
  either way; the caster's kind, +2Fh and copy length are freed unseen
  (5ABE6 stubbed); 889DD always passes 8824A a flag of 0 (bit 31 vs 30);
  4CE24's record kind, message and stride only reach the rumour, which
  stops at 6CE7E in this harness (no RUMOR.DAT).
- `text_record_into`: 5 mutants, 4 caught; the width passed to 3D412 is
  unused with flags 0 (equivalent).
- The two object bounds: both caught (the hang cases run on without them).
- The Engine routes in enginequest.rs were not swept.

## Found on the way

- **object::create_child** (8DCE3) walked to the head of a list whose
  +3Bh links go round without end, and **object::search** (8E55F) nested
  into a tree whose child links go round without end (a Rust stack
  overflow). The original spends its budget there (hang lines). Both now
  stop: `CHAIN_STEPS` (bound_stop) and `WALK_DEPTH` as the other walks.
- **A between-case leak in gen_qcom:** a clock's record index past its
  section (clock_target) reads the gap 310100..330000, where an earlier
  case had left an arena pointer on one side. The gap is now cleared per
  case on both sides (not digested).

## Not done

- The rest of "Quests, text and talk" and "Start-up and the rest":
  3F181 (a TEXT.RSC message box in mode 8; msgbox territory), 3FDD2,
  405EB, parse.c's 4A1A2 and its table handlers, talk.c's 16B5A/164AB/
  164CD and table entries, maplogic 880F8/873DE, people.c 41455, init.c
  4F5F3 and 4FF57/4FF2E/4FF11, int.c 994F0/9957D, jmem.c 69F39, camera
  13AB6, disease 684E9/686DA, monster.c 6243B/622EB/62FBE, quests.c+
  4CB5D, qmisc 3081B, note.c's table routines (the notebook, unreached).
- linkframe's 6530C still calls 4A82A by address (gen_linkframe stubs
  it; running it for real there needs TEXT.RSC opened in that session).
- invwin's call of 30F39 is still by address (items-screens territory).
