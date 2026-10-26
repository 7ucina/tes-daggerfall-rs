# chargen: character creation's class questionnaire

Scope asked: character creation end to end (race map, gender, the class
questionnaire, class list, custom class, name, face, stats, skills,
reflexes, summary), pixel-exact screens, routed in the Engine.

## Done: the class questionnaire (question.c), pixel-exact

`src/question.rs` ports question.c bit-exact:

- 51026 the questionnaire: the screen cleared, CHGN00I0.IMG (its palette
  x4), the two scrolls SCRL00I0/SCRL01I0.GFX, ten questions each until an
  answer, the scroll rolled by clicks on its ends or the arrow keys, an
  answer counted towards its question's kind (18520B, at most 10), its
  sound and film, the kind's palette entry tinted; the class from
  CLASSES.DAT offered (3B0B4) and, taken, CLASSnn.CFG loaded into
  [195BEC]; -1 refused.
- 51490 a question drawn (rand % 40 + 1 until not yet asked), record 9000
  of TEXT.RSC (3D412) searched for "{n.", its lines (up to FCh) laid out
  into [195C44] at x 14h a line apart, "x)" noting answer x's line.
- 516FD / 5175B the scroll rolled and drawn, the text's window drawn.
- CD126 a GFX frame drawn (row table, coded rows through C8017).
- 5183B / 51991 the answer under the keys (a, b, c) or a fresh click
  strictly inside an answer's rows.
- 51A5A CLASSES.DAT's lookup by the three counts (no match: the fatal box
  "Invalid answer combination").
- CE46D / CE49E the copy-until and append-byte helpers.

Hooks (`QuestionHooks`): the file loads (6CB53: for real in the test and
the Engine), the flips to A0000h, the mouse, the cursor, the palette
(CD367 / CD33A / 4FF2E), the screen clear, sound, the films (pflc.c
51B3E, not ported), the yes/no box 3B0B4, 4FF57.

Finding: CD126's `loop` counts CX only (the callers' ECX high half is
0017h, from the checked memcpy's file argument; a 32-bit count would run
0x170030 rows) - checked on the emulator, the port counts 16 bits.

### Test

`harness/gen_question.py` / `tests/question.rs`: 900 cases on a booted
machine, the real fonts, TEXT.RSC, the scrolls and CLASSES.DAT /
CHGN00I0.IMG / CLASSnn.CFG through the DOS model (6CB53 runs for real;
its name is put after "ARENA2\" first, a register change, as the game's
own directory is ARENA2). Kinds: page (51490), roll (516FD), chosen
(5183B), class (51A5A), run (51026 with a scripted mouse and keys; the
script running out is a 'stop', the screen waiting for ever). Compared:
every hook call, the result and value, the whole screen, DGROUP, the work
area, the heap, the class record, the scrolls, the text's colour
(12B500..) and the flags at 147960. The generator's output is
byte-identical under LEAKCHECK=1.

Results: 282 page, 186 roll (15 faults), 182+ chosen (aimed at the
answers' edges and the last band's end), 89 class (14 fatal boxes), 161
run (84 through to the class, 77 stopped where the script runs out).

### Mutants (src/question.rs)

65 applied in three sweeps. The first pass missed 14; real gaps closed
in the generator: the text's colour [12B508] was never set (text drawn
in colour 0 on a cleared screen: invisible, so the text's place and its
start went unchecked), the 4FF57 keys were the wrong scan codes, no
click was held across two frames, the last band's end was never in the
window. 10 survive, all equivalent or out of reach:

- 51991's four edges (`top >= s+30h`, `bot <= s`, `top < s`,
  `bot > s+30h` against their non-strict forms): at each tie the band is
  empty (y0 = y1) or the edge value is the same either way.
- `frames != 1` vs `> 1`: no GFX has 0 frames (the original divides by
  zero there).
- the checked memset's line B3h: the site note is overwritten by the next
  checked call before anything reads it.
- `kept != 0`: the 64000-byte block is always allocated here.
- the counts' `< 10`: ten questions, counts cleared first - a kind can't
  pass 10.
- 51026's first clear of [147964] bit 0: cleared again before every page.

src/enginequiz.rs: 7 mutants, the key mapping, the keys let go, the
class taken and the file loads caught (tests/engine_quiz.rs checks each
answer counted towards its question's kind); a key-release step that
nothing could observe was dropped from the port (5183B reads the keys
as held).

## The Engine

`Creation::quiz` (`src/enginequiz.rs`): the questionnaire answered by a
script (1 a, 2 b, 3 c; each the answer's key held for a frame) or
the front end's `Feed` when one is set; the class it picks replaces
`Creation::class`. Screens drawn by the port, the palette kept in
`Defaults::dac`, the films by address. dagger-view: `--quiz abcab...`.
`tests/engine_quiz.rs`: scripted answers reach the start with the class
record a CLASSnn.CFG and the attributes from it, ten answers counted,
the same answers the same game, other answers another class, answers
running out stop creation.

## Not done (next rounds)

- intro.c's new-game driver (3A3CE, ~3K): the race map (tamriel/map100),
  gender (3B0B4), the class list (7D3CA/7D5D9), the questionnaire's call,
  the custom class (52DC3), 245EF, 9063D, the intro films (3AF3F). The
  Engine's creation still sequences the ported pieces itself.
- generate.c 9063D (1533) and its screens: the name entry 53A89 with
  90C3A's frame, the face picker 9117A, the attribute screen 91247, the
  skills 914C8/9169B/91817, the reflexes, the summary, the button loop
  90FA1 (tables 18801C), 90E79. custom.rs ports the rules (roll, points);
  the screens are not ported.
- 3B0B4 (the yes/no text box) and pflc.c's film player (51B3E, 51CF9,
  51DCF, 5209D, 522B7, 523C1).
- custom.c's driver 52DC3 (hooked) and 53494 / 537B6.
