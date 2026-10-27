# Round: quests-5 (the %sp divergence, quests-4's sweeps, the editor stream)

## The divergence behind %sp

With %sp in gen_text the reshuffled stream has case 826 "l%mpw%hpr%t"
(quests-4 counted it as 831) faulting in the original and not in the port.
First differing step: %mpw's item has bit 800h at +2Ah, so 48663 reads its
powers' text from TEXT.RSC (4A6B5 -> 3D412). That reads the directory on
[195D6C], a handle gen_text's session never opened:

- the original's lseek (A006E) is an int 21h, and gen_text had no DOS:
  unicorn faulted there, while the port's clib gave DOS error 6 and went on;
- with DOS attached (only the standard handles, as `Machine::new`), the
  original fails the reads, finds no record and allocates its message
  (A00AF). gen_text's image is unbooted - extender kind [1893D6] = 0 - and
  B3525 then grows the heap through DOS (B836B: int 21h EDh / 4Ah), not
  DPMI; the original stops there. The port's heap grew by DPMI regardless.

Fixes: gen_text attaches `dos.Dos` (no file opened); `heap::grow` is now
B3525's dispatch - DOS/4G (1, flavour 0) or kind 9 grow by DPMI (B3476,
`grow_dpmi`, unchanged), any other kind checks [18D9E4], [1893A8] and the
size like B3553 and then stops (`bound_stop`: the DOS block resize isn't
modelled). `boot` now writes the extender kind first, where the start-up
does (9E041), since its own mallocs come before boot_table is applied.
826 now matches.

%sp stays wired: `TextHooks::spell_name` (handler 37856), gen_text runs
37856 for real with 8C566 / 3EC2A logged and the box answering QSTR,
`ByCall` routes it to the Engine (spellmaker::name_entry returns the box's
EAX). gen_text also writes 3D412's stale directory-size word
(` | dstale:W`, captured at 3D43A) for the test's `dir_stale`.

## Vectors

- gen_text: DOS attached; %sp ported (text_ported.txt); dstale field.
- gen_smallbits: a fifth stream (300 cases): 4AA47 on a written holiday
  list (region bytes 17CA8E, days 17CA24, the FFh end or not), regions
  FFFFFFFFh / 1FFh / FFh / 100h / random: the compare is the whole region
  + 1 against the byte (FFFFFFFFh meets a 0 byte).
- gen_typing: a third editor stream (100 cases, seed + 2000): 3-24
  characters / backspaces / deletes, 83 of 100 ending on enter, and half
  with the memory checker's noting byte 188AAD set (` mc M` in the head,
  ` mc D` digest of 188AB0..188AC0 at the end): A0AD9's size lands in
  188ABA, which only escape's put-back overwrites. The first 500 lines are
  unchanged.

## Mutation checks

- custom::save_class vs copyline: 4/4 caught.
- arrive::people_range vs smallbits: 3/3 caught.
- calendar::holiday_name vs smallbits: 1 of 2 missed before (`region & 0xFF`:
  the shipped list starts with its end, so the region never mattered);
  2/2 caught with the fifth stream.
- textfield::editor vs typing: 1 of 11 missed before (A0AD9's size 0xA0
  at line 38h: only noted, in 188ABA, with 188AAD = 1); 11/11 caught with
  the third stream.
- text.rs 49F68 ('h' cases) and the %sp arm vs text, textnames: 4/4
  caught.
- heap::grow's dispatch vs text, boot: the DPMI fallback in place of the
  stop is caught (case 826); `ext != 0` for the DOS/4G test survives -
  equivalent on every image the generators run (kinds 0 and 1 only; the
  Phar Lap kinds 2..8 and the flavour byte never occur).

## Checked

67 tests (the unbooted generators' tests, the booted text / typing /
frame / boot / heap ones) pass with the heap change.
