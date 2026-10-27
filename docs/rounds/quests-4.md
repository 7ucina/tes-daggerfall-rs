# Round: quests-4 (text and quests: the leftovers of quests-3)

## Ported

| Routine | Where | What |
|---|---|---|
| quests.c 4CB5D | `building::offer` | a person's own quest offer: its faction (type 4, not 197h) rolls an 'R' file, else 'A'/'K' unless [1789FA] is 3, into [1961F5]; `person_body` runs it; Engine route |
| talk.c 161FA 16228 | `talkscreen::button` | the log's first-line arrows (buttons 10h / 11h) on [1965B4] against [1965A8] - 12h (signed) |
| spells.c 37856 | `spellmaker::name_entry` | now returns the box 3EC2A's EAX (what %sp would give); enginelast.rs answers 37856 with it |
| custom.c 5559C | `custom::save_class` | the class's 4Ah bytes at [195BEC] written to the file named at 195C94 (6CE0D, A0B42, 9DEA7) on the DOS model; Engine route (gen_creation now runs it for real) |
| inpstr.c 8C2D7 | `textfield::editor` | the editor's own loop (the town map's and automap's find): the box cleared (144D00), the cursor on the BIOS clock's bit 5, the text, the frame's end, then 8C6E9; Engine route under a feed only |
| arrive.c 405EB | `arrive::people_range` | [1996F0]: 1 outside an area, else C1Ch (was inline in 3FC4B) |
| parse.c 4A8B6 | `text::no_building` | the building stub: always 0 (was inline in %brd/%dnc) |
| parse.c 4AA47 | `calendar::holiday_name` | the holiday's name (17CAC3 by 4A8DB) (was inline in %nh) |

## %3hn (quests-3's unexplained survivor)

49F68 is unreachable from text: its entry in the '3' code table is named
"1hn" (the original's slip; the bytes before the handler pointer at the
table's 3rd-letter array read `1hn\0\0`), so "%3hn" matches nothing and
writes nothing. Changing the handler couldn't fail any template. Fix:
gen_textnames' 'h' cases call the heroes' handlers (49DD4, 49EAF, 49F68)
directly, the test through `text::code_handler`.

## Vectors

- gen_quests: a third stream (300 cases, seed + 2000): 4CB5D over the real
  quest-file listing with planted faction kinds 4 / 197h, [1789FA] and the
  player's level; [1961F5] lies in the digested image.
- gen_talkscreen: the arrows run for real; an aimed block clicks buttons
  10h / 11h with [1965B4] at [1965A8] - 12h's edges.
- gen_textnames: the 'h' cases.
- gen_smallbits: a fourth stream for 405EB, 4A8B6, 4AA47.
- gen_copyline: a 'saveclass' stream for 5559C (name empty or not, the
  block past the top of memory, a hard-disk path that won't open, a file
  planted).
- gen_typing: an 'editor' stream for 8C2D7 (CD31A plants each frame's key;
  none left: escape).

Also: clib::write in binary mode latches a fault for a buffer past the
top of memory (the original faults there; the port's slice panicked).

## Mutation checks

- talkscreen.rs news arrows: 6/6 caught.
- building::offer: 9/10 caught; the miss (the id's sign extension) was an
  equivalent mutant - 192EE sign-extends the id itself - and the cast is
  gone.
- Not run (turn limit): custom::save_class, textfield::editor,
  arrive::people_range, calendar::holiday_name, text 49F68 via the 'h'
  cases. Mutant lists were drafted (m_custom, m_editor, m_small, m_cal,
  m_text in the round's scratchpad) but not run.

## Left

- %sp in text.rs: wired once (a TextHooks::spell_name hook, gen_text
  logging 8C566 / 3EC2A and answering the box), then taken out. Adding
  'sp' to gen_text's codes reshuffles its random stream, and the new
  stream turns up a mismatch that has nothing to do with %sp: case 831
  "l%mpw%hpr%t" faults in the original in handler 48663 and not in the
  port. That needs looking into first; then re-add the hook (the Engine's
  `Defaults` answering by address 37856, whose route already returns the
  box's EAX).
- The editor stream's results are mostly escape (99 of 100 "ok 0"); enter
  with digits is rare.
