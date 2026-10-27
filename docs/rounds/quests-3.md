# Round: quests-3 (STATUS round 5: text and quests, the remainder)

## Ported

| Routine | Where | What |
|---|---|---|
| talk.c 15CF9 15BCA 15E1E 15E58 15E88 15EB8 15EE8 16192 161C1 | `talkscreen::button` | the talk screen's own buttons: pages, categories, tones (with 19067's reaction), the log's arrows; gen_talkscreen runs them for real |
| talk.c 15F4E 17348 1625D | Engine routes | the end, a click on the list, ask (converse.rs) |
| parse.c 49D0C 49D3E 49D70 49DA2 | `text::handler` | %12m %12f %36m %36f |
| parse.c 49DD4 49EAF 49F68 (+4A07F, CE3E3) | `text::handler` | %1hn %2hn %3hn, the heroes' names (TEXT.RSC's book titles) |
| parse.c 49E25..49FF3 | `text::handler` | %1g1..%3g3, the heroes' pronouns |
| quests.c 4BCFA | `quests::load_starts`, `qcom::load_starts` | a new game's start quests ("_*.qbn": _BRISIEN, _TUTOR__) |
| maplogic.c 880F8 | `area::map_location` | the location a map item reveals (Engine route; its quirks kept: a roll of 0 takes only a flagged first entry, none free reads location [196A28]) |
| text.c 3F181 | `msgbox::put_up_record` | 3F09F's box only put up; Engine route under a feed |

Vectors: gen_text gains a block of the digit codes (3300 cases), gen_textnames
the heroes' names and fields, gen_boxopen a 3F181 block (750), gen_qinit the
start quests and 880F8 on the region's real table (831).

The Engine runs 4BCFA after the world is up, only on the intro path
(`Creation::intro`): the original runs it as the intro's last step;
the other new games skip the intro, and running it there would move
the random stream the scenario tests (engine_move, engine_routes,
engine_screens) are tuned to.

## Mutation checks

Caught: text.rs's digit codes (after gen_text's digit block got its own
numbers and genders, gen_textnames a planted player name and the
pronouns), msgbox `put_up_record` (4/4), quests `load_starts` (3/3),
area `map_location` (flags planted per case; 4 of 5). Missed and left:
area's memset of the frame (1E3D3 rewrites all 14h bytes), talk.c's
15E1E choice of row 1 (always 1 already there) and the log's > 64h
boundary; the %3hn seed (49F68 reading [190CD8] instead of [190CDC]
passes textnames - not understood; the code matches the disassembly).

## tools/regen_key.py

The key now hashes the src/*.txt lists a generator names (text_ported.txt,
text_session.txt): before, changing text_ported.txt left the text vectors
cached. Every generator that reads such a list gets a new key: the gate's
regen of them is expected byte-identical.

## Left

- quests.c 4CB5D (a person's own quest offer): ported in 52f22ff, taken
  back out: gen_building/click/tavern reach it but don't see its result
  (the file picked into [1961F5]), so its mutants went uncaught. It needs
  a generator that digests [1961F5] and plants faction kinds 4 / 197h.

- talk.c 161FA / 16228 (the news arrows): ported, then left with the
  table's stubs: no vector reaches the news ([1965B4]).
- custom.c 5559C (saving the custom class: 6CE0D, A0B42, 9DEA7) - not
  ported: no booted generator covers custom.c's file side.
- inpstr.c 8C2D7 (the text editor), text.c+ 405EB, parse.c 4A8B6 / 4AA47.
- The inline annotations (talk.c 16B5A 164AB 164CD, parse.c 4A1A2, quests.c
  4C874 4C8CF) are STATUS round 1's.
