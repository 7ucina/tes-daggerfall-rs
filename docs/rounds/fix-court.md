# fix-court

The court's two optional fixes (docs/fixes.md), both in src/crime.rs,
both re-run on the original first (`harness/confirm_fixes.py FALL.EXE
plea sentence`), tested in tests/fixes_court.rs.

## PleaSkillByValue (bit 4)

- **Original** (2118B, step 8): the plea's skill is practised by its value,
  `3D01C(value, 1)`, which adds a use at player + 9Fh + 6 * value.
  `confirm_fixes.py plea` (Etiquette 40): "slot 8 item pointer 01002000 ->
  01002001 (should stay 01002000); Etiquette uses +9Fh+6: 0 (should be 1)".
- **Change**: `court_step` step 8 practises skill 1 (Etiquette) or 2
  (Streetwise), the number, when the fix is on; the value still goes into
  the persuasion chance as before.
- **Test**: off, the port gives the original's (01002001, 0); on, (01002000,
  1). The case is confirm_fixes.py's, with the in-session check its stub
  answered (mode 15h).
- **Risk**: none beyond Etiquette and Streetwise levelling a little faster
  from pleas; nothing else is written.

## SentenceRepSign (bit 5)

- **Original** (20C87): `base - rep * mult` below 0, `base + rep * mult`
  otherwise, so a good legal reputation costs as much as a bad one.
  `confirm_fixes.py sentence` (crime 4: base 1000, multiplier 6, clamp
  10..1500; rand() held at 0): "rep -50: 96 days | rep 0: 75 days | rep 50:
  96 days".
- **Change**: the sentence's arithmetic is now `crime::sentence(m, c)`
  (base, reputation, clamp: the same steps, factored out of `open_case`
  for the test; crime.txt's vectors still pass), and with the fix on it is
  `base - rep * mult` for both signs.
- **Test**: days with every coin tails (3 a 40-gold chunk): off [96, 75, 96]
  as the original, on [96, 75, 51]. The clamp still bounds it: reputation
  +100 gives 1000 - 600 = 400 (30 days), -100 gives 1600 held at 1500; off,
  +100 is held at 1500 like -100. Every crime record's result stays within
  its minimum (and its maximum where the maximum isn't below it - crimes
  9 and 10 have 0).
- **Risk**: the clamp's minimum is the only floor: with low minima (crime 4
  is 10) a well-liked character's sentences get short. That is the
  formula's evident intent, not a new rule.
