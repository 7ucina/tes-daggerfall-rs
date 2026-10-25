# Daggerfall port: coverage audit 1 (2026-10-22, master after magic-item merge)

Total: 432 of 3056 game functions ported, 73749 of 673012 bytes (11%).
Module attribution below is by re/modules.txt start addresses extended to
the next module (approximate: modules were named by the "x.c" strings
their asserts cite, and two are known misnomers: generate.c = custom-class
screens, char.c = paper doll). "clib/runtime" = 9DC00 and up.

## 1. Per module (by size, largest first)

| module | start | fns ported/total | bytes ported/total | what's left |
|---|---|---|---|---|
| clib/runtime | 9DC00+ | 69/743 | 7356/99071 (7%) | stdio (fopen/fscanf ~30 KB closure), float printf/scanf, x87 helpers, DPMI/int386, memchk reporting; much is unreachable or debug |
| inven.c | 092349 | 14/101 | 3320/28791 | equip dispatcher 95F82, repair scheduling 9830F (floats), item lists/UI, inventory screen |
| talk.c | 014AE8 | 24/97 | 2828/27230 | dialogue: topic picking, NPC reactions/disposition, greeting texts (rules part worth porting) |
| parse.c | 04633F | 137/257 | 9433/18238 | remaining %codes (kg, rn, q1..q12b via 4A044, 494E1, 4A231, 4A56A, 4A0C0 …) |
| click.c | 0744FD | 0/71 | 0/16381 | world-click handling: activate doors/NPCs/items/containers (logic mixed with input) |
| equip.c | 05DE74 | 16/46 | 6087/16037 | equip slot mapping, paper-doll picture choice, books |
| text.c | 03D412 | 0/44 | 0/15422 | message boxes 3F09F/3EC2A (presentation; the #1 hook) |
| guilds.c | 06DC35 | 16/48 | 3098/15093 | 6DC35 dispatcher (6159 B), training, guild services screens |
| support.c | 07CB4F | 1/86 | 60/14162 | gold/wealth 7F1E3/7F2A8/7F349/7F558/7F57B, message line 7CBA1, misc helpers |
| qcom.c | 029958 | 0/20 | 0/13234 | quest script interpreter (QBN commands) |
| spells.c | 037014 | 2/60 | 736/13073 | spell catalogue, spellbook management, effect setup |
| custom.c | 052DC3 | 0/63 | 0/12527 | custom class creation screens (rules: advantages/disadvantages cost) |
| loadsave.c | 079A6E | 0/39 | 0/12503 | save/load (SAVETREE, SAVEVARS…) |
| automap.c | 026904 | 0/62 | 0/12353 | automap (presentation) |
| travel.c | 09AC43 | 8/51 | 2278/12140 | travel map UI (presentation) |
| itemmakr.c | 055F0F | 10/47 | 2062/12038 | item-maker screens |
| maplogic.c | 086314 | 0/39 | 0/11992 | location/map logic: dungeon/town selection, discovery |
| disease.c | 065937 | 10/28 | 4755/11660 | vampirism 66352 + helpers (round running) |
| colstuff.c | 0219B8 | 0/17 | 0/11319 | collision / movement (engine state) |
| qinit.c | 031B8A | 0/17 | 0/11029 | quest loading/initialisation (QRC/QBN files) |
| intrface.c | 0802B2 | 0/39 | 0/9489 | HUD/interface |
| runspell.c | 05A91A | 3/28 | 1078/9405 | casting, add-effect 5AAE4, effect application per frame |
| faction.c | 01B69D | 4/50 | 492/9296 | FACTION.TXT parser, rumours (rules ported live before 1B69D) |
| init.c | 04ECAE | 0/29 | 0/9080 | game start-up after main(): data loading |
| args.c | 0827C3 | 0/12 | 0/8885 | Z.CFG loader (needs stdio fopen/fscanf) |
| sheet.c | 03B1F3 | 5/36 | 1687/8735 | character sheet (presentation) + advancement bits |
| spfx.c | 0892BB | 3/64 | 690/8689 | spell visual effects (mostly presentation) |
| monster.c | 0622EB | 0/30 | 0/8268 | monster AI/state |
| qkey.c | 02CE9E | 4/9 | 4184/7712 | (combat blow lives here: 2D62F) |
| generate.c | 09063D | 0/30 | 0/7409 | custom-class screens (misnamed) |
| weapons.c | 072916 | 0/14 | 0/7138 | swing animation, target picking |
| note.c, options.c, objlib.c | | 0 | ~20 KB | notes/journal, options screen, object helpers (objlib remainder) |
| damage.c | 02ECBE | 4/29 | 998/6256 | damage apply 2E914 (hook ×2), death 2ECBE, strike enchantments 2E2CF |
| bank.c, potions.c, rest.c, career.c, disk.c, archive.c, object.c | | 35–57% | | remaining are screens/drawing |
| sky.c, kludge.c, tamriel.c | | ≤10% | | time passing 4AC01 (big hook), sky drawing |
| quests.c, qmisc.c | 04BCFA, 03053E | 0 | 11 KB | quest runtime helpers |
| maploads.c, moninit.c, profile.c | | 0 | 16 KB | map/monster loading, profiling |
| names.c 97%, crime.c 86% | | | | done except text-record codes / prison 217E7 |

## 2. Standing hooks (unported callees named in `pub trait …Hooks`)

56 distinct. Ranked by how many ported modules call them:

| addr | callers | size | what |
|---|---|---|---|
| 3F09F | 6 (bank, character, crime, inventory, rest, trade) | 226 | message box by text id (text.c) — presentation |
| 7CBA1 | 4 (character, combat, disease, spell) | 197 | message line (support.c) — presentation |
| 3EC2A | 3 (bank, potion, rest) | 458 | notice box — presentation |
| 69938 | 3 (character, combat, potion) | 84 | play sound — presentation |
| 6CB53 | 3 (character, crime, rest) | 310 | disk.c load helper (image/file) |
| 7F2A8 | 3 (crime, trade, travel) | 62 | can afford (gold + letters) — RULE |
| 4AB2F→4AC01 | 2 (crime, travel) (+rest's own) | 1218 | time passing: the minute/hour tick — RULE, central |
| 2E914 | 2 (combat, disease) | 714 | apply damage to a creature — RULE, central |
| 7F1E3 | 2 (bank, trade) | 197 | take gold — RULE |
| 7F349 / 7F558 / 7F57B | crime / bank | 75/35/94 | wealth, can carry — RULE |
| 66352 | disease | 1242 | become vampire (round running) |
| 2CE9E | text | 1937 | quest symbol lookup — quest system |
| 58E15 | disease | 1994 | paper doll (char.c) — presentation |
| 5AAE4, 5AFD5, 8A4E4 | damage, inventory | 258/283/108 | add/start/end spell effect — runspell core |
| 2E2CF, 2FC03, 2ECBE, 2F369 | combat, rest, damage | 653/354/878/145 | strike enchantments, special attack, death, black-out |
| 96F95, 4BBD8 | inventory | 364/107 | item breaks, equipped event |
| 4AC01-adjacent: 40C87, 7DF35, 1F5FD, 1F525 | rest | | rest helpers (tavern room checks, encounter) |
| 876AD, 9A744, 191DA, 217E7 … | crime | | crime leftovers (prison serving clears VGA) |
| 1CF3E | faction | 469 | rumour writer (uses write — now ported) |
| 50069 | archive | 439 | error message |
| 20057, 2001F | travel | 50/56 | terrain at a map pixel (needs world map data) |
| 97101, 1C713, 972C7 | character | | inventory add, misc |

The rule blockers worth porting soon: money (7F1E3/7F2A8/7F349/7F558/7F57B),
time passing 4AC01, damage apply 2E914 (+ death 2ECBE), and runspell's
effect start/add/end (5AAE4/5AFD5/8A4E4). The rest are presentation.

## 3. Ranked queue of next rounds

1. **money (S)** — support.c 7F1E3 take gold, 7F2A8 can afford, 7F349
   wealth, 7F558, 7F57B can carry (+ gold weight). Unhooks bank, trade,
   crime, travel. Prereq: object.rs (letters of credit are items).
2. **time passing (M)** — tamriel.c 4AB2F/4AC01 (1218 B): minute/hour/day
   ticks: calls disease daily tick, rest recovery, clock split, store
   restocking/loan due checks. Unhooks crime, travel, rest; it is the
   spine of the per-frame state. Prereq: calendar, disease, rest (done).
3. **damage and death (M)** — damage.c 2E914 apply damage, 2ECBE death /
   corpse (878 B), 2F369 black-out, 2E2CF strike enchantments, 2FC03
   special attack. Unhooks combat (blow), disease, rest. Prereq: object.
4. **spell effects runtime (L)** — runspell.c 5AAE4 add effect, 5AFD5
   start, 8A4E4 end, per-tick effect application (5A91A..5CA87 rest).
   Unhooks damage/inventory/potions; prereq: spell.rs, object.rs.
5. **save/load (L)** — loadsave.c 79A6E..7C432: write the game state
   (SAVETREE.DAT object tree, SAVEVARS, faction data) through the ported
   write(); verify by running the original's save writer in the emulator
   from the same state — no save file needed — then load it back.
   Prereq: object.rs, faction.rs, clib write. Gives a test save at last.
6. **quest core (L)** — qinit.c 31B8A (loading QRC/QBN from ARENA2 via
   disk/archive), qcom.c 29958 (the QBN command interpreter), quests.c
   4BCFA, qmisc.c 3053E; 2CE9E symbol lookup (unhooks text). Split into
   two rounds: load+symbols, then the interpreter's commands.
7. **stdio + args.c (M)** — fopen A3093, fscanf A31A6 (only the paths
   %s/%d actually taken), fclose; then args.c 827C3 Z.CFG loader. Lets
   tests use the real config state instead of setting it by hand; also
   xxdef.c. Prereq: clib, heap.
8. **dialogue rules (M)** — talk.c 14AE8..1889E: NPC disposition/reaction
   rolls, topic choice, "where is" answers, rumour picking. Prereq: text,
   faction, names.
9. **world clicks / activation (M)** — click.c 744FD..76952: activating
   doors, locks (lockpick roll 13438/1345E found by the archive round),
   containers, NPCs, items; split rules from input. Prereq: object.
10. **monsters (M)** — moninit.c 78566 (monster creation from MONSTER.BSA
    records via archive), monster.c 622EB state/levels. Prereq: archive,
    object, itemgen (loot).
11. **map logic (M)** — maplogic.c 86314, maploads.c 1DAED: location
    selection, discovery, dungeon/town loading tables from MAPS.BSA.
    Prereq: archive, travel. Feeds travel's terrain hooks 20057/2001F.
12. **float printf + x87 helpers (S/M)** — the float formatter behind
    18D8C0 (AAEAD 1462 B) so sprintf's %f/%e/%g stop returning None
    (trade.c shop text, repair 9830F). Prereq: printf.

Also small: guild 6DC35 dispatcher rule parts; custom.c class-creation
cost rules (advantage/disadvantage points); remaining %codes (kg, rn,
q-lists after quest core).

## 4. Presentation to leave for later

- XnGine (C0000..161568, assembly): 3D renderer, fonts, palettes, VGA,
  shaders, set/world loaders' rendering side.
- text.c message boxes (3F09F/3EC2A), support.c message line 7CBA1,
  intrface.c HUD, automap.c, sheet.c screens, travel map UI (9B2E2..9C860),
  pflc.c/intro.c (FLC movies), spfx.c (spell visuals), icons.c, picklist.c,
  pickbook.c, options.c, note.c/logbook.c screens, char.c paper doll
  (58E15), weapons.c swing animation, sound.c (69938).
- Prison serving 217E7 clears the VGA page at A0000h (over our flat
  layout's C library code): needs the presentation layer modelled first.

# Audit 2 (master 62b0605)

# Coverage audit 2 (master 62b0605)

tools/coverage.py: **590 of 3056 game functions, 121534 of 673012 bytes (18%)**.
Audit 1 (docs/ROUNDS.md) queue: all 12 rounds done or partly done.

Module attribution below uses re/modules.txt ranges (a function belongs to
the last module whose string-citing range starts before it); `clib` =
9DA00..BB27F, `xngine` = object 2. Names can mislead (e.g. generate.c is
custom-class screens, qkey.c holds the quest symbol lookup, parse.c the
text expander).

## 1. Coverage per module (ported fns / total, bytes, %)

Mostly done (>= 50% of bytes):
- qkey.c 7/9 97%, names.c 6/7 97%, crime.c 7/8 86%, region.c 8/10 78%,
  archive.c 7/10 74%, rumor.c 4/5 71%, disease.c 17/28 63%, parse.c
  139/257 55%, object.c 29/54 53%, disk.c 9/16 53%, moninit.c 8/14 52%,
  qcom.c 6/20 51%, loadsave.c 13/39 51%.

Partly done (15-49%):
- damage.c 12/29 47%, career.c 4/19 42%, tamriel.c 6/24 40%, bank.c
  19/30 39%, equip.c 16/46 37%, potions.c 7/18 37%, jmem.c 4/12 35%,
  rest.c 5/8 34%, runspell.c 8/28 32%, faction.c 11/50 28%, qmisc.c 13/25
  27%, spfx.c 10/64 27%, song.c 23%, guilds.c 17/48 21%, travel.c 8/33
  19%, sheet.c 5/36 19%, talk.c 29/97 18%, args.c 1/12 17%, itemmakr.c
  10/47 17%, maploads.c 4/20 16%, click.c 13/71 15%.

Barely touched (<15%) but large:
- clib 91/761 10% (99 KB; mostly float/x87, stdio paths not taken, the
  memory checker's reporting, DOS/BIOS wrappers)
- inven.c 14/101 11% (29 KB), support.c 10/86 7% (14 KB), spells.c 2/60
  5% (13 KB: spellbook/spellmaker UI + rules), maplogic.c 2/39 3% (12 KB:
  entering areas), sky.c 1/16 4%, kludge.c 1/28 0%, tavern.c 3/24 8%,
  book.c 2/22 14%, color.c 1/8.

Untouched (0%), game state or rules:
- qinit.c 17 fns 11.0 KB (quest loader), monster.c 30 fns 8.3 KB
  (spawn/encounter tables, monster state), custom.c 63 fns 12.5 KB (class
  creation), generate.c 30 fns 7.4 KB (custom-class screens), quests.c 28
  fns 5.4 KB (quest events/triggers), objlib.c 24 fns 6.3 KB, objcode.c
  12 fns 3.8 KB, init.c 29 fns 9.1 KB (game init), main.c 9 fns 4.8 KB,
  weapons.c 14 fns 7.1 KB (swing/targeting), mplace.c 11 fns 3.9 KB
  (placing things in the world), links.c 13 fns 3.2 KB, people.c 6 fns,
  profile.c 20 fns 5.0 KB, steal.c, trade.c (float shop text), daedra.c
  1 fn 1.8 KB (daedra summoning), engsupp.c 13 fns 3.0 KB, question.c.

Untouched, presentation (see §4): automap, intrface, colstuff, options,
icons, pflc, intro, note, logbook, pickbook, picklist, sound, keys,
inpstr, fs2df, sosez, camera, text.c (text windows), xngine.

Module docs' own "not ported" notes (selected): float sprintf (18D8C0);
4A6B5 text records (behind %n, building names, %it); quest loader 332F7
and per-resource initialisers 31B8A/32A05/32EC8; potion mixing 8EEBC;
equip dispatcher 95F82; repair scheduling 9830F (x87); guild dispatcher
6DC35, spell purchase UI; becoming-vampire relocation calls; rest screen
7193D and attribute restore 71518; most of 7A983 (post-load fix-ups) and
the save orchestrator (6D873 mkdir, 6CEFC copy, 7AEF5); 1335E archive
write-back; maplogic.c area entering 86314; creature creation 78566;
talk.c conversation proper 14AE8 / answer table 1625D; unported %codes
kg, rn and region-faction codes (191DA/19234), pqp/sp, q1..q12b (4A044).

## 2. Hooks still standing (unported routines named in hook traits)

95 unported routines are named across the hook traits (plus the generic
TimeHooks::call and QcomHooks::call, which route ~25 more by address:
time's 19676/4B7E3/4B66E/6770E/67550/34F3F/4B9A1/4BAE2/4BA0F/70A8E/
26565/8B3EA/2C5ED; qcom's 2C5ED, 310E1, 97101, 306FE...).

Ranked by number of traits naming them:

| routine | traits | what | kind |
|---|---|---|---|
| 3F09F | 9 | message box by text id | presentation |
| 69938 | 6 | play sound | presentation |
| 7CBA1 | 5 | message-line print | presentation |
| 3EC2A | 4 | notice popup | presentation |
| 876AD | 3 | move/relocate into a location (area change) | state (world) |
| 191DA | 3 | region's faction by type (tree search 19234) | **state** |
| 97101 | 3(+qcom) | give item to player: id, stacking, container slot | **state** |
| 50069 | 3 | error box | presentation |
| 4BBD8 | 3 | quest event trigger (quests.c) | **state** |
| 7DF35 | 2 | building record of an object | **state** |
| 40C87 | 2 | guards dispatched / alert level | **state** |
| 20057 | 2 | terrain (ported in map.rs; save hook not rewired) | wiring |
| 2F490 | 2 | spawn effect/projectile object (+XnGine picture) | mixed |
| 96F95 | 2 | item breaks (message + 97101) | **state** |
| 59973 | 2 | char.c paper doll picture | presentation |
| 4A044 | 1 | quest lists (q1..q12b) | state |
| 14AE8 / 1625D / 16AA3 / 17DE3 | 1 | conversation proper | UI+state |
| 5B9DF (+CAE0E table), 5C1CA, 5C6A2, 5C897, 89035, 89757 | 1 | spell effect appliers at cast | **state** |
| 1C713, 972C7 | 1 | career/item helpers | state |
| 8523E | 1 | ship model | presentation |
| 6CA5C, 6C9E2 | 1 | amount input, yes/no | presentation |
| 74ECA, 751DB, 74C81, 7653C, 7425E, 1374D | 1 | entering/door/switch/steal flows | UI+state |
| 922F6 | 1 | inventory window open | UI |
| 1CF3E | 1 | rumour writer (needs write, now ported) | state |
| 86314, 1DF7F, 1DC12, 1335E, C2D81 | 1 | area leave, region load, discovery save, archive write, XnGine location id | state |
| 342E3 | 1 | building keeper NPC | state |
| 144D00, 1F5FD, 1F525 | 1 | rest screen / XnGine | presentation |
| 641CD, 64337, 64467, 2BC80, 2BCCF, C2FF5 | 1 | links save/load, before/after save, camera | state |

Blockers for game state (ranked): 97101 give-item (+96F95), 191DA region
faction, 4BBD8 quest events, the effect appliers (5B9DF family), 876AD
relocation, 40C87 guards, 7DF35 building record, the weekly/daily world
updates behind TimeHooks (19676 5.6 KB, 4B7E3, 4B66E, 6770E, 67550).

## 3. Ranked queue of next rounds

1. **give item & item breaks (S/M)** — 97101 give item (98F1D, 8EB88 ids,
   stacking into the container table 1959D8/18822C), 96F95 break. Unhooks
   character, click, disease, qcom, damage, inventory. Prereq: object,
   inventory. Pure state.
2. **region factions & politics (M)** — 191DA + 19234 tree search, then
   the time events 4B7E3 (region ruler/legal change rolls) and 4B66E
   (pardon decay); unhooks crime, damage, disease, the rn/region text
   codes, time. Prereq: faction, map, time.
3. **world weekly update (L)** — 19676 (5597 B, called by pass_time every
   7/38 days: faction power, alliances, wars?). Split: read and outline
   first, port its rule core. Prereq: faction (#2).
4. **creatures (L)** — 78566 creature creation (career tables, level
   scaling; pictures as hooks) and monster.c 622EB..63FCF spawn/encounter
   tables (which monsters by dungeon kind/region/level). Prereq: monster,
   archive, map.
5. **quest loader (L)** — qinit 332F7 + 31B8A places (from map tables),
   32A05 people (names, factions), 32EC8 items/foes (itemgen, monster).
   Prereq: map, names, monster (#4), quest. Then quest data is real.
6. **quest events (M)** — quests.c 4BCFA..4C787: 4BBD8 event trigger,
   quest slot lifetime, 4A044 quest lists (q1..q12b codes); unhooks
   click, damage, inventory, talk. Prereq: quest, qcom.
7. **spell effect appliers (M)** — 5B9DF via XnGine's table CAE0E, and
   5C1CA, 5C6A2, 5C897, 89035, 89757: per-type effects at cast (heal,
   damage, fortify, drain, transfer, soul trap, light, ...). Completes
   effect.rs. Prereq: effect, damage. DONE: 5B9DF and the 33h appliers
   (88CF5..8A4BD, with 89035/89757 serving the ticks too, 89408, 5BC5B)
   in effect.rs `apply`; 5C1CA missile, 5C6A2 area and 5C897 picture stay
   hooks (3D/presentation), as do the pick lists the create-item and
   dispel appliers put up; the picks (88C0E, 891E6) are ported.
8. **load/save orchestration (M)** — rest of 7A983 (post-load fix-ups),
   the save orchestrator (6D873 mkdir, 6CEFC copy, 7AEF5), 1335E record
   write-back, 1DC12 discovery save, links 64337/64467. A full save →
   load of the game state then runs end to end. Prereq: save, map.
   DONE (save::save_game 7A638, save::load_game 7A983 with its fix-ups,
   tests/saveload.rs end to end). Still hooks: the quest data swizzle
   2BC80/2BD1E and 2BCCF/2C0A8 (needs well-formed quest blocks), the
   links 641CD/64337/64467, area leave 86D37, monster pictures 78C79,
   the automap load 28F56, and XnGine/sound/progress.
9. **lycanthropy/vampire schedule & guards (S/M)** — 6770E, 67550 (moon
   and feeding events), 40C87 guard dispatch, 7DF35 building record.
   Prereq: disease, time, crime.
10. **equipping & potions (M)** — 95F82 equip dispatcher (group/kind →
    slot, two-handed), 922F6 inventory open state, 8EEBC potion mixing.
    Prereq: inventory, potion, object.
11. **custom class creation (M)** — custom.c rule parts: advantage/
    disadvantage point costs, skill/attribute allotment, reputation
    modifiers, the class record built; generate.c screens as hooks.
    Prereq: character.
12. **float formatting & x87 (M)** — the float formatter behind 18D8C0
    (AAEAD 1462 B) so sprintf's %f/%e/%g complete; then repair
    scheduling 9830F and trade.c's shop text. Prereq: printf.

Also worth a round each later: talk.c conversation proper (14AE8/1625D:
greeting by disposition band, topic tables), guild dispatcher 6DC35's
rule parts, daedra summoning daedra.c 202C5 (1.8 KB, rules + dates),
mplace.c placing things, weapons.c swing/targeting (733AD), init.c /
main.c per-frame state (1025B main loop body: 810 B of calls).

## 4. Presentation left

Roughly 183 KB of the 673 KB (27%) is presentation, best left for a
renderer/UI phase:
- XnGine (object 2): 358 functions, 81 KB — drawing, 3D, textures,
  palette, input, timers (assembly).
- UI modules at 0%: text.c 15.4 KB (text windows), automap 12.4 KB,
  colstuff 11.3 KB, intrface 9.5 KB, note 6.9 KB, options 6.6 KB, sound
  4.9 KB, fs2df 4.8 KB, pflc 4.3 KB, icons 4.2 KB, pickbook 4.0 KB,
  intro 3.8 KB, picklist 3.6 KB, keys 3.3 KB, logbook 3.1 KB, sosez 2.0
  KB, inpstr 2.0 KB, camera 0.5 KB (~102 KB).
- Plus UI parts of partly ported modules (talk, click, spells, sheet,
  inven, guilds, bank screens).
Game-state code left: roughly 673 − 183 − 122 (ported) ≈ 370 KB, of which
the clib's untaken paths are ~85 KB.

# Coverage audit 3 (master df02ef1)

tools/coverage.py: **848 of 3056 game functions, 184302 of 673012 bytes
(27%)**. (coverage.py now counts every routine a doc comment opens with -
`2BC80 (`save`) / 2BCCF:`, `57E76 / 57EDB:` - and only on a doc comment's
first line, so a callee that happens to begin a prose line is not counted:
846 before, +6 second routines, -4 such callees: 972C7, 614FB, 6A654,
135D00.) Audit 2's queue is done: give item, politics, world update,
creatures, quest loader, quest events, spell appliers, load/save end to
end, lycanthropy/guards, equip + potion mixing, custom class, plus the
fatal-box convention and TEXT.RSC.

Left: 489 KB of the 673 KB game object = **234 KB in game-state modules**
(much of it interleaved with UI and the 3D world) + **167 KB presentation
modules** + **87 KB clib** (float/x87, untaken stdio paths, DOS/BIOS,
checker reporting); XnGine's 81 KB (object 2) comes on top.

## 1. Remaining per module (bytes left, largest first)

Game state (G), mixed (M: rules interleaved with UI/3D), presentation (P).

| module | ported fns | bytes ported/total | left | kind | what is left |
|---|---|---|---|---|---|
| inven.c | 18/101 | 6232/28791 | 22.6 K | M | use item 94FA8 (potions, books, soul gems, spell items), take/drop 949AA, recipe use 954DD, list building 934F6, window 92ED8; small state: 972C7 give equipped, 94E25/94F31 equipment effects off/on |
| talk.c | 34/97 | 11332/27230 | 15.9 K | M | conversation proper: entry 14AE8, topic answers 15176, symbol answers 1839C/174C3, 18BDC, 16AA3/17DE3 |
| click.c | 13/71 | 2521/16381 | 13.9 K | M | enter-building dispatch 751DB (bank, guild 6DC35, tavern), house search 7461D, building flows 74C81/74ECA; 77B9E music by place (P) |
| support.c | 12/86 | 1457/14162 | 12.7 K | M | object placing 7D819, copy 7FA4B, many small helpers; message line/boxes (P) |
| text.c | 7/44 | 2881/15422 | 12.5 K | P | text windows, message boxes 3F09F/3EC2A/3EDF4 |
| spells.c | 2/60 | 736/13073 | 12.3 K | M | spellbook/spellmaker 37014, 38911 (UI), spell records |
| guilds.c | 17/48 | 3201/15093 | 11.9 K | M | dispatcher 6DC35 (6.2 KB: services, training, ranks), 7110F, 70887 |
| colstuff.c | 0/17 | 0/11319 | 11.3 K | P (engine) | collision/movement 2294E, 2257C (corpse pile placement) |
| automap.c | 9/62 | 1317/12353 | 11.0 K | P | |
| itemmakr.c | 11/47 | 2165/12038 | 9.9 K | P | item-maker screens (point rules ported) |
| maplogic.c | 11/39 | 2339/11992 | 9.7 K | M | area load 86794, relocate 876AD, leave 86D37, 86F50, 86397, 8795D |
| intrface.c | 0/39 | 0/9489 | 9.5 K | P | HUD |
| travel.c | 8/33 | 2278/11737 | 9.5 K | P | travel map UI |
| equip.c | 17/46 | 6895/16037 | 9.1 K | M | 615E0 (creature equipment/AI set-up), 5EE0C |
| init.c | 2/29 | 543/9080 | 8.5 K | M | new game 4F5F3, data loading 4ED36 (23 XnGine calls), 5069B |
| monster.c | 3/30 | 482/8268 | 7.8 K | M | AI: 6243B/63B47 attacks (2E914), 63846, 63512, 63FCF |
| args.c | 1/12 | 1587/8885 | 7.3 K | P | 830C7 debug/cheat keys (28 XnGine calls) |
| weapons.c | 0/14 | 0/7138 | 7.1 K | M | player attack 733AD (2D62F blow, skill use), bows 72E85, 7425E |
| sheet.c, note.c, options.c | | | 20.6 K | P | |
| generate.c, custom.c | 36/93 | 8245/19936 | 11.7 K | P | class screens (rules ported) |
| objlib.c | 0/24 | 0/6279 | 6.3 K | M | 84A7C (objects by building kind), 85407, 86149 |
| runspell.c | 10/28 | 3253/9405 | 6.2 K | M | creature cast 5BCDE, missile 5C1CA, area 5C6A2, 5CB47; 5A9F8, 5B828 (state, small) |
| faction.c | 15/50 | 3163/9296 | 6.1 K | G | rumour writer 1CF3E, 1D2F0, 1D1A1, 1C314, 1C713 |
| parse.c | 184/257 | 12381/18238 | 5.9 K | G | %kg 4A3EC and the codes listed in text.rs's doc |
| kludge.c | 1/28 | 34/5692 | 5.7 K | G | 4504D (test characters / starting kit from class*.cfg) |
| sky.c | 1/16 | 275/5801 | 5.5 K | P | |
| main.c | 0/9 | 0/4753 | 4.8 K | M | main loop 1025B, per-frame player 10585, 10B11 |
| maploads.c | 5/20 | 1213/5588 | 4.4 K | G | 1E928, 1EC32, area index 1E3D3, 1E34D |
| mplace.c | 0/11 | 0/3902 | 3.9 K | M | placing things 25BDD, 26081, 2599F |
| qmisc.c | 14/25 | 1833/5708 | 3.9 K | G | 310E1 (quest object make), 3053E, 30A6E, 31658, 319B6 |
| bank, potions, rest, quests, career, loadsave, links, disease, object, qcom, damage | | | 2.3-3.7 K each | M | mostly screens; state bits: disease 680DD/67D4F (vampire sun/feeding damage), qcom 2B5EF/2C5ED, quests 4C075 offer, 4CFA7, damage 2F490 spawn effect object, rest 7193D (rest loop) |
| daedra.c | 0/1 | 0/1838 | 1.8 K | G | daedra summoning 202C5 (days, costs, quest pick) |
| people.c, tavern.c, steal.c, trade.c | 3/40 | 321/6752 | 6.4 K | G | people 41455.., tavern rooms 1F525/1F5FD, steal 1374D, trade text |
| other P at 0%: sound, fs2df, pflc, icons, pickbook, intro, picklist, char.c, keys, question, logbook, sosez, inpstr, camera, color, book, int, profile, engsupp, objcode | | | ~55 K | P | |

## 2. Hooks still standing

114 unported routines are named in hook traits (plus those routed by
address through TimeHooks/QcomHooks/Loader `call`). By number of modules
whose traits name them:

| routine | traits | what | kind |
|---|---|---|---|
| 3F09F | 11 | message box by text id | P |
| 69938 | 6 | sound | P |
| 3EC2A | 5 | notice box | P |
| 3EDF4, 7DE23 | 3 | quest message window | P |
| 7D3CA | 3 | pick list | P |
| 728D2 | 3 | weapon pictures | P |
| 876AD | 3 | relocate into a location | M (maplogic) |
| 2F490 | 2 | spawn an effect object (+3D picture) | M |
| 77960 | 2 | place a creature in the 3D world | M |
| 86397 | 2 | area buffers reset | G (small) |
| 94E25 / 94F31 | 2 | equipment effects off / on (94F31 = a 95F82 loop) | G (small) |
| 972C7 | 2 | give an item equipped | G (small) |
| 4F3F6, 59973, 7D62B | 2 | screen refresh, paper doll, question box | P |
| 20057 | 2 | terrain (save, travel) | G (tiny) |
| 14AE8, 16AA3, 17DE3, 287BD | 1 | conversation, map marker | M |
| 1CF3E, 1D8AD, 1D113, 1D176 | 1 (+time call) | rumours | G |
| 1E3D3, 1E34D, 1DF7F | 1 | MAPS.BSA area records | G |
| 2257C, 40AFD, 40FC1, 4083A, 410D7 | 1 | corpse pile, guard AI bits | M |
| 5A9F8, 5B828, 342E3, 1C713 | 1 | spell item make, end effects by type, building keeper, background person | G (small) |
| 5C1CA, 5C6A2, 5C897, 2F3FA | 1 | missiles, area spells, pictures | P/3D |

The presentation hooks (3F09F, 69938, 3EC2A, 3EDF4, 7D3CA, 728D2, 59973,
4F3F6, 7D62B) are the long-lived ones: they stay hooks until a UI layer
exists.

## 3. Wiring round: hooks whose routine is already ported

Tests still stub these (checked in tests/*.rs); each becomes a call into
the port, with the routine's own hooks forwarded by an adapter, and the
vectors regenerated:

- time passing 4AB2F (`time.rs`): travel, rest, talk, crime
  `pass_time`, qcom's `call(4AB2F)`. Largest change: those generators
  then run the whole time tick, so their sessions need time's state.
- guards 40C87 (`guards.rs`): click `guards`, rest's guard calls.
- building record 7DF35 (qinit.rs): click, rest `building`.
- crime 7DDC9 (damage.rs): click `crime`; talk's and trade's 7DDC9
  hooks are documented as a question/remark - check they are the same
  routine before wiring.
- magic items 60430/6077F/5F75B (magicitem.rs): itemgen/effect
  `magic_item`/`artifact`/`book`, time's and qcom's `call`.
- give item 97101 (inventory.rs): click `give`, character, qcom.
- delete 8DA91/8DA4D (object.rs): bank, click, combat, crime, inventory.
- new object 8DCE3 / make item 5E540: character, inventory, bank.
- disease::shapechange 67027: effect.rs `special` (type 5Ch).
- 676A4 (disease.rs) in time.rs: needs time to be re-entrant (a curse
  taking hold passes time again) - port the re-entry, or leave it.
- 4C274 (quests.rs), 1FFF1 (map.rs), 5A72F (effect.rs), 72360 (rest.rs)
  in time.rs's own `call`: time's adapter can route them to the ports.
- membership/items 70308/702A0 (guild.rs): travel, faction, crime, rest.
- skill use 3D01C (character.rs), poison 65A8C (disease.rs): combat.
- 4A044 (text.rs): talk `word`.
Size S/M: no new porting, but many generators change (mostly by losing
stub lines). Run it alone (it touches most test files).

Done in the wiring round: 3D01C (combat), 70308/702A0 (faction, travel,
crime, rest), 7DDC9 (damage::question in click, talk, trade - it is the
yes/no question, not a crime routine), 67027 (effect's special spell),
time passing in rest (4AC01) and crime (4AB2F) with time's callees
stubbed from harness/timestubs.py. Still standing, and why:
- 97101, 8DA91/8DA4D, 8DCE3/5E540, 65A8C: the click, bank, combat,
  character, inventory and blow generators build objects in plain
  buffers, not in the jmem pool; these need pool-backed worlds.
- 40C87, 7DF35 in click/rest: guards need the creature set-up (78566)
  and 7DF35 the world's building list; both answer scripted today.
- 60430/6077F/5F75B: itemgen/effect/qcom stub them as item makers whose
  own callees (5E540, the pool) the generators don't provide.
- 4A044 in talk: needs TEXT.RSC opened in gen_talk and the expander's
  hooks (quest symbols) behind it. (Wired by the conversation round.)
- 4AB2F in talk, travel, qcom: talk passes the player's word +28h
  (up to 32767 minutes) and travel whole journeys, about a dozen logged
  stub calls a minute - too slow for their case counts; qcom not tried.
- time's own call(4C274/1FFF1/5A72F/72360): routing them to the ports
  changes gen_time's stubs; rest's test routes 72360 to rest.rs.

*Wiring round 2* (gen_time now a pool world, GENS time:$G):
- time.rs runs 1FFF1 (map::climate_kind; its value is unobservable -
  3522C only reads an unused byte with it), 70A8E (blessing_ends; gen_time
  gives the player real pool blessings ending near the clock) and the
  world update's rumours 1CF3E/1D113/1D176/1D8AD (rumour.rs on the
  session's RUMOR.DAT; 15% of cases aimed at a full update, the files
  digested). rest and crime pass time without the game's files: their
  rumours stay stubs (TimeHooks::real_rumours false).
  FactionHooks::rumour returns Option now (a faulting rumour stops the
  world update, as in the original), and rumour::write stops after a
  faulting player-ties walk.
- qcom's 30854 hands quest items over through inventory::give_item_checked
  (97101, guarded); 3077F's deletions run guarded.
- spellbook 5AE5F runs 67027 (disease::shapechange) for spell 5Ch, its
  callees through ScheduleHooks (BookHooks' supertrait).
Still standing: 5AE5F's 4BC43 (needs QcomHooks) and 5ABE6 (EffectHooks)
in gen_spellbook/gen_invuse; time's 4C274, 5A72F (EffectHooks per
minute) and 72360 (rest's fatigue: its passing out passes time again
and can kill - the death hook set) and 676A4 (re-entrant); 8DA91 in
crime (time budget); qinit's 87F76/1E3D3/86397 (gen_qinit steers its
places through them); the area callers in disease/crime/save (no
MAPS.BSA or pool world in their generators); the magic items
60430/6077F/5F75B (reached through ItemHooks in time and qcom, whose
generators make no items of those groups).

## 4. Ranked queue

1. **wiring (S/M)** - §3. Prereq: none. Run alone.
2. **small state hooks (S)** - 972C7 give equipped, 94E25/94F31 (a loop
   over the ported 95F82), 86397, 1C713, 342E3, 5A9F8 spell item, 5B828
   end effects by type, 20057's save hook, 1E3D3/1E34D/1DF7F area
   records. Replaces the multi-trait state hooks of §2 in one go.
   Done: 5B828 (effect::reveal, in the blow), 1C713 (faction::add_person,
   in career), 972C7 (inventory::give_arrows, in effect's create item),
   94E25/94DB4/94F31 (inventory::equipment_off/on, in disease's cures and
   skill bonuses, effect's cure and qcom; CurseHooks::equip_call carries
   their unported callees). Still standing: 972C7 in career (its 8DA91
   would free OBJ, not a pool block); 86397 (disease passes a stack record
   only 1E34D's hook fills; qinit's area at 1970C8 holds the area loader
   hook's fake pointers); 342E3, 5A9F8, 20057, 1E3D3/1E34D; and the
   pool-backed generator worlds that 97101/8DA91/8DCE3 in click, bank,
   character and inventory need.
   *Pool-world round*: harness/poolworld.py (and tests/common's
   PoolWorld) give generators a booted session with the object system
   started, restored per case, the player and its containers made by
   8DCE3. On it: bank (8DCE3/5E540 for letters of credit, 8DA91 cashing
   them), inventory (8DCE3 for a held spell's object), equip (8DA4D
   deleting gold), click (97101 picking up, 8DA91 the held spell),
   career (8DCE3/5E540/972C7/97101 for starting items, 8DCE3 for the
   background people; 972C7's ArrowHooks folded into real calls). Still
   standing: 8DA91 in crime (gen_crime is at its 60 s budget with time
   passing; a per-case restore would add about 30 s), 8DA4D/65A8C in
   combat's blow, 97101 in qcom, and the magic items 60430/6077F/5F75B.
3. **conversation (L)** - talk.c 14AE8 entry, 15176 topic answers,
   1839C/174C3 symbol answers (2CE9E ported), 18BDC, 16AA3/17DE3; NPC
   disposition, where-is answers, rumour pick. Pictures/windows hooks.
   Prereq: talk, text, faction, quest. Replaces talk's 4 hooks.
   *Done in part (src/converse.rs)*: 14AE8 with 19067, 18ACE/18BDC,
   17E5B/174C3/1822D, 18339, the log 17055/1710E/16B91/16CF2/16DA8/
   17021, 1652C/165C3 and 15F4E; talk's `converse` and `word` hooks are
   gone. Left: 15176 (the topic page redraw - mostly presentation),
   1839C/1889E (the "any news" list), 17179/17B98 (the topic list
   lines), 18172, the answer table 1625D, 16AA3/17DE3 (still hooks).
4. **inventory actions (M/L)** - inven.c 94FA8 use item (drink, read,
   cast from item, soul gems), 949AA take/drop/transfer, 954DD recipes
   in hand, 934F6 list building (the state part). Prereq: inventory,
   potion, effect, item. Screens as hooks.
   *Done (src/invuse.rs)*: use 94FA8 (light 5E722, drink 9038D, quest
   item 98B91), take 949AA (the map 98C7E, gold 7F185/7F51B, 98F1D,
   CE44C's slot search inline), what-is-it 954DD (recipe text 993CB),
   45A1D (make_carried / make_equipped; creature.rs's 2% extra now calls
   it - `CreatureHooks::treasure_quest` is gone). 954DD is not "recipes
   in hand": it is the item's description. No caller hooked 94FA8/949AA/
   954DD (their callers are the inventory screen, unported). Left: 934F6
   is presentation (blits the item's picture and draws its overlays; the
   only state is a +79h bump it undoes), the screen's own loop and 92BF7;
   casting 5A91A, 5AE5F, 2E914 in the use path, the painting 5F5E7 and
   a book's title 75172 stay hooks.
5. **rumours & faction leftovers (S/M)** - 1CF3E rumour writer (write()
   ported), RUMOR.DAT 1D8AD/1D113/1D176/1DA2D, 1C314, 1D1A1, 1D2F0.
   Replaces time's routed rumour calls. Prereq: faction, time.
6. **area enter/leave (L)** - maplogic.c 876AD relocate, 86794 area
   load (blocks via archive; the 3D build as hooks), 86D37 leave, 86F50,
   8795D; maploads 1E928/1EC32. Replaces 876AD in crime/disease/save.
   Prereq: map, archive, links, quests. Split: the state part (which
   location, objects/people made, quest relink) first.
   DONE (src/area.rs, src/enter.rs; tests/area.rs on the real MAPS.BSA,
   tests/enter.rs on pool worlds): areas 1DFCD, 1E0C6, 1E1F1, 1E34D,
   1E3D3, 1E502 (1DF7F counted with 1DD39), 86397, 8795D, 87D71, 87E68
   (shared with qinit), 87F76; leaving 86D37 (with 8EB52, 8EAF1/8EAA7,
   92280, 4105A, 279B9, 64301), 86314, 866B4, 876AD, the door check
   86F50 and its lock 135E6. Hooks that stand: 7FA4B (support.c: the
   area's state kept on leaving), 86794 (loading a dungeon: mostly
   XnGine and blocks), 87281 (a building's front door), 86B0B, 88732,
   88A68, 28C72, XnGine C2D81/C2FF5/14B45B; 1E928/1EC32 build a town's
   blocks from BLOCKS.BSA (3D world: left as engine). 7461D/74024 (house
   entering, the activate dispatcher) not started. Not wired: qinit's
   87F76/1E3D3/86397 hooks (gen_qinit scripts its locations to steer the
   place matching), disease's 1E34D/86397 and crime/disease/save's 876AD
   and save's 86D37 (their generators have no MAPS.BSA, pool world or
   86D37's hook set; each is a generator move first).
7. **guild services (M/L)** - 6DC35 dispatcher's rule parts (training
   cost/limits, promotions, services by rank: identify, buy spells,
   daedra summoning 202C5), 7110F, 70887. Prereq: guild, spell.
   DONE (src/guildsvc.rs): 6DC35 whole (by guild number 70EC0 and the
   person's service word; picture table 710AE), standing/joining and
   promotion 6D91A, guild item 7141A, 6F55F/70715/6F673/705B0 wrappers,
   guild quest 70DFD, donating 70D48, curing 70755, blessing
   70887/70B9C/70A8E/70AFA, temple healing 71518/71475, 71331, the Mages
   Guild's spell list 6FDBE, daedra summoning 202C5. No skill training
   is reached from 6DC35 (its services are identify 61398, recharge
   5F401, the shop 5F1BD, the potion maker 8F246, the spellmaker 36F69,
   the item maker 55E35, the spell shop 6F59F, item windows 922F6 and
   7567B; 3C9C1 shows the help texts). Left as hooks: the hall's menu
   7110F (input loop), the spell
   shop's screen 6F59F/6F73A/6F7B5/6F92F/6FAD4 (its buy 6F9EF is ported
   in trade.rs), 6FD03.. (help texts), and the callees above; 70A8E's
   caller is not wired (who calls it is not looked at).
8. **spellbook & spellmaker (M)** - spells.c 37014 (buying, the
   spellmaker's record and cost via 3A0C0), deleting/sorting the book;
   38911 is UI. Prereq: spell.
   DONE (src/spellmaker.rs, src/spellbook.rs): all of spells.c but 36F18
   and the name entry 37856 (hooks: drawing, 8C566 input); the book's
   frame 4193C, 42380, ready spell 5AE5F. Left: the book's button
   handlers (table 17B6D0: 420AF, 420CE, 420F0, 422B1, 422EE, 42337 -
   likely its deleting/sorting, not looked at), its opening/closing
   417C8/41D27 and list building 41672/41E7D; 5AE5F's callees stay
   hooks (67027, 4BC43, 5ABE6 are ported - a wiring round can connect
   them); 5A91A (another ready path).
9. **creature AI state (L)** - monster.c 6243B/63B47 attacks (2E914
   ported), 63846, 63512, 63FCF; equip.c 615E0 set-up; mplace 25BDD.
   Movement/collision (colstuff) stays engine: hook it. Prereq:
   creature, damage, combat.
   DONE (src/ai.rs, tests/ai.rs): the frame 61E9B, foes 61CBC, deciding
   615E0, closing in 63512 (63846, 63FCF, 63ED8, 6379A), 62700/62855,
   62229, 6310D/633BC, 6328F, 631DD/631AA, 629F8/62B0A/62C15/62CB6
   (6299F, 5C9BF, 8EA20), casting 62D57, 62EBE, the knock back 2F824,
   gravity 80CF9, falling 63B47, mplace's settling 2682B, XnGine's polar
   CE6E2; guards.rs's off_view is now attack::turn. Hooks: C808D, 2257C,
   23C72, 9A915, 69938 and the ported 733AD, 73DF9, 5B107, 2E914 (their
   hook sets are not on AiHooks - a wiring round can bring them in).
   622EB/6243B (a wandering walk) have no caller.
   Left: mplace 25BDD/26081/2599F (placing things in blocks: 3D),
   colstuff 2257C. 61E9B's caller is main.c 1025B (round 12).
10. **player attack (M)** - weapons.c 733AD (melee: target pick -> 2D62F
    blow -> damage), 72E85 bows (arrows), 7425E; steal 1374D. Input and
    swing animation as hooks. Prereq: combat, damage, creature.
    DONE (src/attack.rs, tests/attack.rs): 733AD, 72E85, 72AC7, 72C23,
    7425E (+99922, 13A00/13981, 138E4), 1374D, 97488, 73980, 73DF9,
    73F5D, 63DDC, 40BCD, 41409, 72851, 62EF7 (and XnGine C7FD9/C7FF4);
    combat's 65A8C/8DA4D now run (gen_blow on a pool world). Left:
    73B3E (an arrow's flight step: collision 219B8), 73ADF, 72916/728D2/
    73EDB (weapon pictures), 74024 (the activate dispatcher), 7461D
    (entering a building through its door); click.rs's `steal` and
    `switch` hooks still stand (ClickHooks would need AttackHooks, which
    brings the blow's whole hook set); guards.rs's `off_view` (62EF7) can
    now be the ported `attack::turn`; 40C87, 41347, 401F1 stay hooks in
    attack.rs (the guards need the creature hook set).
11. **new game & start-up state (M/L)** - init.c 4F5F3 (new character
    into the world), 5069B, kludge.c 4504D (starting kit), career.c
    245EF biography; 4ED36's data loading only where it fills game
    tables. Prereq: character, custom, itemgen.
    DONE (src/newgame.rs, tests/newgame.rs; character::questionnaire,
    tests/story.rs): 5069B (the player's object tree), 4F47C (a fresh
    world), 50220 with 50344/80E34 (a new character's figures), 4F4B7
    (the start position), 50E3F (the world reset after a game ends);
    245EF with 2487C/248FE/249CE/24BD9/24C06 and XnGine CE7A7; the
    expander's %dam 47006 (4A231) and %enc 473F0. Corrections: 4F5F3 is
    the shutdown (it frees ~30 start-up buffers between engine calls),
    not the new character - left; kludge.c 4504D (the debug "Deathstroke
    Bunwun" kit) has no caller (44F85, its only one, is unreferenced) -
    left. The new character's flow is intro.c 3A3CE (screens: province,
    class, the questionnaire, then 9063D, 50220, 4F4B7); its own state
    is a few record clears. Left: 24AB1 (the click, a hook), the
    logbook pages 255B7/2576B/2581C/254E2/25539, 4ED36's data loading.
12. **main loop spine (M)** - main.c 1025B/10585/10B11: the per-frame
    order of the ported systems (time, effects, guards, AI hooks). With
    it the port runs the game's frame without a renderer: input and
    drawing as hooks. Prereq: most of the above.
    *Done (src/frame.rs):* 1025B, 10585, 10B11, 10EA6. One frame runs for
    real the guards' countdown, real time (time passing), the creatures,
    303F1, 70496, 8DD46, the weapon's frame (and the swing, blows,
    damage), breath and the view's state; `ByCall` routes the ported
    callees those reach (40C87, 733AD, 73DF9, 2E914, 6328F, 67270, CE6E2,
    62700, 7DF35, 86314) to the ports and everything else to one
    `FrameHooks::call`. Still hooks inside the frame: the spellmaker
    37014, the spellbook 4193C, the court 2118B and 4C242 (large hook
    sets; they act only while their screen is up), and ~55 unported
    systems. tests/frame.rs is the first test running many modules
    together: up to six frames in a row per world, comparing each
    frame's calls, DGROUP, the arena, XnGine's view block and the seed.
    Found: sprintf to a null buffer (archive.rs's not-found message with
    no [195C44]) is the memory checker's report into the fatal box in
    the original, None (a fault) in printf.rs - left, the frame's world
    has a message buffer. Not reached by the frame's world: guards'
    step_aside (no area people), guard creation past MONSTER.BSA (not
    open: the fatal box), breath's building record.

Also small: disease 680DD/67D4F (vampire sunlight/feeding damage), qcom
2B5EF/2C5ED, qmisc 310E1, quests 4C075 (the offer), rest 7193D's rule
loop, tavern rooms 1F525/1F5FD, people.c, %kg 4A3EC.

## 5. End state

Realistically portable by this method (differential, routine by routine,
with hooks): about **130-150 KB of the 234 KB** game-state remainder - the
rules inside inven/talk/click/guilds/spells/maplogic/monster/weapons,
the faction/rumour/quest leftovers, start-up and the main loop's order.
That brings the port to roughly 50% of the game object's bytes and
essentially all of its *rules*. The other ~90 KB of those modules is
interleaved with the 3D world (collision, movement, placement in blocks,
picking targets on screen) or with screens, and ports only together with
an engine.

What this method does not produce, and a playable port still needs:
- **a renderer**: XnGine (81 KB of assembly: 3D world, block geometry,
  textures, sprites, palette, fonts) and the 167 KB of presentation C
  (windows, HUD, automap, sheets, travel map, movies). Digests compare
  these poorly; they would be rewritten against the file formats (DFU
  documents them) rather than ported bit-exact.
- **input**: keys, mouse, the button tables of every screen.
- **sound and music**: HMI/XMI, sound effects.
- **the engine side of the world**: collision and movement (colstuff),
  creature movement, area streaming.

The end state is a bit-exact, tested *game-logic core* (rules, world
state, quests, saves) with hooks where the original draws, plays sound or
reads input - the part hardest to reproduce faithfully - onto which a new
renderer/input/audio layer is built.

# Coverage audit 4 (master cedc557)

tools/coverage.py: **1116 of 3056 game functions, 268003 of 673012 bytes
(40%)**, up from 848 / 184 KB at audit 3 (+268 functions, +84 KB). Audit
3's whole queue is merged: wiring 1-2, small hooks, conversation,
inventory actions, rumours, entering/leaving areas, guild services,
spellbook/spellmaker, creature AI, player attack, new game, main loop,
plus pool-backed generator worlds and the harness speed-up (all
generators under 60 s; regen_check 332 s). In flight: the remaining
expander codes (%hnt, %pqn, %pqp, %kg, 494E1.. - parse.c).

## 1. Remaining per module (bytes left, largest first)

G game state, M mixed (rules inside screens or the 3D world), P
presentation, E engine, C C runtime. Ranges are re/modules.txt's (by
assert strings), so a module also takes the unnamed code after it.

| module | fns | bytes ported/total | left | kind | what is left |
|---|---|---|---|---|---|
| xxdef.c | 53/458 | 6840/64552 | 56.4 K | C | the C library: x87 float, stdio write side, time/localtime, the checker's reporting (A375B, MEMCHECK.LOG), DOS/BIOS calls |
| travel.c (+) | 48/211 | 5689/31916 | 25.6 K | P | travel map screen; its rules are in travel.rs |
| inven.c | 30/101 | 10843/28791 | 17.5 K | M | the inventory window (92ED8, list building, 922F6 open state), drag and drop, 934F6 picture |
| click.c | 13/71 | 2521/16381 | 13.5 K | M | entering a building's service (751DB: bank, guild, tavern), 744FD/74589, house search 7461D, activate 74024, 74C81/74ECA, 1490D, 612A1 |
| xerftrc.c | 10/125 | 1790/14743 | 12.6 K | C/P | error/trace reporting, start-up messages |
| support.c | 14/86 | 1612/14162 | 12.3 K | M | area state kept on leaving 7FA4B, object placing 7D819, message line (P) |
| text.c | 9/44 | 3525/15422 | 11.6 K | P | windows, message boxes 3F09F/3EDF4/7DE23 |
| automap.c | 10/62 | 1404/12353 | 10.7 K | P | |
| colstuff.c | 1/17 | 978/11319 | 10.1 K | E | collision and movement 2257C, 2294E |
| itemmakr.c | 11/47 | 2165/12038 | 9.6 K | P | screens (rules ported) |
| intrface.c | 2/39 | 427/9489 | 8.8 K | P | HUD |
| args.c | 1/12 | 1587/8885 | 7.1 K | P | debug/cheat keys 830C7 |
| sheet.c, note.c, options.c | 5/109 | 1687/22240 | 20.1 K | P | |
| init.c | 8/29 | 2543/9080 | 6.4 K | M | data loading 4ED36 (XnGine), shutdown 4F5F3 |
| generate.c, custom.c | 38/93 | 8428/19936 | 11.2 K | P | class screens (rules ported) |
| objlib.c | 0/24 | 0/6279 | 6.1 K | M | objects by building kind 84A7C, 85407, 86149 |
| equip.c | 22/46 | 10355/16037 | 5.5 K | M | 5EE0C, item pictures |
| maplogic.c | 20/39 | 6371/11992 | 5.5 K | M | dungeon load 86794, front door 87281, 86B0B, 88732, 88A68 |
| parse.c | 189/257 | 12736/18238 | 5.4 K | G | expander codes (round in flight) |
| kludge.c | 2/28 | 242/5692 | 5.3 K | - | debug kits; 4504D has no caller |
| runspell.c | 14/28 | 4155/9405 | 5.1 K | M | creature cast 5BCDE, missiles 5C1CA, area 5C6A2, 5C897 |
| talk.c | 65/97 | 22464/27230 | 4.7 K | M | topic page redraw 15176 (P), 16AA3, 17DE3 |
| qmisc.c | 14/25 | 1833/5708 | 3.8 K | G | 310E1 (quest object make), 3053E, 30A6E, 31658, 319B6 |
| bank.c | 19/30 | 2392/6109 | 3.6 K | M | amount input 6CA5C, confirm 6C9E2 (P), 8523E |
| mplace.c | 1/11 | 217/3902 | 3.6 K | E | placing things in blocks 25BDD |
| qcom.c | 12/20 | 9882/13234 | 3.3 K | G | 2B5EF, 2C5ED |
| tavern.c | 3/24 | 321/3576 | 3.2 K | G | rooms and drinks 1F525/1F5FD |
| potions, damage, maploads, loadsave, quests, rest, links, disease | | | 2.5-2.9 K each | M | mostly screens; state: maploads 1E928/1EC32 (BLOCKS.BSA, E), quests 4C075 offer, damage 2F490 effect object, rest 7193D loop |
| guilds, spells, weapons, career, object, qinit, jmem, main, people, monster, trade, spfx | | | 1-2.2 K each | M | small leftovers listed in each round's status above |
| sound, profile, fs2df, pflc, icons, intro, objcode, char, keys, question, engsupp, logbook, book, sosez, inpstr, color, camera, int, sky | | | ~57 K | P | |

Of the 405 KB left: **~140 KB in G/M modules**, ~150 KB P, ~70 KB C
runtime (xxdef + xerftrc), ~14 KB engine (colstuff, mplace), plus
XnGine's 81 KB.

## 2. Hooks still standing

125 unported routines are named in hook traits (a script over `pub
trait` bodies; addresses in trait docs count). Most named:

| routine | traits | what | kind |
|---|---|---|---|
| 3F09F | 15 | message box by text id | P |
| 69938 | 11 | sound | P |
| 7CA1F, 12B136, 12DB50, 7CB4F, 7D3CA, 7D62B, 59973, 37856 | 2-4 | drawing, pictures, pick lists, question box, name entry | P |
| 3EDF4, 7DE23 | 4 | quest message window | P |
| 728D2 | 4 | weapon pictures | P |
| C808D, 23C72, 9A915, C2D81, C2FF5, CE70D | 1-3 | heading, line of sight, block lookup (XnGine) | E |
| 41347, 2F490, 77960 | 2-3 | creature/effect objects placed in 3D | M |
| 287BD, 64589, 87281, 13F4B | 2 | map marker, door/activate parts | M |
| 342E3, 20057 | 2 | building keeper, terrain | G (small) |
| 751DB, 744FD, 74589, 922F6, 1490D, 612A1 | 1 | click.c's building flows | M |
| 6CA5C, 6C9E2, 8523E | 1 | bank input/confirm | P |

## 3. Wireable now: ported routines still named in a hook trait

78 routines are ported yet still named in some trait. Some are trait
docs naming the port a method forwards to, so each needs a look; the
real candidates, by module:

- **40C87 guards**: click, rest, enter, talk, attack (needs the creature
  hook set on those traits, or the `ByCall` adapter frame.rs uses).
- **876AD enter**: crime, disease, save; **86397/1E34D** disease;
  **87F76/1E3D3/86397/78566** qinit (gen_qinit steers places through
  these: move it to the real area code with scripted MAPS.BSA picks).
- **4AB2F time passing**: talk, travel (too slow before the native stub
  hook; retry now), disease.
- **Magic items 60430/6077F/5F75B**: itemgen (needs a generator making
  those groups).
- **8DA91** crime; **1374D/7425E/8B48B** click (steal, switch);
  **5ABE6** click, spellbook; **4BC43/417C8** spellbook.
- **733AD/73DF9/5B107/2E914** ai; **2D62F/63512** frame (frame.rs routes
  some through `ByCall`; the trait entries are what is left).
- **63495, 96F95, 8A4E4, 5AFD5** in the damage/inventory break paths.
- **1CF3E/1D113/1D176/1D8AD** in rest's and crime's time passing (they
  run without the game files; `TimeHooks::real_rumours`).

## 4. Ranked queue

1. **Text codes (M, in flight)**: the remaining expander codes, so the
   tests stop skipping "U" cases (section 5).
2. **Wiring 3 (M)**: section 3, by value: guards in click/rest/enter/
   talk/attack, enter's 876AD in crime/disease/save, qinit on the real
   area code, time passing in talk/travel, click's steal/switch paths.
3. **C runtime: stdio's write side, time, the checker's report (M)**:
   fopen for writing A3093, fputs B6E16, fprintf B702B, fflush B700B,
   time B6E97, localtime B6FF9, and A375B/AB521/AAEAD (MEMCHECK.LOG). A
   null buffer to sprintf (archive's not-found message with [195C44]
   unset) logs and carries on in the original; the port gives None
   (printf.rs). Prerequisite for any faithful C-runtime error path.
4. **click.c's building flows (M/L)**: 751DB (bank, guild 6DC35, tavern
   by building kind), 744FD/74589, 74C81/74ECA, 7461D house search,
   74024 activate; puts guildsvc/bank/tavern behind one entry.
5. **Tavern and people (S)**: tavern.c 1F525/1F5FD (rooms, drinks,
   prices), people.c 41455.., trade.c's remaining text.
6. **Quest leftovers (S/M)**: qmisc 310E1/3053E/30A6E/31658/319B6, qcom
   2B5EF/2C5ED, quests 4C075 (the offer), 4CFA7.
7. **Objects by building and area state (M)**: objlib 84A7C/85407/86149,
   support 7FA4B (area state kept on leaving), maplogic 86794 (the dungeon
   load's state part), 87281, 86B0B, 88732, 88A68.
8. **Spells in the world (M)**: runspell 5BCDE (creature cast), the state
   parts of 5C1CA/5C6A2/5C897 (missile flight stays a hook), damage 2F490.
9. **Inventory window state (M)**: 922F6 open state, 92ED8 list
   building, drag/drop rules, 5EE0C.
10. **Rest loop and smaller M leftovers (S/M)**: rest 7193D, bank 8523E,
    talk 16AA3/17DE3, potions/loadsave/links remainders.

## 5. Tests that skip cases without comparing state

| test | skipped | why |
|---|---|---|
| talk | 98 of 3400 lines (U) | the case reaches an unported expander code; `unported += 1; continue` - nothing compared. Hid two converse mutants (15C18's 0Eh test, 1625D's 1F8Ch) |
| textrsc | 44 of 1000 (U); 30 hang | U as talk; a hang (a scan going round forever) compares the result only |
| story | 16 of 800 (U); 91 item-maker lines | U as talk; the item maker's 5DE74 box is not modelled, so those lines are not digested |
| rumour | 1 of 2000 (U) | as talk |
| qinit | 57 hang | a place fitting no location: the original draws forever; skipped |
| time | `unported` lines (none now) | a rumour text meeting a missing code |
| all tests | fault lines | by convention a fault compares the result only (the original stops mid-routine). Lines containing "fault", an upper bound: text 580, frame 377, time 234, career 217, qinit 125, moon 100, spellbook 83, creature 79, config 74, custom 68, effect 63, shelf 57, monster 55, textnames 52, story 51, rest 49 |

The U skips are the ones that hide behaviour: the case runs real code
before it reaches the missing code, and none of that is compared. Once
the text-codes round lands, a U line should be a test failure, not a
skip.

## 6. End state

Audit 3 put the portable game-state remainder at 130-150 KB of 234 KB,
i.e. a port of roughly 315-335 KB. Since then **84 KB** has been ported
(268 KB now), so about **55-65% of that estimate is done**. Of the ~140
KB still in G/M modules, an estimated **50-70 KB** is rules this method
can reach (the queue above); the rest is screens and the 3D world
interleaved with them. Kludge.c (5 KB) is dead code. The C runtime's ~70
KB matters only where game state passes through it (round 3).

The end state is unchanged: a bit-exact game-logic core with hooks where
the original draws, plays sound, reads input or moves things in 3D. The
main loop (frame.rs) now runs whole frames of that core against the
original; a playable port still needs a renderer, input, audio and the
collision/movement engine on top.

## 7. Wiring 3 status

Wired (each a mutation in the callee now fails the caller's test):

- **Time passing 4AB2F** in talk (the fee's journey), travel (a journey
  made; travel_time now returns Option) and disease (becoming a vampire,
  21 days): TalkHooks, TravelHooks and CurseHooks extend TimeHooks; the
  generators install timestubs and their lines carry the time log's
  digest (travel's also DGROUP below the start-up stack). Real time
  passing exposed a gen_travel bug: its nesting test read the wrong spec
  field, so the original's inventory was never nested while the test's
  was - unseen until time's walk of the player's first child.
- **Stealing 1374D and doors/switches 7425E** in click, through attack.rs
  on an adapter over ClickHooks (`attack_call` for 41347, 6328F, 401F1).

Still standing:

- **Guards 40C87** in click, rest, enter, talk, attack: sending guards
  with `now` set always makes them (40E9D: the pool and 78566 with
  MONSTER.BSA), which none of those generators' worlds has; time.rs's
  Callees adapter would serve once one does.
- **876AD** in crime/disease/save and **86397/1E34D** in disease: need
  gen_enter's world (pool, location table, building records).
- **qinit's 87F76/1E3D3/86397**: gen_qinit's scripted locations are what
  lets place matching succeed; real MAPS.BSA data needs aimed picks (a
  round of its own).
- **Magic items 60430/6077F/5F75B** in itemgen: gen_itemgen is an
  unbooted machine with no magic item table or book files.
- **Crime's 8DA91**: gen_crime is not on a pool world.
- **Spellbook 5AE5F's 4BC43/5ABE6**: need the QcomHooks/EffectHooks sets
  on BookHooks.

## 8. Round 4 status: click.c's building flows

Ported (src/building.rs): the shelf (1960D9h) - stock moved on entry
74AF2, the visit's list 76A32, put back 74C10, the books' titles 75172 and
pick 74ABA; entering shops 74C81 and other buildings 74ECA; the
person-click dispatcher 751DB (quest offers 4C274/4CD80 first, the
daedra's screen, the guild halls, then by building kind: banking and
selling menus, the repair screens, the palace) and plain talk 756C6; the
screens 758F0/767A6/75B7A; a door 7461D and the activate dispatcher 74024.
click.rs's 7499C enters through them and ClickHooks extends BuildingHooks
(the npc_click, person_click, enter_shop and enter hooks are gone; the
click test runs talking and entering for real).

Still by address (BuildingHooks::call): the guild halls' dispatcher
6DC35 (its own world, gen_guildsvc), talk's start 15674 (gen_talk), the
quest loader 4BDB7 (gen_qinit), filling a shelf by kind 5EE0C (equip.c,
660 bytes, unported), the book list menu 7D24F, 59B7B (reading a book),
the quest events 31843/2C406/4CB5D, loading a dungeon
86794, leaving 86D37, 287BD/87281/873DE (a house's front door), 926AD,
the picture loads 6CB53 and the activate dispatcher's targets (click.rs's
handlers, tested there; 75E7B, 7606C, 76503 unported).

## 9. Round 6 status: quest leftovers

Ported: qcom's clocks - 2C5ED (start: targets made objects by 2C96B,
length rolled, taken, or the travel time 2FF2C through travel.rs 9CEC4;
check: run out), 2C9C2 (run out: flag, restart, task) and 2C589 (start a
new quest's clocks); qmisc.c whole as src/qmisc.rs - 310E1 (a quest
object's world twin), 3053E (the hand-over when a quest ends), 30A6E (the
item icons), 31658 (the pickpocket's give), 319B6 (the move to a quest
place); quests.c 4CDE3 (the quest's reputation event) and the offer
4C075. Wired into qcom's handlers (types 4, 1Ah, 37h/3Fh, 4Ch, 53h, the
clock types), the quest loader (2C589, 4C075) and the relink (4C588's
310E1); every generator that stubbed them runs them for real.

Not done:
- qinit on the real area code (87F76/1E3D3/86397): gen_qinit's place
  matching rests on its scripted locations (LOCS, fill_area), and the
  test's 57 hang cases are places that fit no scripted location. Real
  MAPS.BSA areas need gen_area's session (MAPS.BSA open, the region
  tables by 1DD39) in gen_qinit and aimed region/location picks so the
  places still match - a round of its own.
- 4CFA7 (an armour/condition figure over the 27 equipment slots): its
  only caller is the outfitting 4D195, unported, so it would not be
  reached.
- 2B5EF (from main 10010): the quest debugger's overlay - keys, drawing
  the quest's tasks, clocks and timers on screen; presentation.
- Still by address in qmisc: the guild notes 70624 (705D9/705FD, the
  Mages Guild tutorial quests), the area view 1EE84/1F0C5, the region
  load 1DD39, entering 876AD and 86794 (gen_qcom has no MAPS.BSA), the
  outdoors test 8661C, the message box 7CBA1.

## 10. Round 5 status: taverns, people, trade text

Ported (src/tavern.rs): the tavern screen - opening 1EE84 (building kind
0Fh in 751DB is the tavern, not a palace; building.rs now opens it),
its frame 1EF2E (run by frame.rs's main loop), closing 1F0C5 and the four
buttons (179E24h: room 1F15D, back to talk 1F4FE through 756C6, food
1F3BC, leave); renting - the day count's price 1F1C2 (7 a day, a day less
over Heart's Day, free to a knight here 71331, else haggled through
trade.rs's 9784E/97A85/97B2A), paying 1F32D, rented 1F5FD, days left
1F653, extended 1F6BB, booked on a random bed 1F592, used 1F525; meals
1F3BC/1F40E (holiday prices 4A98C, fatigue to its most). The beds are
objcode.c's markers (src/objcode.rs): the visit 99D75, 9A022, 9A0A0,
9A139 (keeps the last marker from its pick on - kept) and the grid
square 9A915.

Wired: rest.c's 7269F runs 1F5FD/1F525 for real (RestHooks lost
room_rented/use_room); the main loop runs 1EF2E; 751DB opens the tavern.

Not ported, no caller: tavern.c's 1F6E2..1FBF5 (rented rooms' keys
stashed across areas), people.c's 41455, trade.c's haggling screen 684E9
(the only setter of screen mode 0Dh, so 685EC's body never runs).
Still by address: 9A0A0's other callers (42C94.., 46279, 6641F, 7748E..)
could now use objcode::nth.
qmisc's 1EE84/1F0C5 (called "the area view" in section 9) are the
tavern screen's open and close, now ported here: wireable.

## 11. Round 8 status: spells in the world

Ported (src/missile.rs): a creature's missile 5C1CA (5BCDE is the player's
held missile let go at the cursor, not a creature's cast), a frame of
flight 5C448, an area spell 5C6A2, a hit 5C856 (naming 5CA87/5CA28 into
the object's +76h, over its direction - kept; the name search runs on past
80h records while they are not in use), the casting picture 5C897/5C8CA,
the hit queue 7D774/7D7BA, damage.c's flash 2F490 and XnGine's CE70D.
Hooks: C2000/C2043, 23EC2, 219B8, 23C72, sounds, 2F72F, 135DE4, 7E31C,
CDB7A (MissileHooks; the tests' answers are harness/missilestubs.py and
tests/common's MissileAnswers).

Wired: effect.rs (5ABE6's picture and flash, 5B107's missiles, the area
spells and their queue - EffectHooks lost five hooks), frame.rs (5C8CA).
Still by address: building.rs's 74024 (5C6A2/7D7BA/5BCDE: gen_building's
held spell is a stand-in in its door buffer, not a pool object, so the
real launch would walk garbage), attack.rs's and damage.rs's 2F490 (a
person's or creature's hurt: their generators would need the missile
stubs), 7D819's flight branch (7D819 itself is unported), the rest of
runspell.c (5B206, 5B24C, 5B6AE, 5CB47, 5CE17, 5D151).

## 12. Round 7 status: area state and building objects

Ported (src/keep.rs): support.c's kept state - 7FA4B on leaving and 7F8AE
on coming back, with their visits 7FCBF, 7FD7E, 7FDEA, 7FEB9, 7FF73, 7FFE7
and the deferred deletions 7D723; automap.c's automap object 27515, the
marks 28F56 (visit 28ED1, 28E24, 28EAA), the dungeon's automap load 28C72
and the buffer 27947; the sky 88A68; a house's front door 87281 with 871FA
(door lock 7E3CD, closing time 4B4A2, welcome box 97C2E, shelf stock
14853/1490D/6103A, lights 99D0D); the area grids 7E5C2/7E74E, 88213 and
the shop keeper's way home 86A71. Coverage 1285 of 3056 functions.

Wired: enter.rs (86D37 keeps the area (7FA4B), 866B4 runs the sky, 876AD
the front door and the automap load), newgame.rs
(the dungeon start's 28C72; gen_newgame's 86794 stub now leaves [1789FA]
3 as the real load does, which had hidden 28C72's whole body), save.rs
(load_game's 28F56).

Mutations: keep.rs 110 of 113 caught on the final vectors. The three
misses are equivalent: the haze clamp `> 32h` vs `>= 32h` (32h is stored
back), and in 7E5C2 `x < lx` vs `x <= lx && x != 0` and lx starting at 100
instead of 10000 (only dx = -lx for a negative least x is kept, and
neither changes a negative least x). The wiring's aimed mutants: caught by
saveload and newgame, except 28F56's flag in newgame, unobservable there -
the marks come from the automap object's +847h, and a new game's automap
object is always freshly made, all marks zero (saveload and keep catch it).

Kept bugs: 28C72 clears 50000 bytes at [195C44], whose buffer is 2804h.

Left (still hooks): maplogic 86794 (the dungeon load's state part, 733
bytes), 86B0B (556; the only caller of 7F8AE, so keep::restore is ported
and tested but not yet called) and 88732 (400) in enter.rs; objlib's objects by
building kind 84A7C (994), 85407 (523), 86149 (459); building.rs's
dungeon door still calls 86794/28C72/87281 by address (BuildingHooks is
not EnterHooks, and gen_building's 86794 stub would need the dungeon flag
like gen_newgame's); frame.rs and attack.rs stub 7FA4B/87281/28C72.

## 13. Round 10 status: the rest loop and smaller leftovers

Ported:
- rest.rs: the rest screen's frame 7193D (choose, the hours typed, the
  count down or up until healed; each hour passes time 4AC01 and rests
  71606 for real) and the end of resting 7212B (the transformation
  movies, the skill tally 3CCA3 after 360 minutes); 8D800 (point in a
  rectangle). frame.rs runs 7193D for real now (gen_frame: some frames
  put the rest screen up with a click; 12B136 lets the button go on both
  sides; 71606's fatigue change 7242F runs for real).
- links.rs: 64228 (set-up for an area), 64589 (an object used: its
  records started), 654EA (a record readied), 658CA (turning models),
  65748 (direction), 657B2 (an object's movement).
- bank.rs: 8523E (a ship's model id); only 85163 (the 3D object load)
  stays a hook.
- talk.rs: the face picture 16AA3 (FACES.CIF / CHLD00I0.RCI).

Fixes found on the way: the skill tally's sprintf now keeps the memory
checker's call site (sheet.c 2A2h) as the original does; random::div0
gives 0 for i32::MIN / -1 (the divide-error handler skips an overflowing
idiv too); gen_talk sets the data paths 1917E4/191834 in most cases (the
booted session left them empty: no data file ever opened in talk).

Mutations: rest loop 82 of 86 (the misses: free lines A5h/C1h are
overwritten at once by the prompt's sprintf call site; the movie's last
two writes repeat values 7212B has just written, with the movie's
callees hooks; 8D800's corner swap - every rectangle 7193D passes is in
order); links 53 of 55 (the sixth turn model sits behind the fifth, both
0; the sign of the distance word is shifted out); bank 8523E 5/5; face
load 8/8.

Kept bugs: 64589 compares the object id's word sign-extended with the
record's unsigned word (ids from 8000h never match). Not modelled: a
negative moving count sends CE44C on through memory, where the original
finds 64589's own locals on the stack (the port faults: None).

Left: the links' per-frame motion 64708 with 6480F and its per-kind
handlers (64A35.., moving objects, collisions); talk 17DE3 (place known:
87D71 and 86397 are ported, but talk's booted session has no location
tables - it needs gen_area's session or MAPS.BSA loaded to be checked);
qcom's 7212B call (gen_qcom stubs it); potions 8F11D/8F246/8F31F (the
potion maker screen)/8F9E1/8FBE8/8FC79/90426/9046D/90572 and loadsave
7A191/7A3D0/7A42B/7B222/7B5AF/7B624/7B72D/7B75C/7C908.. (screens and the
save list mostly) - not looked at in depth.

## 14. Round 9 status: the inventory window

Ported (src/invwin.rs): opening 926AD/922F6 (over the ground a new pile
beside the camera), a frame 92903 (the haggled deal settled; the button
or cell under the click dispatched through the tables at 188281, seven
per shop kind, and 188425, 45 cells), closing 92BF7, drawing 92ED8 with
the screen copies real (A1023 into [143550]) and the lists built (95D2C,
95E32, 958D0, 95B81, the cell 934F6 - at the repairer it makes an item
whole once its time is up - 93372, 9751E/97616, the condition figures),
the clicks 9401E, 94264, 94324, 945C0, 946D4, the buttons (97D5A..97DC0,
scrolls 93EE5..93F72, tabs 93FB1, 922CA, the wagon 97CC9), hiding 98224
with 5FD36, stealing 97E4B, giving back 98008/92013, dropping gold 97DE2,
identifying by spell 980DF/9848E, the repairer 99211/992FA (9830F's
unset stack words come from the hooks), the prices 96997/91DE1,
96A14/91F7C, 984E0, after a deal 98538/99391/97F6F/921CC, closing's
96AB4/9219A/98F50, the weapons in hand 98F7A, magic items' values
991E7/99155, the wagon 97271/971C1/9721F, arrows 973B3, 94D5A, CE44C.
text.rs's %kg became `weight_text`; printf gained `itoa` (A0DD9).

Hooks (ActionHooks::call by address): pictures 92349/92476, 144F68/
144FB4, 7CA1F, 93A6A/93BD9/93DCB, 58E15, CE31C, CD308/CD31A/135E90,
the key binding 42F0F, 8C4E4, 30F39, 728D2, 3B1F3, the guards 40C87,
[195ADC], and 92BF7's wait for Escape to clear (KEY_WAIT 92C39).

Kept: a pile not under the one the window started from makes closing
walk on through 0 and low memory for ever (None in the port); an item
moved under 96AB4's walks can be met again for ever (None past 100000
visits). The arrows' extra frame 3/8 (+79h up then down) is seen only
by the picture hook. A booted session's region price factors are all
zero (every price 0): gen_invwin sets the region's.

Wired: invuse.rs's 94FA8 closes the window for real (letters, books).
Still by hook: click.rs's open_window (922F6) and building.rs's shelf
window (922F6), effect.rs's and spellbook.rs's 926AD, frame.rs's 92903
(the main loop: gen_frame's worlds would need the window's pictures,
screen and hit map before 92903 could run there), save.rs's own 922CA.
Not ported: the transport screen 98651/98941/98A15 (a modal loop), 95EDB
and 98573 (no caller found), 93ECD (empty).

## 15. Round 7b status: arriving in an area

Ported (src/enter.rs): 88732, the terrain quarters about the camera
(each whose location changed is noted and looked up, greets the player
for kinds 4/7/0Ah/0Ch, and has its rectangle flattened by 88281 in
XnGine's two terrain maps), now run by 866B4 for real. (src/arrive.rs):
86B0B, a town's area entered (1E3D3, the automap buffer, people
gridded, 4105A, quest looks 4CA9D/4C8EB, shop keepers home 86A71,
wandering people 3FC4B/4037E/405EB/8661C through guards.rs's 401F1,
quest relink 4C759, kept state back 7F8AE - so keep::restore now runs
from a real caller - guild halls 28D1A, the welcome); 86794, a dungeon
loaded (1E0C6/1E1F1, BLOCKS.BSA open/close, the tower door
461E9/461A3/46114, links 64228, flats 7E5C2, sky colours 1478F, the
start marker's fatal box, the automap 28EAA/28E24/28F56, lights
263D0/2631D, HAZE.000, marker counts 9A663 = objcode::count). 1311 of
3056 functions (1311 counted by tools/coverage.py).

Hooks kept: the 3D builders 1EC32 (a town's blocks: 1E576..1E928,
84F8F/84A7C/847BC/848CA/849E4/843E0/845F1/84E5E, 88551/888C2, about
6.4 KB - the objects by building kind live here) and 35D6D (a dungeon
block: 36233.., about 5.4 KB); XnGine's 25BDD, C7FD9, CD33A, 135E39,
C3FCB, C3A60; TEXT.RSC's 4A6B5 (the expander's own tests cover it).
objlib's 85407 (the 3D model cache, BNODEs from ARCH3D.BSA, bank.rs's
`load_model` callee) and 86149 (a light/effect placed at the camera,
XnGine 136AD8/154D00) are 3D presentation, not game state.

Not wired: enter.rs still reaches 86B0B (866B4) and 86794 (876AD) by
address. gen_enter's world is synthetic (no MAPS.BSA, no region), so
running them for real there needs gen_arrive's region-backed session;
newgame's and frame's generators stub them likewise. qinit 87F76 on the
real area is still open (same session would serve it).

Tests: gen_enter regenerated (terrain maps, aimed quarters: each clamp
at exactly 7Ch, an edge of 0 - the division by zero - kinds 10h and
up, a low z byte of 0, flat high ground for the 7Fh cap); gen_newgame
and gen_frame regenerated (88732's callees stubbed instead of 88732).
gen_arrive: 1200 cases on six regions (pool-backed session, region
loaded by 1DD39, dungeon ids from MAPDITEM; aimed as below).

Mutations: quarters/flatten 39 of 40 caught after aiming; the miss is
equivalent (`0x7C - xi < wide` vs `<=`: at equality the clamp assigns
the same value). Two earlier misses proven unobservable and left out of
the final list: 88281's first memset's line 4E2h (the second memset of
the same row records 4E3h over it before anything reads it), and
88732's quarter index read back from [1A94C0] vs the loop's i (written
just before; only stubbed hooks run between).

arrive.rs: 50 of 52 caught after an aiming round (the first sweep's 52
of 52 was false - the test failed at baseline; honestly it was 18 of
52). gen_arrive now reads each area before the case (then restores):
a town's true corner, size and building record kinds (player inside or
on 8661C's edges; quest people in buildings of kinds 0Bh/0Eh/1/10h+);
a dungeon's class and corner (an automap object of that class under the
player - 28EAA keeps only a found one, so 28E24 had never run - and a
tower's start marker on the area grid). Named areas: dungeons of
classes C36Bh/C36Dh/C371h/C35Fh (regions 20 and 26 added), dungeons
with a W0000009 tower block (17/227, 23/17, 26/2, 26/35, 5/10, 5/114,
5/130), large towns (the 1Eh clamp), towns of kinds 7 and 9. Booted
zeros that hid branches: the weather bytes 195E2A (now set, with the
climate DFh..E9h); 25BDD's constant answer made both light tables equal
(it now steps per call); [136911] was outside the digests. The clock's
day is often one whose first roll is on 4C8EB's odds (25, 50). The
player now has guild memberships, but 28D1A's 287BD is still never
called: no building record the cases reached carried guild word 6Ch or
2Ah (those seen carry 0, 16h, 28h, 29h, 1FEh); no mutant there survived,
but a later round could look for a town whose records hold 6Ch/2Ah.

The two misses are unobservable: 405EB's range 1 needs the world's +1Bh
FFFFh, but 86B0B has just copied the town over the world and every town
record's +1Bh is its index (checked over the six regions' towns); and
1478F's 10-byte copy (vs 8) is overwritten whole by the five words
after it (range(0, 4) cannot fail between).

Kept bugs: 3FC4B makes each wandering person a 3-byte object (401F1
writes its +47h word inside it); 2631D walks up a light's parents for a
block forever when there is none (the port stops at 0; the vectors keep
lights inside blocks); 28D1A's "no guild" value -5 is compared as a
dword, so it never matches a word.

# Coverage audit 5 (master c4e16f9)

tools/coverage.py: **1370 of 3056 game functions, 327161 of 673012 bytes
(49%)**, up from 1116 / 268 KB at audit 4 (+254 functions, +59 KB). Audit
4's whole queue is merged: text codes, wiring 3, the C runtime's write
side, click.c's building flows, taverns, quest leftovers, area state
(7, 7b), spells in the world, the inventory window, the rest loop. Also
since audit 4: the shared mutation driver tools/mutate.py with the
incremental `mutate` profile, aimed cases in their own streams
(HARNESS.md), merge_round.sh skipping an unmoved merge's re-run.

## 1. Remaining per module (bytes left, largest first)

Kinds as in audit 4 (G game state, M mixed, P presentation, E engine, C
C runtime). A module runs from its first string-citing function to the
next module's (re/modules.txt), so it takes the unnamed code after it.

| module | fns | bytes ported/total | left | kind | what is left |
|---|---|---|---|---|---|
| xxdef.c | 76/458 | 10780/64552 | 52.5 K | C | x87 float, the rest of stdio, DOS/BIOS calls; only where state passes through |
| travel.c (+) | 50/211 | 5813/31916 | 25.5 K | P | the travel map screen (rules in travel.rs) |
| text.c | 12/44 | 4212/15422 | 10.9 K | P | windows and message boxes 3EDF4/7DE23 |
| xerftrc.c | 19/125 | 3872/14743 | 10.6 K | C/P | error and trace reporting |
| colstuff.c | 1/17 | 978/11319 | 10.1 K | E | collision and movement 2294E (2215 bytes) and kin |
| automap.c | 17/62 | 2331/12353 | 9.8 K | P | the automap screen |
| support.c | 27/86 | 4443/14162 | 9.5 K | M | object placing 7D819 (862; its flight branch is missile.rs's), the message line (P) |
| click.c | 26/71 | 7022/16381 | 9.1 K | M | 7653C/76A8F/9A7B8/5FE55/612A1 (ClickHooks), 75E7B/7606C/76503 (activate targets), screens |
| itemmakr.c | 13/47 | 2959/12038 | 8.9 K | P | screens (rules ported) |
| intrface.c | 2/39 | 427/9489 | 8.8 K | P | HUD |
| args.c | 1/12 | 1587/8885 | 7.1 K | P | debug/cheat keys 830C7 |
| sheet.c, note.c, options.c | 5/109 | 1687/22240 | 20.1 K | P | |
| init.c | 8/29 | 2543/9080 | 6.4 K | M | data loading 4ED36 (1728, mostly XnGine set-up), shutdown 4F5F3 (1989) |
| objlib.c | 1/24 | 104/6279 | 6.0 K | M | the town block's objects: 84A7C (994: a block's object made in the pool, its records placed at the block's corner), 84F8F, 847BC/848CA/849E4/843E0/845F1, 84E5E; 85407 model cache and 86149 camera light are P |
| sky.c, fs2df.c | 2/27 | 446/10576 | 9.9 K | M/P | 35D6D (1098) + 36233 (1458): a dungeon block built (objects into the pool, models) |
| custom.c, generate.c | 44/93 | 9728/19936 | 10.0 K | P | class screens (rules ported) |
| kludge.c | 4/28 | 654/5692 | 4.9 K | - | debug kits (4504D no caller) |
| equip.c | 24/46 | 11257/16037 | 4.7 K | M | 5EE0C (660: a shelf filled by kind), item pictures |
| talk.c | 68/97 | 22929/27230 | 4.2 K | M | 17DE3 (120), 17A61, 3E7D7, 411BF (TalkHooks), topic redraw 15176 (P) |
| inven.c | 82/101 | 24542/28791 | 4.1 K | P/M | the transport screen 98651/98941/98A15, pictures |
| bank.c | 19/30 | 2392/6109 | 3.6 K | P | amount input 6CA5C, confirm 6C9E2 |
| mplace.c | 2/11 | 383/3902 | 3.4 K | E | placing things in blocks 25BDD |
| potions.c, loadsave.c | 34/57 | 12667/18520 | 5.7 K | P | the potion maker and save-list screens |
| disease, damage, maploads, guilds, qcom, maplogic, spells, engsupp, objcode | | | 2.0-2.5 K each | M | maploads 1E576/1E928/1EC32 (the town's blocks, with objlib); damage 2F369/2F3FA/40AFD/40FC1; the rest small leftovers named in §7-§15 |
| tavern, runspell, spfx, career, parse, object, qinit, quests, jmem, main, people, weapons, links, trade, monster, qmisc | | | 1.0-1.7 K each | M | runspell 5B206/5B24C/5B6AE/5CB47/5CE17/5D151; links' per-frame motion 64708/6480F; tavern's keys 1F6E2..; people 41455, trade 684E9 (no callers) |
| profile, sound, pflc, icons, intro, char, keys, question, logbook, book, sosez, inpstr, color, camera, int, song | | | ~50 K | P | |

Of the 338 KB left: **~93 KB in G/M modules** (down from ~140), ~150 KB
P, ~63 KB C runtime (xxdef + xerftrc), ~13.5 KB engine (colstuff,
mplace), plus XnGine's 81 KB.

## 2. Hooks still standing

104 unported routines (28.6 KB) are named in hook traits (a script over
`pub trait` bodies; addresses in trait docs count). Most named:

| routine | traits | what | kind |
|---|---|---|---|
| 69938 | 12 | sound | P |
| 3EDF4, 7DE23 | 4 | quest message window | P |
| 41347 | 4 | a person/creature object placed in 3D | M |
| 728D2, 7CA1F, 12B136, 12DB50, 7CB4F, 7D3CA, 7D62B | 3-4 | weapon pictures, drawing, input, pick lists, question box | P |
| 58E15 | 3 | the paper doll redrawn (1994 bytes) | P |
| 20057 | 3 | terrain at a map square | G (small) |
| 23C72, C2000, C2043, C2D81, C2FF5 | 2-3 | line of sight, heading/step, block lookup (XnGine) | E |
| 287BD | 2 | guild hall map marker (387) | M |
| 13F4B, 2F72F, 342E3, 77960, 9A6D0 | 2 | activate parts, knock-back, building keeper, creature place, marker | M |
| 17DE3, 17A61, 411BF, 3E7D7 | 1 | talk's place known, topic lists | M |
| 217E7, 20C55, 6974E, 9A744 | 1 | crime's leftovers | M |
| 7653C, 76A8F, 9A7B8, 5FE55, 612A1, 744FD, 74589 | 1 | click.c's remaining flows | M |
| 2F369, 2F3FA, 40AFD, 40FC1, 5A9F8, 797E2 | 1 | damage's leftovers | M |
| 4083A, 410D7, 14B45B | 1 | guards' placing | M |
| CB552 | 1 | spellmaker's (7071 bytes, XnGine) | P/E |

## 3. Wireable now: ported routines still reached by a hook or by address

95 ported routines (35 KB) are still named in some trait (some only as
the port a method forwards to - each needs a look). With the "still by
address / not wired" items of §7-§15, by how much each would move into
real coverage:

- **The arrival pair 86B0B/86794** in enter.rs (866B4/876AD), newgame,
  frame and qcom (876AD, 86794): gen_enter/gen_newgame/gen_frame/gen_qcom
  stub them because their worlds are synthetic. gen_arrive's
  region-backed session (MAPS.BSA open, region by 1DD39) is the world
  they need. Same session: **qinit 87F76/1E3D3/86397** on the real area
  (gen_qinit's scripted LOCS; 57 hang cases), **talk 17DE3** (place
  known: needs location tables), **876AD** in crime/disease/save and
  **86397/1E34D** in disease (§7).
- **building.rs's by-address calls**: the dungeon door 86794/28C72/87281
  (BuildingHooks is not EnterHooks; gen_building's 86794 stub lacks the
  dungeon flag), 287BD/873DE, 926AD, the held spell 74024 →
  5C6A2/7D7BA/5BCDE (gen_building's held spell is a door-buffer stand-in,
  not a pool object), the shelf window 922F6, the guild dispatcher 6DC35,
  talk's start 15674, the quest loader 4BDB7, the quest events
  31843/2C406/4CB5D, leaving 86D37.
- **The inventory window's entries**: click.rs's open_window 922F6,
  effect.rs's and spellbook.rs's 926AD, save.rs's own 922CA copy,
  frame.rs's 92903 (gen_frame's worlds need the window's pictures,
  screen buffer and hit map).
- **frame.rs and attack.rs stubs of 7FA4B/87281/28C72**; attack.rs's and
  damage.rs's 2F490 (their generators would need the missile stubs).
- **Guards 40C87** in click, rest, enter, talk, attack (5 traits): the
  worlds need the pool + MONSTER.BSA for 40E9D's creature; time.rs's
  Callees adapter serves once they have one.
- **qcom's 7212B** (gen_qcom stubs the end of resting); qmisc's
  1EE84/1F0C5 (the tavern screen, ported); 9A0A0's other callers
  (42C94.., 46279, 6641F, 7748E..) → objcode::nth.
- **Magic items 60430/6077F/5F75B** in itemgen and enter (gen_itemgen is
  unbooted: no magic item table or book files).
- **Spellbook's 4BC43/417C8/41D27/39993, 5ABE6** (need QcomHooks /
  EffectHooks on BookHooks/ShelfHooks).
- **ai's 733AD/73DF9/5B107/2E914/9A915, frame's 2D62F/63512/CE70D**:
  frame.rs routes some through `ByCall`; the trait entries are what is
  left.
- **Time's rumour hooks 1CF3E/1D113/1D176/1D8AD** (time, world, faction).
- **Small**: crime's 8DA91/8E3F7/A0024/7D723/1B470, damage's
  21597/67270/96F95/5AAE4, disease's 9A0A0/94E25/94F31/5AFD5, config's
  9DAEE, talk's 174C3/C7FD9, text's 1664A/2CE9E, career's 192EE/4633F,
  progress's 66B7A/66C5B.

## 4. Ranked queue

By game-state value per byte; sizes S (<2 KB new code or a few
generators), M, L.

1. **Wiring 4: the region-backed session (L)**: move gen_enter,
   gen_newgame, gen_qcom (and gen_frame where it enters an area) onto
   gen_arrive's MAPS.BSA/region session, then run 86B0B/86794 for real
   from 866B4/876AD; qinit 87F76/1E3D3/86397 on the real area with aimed
   region/location picks (the 57 hangs should mostly turn into compared
   cases); 876AD in crime/disease/save, 86397/1E34D in disease; talk
   17DE3. One session serves all of §3's first item.
2. **Wiring 5: building.rs and the window (M)**: building.rs onto
   EnterHooks (dungeon door 86794/28C72/87281), the held spell 74024 on a
   real pool object, 922F6/926AD/922CA through invwin.rs from click,
   building, effect, spellbook and save; frame/attack's 7FA4B/87281/28C72
   stubs; attack/damage's 2F490 with the missile stubs.
3. **Town blocks (M/L, M = state)**: maploads 1EC32 (590) with 1E576/
   1E928 and objlib's 84F8F/84A7C/847BC/848CA/849E4/843E0/845F1/84E5E,
   88551/888C2 (about 6.4 KB). 84A7C makes a block's object in the pool
   (8DCE3, kind 2Bh, its id from the world's +25h counter, the block's
   records copied and moved to the block's corner, records of kind 199
   handed to 849E4, 848CA/847BC after); 84F8F numbers it and marks
   buildings of kinds 11h-16h - game state the kept area, saves and
   quests read. Model loads (8523E→85163, CE808) stay hooks. Judged
   state, worth porting.
4. **Dungeon blocks (M, judged state)**: 35D6D (1098) + 36233 (1458) and
   kin (about 5.4 KB): a dungeon block built (arrive.rs's 86794 calls it
   per block record at 19676C); read its body first to split pool
   objects from model/25BDD work. After 3 (likely shares the object
   makers).
5. **Guards in the worlds (M)**: give click/rest/enter/talk/attack's
   generators the pool + MONSTER.BSA so 40C87 → 40E9D runs real
   creatures (78566 ported); guards.rs's 4083A/410D7/14B45B placing.
6. **Object placing and shelves (S/M)**: support 7D819 (862, the
   non-flight branches), equip 5EE0C (660, a shelf filled by kind - the
   last unported piece of the building flows), 287BD (guild hall marker;
   aim a town whose records hold 6Ch/2Ah).
7. **Damage and crime leftovers (S)**: damage 2F369/2F3FA/40AFD/40FC1/
   5A9F8/797E2, crime 217E7/20C55/6974E/9A744, 342E3 building keeper,
   20057 terrain.
8. **runspell remainder (S/M)**: 5B206/5B24C/5B6AE/5CB47/5CE17/5D151
   (about 2.6 KB) - held spells, spell targets, the rest of casting.
9. **Talk and click leftovers (S)**: talk 17A61/3E7D7/411BF, click
   7653C/76A8F/9A7B8/5FE55/612A1/744FD/74589, activate targets
   75E7B/7606C/76503.
10. **Links' per-frame motion (M, judged mostly 3D)**: 64708 (263) +
    6480F (424) and the per-kind handlers 64A35..: doors, platforms and
    switches moved each frame, collisions through XnGine. The positions
    are saved, so it is state at the edges, but most of the logic is
    movement; port only after 1-3, with collision as hooks.
11. **Generator budget (S)**: the speed items in §7, before more
    rounds lean on frame/diseaseday.

Not queued (presentation or engine): the transport screen, potion maker
and save-list screens, 58E15 paper doll, CB552, 2294E collision, 4ED36
data loading (XnGine set-up), 4F5F3 shutdown, 830C7 cheat keys.

## 5. Tests that skip cases without comparing state

The U skips are gone (audit 4 round 1: U = 0 in talk, textrsc, story,
rumour, quest). What is left compares the result only:

| test | lines | why |
|---|---|---|
| qinit | 57 hang | a place fitting no scripted location: the original draws forever (wiring 4 should shrink this) |
| tavern | 47 hang | emu.Hang (the step budget ran out); cause not classified - worth a look |
| story | 26 hang | a question not there: the search walks on for ever; plus the item maker's 5DE74 box lines not digested |
| restloop | 25 hang | emu.Hang; cause not classified - worth a look |
| textrsc | 21 hang | a scan going round forever |
| frame, invwin, quests | 6, 5, 1 hang | runaway walks (kept bugs, None in the port) |
| all tests | fault lines | by convention a fault compares the result only. Lines containing "fault", an upper bound: text 681, frame 408, time 234, career 217, textnames 133, qinit 118, moon 100, restloop 98, spellbook 83, creature 79, config 74, custom 68, effect 65, tavern 64, shelf 57, monster 55, story 51, talk 40, rest 40, enter 24 |

A fault line runs real code up to the fault and none of it is compared;
where a test has hundreds (text, frame), a later round could compare the
state written before the fault (the original stops mid-routine, so only
writes before the faulting access are defined).

## 6. End state

Audit 4 put the reachable rules at 50-70 KB beyond 268 KB; 59 KB has
been ported since (327 KB now), so that estimate is essentially used up.
Of the ~93 KB left in G/M modules, an estimated **25-40 KB** is state
this method can still reach: the town and dungeon block builders (~12
KB, rounds 3-4), object placing/shelves, runspell, damage/crime/talk/
click leftovers, guards' placing - plus wiring rounds that add no bytes
but turn hooked paths into compared ones. That makes the end of the
method roughly **355-370 KB of 673 KB (53-55%)**; the rest is screens,
the C runtime and the 3D/collision engine.

The end state is unchanged: a bit-exact game-logic core with hooks where
the original draws, plays sound, reads input or moves things in 3D;
frame.rs runs whole frames of it against the original. A playable port
still needs a renderer, input, audio and collision/movement on top.

## 7. Generator budget

regen_check (JOBS=4, alongside nothing else) at c4e16f9:
all 93 generators reproduce; **none is over 60 s** (round 9's 86 s for
frame was likely concurrent load: mutation sweeps were running). Slowest: frame 56, restloop 51,
career 43, diseaseday 42, travel 37, spellbook 36, click 35, blow 35,
bank 35, enter 34, talk 32, quests 32, invwin 32, creature 31.

Watch list (the next rounds grow these): **frame** (wiring 4/5 add real
area entry and the inventory window to its frames - profile per op
first; a dos.Snapshot per world instead of rebuilding it per case, as
fileio/names do, if set-up dominates), **restloop** (long countdowns:
cap the typed hours in most cases, keep a few long ones aimed at the
interruption branches), **diseaseday** (21 emulated days; already
TimeLog-hashed - only fewer long cases would help), **enter/newgame**
once they move onto gen_arrive's region session (load the region once
per process and restore a snapshot per case, as gen_arrive does).

## 8. Round 3 status: town blocks

Ported (src/townblock.rs): maploads.c's town block builder 1EC32 with
1E576 (the block object, kind 26h), 1E614 (the block's RMB name from
its kind's template, or the fixed name at 1A5B38, found in BLOCKS.BSA
and loaded), 1E7A8 (the RMB's section index), 1E854 (a section's
place and heading; KRAVE01.HS2 makes its record kind 0Bh, faction
19Eh), 1E928 (the block's own models and flats, kind 38h: people from
flats with a faction, archives 1F6h..1F8h/1FEh take the climate's
texture set, lights their picture's level), 888C2 (automap squares)
and 88551 (ground and scenery into XnGine's terrain maps); objlib.c's
84F8F (a building: outside, closed by the odds roll for kinds 11h..14h
not of a guild, always for 15h/16h, else numbered with its inside),
84A7C (a section copied into a kind-2Bh object, models/flats/section-3
records turned by 8302D and moved; models over id 10 get their 3D
object and are set on the ground), 849E4/844FB (editor markers), 848CA
(people), 847BC/843E0 (doors), 845F1 (people, flats, lights 84480,
markers), 84E5E (a record's faction; palaces by harbour). 1389 of 3056
functions, 334 of 673 KB (was 1370 at 70859a2).

State/3D line: all of the above is game state (objects in the pool,
the location's building records, automap, terrain map bytes). Hooks:
XnGine's 14B45B (ground height), CE808 (model size), 85163 (model
object, through bank.rs's 8523E), 135DE4/135E39 (a light's picture
record), C7F07 (a door's orientation matrix at +53h).

Tests: gen_townblock (480 random cases on four regions' real towns -
mostly small ones, 1EC32 being heavy in emulation - plus direct ops
84F8F on a synthetic RMB, 845F1, 843E0, 88551; aim block 1: the
building counter not 0, 64-square towns (the 42h odds), a fixed name
differing at the 9th character, filled terrain maps, quarter 4's
writes put into the digests; aim block 2: 1E928 directly on a
synthetic RMB). Booted zeros set: the building-kind table ([195C90],
aimed at the textures the RMBs use), [195BF8]'s word, the terrain maps
and quarters, the RMB/automap buffers. About 55 s.

Mutations: 526 of 537 caught (one, 84E5E's walk ending at 1, hangs the
test: caught). The 11 misses are unobservable: 1E614's checker line
(1DCh) and strcpy size (A0h) are overwritten by the next checked call
in every path (BLOCKS.BSA has no section with an empty outside, so
84A7C's memcpy always follows; a missing name gets 12FCE's own
sprintf); 844FB's and 843E0's zero writes (+13h twice, +1Dh, +17h) and
their shifted twins (+14h, +1Eh, +18h) land on a new object that 8DCE3
has zeroed whole, the shifted bytes rewritten after (+15h, the +1Fh id)
or zero; 1E928's `v >= FFh` vs `> FFh` stores FFh either way.

Kept bugs: 84E5E compares a person's unsigned faction word with the
region's sign-extended (a faction of 8000h or more never matches);
84F8F writes +15h/+1Dh through a 0 when its section is empty (none in
the shipped data).

(Wired since: §13.) Not wired at the time: arrive.rs's 86B0B called 1EC32 by address. Running it
for real in gen_arrive took that generator from 22 s to 442 s and 154
of its town cases over the 50M-instruction budget (its big towns,
aimed for 4037E, are the costly ones). Wiring needs gen_arrive's town
cases split: big towns only where 4037E's clamp is aimed and with the
blocks run, or a faster pool allocator in the harness. Left for the
dungeon round (35D6D, which also reaches 845F1's flat/light branches
and 844FB/84480 from 20723..): 845F1's ECX=1 path is covered here by
the direct op only.

## 9. Audit 5 round 1 status: Wiring 4 (partial)

Shared session: harness/regionworld.py and tests/common's RegionWorld -
gen_arrive's region-backed pool session (data paths, disk tables,
MAPS.BSA open, the object system, region R by 1DD39) as a PoolWorld;
`tables=True` / `with_tables` also loads POLITIC/CLIMATE/REGFLAT by
1FE74. gen_arrive and tests/arrive use it (arrive.txt byte-identical).

Now real: enter.rs's 866B4 runs 86B0B and 876AD runs 86794
(arrive::enter_town / load_dungeon); newgame's dungeon start runs 86794.
gen_enter keeps its 2000 synthetic cases (stream unchanged; only stub
lines differ) and adds a region-backed block (own stream, seed*1000+1;
regions 17, 23, 5 with POLITIC/CLIMATE loaded - the booted session had
them zero, so check_region saw region 9 everywhere and 866B4 never
reached 86B0B): 300 cases, 56 reach 86B0B through 866B4 and 148 the
arrival code through 876AD. gen_newgame's synthetic dungeon starts now
end in 86794's error box (MAPS.BSA not open), as the original does.

Fault paths found: 88281's modelled fault did not stop its callers
(flatten/quarters now return None; 866B4 stops); cyclic object trees
made the port's walks overflow the Rust stack where the original's stack
overwrites code and faults (object::WALK_DEPTH = 4096: past it the walk
stops as a fault); the runaway emulated stack also overwrote
gen_enter's synthetic tables at 3C0000 for the next case (cleared per
case on both sides).

Mutations (tools/mutate.py): enter wiring 6 of 8 caught; the two misses
(dropping the `?` after 88281 / 88732) are unobservable: by then the
fault flag is set, Machine::guard returns None whatever runs after, and
fault lines compare only that - the `?` only cuts the run short.
arrive.rs's 52 mutants against the enter test alone: 18 caught (tests/
arrive keeps 50 of 52). newgame wiring 2 of 3: the dungeon argument
(-1 vs 0) is not caught - on synthetic worlds both lookups fail into the
same error box; only a region-backed newgame block would tell them
apart.

Left (next wiring round):
- A region-backed newgame block: 4F4B7 always changes region; 86314
  lets go of the region and the real 1DF7F reload then runs past the
  emulator's step budget in the file reader (6CDE2, A953B, AD88F) - find
  what 86314 closes or frees that 1DD39 needs (gen_enter's region block
  keeps 1DF7F stubbed for the same reason, so its 876AD cases into
  another region leave the tables freed).
- qinit 87F76/1E3D3/86397 on real areas (the 57 hangs): gen_qinit's
  session (MONSTER.BSA, CLASS*.CFG) must merge with RegionWorld's, and
  its scripted place picker 87E68 be replaced by the real map table.
- gen_qcom/qmisc/guildsvc's 876AD, 86794, 1E3D3, 87F76, 86397, 1E34D;
  crime/disease/save's 876AD (their hook traits need EnterHooks and
  their generators the arrival stubs); talk 17DE3 (location tables).
- More of arrive.rs from the enter side: aim gen_enter's region block
  (own stream, an aim block after it) at arrive's mutants.

## 10. Audit 5 round 2 status: Wiring 5 (partial)

Now real:
- **The item window's entries** (invwin.rs): building.rs's shelf (74C81,
  74ECA: 922F6) and its dungeon exit door's ground window (926AD(1, 0,
  2)); click.rs's containers, corpses, chests and house doors (922F6;
  ClickHooks loses open_window); effect type 28h (926AD(1, 4, 8);
  EffectHooks loses inventory); the spellbook's close back to the
  inventory (41D27: 926AD(2, [195D38], [196288])). save.rs's 922CA copy
  is invwin::first_tab (the first category tab, not "dungeon marks").
  922F6 is one guarded routine now (its deletion of a refused pile's
  contents ran outside any guard).
- **building.rs's doors**: a dungeon's door on foot loads it
  (arrive::load_dungeon(-1), keep::load_automap), a house's door runs
  keep::front_door, the exit door's "no" leaves (enter::leave, 86D37).
  gen_building's synthetic world has no MAPS.BSA, so its 22 dungeon loads
  end in the fatal box ('exit' lines); real loads are gen_enter's aim 2
  (own stream, seed*1000+2, after the region block): 90 door cases on the
  three regions' sessions, 33 load a real dungeon. tests/enter's Rec
  serves BuildingHooks.

Fault path: 98F7A (weapons_held) now stops at a bad weapon pointer's
+69h read (98FDA) as the original does; the port's guarded reads had run
on and written the held kind, tallies and values (shelf compares state on
fault lines).

Coverage the real window needed: gen_click's players had a filler +43h
(above 8: the window refuses, then deletes filler contents and faults -
254 lines fault-only); now set by the case number (544 open, 49 fault).
gen_shelf's random closes never opened a window (filler +43h and weapon
slots): aim block close2 (63 of 120 open). gen_effect's +43h was drawn
from 0..4 (the refusal never met): set by the case number on 28h.

Mutations (tools/mutate.py; 48 wiring mutants plus rewrites): the
building/click/effect/spellbook/invwin call sites are caught except:
- building's and spellbook's InvHooks/EquipHooks forwards (3F09F, 69938,
  96F95, 8A4E4, 5AFD5, the sound's volume): unobservable - 922F6/926AD
  reach their hooks only through `call` (42F0F, 3EC2A, 92349, 12B136);
  weapons_held, refresh_values and delete_children take none.
- effect's how 1 vs 2: equivalent at kind 4 (how matters only at 0, the
  key, or at 1 with kind 0, the ground pile).
- spellbook's 12B136 routing: unreachable - 41D27 drains [12AC00]
  through `mouse` before 926AD, nothing between sets it.
- NOT settled: dropping `?` after keep::front_door and enter::leave in
  building.rs (neither guards itself, so their faults stay on the outer
  latch and the door gives None either way; a None from a guarded callee
  inside them would differ - not ruled out, no case reaches one).
The building and click vectors changed throughout (stubs became real
code), and their earlier rounds' mutant lists are gone: a full re-sweep
of building.rs/click.rs with fresh lists is owed.

Left:
- (b) the held spell 74024 on a real missile object (5C6A2, 7D7BA,
  5BCDE through missile.rs): gen_building needs harness/missilestubs.py
  and the test's MissileAnswers on building's ByCall.
- (d) frame.rs/attack.rs's stubs of 7FA4B/87281/28C72 and
  attack/damage's 2F490 (gen_frame is already 56 s).
- frame.rs's 92903 (gen_frame's worlds lack the window's pictures,
  screen buffer and hit map); guildsvc's and qcom's 922F6.
- tools/mutate.py run from tools/ shadows the stdlib `dis` with
  tools/dis.py when an exception's traceback is printed (only on a crash).

Fresh sweeps (after the coordinator's request; tools/mutate.py run as
`python3 -I`, one sweep after another in one shell; operator mutants -
==/!=, </<=, &&/||, dropped ?, constants +1, removed stores - over the
code the wiring changed or now reaches; lists generated by a script,
kept only where the text is unique):
- building.rs: 109 mutants, 95 caught, 12 missed, 2 not valid (a dropped
  ? in a match arm does not type-check). gen_building gained aim 1 (own
  stream, seed*1000+1, 60 front-door cases after the random ones; the
  loop body is one function, the random lines byte-identical): the
  camera's parent chain runs on to a bad pointer in 4B28C's guarded walk
  inside 87281 - the dropped ? after keep::front_door is now caught.
- click.rs: 102 mutants, 89 caught, 13 missed.

Misses, not settled unless said:
- enter::leave's dropped ?: untestable as things stand - leave guards
  nothing, so its faults stay on the outer latch (the door gives None
  either way); its only latch-free None is pool_release's bad-pointer
  report, where the original ends the game (50069) and the port, not
  modelling that as an exit, gives a bare None: no passing vector can hold
  such a case until object.rs models the box.
- building: book_title's ? in the bookshop listing (a missing book file
  is a latch-free None; no listing case meets one); keep::load_automap's
  ?, creature::treasure's ?, enter_house's ? (guarded: a None would
  differ) and click::enter_building's ? (no case faults there); strcpy's
  size 4 vs 5 at 1DFh; [196263] = 0 on the indoor house door; the
  picked-open house's `female` (+40h, & 1) twice; [196271] = 2 (both
  mutants: no exit-door case with [1959E8] 0 reaches it).
- click: pick_up's child test (!= 0 vs != 1) and weight limit (> vs >=);
  the item-taken event's ? and its two arguments; the quest building
  code test (code != 0 vs != 1); the break-in window's ? (922F6 at
  196120 faults in no case); the corpse's name sprintf ? and its strcpy
  size; the door's +19h 4000h test; person's ?; the chest's +3Fh read
  twice (+40h: the low byte of a pointer that is 0 or a pool address).
These need aims of their own (a later round): most are on paths the
earlier click/building rounds swept with lists now lost.

### The fatal box and the misses, settled (follow-up round)

Fatal box: object.rs's two 50069 reports now end the game like every
other box. 6A0D4 (pool_release) reports a bad pointer (175B02h); 8DB21
(new_object) an exhausted pool (176E70h). With [1962AA] set the box
returns and both carry on as the original does (the block freed anyway;
object 0). A header outside memory faults before any box (the guard's
latch, no exit). No hooks reach either, so Machine::fatal_box_unhooked
keeps the message in `unhooked_fatal` and the building test logs it as
the box's call. The other 50069 sites in object.rs's ranges: 69EF7
(pool_init) already ended the game; 6A23F/6A26D are in 6A1FD, not
ported. The building test's exit lines now compare the state where the
game stopped (HARNESS.md's convention; they compared only the calls).

The exit door now saves the automap through save.rs's 28BCD for real:
gen_building stubbed 28BCD, which the original's 86D37 also calls,
while the port's leave ran it for real - a mismatch hidden because every
leave case had faulted in 8E005 on the player entity's garbage sibling
links.

New aims (each its own stream after the earlier lines, which stay
byte-identical): gen_building aim 2 (60 exit doors leaving with a
spoiled person in the area's list: 38 end in the box), aim 3 (40 shop or
house entries with the pool exhausted), aim 4 (120: an indoor house door
with [196263] set first; a picked-open house with no room, or room for
one 6Bh object, record kind 9; a bookshop whose only file-table entry is
the book and whose directory list sits at the top of memory; a shop's
door with no room); gen_click's first aimed block (280, seven variants -
gen_click's loop body is now case(n, r, aim)).

Now caught: enter::leave's ?, the six pool_release and three new_object
mutants, and of the misses above - building: book_title's ?, [196263] =
0, treasure's ? and table argument, enter_house's ?,
click::enter_building's ?, [196271] = 2 (both); click: pick_up's child
test and weight edge, the quest building code test, the steal's +19h bit
test, the chest's +3Fh reads (both).

Proven unobservable:
- strcpy's size 4 vs 5 (1DFh) and 0A0h vs 0A1h (483h): the size is only
  noted ([188ABA]) at checker depth 1, and [188AAD] only rises in A0ED9
  with the checker on ([188ACB] = bit 0 of [188A42]), off in the shipped
  game (heap.rs).
- the picked-open house's `female` (+41h, & 2): 5FA0E never reads its
  sex argument (it reads the player's +40h bit 0 again).
- the corpse name's sprintf ?: its format is the fixed "You see a dead
  %s." into a constant buffer, so its only None is a fault, which the
  click's guard turns into None either way.
- the exit door's save_automap ?: its None is only a fault (fixed
  formats "at%05d.amf" and "%s%s", constant buffers).

Still open (reachable, not aimed):
- building: keep::load_automap's ? - besides faults its only None is the
  exhausted-pool box in automap_object's 2800h object, reached from the
  door only through gen_enter's real dungeon loads; catching it needs a
  pool with room for the whole load but not the automap.
- click: the item-taken event's ?, kind (3 vs 4) and second argument
  (0 vs 1): the aimed quest object (kind 0Eh under [195A00], +47h = the
  item's +26h) does not change the outcome - why find() misses it was not
  established; the break-in window's ? (922F6 over 196120 needs a fault
  or box inside its own guard); person's ? (a fault inside 751DB's own
  guard: the aimed quest person did not fault).

## 11. Audit 5 round 4 status: dungeon blocks

Ported (src/dungeonblock.rs): fs2df.c's block builder 35D6D (the RDB
named "%c%07d.RDB" from the block record's word - bits 0..9 the number,
11..13 the letter in NWLSBM, bit 10 the start marker's flag - loaded into
[195C44]; the four quarter objects, kind 2Fh; each quarter's list built
after XnGine's 135E90 cache clear, then its actions linked and the start
marker's light colour/range/level given to the quarters; the RDI in a
kind-3Ch object), 36233 (records: models kind 6 with id and look from
the RDB's model list (369A0), 2BFh/2C0h deleted away from the corner
block, 226h made a door with its duration; lights kind 7; editor markers
(844FB; frame 0Ah the start marker, 0Fh/10h their fields, a 1..6 roll);
people (845F1); plain flats kind 21h; each listed in 1985D4 (over 201h:
the fatal "Object count exceeded."), placed from the world's corner and
the block's, flats lifted by half their picture's height), 361B7 (a
model's action from the +233Ch list), 367E5/36AA7 (action chains),
36C6F/36DC9/36F18 (the 27h-byte action records at 199D78), 36A41.
1399 of 3056 functions, 338 of 673 KB (was 1389).

State/3D line: all of the above is game state (pool objects, their
places, the action records the links code runs, the RDB's patched model
data). Hooks: XnGine's 135D00 (a picture's record, waited on with
135E39) and C7F07 (a model's orientation matrix at +53h). 135E90 (a
400h-byte cache and two words cleared) is ported in the module, being
three stores.

Tests: gen_dungeonblock on regionworld's session (regions 17, 23, 5, 26;
each case reads dungeon D by 1E0C6 with 86794's copies and opens
BLOCKS.BSA): 300 random cases (single blocks and runs of 2..3, the
action count carrying over); aim block 1 (own stream) 35D6D on chosen
RDBs by rewriting the block record's word - the people blocks
(S20..S205), the one 6392h 'F' 416Bh flat (S161), start markers and empty
quarters (M0..M8), 2BFh/2C0h and every marker kind (N...), doors (B...),
S999, bit 10, letters past NWLSBM and missing numbers (the fatal box,
some with an error already reported); aim block 2 (own stream) 36233 +
367E5 directly on a synthetic list in the work buffer - what no shipped
RDB holds (scanned): type bytes with high bits, action offsets of 0, a
list ending in 0, flags/colours with the sign bit, marker frames over
1Fh, picture frames of 40h on, lights and no-type records in chains,
more than 200h objects; aim block 3 (own stream) the same with links of
1, people of faction 0 and stale 1985D4 entries past the count (named by
an unmade frame-2Ah start marker that starts a chain). Chains are
acyclic (shared action records make cycles, where the original writes
action records forever). About 45-65 s (by load).

Mutations (tools/mutate.py): 205 written; all caught but 15, each
unobservable: 35D6D's name site line 3Bh (every path then runs another
checked call - archive.c's not-found sprintf or 8DCE3's memset - before
anything reads it); the width +4 vs the height +8 (equal in every RDB),
a quarter root <= 0 vs < 0 (no RDB has a root of 0; the empty ones are
negative); the quarters' +13h stored as a byte (the high byte is the
index's, 0..9); 369A0's first copy of 4 for 3 (the 4th byte is cleared
after) and third copy of 7 for 8 (its buffer is never read); a model's
+24h 0 written at +26h (8DCE3 zeroed the whole object); 845F1's texture
and faction passed unsigned (it keeps their low words only); 367E5's and
36AA7's action offset < 0 vs <= 0 (36233 has already run 361B7 on every
model of the walked lists, and 361B7 is idempotent; no RDB model has 0);
`a != 0` vs `g != 0` (an action is never at address 0); 36A41 comparing
low words (offsets in an RDB of at most 52514 bytes); the head record's
+0Ah cleared at +0Bh (the 27h-byte clear just zeroed it); 135E90 after
the quarter's records instead of before (36233 only ends the game on
over 201h objects, and no block holds more than 391 records).

Kept bugs: 36233's object pointer is a local of the whole walk - a
record of a type other than 1..3 lists and places the previous record's
object again (as the first record, the original reads a stack slot
earlier calls left; the port starts from 0; shipped RDBs only hold types
1..3); 36AA7 on a chain record of no type goes round forever (port:
None); 1985D4's entry 201h is written over 1995D4 (the quarter objects)
before the fatal box; a person's +47h is overwritten by the raw faction
word even when 845F1 gave a 0 the region's.

(Wired since: §13.) Not wired at the time: arrive.rs's 86794 called 35D6D by address. Run for real
in gen_arrive, that generator went from 22 s to an estimated ~900 s
(863 of its ~1200 lines in 650 s under load) - every dungeon case builds
all its blocks. Wiring needs gen_arrive's dungeon cases cut down (one or
two blocks, or a dungeon of few blocks) or a faster pool allocator in
the harness (the same need as 1EC32's in §8). 845F1's non-person
branches (ECX 1) are still not reached by real data: 36233 calls it
with ECX 0 (people only); its flats/lights/markers come from other
callers (20723..).

## 12. Audit 5 round 1b status: Wiring 4b (partial)

qinit on real areas: QinitHooks' area hooks default to the real 86397,
1E3D3 and 87F76 (area.rs) and return Option (a fault or the fatal box
stops the set-up). 87F76's arguments are the person record's +04, +06,
+03 as mode, kind and retry (the hook had them named region and
location). gen_qinit / tests/qinit now run on regionworld's session
(region 17, Daggerfall) with MONSTER.BSA and the class files added; the
scripted two-location maps, the synthetic map table and the area stubs
are gone (87E68 keeps only its 300-draw counter). The region byte must
be the session's: 1E3D3 names MAPPITEM by it, and a random one read
another region's tables with region 17's count - garbage offsets that
overran the stack. Hangs (places fitting no location): 57 -> 26 (the
real quests' 7 gone); compared results 577 -> 604. Aim block 1 (80
one-person quests: a town of kind -1, and a dungeon of a kind region 17
has two of with retry 2 and the world's +1Bh on one of them) and aim
block 2 (12 one-place quests after 1DD39 changed the region to 31 or 61,
maps with locations but none of a type under 3) follow the random cases.
Mutations: 51, all caught but 31B8A's `tries >= 32h` (49 collisions
then a draw with no fit; reachable in principle, no case does).

talk.c 17DE3 ported (talk::place_known; TalkHooks::place_known defaults
to it). Its area is a stack local in the original; the port keeps it at
talk::PLACE_AREA (disk::SCRATCH + 6800h). Checked by an aim block in
gen_area (140 lines over regions 17, 23, 44, 5); tests/talk keeps a
scripted answer (its booted session has no map). 9 of 13 mutants
caught, 4 unobservable (reasons in the commit and the module).

Left:
- qcom's Loader still passes 87F76/1E3D3/86397 on by address (gen_qcom
  stubs them): qcom's quest loads (action 08) don't reach real areas.
- 876AD (enter::relocate) for real in crime, disease, save, qcom, qmisc
  and guildsvc: each generator needs a RegionWorld session plus
  gen_enter's stub set for 876AD's callees (C2FF5, 69D36, C2D81, 9A6D0,
  1FF3F, 14B45B, 4A6B5, C3FCB, C3A60, the arrival stubs), and each hook
  trait an EnterHooks adapter forwarding `call`. qmisc's 319B6 is the
  smallest start (1DD39, 876AD, 86794 in a row; an aim block on a
  RegionWorld would do).
- A region-backed newgame block (section 9).

## 13. Generator speed: the block builders wired into the arrival code

Profiled first (harness: a UC_HOOK_BLOCK counting bytes per function -
added before the code runs or followed by `uc.ctl_flush_tb()`, since
blocks already translated never call a new hook; a first profile read
far too low for that reason). With 1EC32/35D6D real in gen_arrive, 49 of
120 cases stopped at the 50M budget, not in loops but in quadratic work:

- 8EB88 (a new object's id) searches the whole world tree (8E925) for
  each serial it tries: 84% of a large town's 86B0B (11.5 s -> 1.8 s
  with a walk-free stand-in, measuring only);
- jmem's first-fit allocator 69F8A walks every block, used or free: 73%
  of what remained.

Neither is fixed by more memory: [1A3F94] (DPMI pages x 4 KB, set by
69E3C in main, 0 in the booted session) picks the 1.25 MB pool; the
2 MB one (a 16 MB machine) left all 49 hangs. Unicorn's instruction
count costs ~7%.

Changed: emu.py maps the guest memory from a host mmap (`e.ram`,
`e.ram_base`; gen_arrive byte-identical and no slower), and
harness/fastobj.py runs 69F8A and 8E925 in C on it - object.rs's
pool_alloc and find_by_id exactly, same writes in the same order,
falling back to the emulated routine on a pointer outside the arena, a
tree deeper than WALK_DEPTH or 16M visits (faults and endless walks as
before). Opt-in: no instruction budget used, no stack left behind;
gen_frame reads stale stack (its 'staler' stubs) and its lines change
under it (2D62F's stale value), so it doesn't install them.

| generator | before | after | vectors |
|---|---|---|---|
| gen_townblock | 54 s | 22 s | identical |
| gen_dungeonblock | 42 s | 23 s | identical |
| gen_arrive (stubbed builders) | 22-27 s | 22-24 s | identical |
| gen_arrive with the real builders, 120 cases | 212 s, 49 hangs | 35 s, none | - |
| gen_enter | 52 s | 52 s | identical (no gain: its regions' builders are stubbed) |
| gen_frame | 55 s | 58 s | differ (stale stack): not installed |

(All under load ~6: another fork running.) What remains of a real-block
case is spread over real work (888C2 the automap squares 31%, the C
runtime's copies, 8302D, 84A7C, 12FCE): ~0.6 s for a large town or a
dungeon, ~0.08 s for a small town.

Wired: EnterHooks::town_blocks / dungeon_block, defaulting to
townblock::blocks and dungeonblock::block; 86B0B and 86794 stop where a
builder ends the game or faults. By address still (their generators stub
the builders): tests/enter, tests/newgame, arrive.txt's lines, building's
dungeon door; frame takes the defaults (gen_frame doesn't stub 1EC32).

Cases: arrive.txt unchanged; new gen_arriveblocks (gen_arrive with
REAL_BLOCKS) - 180 random cases over the six regions in ~50 s, then aim
1 on its own stream: 12 cases where a builder's 12FCE box ends the game
(a town's RMB name from 1A5B38 with [1A5C26] set; a dungeon's RDB format
broken to ".QDB"). The builders' XnGine callees are answered as in
gen_townblock/gen_dungeonblock; the box logs its message.

Mutations: 16 on the wiring (call sites, `?`s, block-record argument,
loop bound, adapters, the defaults), all caught by tests/arrive after
aim 1 (the four dropped-`?` mutants were missed until a builder's own
fatal box was reached: a fault is latched either way). building's
dungeon override is caught by tests/building; its town override was
dead (removed), frame's were unreached (removed).

Left:
- gen_enter's region block still stubs the builders (52 s already; the
  real ones would add ~0.3 s a case).
- 845F1's non-person branches are still reached only by gen_townblock's
  direct op (dungeon data never asks for them).


## 14. Audit 5 round 8 status: the rest of runspell.c, and icons.c's view pictures

Ported (src/spellbook.rs): 5B24C, casting the last spell again (the key
1Dh from 425F2, still unported, so nothing calls it yet), with its search
5B206; 5CB47, the active spells' icons once a frame (it also ends the
player's own effect-23h spells with no second effect, 8A4E4 run for real,
and with no icon counted drops the eight attributes back to their
maximums). 5B6AE has no caller anywhere in the program (no call, jump or
address): dead code, not ported. Ported (new src/hud.rs, icons.c): 5CE17
the view's pictures (the view copied through the checked copy, the weapon
hand, the hand icon 5DB02, the compass 5D151 with 7ED48, the spinning
needle 7EDD3 and the pointing one 7ED6C, the three bars with Watcom's
truncating /256 and zero maximums through the divide-error handler).
XnGine's CD20E, 144ED8, 144F68, 144FB4 and C808D are hooks. Coverage 1407
of 3056 functions.

Wired: frame.rs runs 5CB47 and 5CE17 for real (ByCall implements
IconHooks and HudHooks); rest.rs's rest screen runs 5CE17. gen_frame:
the frame worlds had [195B68] = the camera or the player object, so
5CE17's row word indexed the row table far into XnGine's data (which the
port does not boot) and nearly every frame faulted in the original's
copy; the HUD's pointers now aim at zeros at 1F00000h with one 3 x 5
header, the chosen object's +6 (the pitch attack/missile/frame read)
copied there, one of [1940D6]'s choices also sets the needle bits, and
[195A7C] is the first creature - no new random draws, every frame line
changed (the call logs).

Cases: gen_spellbook gains a block after its 1500 random cases (stream
seed*1000+1: 300 recast, 300 icons), aim 2 (seed*1000+2: last ids with
a low byte FFh, stale search results and icon counts, the free pool and
points around the price, view flags with bit 0 clear, tall views,
+219h's high bytes, a dozen icons and more, broken links) and aim 3
(faults with no icon counted). gen_hud: 2000 cases plus 200 with
unmasked compass headers. gen_restloop: its body is case(n, hud); 200
lines after its 3000 point the view's globals somewhere sane (and now
and then past memory), both needles on, C808D answered from the line.

Mutations (tools/mutate.py):
- spellbook.rs (5B24C/5CB47): 85 + 1, all caught but five, each
  unobservable: the ICONS_UP store inside the loop (set to 1 just before
  it), the `break` after `ending = false` (the flag only ever falls), the
  clamp's `>` vs `>=` (equal stores the same), the in-loop fault check (a
  faulted read gives 0 and ends the walk), and the row from n / per_row
  (per_row is 11 only for other casters, whose y is overwritten).
- hud.rs: 66 + 2, all caught but seven, each unobservable: bar's
  `v > 0` (v is unsigned), the view flags read as a byte (bit 0 only),
  `k >= 0` (5DB02 gives -1..3), health and points `>= 0` (a zero gives a
  zero bar, drawn as nothing), fatigue `> 1` (d is a multiple of 64, so
  fatigue 1 gives height 0), fatigue's arithmetic shift (the quotient is
  under 2^18) and [199D71] `& 1` (the game only ever stores 1 there).
- Wiring: rest.rs 6 of 6; frame.rs 7 of 9 - the two misses drop the `?`
  after effect_icons and hud::draw, which cannot fault in the frame
  worlds (no broken links under the player; the HUD's headers are the
  zeros at 1F00000h); each routine's fault path is caught in its own test
  and the rest screen's.

Found: the port's first 5CB47 ran its attribute clamp after a link past
memory, where the original has stopped at the read (now None there). Kept
bug: 5B24C never checks its search: with no match the copy is made from
address 47h. [199D71] is never cleared once set, so the hand icon's
spell state stays on.

Left: the caller of 5B24C (425F2, per-frame input); building.rs's held
spell 74024 (gen_building would need the missile stubs and
MissileAnswers; not attempted this round).

## 15. Audit 5 round 1c status: Wiring 4c (partial: qmisc's 319B6)

Now real: qmisc's move to a quest place (319B6) runs its region loads
1DD39, the move 876AD and the dungeon load 86794 through three new
QcomHooks methods - `region_table`, `relocate`, `load_dungeon` - whose
defaults are the ports, through `qcom::Enter` (the arrival code's
unported callees by address, the fatal box as 50069, the discovery bits
1DC12 ported, 86314 ported, 1DF7F by address); the block builders go
through two more, `town_blocks`/`dungeon_block` (the ports by default).
Tests whose generators stub these answer them by address (tests/qcom;
tests/qmisc's synthetic lines).

Shared: gen_enter's stub lists, step builder, region-case set-up and
digests are harness/entercase.py (test twin: tests/common's
build_steps); enter.txt byte-identical.

Cases: gen_qmisc's 2000 lines unchanged; after them, own streams on
RegionWorld sessions (17, 23, 5, with POLITIC/CLIMATE): aim 1, 150
cases - places mostly dungeon locations (319B6 loads the world's
dungeon after placing the player; elsewhere 'Invalid dungeon ID.'),
some in another region (86314 real, 1DF7F stubbed), some missing: 89 ok,
59 exits, 2 faults; aim 2, 30 - a region with no MAPTABLE, the place
often 0 (a run on past the box would find it in the freed table); aim
3, 30 - the entity at x != z (C2D81's arguments). gen_qmisc 29 s.

Mutations (tools/mutate.py): 319B6's 12 wiring mutants and the Enter
adapter's 7: all caught but two, unobservable - the early return after
the second 1DD39 (the current region's table always exists, so its only
None is a fault, and a faulted guard gives None whatever runs after)
and after 876AD (with the builders stubbed its only None is a fault; a
real town builder's box inside 876AD is not reached by this generator).

Left (each needs a new session in its generator, not an aim block):
- crime's 876AD (CrimeHooks::leave_building, 20C87 from indoors):
  gen_crime/tests/crime run on a bare machine without the object system;
  the court after it needs the faction tree and the time stubs on a
  RegionWorld.
- disease's 876AD/1E34D/86397 (CurseHooks::place/load_location/
  free_location, 66352's burial): reached after 7620h minutes of time
  passing, inside gen_diseaseday (the slowest generator); qcom's Ports
  and guildsvc's Via forward the same CurseHooks.
- save's 876AD (TreeLoadHooks::load_area in load_game 7A983): needs
  tests/saveload's session on a RegionWorld.
- qcom's Loader (quest set-up's 87F76/1E3D3/86397 by address): the
  routines run for real in tests/qinit; here gen_qcom's quest session
  would need RegionWorld's map and MONSTER.BSA/CLASS files.
- 876AD's exit through a real town builder's box inside 319B6 (the
  builders are stubbed in gen_qmisc's region cases).

## 16. Audit 5 rounds 6 and 9 status: object placing, shelves, the town map's notes, looks from outside

Ported:
- keep.rs: automap.c's town map notes - 287BD (`mark_place`: a building
  record's name, 8BD50, noted in the at%05d.atf file of the world's id
  kind, loaded into [195C44] after its 50000 bytes are cleared, unless the
  name is there; written back), 281AF (`notes_length`, stops at a zero
  byte), 284DA (`has_note`, stops at a zero word: kept), 2829B
  (`add_note`).
- itemgen.rs: equip.c's 5EE0C (`stock_shelf`: a shelf filled from the
  stock list of its shelf kind at 186483 by group, chance and the items'
  rarity against the quality; groups 6/0Ch swapped in the list itself by
  the player's sex, kept) and 5F0E8 (`stock_books`).
- building.rs: click.c's 7653C (`look_at`: a block's object looked at from
  outside - the map note, the name, the hours of a closed building; a
  kind-38h object on model 1A1h/27h is 1D739) with the activate targets
  75E7B (7653C), 7606C (nothing) and 76503 (7653C below screen 4).
Coverage 1414 of 3056 functions after merging master.

Wired: building.rs's enter_house runs 5EE0C, the house door on foot 287BD,
activate 75E7B/7606C/76503; ByCall gains TextHooks. gen_building drops
those stubs (1D739, 2CE9E stubbed instead), gen_click drops 5EE0C.

Cases: gen_keep's note block (own stream, 300 after the 2500 random lines:
'note2' runs it twice so the second finds the name; notes files with a
zero-low-byte x; the buffer filled first except for TEXT.RSC-named
records, see below). New gen_stock (1500 random + 300 aimed with a
synthetic list put in the table: chances from 80h, groups without an item
list, item indexes from 8000h, shelf kind 0). gen_building aim 5 (120:
looks from outside).

Mutations: keep.rs 25/34 (8 unobservable: five call-site notes the next
checked call overwrites, dx's sign - only bits 6-21 reach the stored
word - and load_file's/write_hd's None after exists_hd opened the same
path; 1 did not build, its twin dz equivalent the same way); itemgen.rs
42/44 after the aims (the outer fault check: the latch stays set and the
item loop's own check returns None the same); building.rs wiring 25/29
after aim 5 (three dropped ?s whose None is a fault or an unreachable game
end, and kind < 0Eh vs <= 0Eh: kind 0Eh's hours are 0-25).

Port fixes: 5EE0C's list or item template past memory faults on its read
in the original; the port's guarded reads gave 0 and ran on until the
pool ran out - the loops now stop at the latch.

Found, then fixed: 8BD50 on a TEXT.RSC-named record (bit 8000h) reads
TEXT.RSC's directory into [195C44] via 3D412; with old bytes in that
buffer the port and the original parted. Root cause: not the DOS models
(both agree - [195D6C] is 0 in the pool session, stdin, and Watcom's
read gives 0 bytes without touching memory), nor low memory, but 3D412's
directory size: it is read (2 bytes) into a stack local [ebp-18h], and
when the read gives nothing the original takes that slot's stale word
(6E44h on the first call in this session - 4704 entries of old bytes
searched - and 0 on a second, the first call's quotient), where the port
read its stand-in slot 3E8C00h. Fix: TextHooks::dir_stale, the slot's
word before the read (default: the stand-in slot, so nothing else
moved); gen_keep captures it at 3D43Ah. gen_keep's aim block 2 (own
stream, 120 lines after the note block, which is byte-identical) takes
the combination block 1 keeps out, half of the filled cases with the
record's id planted in the old bytes at an entry 4448..4703 (or lower),
so a match makes the record's length garbage and its allocation fail.
Mutations: text.rs 5/6 (the miss, the word ^ 1, is equivalent: only
size / 6 is used, and 6E44h/6E45h and 0/1 give the same counts);
quest.rs's RealSymbols forwarding of dir_stale 0/1 - no RealSymbols user
supplies stale words yet, so the inner default answers either way.

Same class elsewhere (stale stack the port doesn't model; the generator
kept out of it or the port gave None) - all four now removed, each
avoided case back as an aimed block on its own stream (earlier lines
byte-identical), the stale words captured (or planted) at the read and
fed back by the test in order, failing on a count mismatch:
- gen_magicitem: 60430 sets its group [ebp-1Ch] only for categories 0-2.
  item::ItemHooks::group_stale (default None); captured at 60540 when the
  category [ebp-30h] is above 2; the 35 old 'stale' lines now compare.
  Aim 1 (300): ordinary records of category 3+, indices past the
  ordinary records, tables with none; aim 2 (200): groups planted in the
  slot - lists pointing past memory (5E450's walk faults: random_item's
  list walk now stops at the fault latch; the test guards each case),
  4/5/0Bh, 6/0Ch with high bits (the dword compare). 8/8 caught.
- gen_diseaseday: the cures 67309/6691F fill (record, saved class,
  disease) - 67309 [ebp-1Ch]/[ebp-28h]/[ebp-2Ch], 6691F [ebp-18h]/
  [ebp-24h]/[ebp-28h] - only when the walk finds them.
  CurseHooks::cure_stale (default None; Via/Cure/Ports don't forward it -
  no test of theirs supplies stale words); captured at 67317/6692D;
  50069 stubbed (fatal_box). Aim 1 (200): the cures without the saved
  class/vampirism/disease records; aim 2 (100): the werebeast cure with
  one of the player's objects planted as its saved class (the stale
  words this session leaves - code address 8DD09h, the stack, freed pool
  blocks - fault in the tree delete). 10/11 caught; the miss, the
  werebeast's record taken as disease + 47h, is equivalent: 67270 needs
  a werebeast disease, so the walk always finds it and its record.
- gen_guild: not observable after all. 700EE's skill [ebp-18h] is stale
  only when no skill beats -1, and its only callers (6FF7E, 7000C) pass
  it as the skill a second call skips, which then finds none either:
  both go on with -1. best_skill returns (-1, None); join_check/rank_for
  no longer fail. Aim (300): skills mostly -1 or below, or one above.
  5/10 caught; the 5 misses are equivalent: the skipped skill's
  placeholder (0, 13h for FFFFFFFFh - the proof above), and best's start
  (0, -2) and `>=` for `>`, which change only values at or below 0 or
  which of two tied skills wins - every caller collapses those
  (threshold gives index 0 for any value <= 0, its table bytes being
  unsigned; 6FF7E only asks < 16h and < 4; a tie's second call finds the
  other at the same value).
- gen_loadvars and gen_factxt: 1CA8C's count [ebp-1Ch] and record
  [ebp-80h] (5Ch bytes). FactionLoadHooks::saved_stale (default None).
  This session's stale count with the save gone is 190FE4h (the original
  repeats the same failed read and copy past any budget), so the aimed
  blocks plant a count (0..6 or negative) and record at 1CAA7: loadvars
  60 lines with the save gone (1CA8C for real), factxt 150 short saves
  (count cut, records missing or cut). 7/7 caught.
gen_click and gen_effect already capture or plant their stale words.

Left:
- support.c 7D819 with its sweep 7DC28 (the frame's walk of the objects
  about the player: nearest creature/person 7DB77/7DBDC, people counted,
  2586B, markers through 2599F (mplace, creature placing), 85992/8591A,
  doors' lists 1996F4): not started; its callees 2599F, 85992, 8591A,
  26081, 2257C, 79913 are unported - state at the edges, after the
  creature-placing work.
- 287BD's other callers: talk's TalkHooks::reveal (talk's session has no
  map; tests/talk scripts it), arrive's guild_marks (EnterHooks has no
  TextHooks; unreachable with the shipped RMB data), attack.rs's (680).
- Click leftovers 76A8F/9A7B8/5FE55/612A1/744FD/74589 and talk 17A61/
  3E7D7/411BF; the 5 open click.rs misses of §10 (item-taken event,
  break-in window ?, person's ?): not attempted.

## 17. Audit 5 round 7 status: damage and crime leftovers

Ported:
- crime.rs: 217E7 `serve` (prison: PRIS00I0.IMG loaded, its palette's
  300h bytes times 4 and set (CD33A), then per day 4AB2F(5A0h) for real,
  the picture copied to the back buffer, "%d days until freedom" into
  1903A4h (A0ED9 + sprintf) for the text box 7CA85; both screens cleared,
  4FF2E, the picture freed, the play flags restored, the shake stopped
  (10FF4, inline) and the vitals restored (21775)); 9A744 `put_out`
  (objcode's 9A139 for real, the camera to the marker, [1940D5] bit 2);
  the clearing walk `clear_guards` (8E3F7 post-order from the world with
  the callback 20C55: kind-12h objects queued for deletion, 7D6EA).
- sound.rs (new): 6974E `play_music` (the song by name; the driver by
  address).
- damage.rs: 40AFD `guards_near`, 40FC1 `surrender` (YieldHooks: 2ECBE,
  20C87), 2F3FA `hurt_flash` with 10F9A `shake`, 2F369 `black_out` (the
  view cleared, 4AB2F(4EC0h) - two weeks - for real, the clock waited on);
  `ScreenHooks`, the presentation by address.
- quest.rs: 342E3 `building_keeper`.
- effect.rs: 5A9F8 `strike_cast` (the player's weapon casting).

Wired: crime.rs's court calls serve, put_out, the walk and the music for
real; CrimeHooks lost sound, walk, put_out and serve (presentation through
ScreenHooks). The others are ported and tested directly but their
callers still reach them by hook:
- damage.rs's 40AFD, 40FC1, 2F3FA, 2F369 and 5A9F8 (effect.rs) are still
  DamageHooks/HitHooks methods (guards_near, surrender, player_hurt,
  black_out, strike_cast) answered by dmgstubs in eight generators
  (blow, death, effect, attack, click, frame, diseaseday, ...): making
  them real needs those generators to drop the stubs and their worlds'
  people lists, view records and spellbooks to be valid; surrender also
  needs crime's 20C87 behind DamageHooks.
- 342E3 is TextHooks::building_npc and a call by address in time.rs,
  rumour.rs, invwin.rs and enter.rs; eleven generators stub it
  (timestubs among them).

Cases: gen_crime's main stream changed (the four stubs replaced by their
callees' stubs; crime.c's own-stub range now 20B00..219B8; more state
zeroed and digested; step cases 1e9 instructions); a 600-case aimed block
(seed * 1000 + 1) calls each routine directly (guards, yield, flash,
black, keeper, putout, song, serve, walk). gen_effect: 2000 lines
byte-identical, then 300 strike cases on their own stream.

Mutations: (tools/mutate.py, final vectors)
- damage.rs 34 of 36: the two misses are 10F9A's halving (`/ 2` vs `>> 1`)
  and its odd fix-up (+1 vs -1): its only caller passes the clamped
  amount times 8, positive and a multiple of 8, so the half is even.
- crime.rs 40 of 47, and 2 of 3 sharper ones for three flag mutants (1 to
  2) that the readers (tests for zero) cannot tell apart: 217E7's opening flags 1962B0
  and 1962A4 are caught when cleared (time passing reads both as
  nonzero); 196294 is read by nothing between its two writes and ends 0;
  the `?` after a day's time passing: serve is guarded, and the only None
  time passing gives here is a fault, latched, so the guard answers None
  either way; the screen copy's size and checker line and the A0ED9 line:
  the final checked memset (line 18Eh) overwrites the checker's record
  and clears the whole screen before anything reads either.
- sound.rs 11 of 12: strcpy's size is only noted with the checker on.
- quest.rs 22 of 22.
- effect.rs 13 of 15: the spell object's id (freed blocks are filled
  with 96h, and cast's copy takes a new id) and the copy's checker line
  (the deletion's checked fill overwrites it).
Earlier sweeps found gen_crime never digested the checker's record
(188A90h, now digested) and the aims lacking: a yield flag of 2, a
clock jump past 2^31, faulting time passing and marker walks, a null or
freed prison picture, a building id of 0 against null people, music on
in a court opening, an escape over a world of creatures, an unused
spellbook entry with the same id, and effect 2 none.

Kept bugs: none new. Surprise: a strike case cured the player and the
equipment coming off and on gave a numbered message; effect.rs's Cure
adapter had it unreachable (now DamageHooks::message_id).

Not ported: 797E2 (a 1Ah/6 weapon turns what it strikes: creature.rs's
78566 needs CreatureHooks/MONSTER.BSA, gen_creature's session) and 20057
(a wrapper of map.rs's 2010F `terrain_at`, already ported: its hook sites
in save/qcom/travel only need wiring).

## 18. Audit 5 round 5 status: guards in the worlds (partial)

Ported (src/guards.rs): 410D7 `dress` (a person's look: one in 32 the
picture 18Fh with +16h bit 6 cleared, else the climate's terrain kind's
look row at 17B667 for a random sex, +15h bit 14 / +49h bit 4) and 4083A
`free_spot` with its callees - 2021B `ground_kind` (XnGine C2D81's
location id, `location_at`, matched to the four quarters at C2893, the
terrain map byte & 3Fh, FFh when no quarter holds it), 404D9 (the cell
and its eight neighbours empty on the town cell map [196DA4]), 406DC (no
other person within 40h by C7FD9), 23DE0 (no creature within 32h and
0..64h above; the camera is written into the list's slot past the last
creature first, and the one found goes to [195C48]), and 40983 (a wall
of 1..63h on the line from the camera's cell, f32 steps at the runtime's
53-bit precision, chopped by A167C). GuardHooks' `dress` and `free_spot`
now default to these. Also 797E2 `creature::transform` (a 1Ah/6 weapon
turns what it strikes into one of 17 monsters at 187A12 unless its +40h
word has bit 1000h; flag +41h bit 4; a health drop comes back to the
weapon as condition through 60270 with a negative wear).

14B45B (XnGine's ground height) stays a hook: it builds a triangle at
14A100 from the terrain map and interpolates (14C021) - 3D, no game
state.

Cases: gen_guards' 1500 random lines unchanged (410D7/4083A's stubs pass
through in the aimed blocks); aim 1 (seed*1000+1, 400 lines) runs them
for real on a synthetic town cell map and XnGine terrain map, directly
and through 401F1 and 40C87(1); aim 2 (seed*1000+2, 300 lines) reaches
each stage of 4083A on an empty map: the camera off the near edges,
people at 3Fh/40h/41h, a creature or the camera at height 0/64h/-1/65h
and distance 31h/32h, turns of 18Fh/190h/191h, planted cells of
63h/64h/65h on 40983's line. gen_creature: case(n, r, aim); its 1000
lines unchanged; aim 1 (300 lines) calls 797E2, 40% of the turnable
cases first probing the new health (snapshot, restored) so the health is
unchanged and the weapon at condition 0.

Mutations: guards.rs 56 of 62 caught after the aims; the 6 misses are
unobservable: 2021B's FFh vs FEh (its only caller tests for 0);
`c == obj` vs `&& c != 0` (no caller passes person 0); the line length's
`>` vs `>=` (equal lengths); the facing's sign extension (62EF7 masks
with 7FFh). Two more f32 ones count as unobservable for cell-sized
coordinates: f32 vs f64 division (for denominators under 2^9 the
quotient's binary expansion has no run of 28 equal bits, so no double
rounding) and c vs (c as f32) in a step (exact below 2^24; above, the
walk is 2^24 steps long, past any budget). creature.rs 797E2: 16 of 18
caught; the misses are the new health's sign (monster health is at most
255*8+255) and the `?` after 60270 (a negative wear never breaks).

Kept bugs: 404D9 steps neighbouring rows by the map's height though the
rows are a width apart.

Left: the guard callers' generators (click, rest, enter, talk, attack,
invwin, building, keep, restloop, newgame) still stub 40C87; in the game
the frame's adapter already sends rest's warning, click's and the
attack's guard calls to the real guards::send, so what remains is test
coverage: each needs a pool + MONSTER.BSA session (an aim block, as
gen_guards'), and 135D00 answered with a texture record (common::
time_call answers 0, which would leave 78566 waiting). The frame, time
and arrive adapters still answer 410D7/4083A by address (their
generators stub them); the real defaults need a region record, cell map
and XnGine quarters in those worlds. 797E2's callers still reach it
through DamageHooks::transform (frame by address).

# Coverage audit 6 (master 7e716e3)

tools/coverage.py: **1424 of 3056 game functions, 344992 of 673012 bytes
(51%)**, up from 1370 / 327 KB at audit 5 (+54 functions, +18 KB). Audit
5's queue is merged except the parts noted in §3: wiring 4 (a, b, c in
part), wiring 5 (part), town blocks, dungeon blocks, runspell, object
placing/shelves/looks (part of 6 and 9), damage and crime leftovers.
Also since audit 5: harness/regionworld.py (a real region's session),
harness/entercase.py, harness/fastobj.py (the object system's two
quadratic leaves natively, opt-in, never in object-system generators),
the fatal box in object.rs's pool, stale-stack capture in place of five
case avoidances (§16), and tools/mutate.py's hang/BUILD/lock fixes.

## 1. Remaining per module (bytes left, largest first)

A module runs from its first string-citing function to the next module's
start (re/modules.txt), so it takes the unnamed code after it. Kinds as
in audit 5.

| module | fns | bytes ported/total | left | kind | what is left |
|---|---|---|---|---|---|
| xxdef.c | 76/458 | 10780/64552 | 52.5 K | C | x87 float, the rest of stdio, DOS/BIOS calls |
| travel.c | 50/211 | 5813/31916 | 25.5 K | P | the travel map screen |
| text.c | 14/44 | 4499/15422 | 10.7 K | P | windows and message boxes 3EDF4/7DE23 |
| xerftrc.c | 19/125 | 3872/14743 | 10.6 K | C/P | error and trace reporting |
| colstuff.c | 1/17 | 978/11319 | 10.1 K | E | collision and movement 2294E and kin |
| support.c | 29/86 | 4647/14162 | 9.3 K | M | the frame's sweep 7D819/7DC28 (callees 2599F, 85992, 8591A, 26081, 79913 unported), the message line (P) |
| automap.c | 21/62 | 3040/12353 | 9.1 K | P | the automap screen |
| itemmakr.c | 13/47 | 2959/12038 | 8.9 K | P | screens |
| intrface.c | 2/39 | 427/9489 | 8.8 K | P | HUD screens |
| click.c | 27/71 | 7340/16381 | 8.8 K | M | 76A8F/9A7B8/5FE55/612A1/744FD/74589, screens |
| sheet.c, note.c, options.c | 5/109 | 1687/22240 | 20.1 K | P | |
| init.c | 8/29 | 2543/9080 | 6.4 K | M | data loading 4ED36 (XnGine set-up), shutdown 4F5F3 |
| sky.c | 1/16 | 275/5801 | 5.4 K | P | sky drawing |
| args.c | 9/12 | 3429/8885 | 5.3 K | P | debug/cheat keys 830C7 |
| custom.c, generate.c | 44/93 | 9728/19936 | 10.0 K | P | class screens |
| kludge.c | 4/28 | 654/5692 | 4.9 K | - | debug kits (dead) |
| sound.c | 1/24 | 149/4854 | 4.6 K | P | the sound driver |
| objlib.c | 4/24 | 1750/6279 | 4.4 K | P | 85407 model cache, 86149 camera light (judged P in §8) |
| inven.c | 82/101 | 24542/28791 | 4.1 K | P/M | the transport screen 98651.., pictures |
| talk.c | 69/97 | 23049/27230 | 4.1 K | M | 17A61, 3E7D7, 411BF (TalkHooks), topic redraw 15176 (P) |
| equip.c | 26/46 | 12130/16037 | 3.8 K | P | item pictures |
| bank.c | 19/30 | 2392/6109 | 3.6 K | P | amount input, confirm |
| mplace.c | 2/11 | 383/3902 | 3.4 K | E | placing in blocks 25BDD |
| potions.c, loadsave.c | 34/57 | 12667/18520 | 5.7 K | P | the potion maker and save-list screens |
| profile, pflc, intro, char, keys, question, logbook, book, icons, sosez, inpstr | | | ~37 K | P | |
| disease, engsupp, objcode, guilds, picklist, damage, qcom, spells, tavern | | | 1.7-2.5 K each | M | small leftovers (§3) |

Of the 328 KB left: **~75 KB in G/M modules** (down from ~93), ~150 KB P,
~63 KB C runtime, ~13.5 KB engine, plus XnGine's 81 KB.

## 2. Hooks still standing

95 unported routines (26.2 KB) are named in hook traits (down from 104 /
28.6 KB); 110 ported routines (42.4 KB) are still named in some trait
(an adapter's forward or a by-address default - §3). Most named
unported:

| routine | traits | what | kind |
|---|---|---|---|
| 69938 | 12 | sound | P |
| 12B136, 12DB50, 7CA1F, 7CB4F, 7D3CA, 7D62B, 728D2 | 3-5 | input, pick lists, question box, weapon pictures | P |
| 3EDF4, 7DE23 | 4 | message windows | P |
| 41347 | 4 | a person/creature placed in 3D (attack, click, enter, talk) | M |
| 20057 | 3 | terrain at a map square (qcom, travel, tree load): wraps the ported 2010F | G, wiring only |
| 23C72, C2000, C2043, C2D81, C2FF5, 219B8, 23EC2 | 1-3 | line of sight, heading/step, block lookup, moving with collisions | E |
| 58E15 | 3 | the paper doll (1994) | P |
| 135D00, 135DE4, 135E39, C7F07, 85163, CD20E, 144FB4 | 2-3 | XnGine pictures, matrices, models | E/P |
| 13F4B, 2F72F | 2 | activate parts, knock-back | M |
| 77960, 14B45B | 2 | creature place, ground height (guards, town) | M/E |
| 9A6D0, 4A748, 59973, 92349, 4F3F6 | 2 | marker, rumour pick, talk/click screens, shelf, break | M/P |
| 17A61, 3E7D7 | 1 | talk's topic lists | M |

## 3. Wireable now: ported routines still reached by a hook or by address

From the "left / still by address / not wired" items of audit 5 §8-§17:

- **Damage callers (§17)**: 40AFD guards_near, 40FC1 surrender, 2F3FA
  hurt flash, 2F369 black-out, 5A9F8 strike_cast are still
  DamageHooks/HitHooks methods answered by dmgstubs in eight generators
  (blow, death, effect, attack, click, frame, diseaseday, ...); surrender
  also needs crime's 20C87 behind DamageHooks.
- **342E3 building keeper (§17)**: TextHooks::building_npc and calls by
  address in time, rumour, invwin, enter; eleven generators stub it
  (timestubs among them).
- **20057 terrain (§17)**: wraps map.rs's 2010F; hook sites in save, qcom,
  travel only need wiring.
- **876AD area entry (§15)**: crime (gen_crime has no object system),
  disease (the vampire burial after ~21 days in gen_diseaseday; qcom
  Ports and guildsvc Via forward the same CurseHooks), save (load_game
  needs tests/saveload on a real region), qcom's Loader (quest set-up's
  87F76/1E3D3/86397 by address; gen_qcom needs a region, MONSTER.BSA and
  class files), guildsvc. Each needs a new session, not an aim block.
- **gen_enter's builders (§13)**: its region block still stubs 1EC32/
  35D6D (gen_enter is 50 s alone). fastobj is allowed there (enter does
  not test the object system).
- **A region-backed newgame block (§9)**: 4F4B7 always changes region and
  the real 1DF7F reload runs past the step budget in the file reader.
- **Wiring 5 leftovers (§10)**: the held spell 74024 on a real missile
  object (gen_building needs the missile stubs); frame/attack's stubs of
  7FA4B/87281/28C72; attack/damage's 2F490; frame's 92903 (gen_frame's
  worlds lack the window's pictures and hit map); guildsvc's and qcom's
  922F6.
- **Per-frame input 425F2**: the only caller of 5B24C (recast, §14).
- **287BD's other callers (§16)**: talk's reveal (talk's session has no
  map), arrive's guild_marks (EnterHooks lacks TextHooks; unreachable with
  shipped RMB data), attack.rs's.
- **The frame's sweep 7D819/7DC28 (§16)**: callees 2599F, 85992, 8591A,
  26081, 79913 unported (2257C is ported).
- **diseaseday's held spells**: the generator leaves out type-1 equipped
  items because "starting one (5AFD5) is not modelled" - 5AFD5 is ported
  now (effect.rs), so this is wireable (§5).

## 4. Ranked queue

By game-state value per byte; S (<2 KB new code or a few generators), M,
L.

1. **Verification debt (S/M)**: settle §5's open misses and avoidances
   first - the cheapest gain in what the vectors actually prove (click's
   item-taken event: find out why find() misses the aimed quest object;
   the break-in window's and person's ?; building's load_automap ?
   with a pool sized to fail at the automap; qinit's tries >= 32h;
   quest's RealSymbols forward; diseaseday's held spells now that 5AFD5
   is ported; gen_itemgen's dropped hang lines emitted as compared hang
   lines).
2. **Damage-callers wiring (M)**: drop dmgstubs' 40AFD/40FC1/2F3FA/
   2F369/5A9F8 in the eight generators whose worlds can carry valid
   people lists, view records and spellbooks; 342E3 for real in time,
   rumour, invwin, enter (drop timestubs' stub); 20057 in save, qcom,
   travel.
3. **Wiring 4d: sessions for the area-entry callers (L)**: save on a
   real region (load_game's 876AD), qcom's Loader on regionworld + monster
   and class files (qinit's real defaults through qcom), crime with an
   object system, disease's burial (an aim block that starts near the
   burial instead of emulating 21 days), guildsvc.
4. **Wiring 5 leftovers (M)**: 74024 on a real missile object,
   frame/attack's 7FA4B/87281/28C72 and 2F490 stubs, guildsvc/qcom 922F6,
   frame's 92903 once gen_frame's worlds have the window's pictures.
5. **gen_enter's real builders + the newgame region block (M)**: fastobj
   in gen_enter, then drop its builder stubs; a newgame block whose
   region change reloads a small region (or a snapshot of a loaded one)
   inside the step budget.
6. **The frame's sweep (M)**: support 7D819/7DC28 with 2599F, 85992,
   8591A, 26081, 79913 (read first: some are XnGine) - the per-frame walk
   of objects near the player.
7. **Talk and click leftovers (S/M)**: talk 17A61/3E7D7/411BF, click
   76A8F/9A7B8/5FE55/612A1/744FD/74589, 287BD from talk's reveal and
   attack.
8. **Per-frame input's state part (M)**: 425F2 - the key-to-action
   dispatch (recast 5B24C and others); key reading itself stays a hook.
9. **41347 and 13F4B/2F72F (S/M)**: a person/creature placed (4 traits),
   activate parts, knock-back - read first for the state/3D line.
10. **Links' per-frame motion (M, mostly 3D)**: 64708/6480F and the
    per-kind handlers, collisions as hooks.
11. **Fault lines that compare state (M)**: §6's tests with hundreds of
    fault lines (text 681, frame 410, time 234, career 217, stock 203)
    compare only "fault"; comparing the state written before the faulting
    access would check real code those lines run.

Not queued (presentation or engine): the transport screen, potion maker
and save-list screens, 58E15, CB552, 2294E, 4ED36, 4F5F3, 830C7, sky
drawing, the sound driver.

## 5. Verification debt

Open mutant misses (reachable, not caught, not proven equivalent) and
generators that still keep cases away from a port/original divergence.
Classes: **stale** (an uninitialised local the port doesn't model - fix
by capture, §16), **env** (the divergence depends on the emulator's own
layout, e.g. its stack, so no game state can match it), **gap** (a real
gap in the cases or the port).

| item | where | class | note |
|---|---|---|---|
| item-taken event's ?, kind 3/4, second argument 0/1 (3 mutants) | click.rs | gap | **caught** (5b28c26): block 1's quest object at LIST+40h sat inside LIST's own +3Fh dword, so its kind byte broke the link; aim block 2 puts it at +80h, and links a non-matching entry past memory for the fault |
| break-in window's ? | click.rs | gap | **caught** (5b28c26): pile 196120 links past memory, window refused, deleting its contents faults inside 922F6's guard |
| person's ? | click.rs | gap | **caught** (5b28c26): the quest list faults inside 751DB's guard; the miss also needed tests/click.rs to fail a port carrying on where the original faulted (it compared only calls and digests for ops with no result value) |
| load_automap's ? | building.rs | gap | its only None besides faults is the exhausted-pool box in the automap object; needs a pool that fits the dungeon load but not the automap. SETTLED (debt round 3, dfae3ab): **unobservable** - after a dungeon load that succeeded, 86794's 28EAA has found or made the automap object of the world's class, so load_automap's 28F56 always finds that object and never allocates; its other Nones are faults inside the door's guard (None either way) and a sprintf/path of the fixed name at%05d.amf (no directory: path() can't fail). gen_enter's aim 4 (45 doors, automap file planted, pool left 200h-3000h) reaches the exhausted pool's box inside the load (86794 -> 28EAA -> 27515 -> 8DB21, by a caller probe), which catches the load's own find_automap ? (newly) |
| 31B8A `tries >= 32h` | qinit.rs | gap | SETTLED (caught): gen_qinit aim blocks 3 and 4 (own streams, seed*1000+3/+4; the 756 earlier lines byte-identical) run one place (+02 101h, +04 -1) over scripted areas - 1E3D3 gives location A (every building strict-fit, every id held by a running quest's places) or B (nothing fits) by the drawn index (B for index % K == K-1; K 2 in block 3, 100..200 in block 4), 86397 only clears the area. Block 3: 27 of 40 cases meet a B draw at exactly 31h collisions; block 4: B rare and A's records under kind 11h, so after -6 (a B draw past 50) A draws keep colliding - 6 of 24 expose the count's reset. tools/mutate.py: `>= 31h`, `>= 33h`, `> 32h`, the dropped reset, `+= 2`, `< 99`, `<= 100`, no 100 limit, strict dropped, `!= -5`, FFFBh - all caught |
| RealSymbols' dir_stale forward | quest.rs | gap | no quest-path test supplies stale words yet. SETTLED (debt round 3): **unobservable today** - RealSymbols has never been constructed (src, tests or harness) since it was added (6319860); it's a public adapter for a future caller. Whoever first uses it must supply stale words in that test |
| newgame dungeon id -1 vs 0 | newgame.rs | gap | synthetic worlds fail both lookups into the same box (§9). OPEN (debt round 1): with MAPS.BSA open the two differ (-1 looks the world's id up, 0 reads location 0), but newgame's pool session lacks the disk layer RegionWorld sets up (data paths, file/dir registries, MAPS.BSA added, the work buffer) - a newgame-local 'M' step mirroring regionworld's open on both sides is the way. SETTLED (debt round 3, e650d1b): **caught** - gen_newgame's aim 1 runs the dungeon start on regionworld sessions (17, 23, 5); 86314 frees the location table, and the 1DF7F stub (logged 'R') re-reads the region by jumping to 1DD39 (map::load_region on the port's side). All 60 end in 'Invalid dungeon ID.' (the world's id isn't a dungeon of these locations); with 0 the port would load dungeon 0 and carry on |
| enter's region block stubs the builders | gen_enter | gap | **done** (96230b5): aim 3 runs 1EC32/35D6D for real from 866B4/876AD (fastobj; 30% broken block names); builder wiring 7/7 caught from enter; gen_enter 57 s alone |
| unused strike spell ids left out | gen_effect | env | the original's search runs past the book into the emulator's stack. SETTLED (debt round 1): not env in this layout - the search ends in the generator's blocks or the pool arena (held alike by the port) or runs off memory; aim block 3 (200 cases: 186 fault, 8 ok, 6 garbage). The stack it crosses held no entry in use in any case; one that did would fail its line. Also fixed: the garbage check read 5A9F8's record after its deletion (96h fill) |
| a material walk that never ends: case dropped | gen_itemgen | gap | should be a compared hang line (result only), not dropped. SETTLED (debt round 1): a hang now prints a result-only line; none occurs - the walk always ends (218 of the 256 bytes from 186591h are nonzero, the roll is at most 256), vectors unchanged |
| a faction made its own enemy: case dropped when it hangs or overflows the stack | gen_world | env | deep recursion runs into the emulator's stack; 0 dropped at 7e716e3. SETTLED (debt round 1): a real PORT bug - on such a case the port overflowed the Rust stack (seed 3 has six). Faction walks now bounded (faction::WALK_DEPTH/WALK_STEPS, a latched fault), politics::search's sibling loop too, world::update guarded, pick stops at the fault: None. Generator: hang lines, a canary band 64 KB down the stack catching overruns that unwind 'normally' (the tree lies below the emulated stack here), TB flush after an overrun. Aim block 1: 300 constructed self-enemy cases, 17 hang lines; 6/6 mutants |
| type-1 held spells left out of equipped items | gen_diseaseday | gap | "5AFD5 not modelled" - it is ported now. OPEN (debt round 1): with 5AFD5 stubbed (as called from 96CCF) a held spell's object is left unstarted and the run then jumps to 10000h (Hang, after burning the 50M budget and 3 GB of call log). Covering it needs 5AFD5 run for real in gen_diseaseday and disease's Equipping::start_spell calling effect::start - CurseHooks has none of the effect/damage/missile/item hooks that needs: a wiring round SETTLED (held-spells round): **wired and covered** - CurseHooks::start_spell (default: by address, as before) and effect::start_held (shared with RealInv); tests/diseaseday's held lines run it for real through an EffectHooks recorder. Cases: gen_diseasespell.py (gen_diseaseday's block 3, PART 'spell', 120 lines, 13 s; diseaseday.txt byte-identical), each case on a fresh session stubbed as gen_effect: cures with items holding crafted spells (spellbook entries 0..2), the 5Ch change of shape aimed (30%), the item's existing held spell planted so taking it off frees a 96h block, and aimed target flags past the spell. Mutants: the wiring 4/4 (start_spell's None, its faulted flag, 96F95's address and call - a held spell's cost can now wear its item out, so Equipping::break_item goes by address instead of unreachable); 5AFD5's dispatch 13/16 against diseaseday (the change of shape, target kinds, listener copy). Misses: forced 1 for kind 0 is equivalent (spell_lands answers 100 for kind 0 before reading anything; only the port's landing slot 3E8000h, which the original keeps on its stack, differs); dropping 5AFD5's cast_queued and start_held's target offset are caught by tests/effect; start_held's stale word -> 0 is missed by both tests (still open: the aimed flags at +118h don't decide the landing chance in any case yet, not established why). SETTLED (copy round): **caught** - block 3's flags went on the old held spell's object, which taking the item off frees and fills with 96h before the new spell lands there: every own-record landing read 96h (bit 2, absorption, which overwrites the chance). Aimed block 5 (seed*1000+5, 60 lines): a silent dry run finds the object the first own-record landing reads, then the same draws run again with reflection/resistance (4, 8, 0Ch) and no resistance bits planted there ('@aADDR:V' pokes), no old held spell, every record kind 1/2 with no child list: 12 landings decided by the stale word. Mutants: stale -> 0 and -> 100 caught; stale ^ 1 missed (reachable, not aimed: it shows only when the 1-100 roll lands exactly on the new value; 100 vs 101 never) |
| text adapters' building_npc -> 342E3 (4 mutants) | time.rs, rumour.rs, invwin.rs, building.rs | gap | OPEN (damage-callers round, audit 6 §9): the four adapters now call the real keeper, but no vector reaches 342E3 through them (a passive hook counted 0 entries in time, rumour, invwin, qcom, qmisc, guildsvc, click, tavern, textrsc, story); a case needs a text code naming a building's keeper (%-code via 8BD50) in each of those sessions. SETTLED (keeper/latch round): only %cpn, %loc, %dbl and %pqp reach 8BD50's default arm (kinds 4, 11h on) and so 342E3, directly or through %n ([195F5C]'s record), %prn (1FA4h) and %pen. **building: caught** (2db9570) - gen_building aim 6, a house-kind record looked at (7653C) with a quest person or place keeping it (84 person, 32 place); the quest object at LIST+80h, since at +40h its kind byte lands in LIST's +3Fh child dword. **time: caught** (5217c33) - gen_time's keeper block: TEXT.RSC opened on both sides (the session had none: no rumour ever expanded a code), ten regional factions of power 0 and the royals (2Ah, 6Ch) at 30000 so each region's turn says crime rumour 582h (%n), [195F5C] = 105h (record 261, %cpn), and 342E3 no longer stubbed in gen_time. **invwin: unobservable** - its only text is the fixed 'Equipping %it' (177099h), and %it's result is copied, not expanded. **rumour: unobservable** - rumour::ByCall is only handed to 1D766 (quest_rumour: its text comes from the 4A748 hook) and 1D8AD (compact: copies stored rumours, errors only); neither expands text, so its TextHooks exists only because RumourHooks requires it |
| unterminated spellbook name: 5CA87's checked copy diverges | missile.rs | gap | OPEN (held-spells round): with a spellbook entry whose name (+2Fh) has no NUL inside the record, 5CA87's checked strcpy (A0B30 -> A8D01/A8D0E) in the original writes other bytes past the spell record than the port's strcpy_at (seen: 2 bytes differ 59h/73h past +2Fh; the original's copy loop's ECX points into DGROUP 1757xxh, not at the next entry). The game's own entries end their names inside the record; gen_diseaseday keeps +50h = 0 as its curse entries do. Needs its own look at A0B30 with the checker off. SETTLED (copy round): **not a divergence** - A0AD9's copy A8CFD is a plain byte-pair strcpy (`mov cl,[edx]; mov [eax],cl; ...` until a NUL; ECX's high bytes are just the call site's file name 1757F4h), the same bytes in the same order as cstring::strcpy even for overlapping runs. gen_missile's committed vectors already compare 402 of 5CA87's copies, 328 of them of names with no NUL in the record (a probe at 5CB38), all matching. The held-spells round's watch saw entry 3's bytes (+2Fh, +49h) differ: its generator then reused a session between cases, and the curse code writes past names (66853's '$' one past the NUL), so entry 3 carried an earlier case's bytes the test's fresh rebuild didn't - gone since each held case got a fresh session. gen_diseasespell's names may now run on: aimed block 4 (seed*1000+4, 120 lines) leaves no NUL in 70% of the crafted names; a held spell whose type then falls outside the cost formulas or past the appliers' table (5CA87 copying over the spell object's types) prints a 'garbage' line, port None (gen_effect's convention), instead of the generator raising |
| Machine::fatal_box's latch guard | machine.rs | gap | OPEN (outcome sweep): no vector has a guarded fault followed by a box the original never reaches. SETTLED in part (57c82f4): **guard removed - caught** by gen_area's 'wild' lines (1E1F1 with [195C44] off memory: the original faults at the list's read, the port reads zeros to the 'not in the list' box with the fault latched). Port bug found there: clib::read into an off-memory buffer panicked (slice copy); it now latches. **'return false' twin - open**: on a fault line no hook may be called after the latch (the original's calls stop at its fault), so it only shows where the box's caller makes a hook call afterwards; 1E1F1's continuation has none. Candidates: townblock's INVALID box (the next building's XnGine calls) with [[LOCATION]+2Bh] off memory, the frame's refused-door box (135E39 next) |
| link kinds calling 3F09F / 65937 left out of gen_frame's links block | gen_frame | gap | SETTLED in audit 7 §9. Was OPEN (links round, §16): gen_frame logs those two callees with fewer arguments than 6480F passes, so the block avoids those kinds; log the full argument lists in gen_frame (and the frame test) and add them back |

Debt round 1 (after audit 6): settled itemgen's hang lines, gen_world's
self-enemy (a real port crash, fixed) and gen_effect's unused strike
ids (not env); open with a plan: newgame -1 vs 0, diseaseday's held
spells; not reached: building's load_automap, qinit's tries, quest's
RealSymbols (and the click/gen_enter items, left to the guards round).
Harness note: after an overrun into the game's code, restoring memory
leaves unicorn's translations of the smashed code in place - flush
(uc.ctl_flush_tb) as gen_world now does; any generator that restores
memory after a code-smashing case needs the same.

Debt round 3: the eight tests the outcome sweep skipped (building,
qinit, quest, newgame, itemgen, diseaseday, effect, world) now check
exit_code on fault (and itemgen's and world's hang) lines - all passed
unchanged; quest, effect and world don't stub 50069 and a passive hook
over each full run counted 0 box entries, so none mislabels the box.
tests/enter logs a box raised where no hook reaches (the pool's,
fatal_box_unhooked), as tests/building does. Still missed after this
round: Machine::fatal_box's latch guard (no vector has a fault followed
by a box), qinit's tries, diseaseday's held spells (a wiring round).

Counts at audit 6: **10 gap, 2 env, 0 stale** (the five stale avoidances were fixed
in §16). Not counted: digests that leave out boot residue below the
start-up stack (gen_talk, gen_travel - a scope choice, nothing steered)
and gen_text leaving session handlers to gen_textnames/gen_textrsc
(covered there).

## 6. Tests that skip cases without comparing state

| test | lines | why |
|---|---|---|
| dungeonblock | 83 hang | synthetic chain records of no type loop forever (kept bug, None in the port) |
| tavern | 47 hang | step budget; cause still not classified |
| restloop | 28 hang | step budget; cause still not classified |
| qinit | 26 hang | down from 57 (real areas, §12) |
| story | 26 hang | a question not there |
| textrsc | 21 hang | a scan going round forever |
| frame, invwin, keep, quests | 7, 5, 2, 1 hang | runaway walks (kept bugs) |
| all tests | fault lines | result only. Lines containing "fault" (upper bound): text 681, frame 410, time 234, career 217, stock 203, spellbook 158, qinit 138, building 135, textnames 133, restloop 126, moon 100, diseaseday 94, effect 92, creature 79, config 74, custom 68, tavern 64, shelf 59, monster 55, magicitem 53 |

## 7. End state

Audit 5 put the reachable state at 25-40 KB beyond 327 KB; 18 KB has
been ported since (345 KB). Of the ~75 KB left in G/M modules, an
estimated **10-20 KB** is still reachable state: the frame's sweep,
talk/click leftovers, 41347/13F4B/2F72F, per-frame input's dispatch,
links' motion at the edges. That keeps the end of the method at about
**355-365 KB of 673 KB (53-54%)**. Most remaining value is now in
wiring (§3) and verification (§5, §6), which add no bytes but turn
stubbed or uncompared paths into checked ones.

## 8. Generator budget

regen_check (JOBS=4) at 7e716e3: **all 98 generators reproduce**.
Slowest under four jobs: frame 94, crime 89, diseaseday 86, qinit 74,
restloop 68, enter 65, arriveblocks 53, story 51, travel 48, spellbook
48 (s).

Alone (one at a time; another fork's work kept the load average at
3-4): frame **61**, crime 57, diseaseday 52, restloop 51, enter 50,
qinit 43. Over ~60 s alone: **frame** only; crime, diseaseday, restloop
and enter are within 10 s of it.

Speed ideas:
- **frame (61)**: profile per op (HARNESS.md's block hook); a
  dos.Snapshot per world instead of rebuilding it per case; fastobj is
  ruled out (stale stack), so any object-system cost must go by fewer
  objects per world.
- **crime (57)**: the 1e9-instruction step cases (195-day sentences):
  cap most sentences, keep a few long ones aimed at the branches.
- **diseaseday (52)**: 21 emulated days per case; start aimed cases near
  the event instead of emulating the whole span.
- **restloop (51)**: cap typed hours in most cases (audit 5 §7's idea,
  not done).
- **enter (50)**: fastobj is allowed (enter doesn't test the object
  system); it would also make room for queue item 5's real builders.

Budget round (after the damage callers; vectors byte-identical, checked
with cmp; times alone at the load noted):

| generator | before | after | how |
|---|---|---|---|
| enter | 64 s alone (81-93 s at load 5-6) | synthetic half 40 s, region half 26 s, run together at load ~6 | split: gen_enter.py prints its synthetic cases + aim 5 (enter.txt), gen_enterregion.py (PART 'region') the region block + aims 2-4 (enterregion.txt); each block has its own stream and sessions, so the lines are the single run's, split at its markers; tests/enter.rs replays each file in its own #[test] |
| frame | 60.8 s (load 2.5) | 54.8 s | native stubs: stubhook specs may set a constant EAX (Emu.record(set_eax=0)); the plain() stubs without queued answers or side effects (130-odd of 140) no longer call back into Python |
| restloop | 53.8 s (load 3) | 50.2 s | the same, for its no-stack, unanswered stubs |
| crime, diseaseday | 57 s, 52 s | unchanged | emulation-bound (the 1e9-instruction sentences, 21 emulated days); faster means fewer instructions, i.e. different cases - left as audit 6's ideas |

Profile notes (gen_frame, 150 cases, cProfile): before, 7.7 s with a
third in Python stub dispatch (27k _stub calls, mostly plain()); after,
5.9 s: emulation ~1.4 s, remaining Python stubs (stack-argument and
answered ones) 0.9 s, pool-world object creation 0.8 s (the emulated
allocator - fastobj is ruled out by the stale stack), fnv digests of
DGROUP and the arena 0.6 s, boot 0.6 s once. gen_restloop: emulation
6.5 of 15.5 s, Python stubs 2.6 s. gen_click and gen_guild use the same
plain() pattern and could take the same change (not over budget).

## 9. Audit 6 round 2 status: the damage callers (partial)

Now for real:
- **40AFD guards_near, 40FC1 surrender, 2F3FA hurt flash (with the shake
  10F9A):** `DamageHooks::guards_near`, `surrender` (now `Option<()>`) and
  `player_hurt` default to the ported routines; surrender's death is the
  real 2ECBE, its court a new `open_case` hook (20C87), the flash's
  XnGine call a new `screen` hook (CD53C). RealBreak no longer forwards
  the three, so they run with the real item breaking. gen_death and
  harness/dmgstubs.py (blow, attack, enchant, effect, diseaseday) stub
  20C87 and CD53C (logged with the row [14294C]) instead of the three;
  frame.rs keeps its by-address routing, click's and rest's adapters
  never reach them.
- **342E3 building keeper:** enter.rs's 86F50 calls it, and the TextHooks
  adapters of time, rumour, invwin and building default to it.
  entercase.ANSWERED and gen_building drop the stub.

Cases: gen_death plants the people list 40AFD reads ([195B14], 190504;
picture words at C780h/C7FFh, awake bytes) and the flash's view record,
and compares 18DC00.. and [14294C]; aim block 1 (300, surrender: the
player near death with guards about, reputations at -21/-20/-1/0/1, the
yes/no box answered yes, a guard just past the counted list). gen_enter
aim block 4 (200, after a 'synthetic' line): quests whose people or
places keep the broken-into building.

Mutations: damage.rs 44 of 47 (40AFD's `return 2` - both callers test
!= 0; the `?` after surrender twice - its death is the player's, whose
2ECBE branch returns Some, and every open_case returns Some). 86F50's
342E3 site 5 of 5.

Left:
- the four text adapters' 342E3: unreached (a passive hook counts 0
  entries in time, rumour, invwin, qcom, qmisc, guildsvc, click, tavern,
  textrsc, story) - mutants missed, not equivalent; talk (1811 entries)
  and crime (88) still stub it in their own way (time.rs's adapter is
  not on their path: their tests pass with it real).
- 2F369 black_out from monster_hit (HitHooks): two weeks of time passing
  per black-out, and monhit/blow/attack have no time-passing session;
  tested directly by gen_crime's 'black' op.
- 5A9F8 strike_cast from strike_effects: needs EffectHooks (spells,
  missiles, items) that the damage generators don't host; gen_effect
  runs it from its own strike ops.
- 20057 in save, qcom, travel: their generators patch 20057 with a
  terrain formula; the real 2010F needs CLIMATE (a RegionWorld session
  with tables) in each.

## 10. Audit 6 round 7 status: talk and click leftovers (partial)

Ported and wired (click.rs, objcode.rs): 744FD/74589 "You see a/an %s"
(the vowels string [183248] by the name's first byte - an empty name finds
the NUL and takes "an", kept; the creature's name at its resistances'
+1Ch); 612A1 (`to_camera_count`: the list from [19615F] moved to the
camera, counting +17h words equal to [195D54] - click_door's "closed");
76A8F (`contents_to_camera`); 9A7B8 (`ship`: up the camera's parents to
the first with +15h bit 0; a block 2Bh moves the camera to whichever door
marker, 13h or 14h, is farther in height; [1940D5] |= 2) with 9A5EF/9A1F7
(`objcode::nearest`: dx^2 + 2dy^2 + dz^2 through 14BC00; a flat that is
no marker at all counts, kept; the nearest flat noted in [195AF4]); 5FE55
(`fill_chest`: 5FA0E until the chest holds something; dungeons by the
door's building kind via 186605, elsewhere the world block's +22h via
1865F2; outside dungeons tables 9..0Eh add a 1Bh/8 item object that then
stands in for the chest for the 4% 614FB and 2% 45A1D extras, kept). The
new walks run under their own guard. ClickHooks loses describe_item,
describe_creature, closed, ship, fill_chest, chest_opened.
talk.rs: 411BF (`person_face`, TFAC00I0.RCI), 17A61 (`list_line`, drawing
through the new TalkHooks::draw_text) with 5A4A9 (`text_width`);
person_face and list_item default to them.

Cases: gen_click - the six stubs dropped (612A1's list planted at
LIST+200h/+280h by the case number from the still-drawn 'closed' answer,
so the stream doesn't move; 217 results changed), aim blocks 3 (180:
ships' doors, chests on tables 9..0Eh, dungeon chests) and 4 (120: no
door marker, list-only and dungeon-list markers, one kind only, tables
8/9/0Eh/0Fh). gen_talk block 3 (300: face and line ops). All on their own
streams; earlier lines byte-identical.

Mutations: click.rs 39/47 and objcode's search 17/18 after blocks 3/4
(only misses re-swept). Unobservable: the count's +2 (caller tests
nonzero), chest == 0 (its only caller passes an object), the 209h note
(the next search's clear overwrites it), rec 0 -> kind 1 (186605's bytes
0 and 1 are both 17), female & 2 (5FA0E ignores its sex argument), the
artifact argument (5FA0E never reaches 6077F), the 16Bh note (overwritten
by the next checked call). Open (reachable): 5FE55's chance roll at
equality and its 1..100 < 4 at 4 - both need the roll's own value aimed
(a two-pass capture). talk.rs 14/18: >= at equal widths (same store), the
building kind's || (no record reads low memory, cleared in these
sessions) unobservable; open: the restore of the font words
[142940]/[142948] - below DGROUP, outside gen_talk's digests.

Backed out: 4A748/3E7D7 (a running quest's QRC message) were ported, but
on M0B00Y07's message 3EAh (width 100h) the port's expander (text.rs
load_record -> expand) gives None with no fault where the original
finishes - likely the 400h-byte symbol-name frame limit or a neighbour.
Find that first, then wire TalkHooks/RumourHooks::quest_message.
SETTLED (§11): not the expander - a runaway case earlier in the file
left memory the per-case restore doesn't cover; 4A748/3E7D7 ported again
and TalkHooks::quest_message runs them.

Not done: 287BD's other callers - talk's `reveal` (talk's session has no
map: the at%05d.atf notes file needs a world id and the disk layer),
arrive's `guild_marks` (EnterHooks lacks TextHooks for 8BD50) and
attack.rs's call; the rest of the click/talk leftovers listed in item 7.

## 11. The quest-message "divergence" (4A748/3E7D7)

Root cause: not the expander. In gen_talk's vectors a 'garble' case
(134) faults in both, but the port's runaway copy writes 30 MB of text
from 1B6000h to MEM_TOP while the original's stops near 1008000h (239
pages). Fault lines compare the result only, and the per-case restore
(dos.Snapshot / the test's copy of the booted machine) covers
10000h..1B6000h, 3E0000h..400000h and the arena only up to its top - so
the port's leftovers stayed, and a later case's heap blocks (allocated
above the old top) carried them into its digests. Reproduced in isolation
(the qrc case alone passes; 'garble 134' then it fails), bisected to that
line, confirmed by dumping both sides' memory.

Fix (gen_talk + tests/talk.rs, mirrored): after a line whose result is a
fault or the game's end, both wipe what the restore leaves -
1B6000h..3E0000h, 400000h..1000000h and from the snapshot's arena top to
2000000h. The original's vectors don't change (no later original case
read its leftovers); without the wipe the test fails (both wipe mutants
caught). The same leak can hit any generator/test pair restoring part of
memory after a runaway fault line (HARNESS.md now says so); talk is the
only one fixed. Left open: the port's garble runaway runs further than
the original's (to MEM_TOP vs ~1008000h) - a fault-point difference the
result-only convention hides (talk.rs garble, not this round's).

Sweep (one-off, gen_talk QRC_SWEEP=1, not in the vectors): every message
of every QRC (229 files, 3588 messages) through 4A748 at widths 0 and
100h, and every TEXT.RSC record (1409) through 4A6B5, each on a fresh
session, both sides: 8585 lines (7878 ok, 526 fault, 181 exit),
**0 disagreements** once the wipe is in. 37 QRC messages end the game at
both widths (a code with no text in that context: 4633F's fatal box), as
in the original.

Ported and wired: text.rs 3E7D7 (`file_record`) and 4A748
(`quest_message`); TalkHooks::quest_message defaults to it (returns
Option; 1664A's hint takes ?). gen_talk no longer stubs 4A748 from 1664A
(19 'ask' lines changed: their running quests have no file name, so 3E7D7
finds no QRC). RumourHooks::quest_message (1D766) still a hook: gen_rumour
writes a synthetic message.

Cases: gen_talk block 2 became `case2(n, force)` (lines byte-identical);
block 4 (300, own stream seed*1000+4): 4A748 called directly - M0B00Y07's
3EAh at widths 0 and 100h first, then random QRCs/messages, quest numbers
with a zero low byte (0100h, 3000h: "%08d" all the same), a stale byte at
1910ECh (3E7D7 ends its copy itself), quiet; block 5 (200, own stream
seed*1000+5): block 2's 'ask' with a flagged answer and a running quest
named after a real QRC, 30% of them a message that ends the game (13 exit
lines). Blocks 1-3's lines are byte-identical.

Mutations (tools/mutate.py, final vectors): text.rs 13 of 22 caught (+1
rewritten from a BUILD), talk.rs 2 of 3, the test's wipe 2 of 2. Every miss
is unobservable: the five checker lines (the next checked call overwrites
each - for a missing file, the path builder's sprintf), fd <= 1 and < 0
(open never returns stdin or stdout), the width in load_record and in the
hook (3E7D7 passes flags 0, so 3D9B1 returns its text before reading the
width), 4A748's ninth name byte (3E7D7 copies exactly 8 and ends its own
copy). Block 4's aims caught the number's low-byte read and 1910ECh's
terminator; block 5's ending messages caught 1664A's dropped ?.

## 12. Audit 6 round 6 status: the frame's sweep

Ported (src/sweep.rs): support.c's sweep of the objects about the player
7DC28 with 7D819 and its callees - the compass's nearest 7DB77/7DBDC,
the town cells 7EB0B and a dungeon's 7E815 (walker [195CD0]: 8E357, or
8E4A8 for the town cells), mplace.c's reach test 26081, a creature out
of reach turned back into its marker 2586B, a marker making its creature
2599F with the notice roll 79913 (and 8B29A, the player's effect value),
objlib/maplogic's flat marker 85992 and picture marker 8591A with
86041/86093; then the hit queue (7D7BA) and the deletions (7D723).
State/3D line: 2455D (the floor under an object: a world walk with
XnGine's collision visitor) and 2257C (moving with collisions) are
colstuff's 3D work, hooks; 78566 (creature making, `SweepHooks::create`)
and 5C448 (a missile's frame) by address. Coverage +18 functions.

Wired: frame.rs runs the sweep for real (7DC28 was a stub); its
`create` runs creature.rs's 78566 with the class word gen_frame captures
when 2599F calls it (FrameHooks::stale 78566). gen_frame stubs 2455D,
5C448 and 5ABE6 instead; 25% of its cases turn a creature into a
creature's marker where the camera stands. All frame lines changed (the
creature list is now the sweep's), and the generator grew about 45%
slower (more cases end in a hang, each 40M instructions): it is split in
two, gen_frame.py (750 cases) and gen_frame2.py (750 from their own
stream, seed * 1000 + 7, tests/vectors/frame2.txt), 43 s and 46 s at
load 7, run in parallel.

Cases: gen_sweep 1500 random cases on a pool world, then aim block 1
(400: stale lists, flights queueing hits, the move's surface/floor
reports, low memory 18h/3Fh, items under the player, 0D2h flats at 800h,
notice rolls computed from the marker's seed and landed on the chance,
water at a fish's edge), block 2 (300: the exact reach's edges, dungeon
cells at the map's edges) and block 3 (60: a dungeon camera just before
the corner) - each on its own stream, earlier lines byte-identical.

Mutations: sweep.rs 229, 222 caught; the 7 misses are unobservable (the
checker line 77h overwritten by the next note; [1940DB] bit 8 only seen
by the stubbed 2257C; every reachable picture table's maximum (+2) is
positive; [187B44] is 0, so the frame table shifted by one holds the
same frames; the always-open walk of an empty child list; i >= 1Fh in
dungeon parity case 0 and i <= 3E0h in case 3 need an x of the other
parity). Wiring: frame 3 of 5 and sweep's create `?` 2 of 2 caught.
OPEN (debt): the frame adapter's class word (78566 stale) and its collide
flag - in the frame worlds 78566 always ends in its fatal box (no
monster/texture data there, as §18 of audit 5 found for the guards), so
2599F never reaches 2257C in tests/frame; gen_sweep covers 2599F with
78566 stubbed.

Kept bugs: 2599F's early return (a fish kind out of the water) leaves the
random seed the marker's; with [1789FA] neither 2 nor 3 a flat's marker
reads its picture index from address 18h; 86093 draws until a range holds
the roll (forever with none - the port gives up as a hang; the shipped
tables always hold one).

Not done: 7DC28's other caller, automap.c's 29670 (unported).

## 13. Audit 6 round 8 status: per-frame input 425F2

Ported (src/input.rs): 425F2, one frame's keys, with the binding tests
42F0F (down: a scan code's state byte, the buttons, the [12AC00] bits,
the mouse's motion codes CCh..CFh which note it for the view, 42E8C)
and 430CD (pressed: the edge latches at 190484 and 199704, the [12AC00]
bits masked by [196279]), 7D068 (a scan code's edge) and 42E24 (the
interaction mode stepped and named). 425F2 runs from main's loop (10010,
after the frame 1025B) and from a few screens' loops - not from 1025B, so
frame.rs has nothing to wire; casting the last spell again (5B24C) now
runs for real from its only caller. Screens, the message line, XnGine's
mouse and the camera move 8DEB4 are InputHooks::call. Coverage 1466 of
3056 functions.

Cases: gen_input.py = gen_spellbook.py with PART = 'input' (the book's
pool world, so recast, 3A2AD and 8DA91 run for real), tests/spellbook.rs's
second test: 1500 random cases (stream seed*1000+5) and an aim block of
300 (seed*1000+6). The booted session's bindings are all 0 and its key
states garbage: every case plants bindings (distinct scan codes, the mouse
codes, junk), key states and latches as pokes, and dungeon markers.
Digests add XnGine's key states, its page at 12AC00h ([12B508]), the
texture cache (filled first, so 135E90's clear shows) and the view's
heading block. Hook calls stop at a guarded fault (the original's grid
read in 9A0A0 faults before 8DEB4). Fault lines compare outcome and calls.
gen_input 18 s; spellbook.txt unchanged.

Mutations: 146 written; after the aim block 139 caught. The 7 misses are
equivalent: down()'s value as 0/1 for scan codes and the CAh/CBh bits
(every caller tests != 0); 42E24's & 3 (step is always 0 and the keys
only set 0..3); the spell-point clamp's >= and the turn clamp's <= / >=
(equal values store the same); the cheat test on [195AE8]'s low byte
(only that byte ever changes).

Kept bugs: letting go of a touch spell with no aimed spell practises the
record at 47h; the marker stepping reads the found marker at 0 when none
is found (+1, +7.. of low memory).

Left: CustomHooks::frame (custom.rs) still hooks 425F2 - running it real
there needs BookHooks and the screens' stubs in gen_custom; main's loop
10010 is unported.

## 14. Main's loop 10010 and the frame tests' leak check

Ported (src/mainloop.rs): 10010's loop from the restart (10178) on.
Each turn (101BE back to 101BE): [18DBFC] 0, the frame 1025B, [18DBFC]
1; with [195D7C] negative 50E3F, [195D7C] = 0 and the restart (3A3CE
with 50E3F's EAX, [18DC0C] = ticks + 12h, 4AB2F(1), [12AA04] = 17h,
12A254(8), CE8C4, [18DC24] = 1); otherwise 5DB95(0), XnGine's frame
counter CE7BB (ported: the count, the roll-over after 12h ticks into
[12AA04], the running average [CDE0E]), [18DBFC] 2, 12B47E(195F64h,
195F66h), 81425, the input 425F2, 2B5EF, [18DBFC] 3, [12B504] =
[196283], CDD81(1), 13A52, [1959AC] + 1, C7F00. The frame and the input
now run in their real order from their real caller; the input's hook
sets (InputHooks, BookHooks, ScheduleHooks) are answered by address on
the frame's FrameHooks (mainloop::Via). Boot (10010..1012E) and the
twelve world updates before the loop are not ported (the boot is all
hooks; the updates run 19676, ported, on a world the frame worlds don't
hold).

Cases: harness/gen_mainloop.py runs gen_frame.py with PART 'main' (its
own stream, seed * 1000 + 9; tests/frame.rs's main_loop): each frame of
a case is one turn of the original's loop in 10010's own frame, with
the input's state (bindings, key states and latches, buttons, mouse
bits and motion, the interaction mode) planted per frame. Main's own
callees are stubbed only where 10010 calls them (return address in
10010..1025B), the input's hooks only inside 425F2 (a flag set at the
call 1021E, cleared at 10223), and 42F0F, 135E90 and 9A915 the other
way round - real inside the input, as src/input.rs runs them, stubbed
in the frame as gen_frame does. Every case also makes a spellbook and
its spell under the player. 300 random cases, then an aim block (100,
seed * 1000 + 10): the recast key on the first frame with the book
holding the last spell (14 recasts reach Via's broadcast and cast),
[195D7C] at 80000000h and its neighbours, [196283] apart from
[196284], CE7BB's last tick 11h..13h before now, an average whose sum
passes 2^31. 634 frames in the random part: 390 past the frame, 381
through the input, 70 through the restart. 33 s. frame.txt and
frame2.txt are byte-identical.

Mutations (tools/mutate.py, src/mainloop.rs against the frame tests):
38, 33 caught. The five misses are unobservable: [18DBFC] = 0 before
the frame (1025B stores 63h before anything reads it - its first
callees are hooks); [18DBFC] = 2 (nothing in the input reads it, and 3
is stored after; only fault lines, compared on the result, keep it);
the frame number bumped after C7F00 (the time slice reads nothing);
Via's open and sound (BookHooks::open/sound are called only by
spellbook::frame and spellbook::open, which need ShelfHooks - Via is
only BookHooks, so no input path reaches them).

Not wired: custom.rs's hook of 425F2 - gen_custom runs on a bare booted
session (no pool world: the player, camera and world are 0), and 425F2
reads the player block, the camera and the world's markers; it would
need a pool session plus every input stub there.

Leak check (the restore contract): gen_frame/gen_frame2/gen_sweep and
gen_mainloop restore through PoolWorld (dos.Snapshot) and their tests
through common::PoolWorld, so LEAKCHECK covers them as it stands:
`LEAKCHECK=1` regenerates all four vector files byte-identical, and
`LEAKCHECK=1` tests/frame.rs (frame, frame2, main_loop) and
tests/sweep.rs pass - no case depends on an earlier one; nothing to fix.

## 15. Audit 6 round 9 status: who sees, what is picked, knock-back

Ported: guards::seen (41347: each of the area's people's line of sight,
23C72 a hook, or-ed in, doubled for a guard 40B83; [19627F] keeps the low
byte; a dungeon has nobody); src/pick.rs (engsupp.c 13F4B: XnGine's pick
12A608 is the hook; the walk 1497D - the cells by the 8E55F search, then
the world's top-level objects - the flat match 14334, the model match
1410F for 6/20h objects, 2Bh list entries and 38h inline entries, the
face index 14438/14096); damage::knock_back (2F72F with 4A3EC's weight
and the monsters' weight words at 1842D9, which it only tests for zero).
sweep.rs's cell walks take a per-cell closure (town_cells_by,
dungeon_cells_by) for the pick. State/3D line: everything but XnGine's
pick and the line of sight is game state. Coverage 1474 of 3056;
tools/coverage.py now prints ported XnGine routines on their own line
(15) - main.rs's 10010 is ported only from 10178 on (its boot not), so it
is cited inside its body and rightly not counted.

Wired: BlowHooks::splash defaults to knock_back (gen_blow, gen_attack
drop their stubs); the attack's door 7425E and a person struck 41409 run
seen with the attack's 23C72 hook (gen_click answers 23C72 instead of
41347; aim block 5 plants people). gen_seen (1500 + 400 aimed) tests the
three directly.

Mutations: pick.rs 66/70 (misses unobservable: 14096's `<=` (14438 only
asks below the count); the flat/model "found" tests on bit 1 or 2 (always
set with bit 0); the walker word written meanwhile (overwritten at the
end, and the port's cell walks don't read it)); knock_back 15/20 (the
weight table's `< 2Ah`, `<= 2Bh` and byte read: entries 2Ah/2Bh are
nonzero and no entry has a zero low byte; `p <= 0` (same at 0); `<= 0Fh`
(stores 0Fh either way)); seen 10/11 (the fault check before a line of
sight: fault lines compare the result only); wiring 7/9 (two fault-path
unwrap_or forms, inside a guard: None either way). The rounding of a
negative speed only shows when the speed wraps past 16 bits (a large
negative size) - the aim block makes it.

Left: 13F4B's callers (attack's AttackHooks::pick, the frame's three, the
automap's 274B7) still answer it as a hook - wiring needs XnGine's record
and the objects it matches planted in their worlds; 41347 in enter
(876AD's door, gen_enter at ~57 s), converse (14AE8) and talk's
crime_seen; 2F72F in missile.rs (missilestubs) and frame.rs (by address).

Leak check: gen_seen and tests/seen first left the scratch (3A0000h, outside
the pool restore) as earlier cases wrote it, which LEAKCHECK=1 caught;
both now put back the session's scratch before each case (1893 digest
fields changed, no result or call), and the vectors equal their
LEAKCHECK=1 run byte for byte.

## 16. Audit 6 round 10 status: the links' per-frame motion

Ported (src/linkframe.rs): 64708, the moving links run once a frame (a
link none of whose records moved, or one stopped by +0Ch bit 10h, leaves
the moving list, the later pointers copied down by A1023); 6480F, one
record moved by its kind - the function table cuts it at 424 bytes, but
it runs to 6530B: a 28-way Watcom repne-scasb switch on +09 (case bytes
at 6498D, targets at 649A9) and two six-way axis tables (64A7D, 64CA1).
Kinds: 1/81h slide (x, y or z by the axis, the change into +1Dh.., a
mount's position copied), 8/82h turn (11-bit angles), 81h/82h waiting on
the lock nibbles of +0Bh; 9 a trap's spell (the trap record 1957CD..),
0Bh a message, 0Ch a riddle (screen kept, question, typed answer, a wrong
one stops the link), 0Eh the camera to the next record's object, 0Fh,
10h..14h doors (99922), 15h damage, 16h..19h effects (6546F), 1Ah/1Bh
curses and diseases, 1Ch the player's +8Dh, 1Eh sound, 1Fh flags, 63h
dungeon text; groups in +04's high nibble lock the others. Helpers:
6530C (text shown by lines at FCh/FDh), 65398 (riddle answers split at
commas and quotes, compared without case), 6546F, 65864. 1480 functions.

State/3D: all of it is game state; no collision happens here (the
movement words +1Dh.. are left for the collision code). Presentation and
the systems the kinds trigger go through LinkHooks::call (sound, messages,
the riddle's screen and typing loop, the camera move, doors started,
damage, diseases, spells cast or applied, text loading).

Wired: frame.rs runs 64708 for real (a Links adapter over FrameHooks;
the frame stops at a fault inside the links).

Cases: gen_linkframe (new, 16 s): 2000 random cases on a pool world plus
aim block 1 (seed*1000+1, 300: records with no object - writes to low
memory -, a mount whose object has no child, the damage trap with a zero
low bound as the countdown runs out, effects 16h..19h). The booted
session leaves every global these read at 0, so each case plants a 256 KB
scratch area (text, answers, typed line, spells, work buffer) and digests
it with low memory 0..1000h; 89035's log carries the effect block (6546F
deletes the object right after). gen_frame PART 1 aim block (seed*1000+11,
40 cases after its 750, earlier lines byte-identical): moving links on the
frame world's objects, a few pointing past memory.

Mutations: linkframe.rs 127/129 on the final vectors (only misses were
re-swept after the aims, then all 129 again after the scratch grew). The
two misses are equivalent: set_direction's index sign-extended vs not
(65748 takes it as u16 as i16 first); clearing the effect block's +1
(8DCE3 with template 0 zero-fills the new object, and an exhausted pool
carrying on with object 0 memsets low memory from 0 first). Frame wiring
3/3 (the call, its `?`, the adapter's answer); reach from the frame test
7/8 linkframe mutants (the 1Ch default is caught by tests/linkframe).
Both generators and tests pass LEAKCHECK=1 (gen_linkframe byte for byte).

Kept bugs: 6530C looks for a next line past its last zero (whatever
follows in the buffer is shown, up to an empty line); 65864 with no match
runs on through memory to a fault.

Surprises: first LEAKCHECK run caught 65864's search reading past the
planted spells into memory an earlier case's riddle had written (the
scratch grew to 256 KB); mounts written by hand (+3Fh) tie the object tree
in loops and 8DCE3's walk never ends - gen_linkframe makes them as real
parent/child objects.

Left: the kinds' callees are hooks - 99922 (attack.rs), 2E914, 65A8C,
65937, 5AAE4, 89035 are ported elsewhere and could run for real from
callers with those sessions; gen_frame's block stays with kinds whose
callees it stubs with matching argument counts (3F09F and 65937 are
logged there with fewer).

## 17. Audit 6 round 11 status: fault lines compare state

Machine (src/machine.rs): from the first fault inside any guard until the
outermost guard ends, every write is journalled and the end undoes them
with the arena top (`stopped()`, `note_write`, `latched()`); the fatal box
doesn't end the game once stopped. Dropping the writes was tried first and
made loops that count in memory (crime's sentence, arrive) spin forever.

Converted (a fault line now compares the generator's digests and calls):
text (75 P lines that latch; 369 U lines and modelled stops stay result
only), monster 322, frame/frame2/mainloop (fault frames; hangs result
only), click 210, career 206 (generator now prints the state), stock 203
(generator), spellbook 158, qinit 138 (test's quest address on a fault
line fixed), building 135, restloop 126, moon 100, textnames 94, creature
89, config 74 (latched only), custom 68 (generator), tavern 64, sweep 62,
keep 35 (generator); time and shelf already compared. rest's 40 "fault"
lines were all hangs, now labelled so. Recorders skip calls once
`m.stopped()`: frame, restloop, tavern, building.

Vector lines changed (fault lines only, nothing else): career 206, stock
203, custom 68, keep 35, rest 40 (relabelled hang).

Divergences this exposed: the checker wrappers (mc_enter/copy/mc_leave)
and every other write the port made past its own fault (156 text lines'
checker record, the effect box after a nested fault) - fixed in Machine,
not per site.

Not converted (result only on fault lines): effect and story (the port
carries on after a nested guard's None, outside any outer guard: the
test's call needs one guard around it, or the port returning at the inner
None); diseaseday (its ok-line state is read after a further 8DA91 call
and the session restarts after a fault); talk, crime, enter, input,
missile, arrive, magicitem, rumour, qcom, invwin, dungeonblock,
diseasespell, attack, death, money, seen, enterregion, textrsc, area,
qmisc, spellmaker, quests, invuse, linkmove (not reached for turns).

Mutants: rollback removed and note_write disabled are caught by
monster/click/career (fault-line state was never compared before); the
arena-top restore is missed (no fault line there allocates after its
fault). seen's dropped fault check stays unobservable under this model:
its line-of-sight call comes after the fault, where the original made
none, and its write is undone.

Round 2 (audit 7 #1): `common::run` (one guard around a test's call; a
nested fault gives None) and `common::log` (no call lines past a stop).
Converted: effect 256 (its two spellbook searches stopped at an explicit
bound short of the address space, the original's stop but unlatched -
186 strike lines were result only; they now stop at the read that
faults), story 31 (gen_story prints fault state: 51 lines), diseaseday
94 + diseasespell 12 (generator prints the state at the fault, no tree
shape or 8DA91 after it: 94 + 12 lines), talk 34 (gen_talk labelled a
spent budget 'fault' - garble 134 among them: 7 lines now 'hang'), crime
31 (generator prints the calls and time passing: 31 lines), enter 24 +
enterregion 5 (generator prints digests; 4 invalid-instruction lines
labelled 'garbage': 28 + 5 lines), missile 19, arrive 19 (19 lines),
magicitem 15, qcom 13, rumour 11, linkmove 13 (test only where no
generator line changed).

Divergences found and fixed: 88281's memset with a negative width - the
original fills every block below the top before its look-ahead read
faults at B722E, the port wrote nothing (cstring::memset now follows
AB6C0's fill past the address space; flatten just stops at the fault);
rumour's copies checked both spans first and copied nothing, where the
original's rep movsd (AD33A) copies every dword below the top
(cstring::memcpy stops at its first access past it; the walks' header
checks became the reads' own latches); rumour's test cleared only the
20000h buffer a runaway copy reads past (both sides clear 10000h more,
vectors unchanged).

Still result only on fault lines: death - case 1282, a strike whose
weapon breaks with the player pointer garbage: the port's 96F95 shows
"is broken" (msg, wpics, refresh) before stopping where the original
faults first - a real divergence, not chased; attack - a 'W' call
logged past the stop through a hook not yet routed through common::log;
input, invwin, dungeonblock, money, seen, textrsc, area, qmisc,
spellmaker, quests, invuse (not reached for turns); progress (left to
the budget round).

Round 3 (audit 7 #1, continued): every test listed above is converted
but progress. Lines changed: death 11 (5 relabelled hang, 6 faults with
their calls), invuse 1, invwin 12, dungeonblock 12, area 3, spellmaker 1
(its one 'fault' was a spent budget: hang); attack, seen, money, qmisc,
quests, textrsc and input compare their fault lines with no vector
change (the generators already kept calls and state, or had no fault).
- death's case 1282 was not a port divergence: gen_death cleared the
  call log on every fault, so the original's own 'msg ; wpics ;
  refresh' before its fault looked like a port-only extra. Both sides
  break the item, show it and fault at the same access.
- Divergences fixed (both the same kind: a stop in the right place that
  didn't latch): 96CCF's spellbook search (inventory::equip_effects)
  checked the span against MEM_TOP and returned None where the original
  faults at 96D85 reading the record's +49h - the read latches now
  (invwin 2545); the expander's bound helper text::ok() returned None
  without touching memory where the original's access faults (textrsc
  879: strcpy at A8CFF reading its source past the address space) - it
  now touches the first byte past the top, and the handler result's copy
  goes straight through strcpy_at (A8CFD copies byte by byte, the bytes
  before the fault written) instead of a pre-scan that stopped before
  copying anything. tests/text now guards expand (common::run): its
  unguarded call relied on ok() never touching memory.
- Mutants: reverting the 96CCF latch is caught (invwin). Unobservable by
  the fault model (everything past a latched stop is undone, dropped or
  turned into None by common::run): seen's dropped fault check, the
  expander's fault check after the copy, fatal_box's latch twin (return
  false). Unreached: the arena-top restore (no fault line allocates
  after its fault) and ok()'s latching touch (no line fails an ok() now
  that the copy latches by itself; tests/text compares only latched
  fault lines, since its FRAME overrun is a modelled stop).
- Still result only on fault lines: progress (budget round), and the
  hang/garbage/modelled-stop lines everywhere by design.

# Coverage audit 7 (master cea6122)

tools/coverage.py: **1480 of 3056 game functions, 362281 of 673012 bytes
(53.8%)**, plus 15 XnGine routines (702 bytes, counted on their own line
since round 9 of audit 6). Up from 1424 / 345 KB at audit 6 (+56
functions, +17 KB). Audit 6's queue is merged in full or in part: the
verification debt (three rounds), the damage callers (part), the
generator budget, talk and click leftovers (part), the frame's sweep,
per-frame input, main's loop, who-sees/pick/knock-back, the links'
motion. Also since audit 6: tools/test_all.sh (the suite in parallel),
regen_check's cache keyed on each generator's inputs, the outcome rule
(every line's ok/fault/exit/hang compared, exit_code on fault lines), the
restore contract with LEAKCHECK=1 on both sides (low memory restored per
case; 11 + 4 case-order dependencies fixed), and two "divergences" traced
to state leaking between cases (the checked copy, the quest message).

## 1. Remaining per module (bytes left, largest first)

Module spans as before (re/modules.txt; a module takes the unnamed code
after it). Kinds: G game state, M mixed, P presentation, C C runtime, E
engine-side 3D.

| module | fns | bytes ported/total | left | kind | what is left |
|---|---|---|---|---|---|
| xxdef.c | 76/458 | 10780/64552 | 52.5 K | C | x87 float, the rest of stdio, DOS/BIOS calls |
| travel.c | 50/211 | 5813/31916 | 25.5 K | P | the travel map screen |
| xerftrc.c | 19/125 | 3872/14743 | 10.6 K | C/P | error and trace reporting |
| colstuff.c | 3/17 | 1350/11319 | 9.7 K | E | collision and movement 2294E, 2455D/2257C kin (hooks by design) |
| text.c | 19/44 | 5873/15422 | 9.3 K | P | windows and message boxes 3EDF4/7DE23 |
| automap.c | 21/62 | 3040/12353 | 9.1 K | P | the automap screen (29670, the sweep's other caller, among it) |
| itemmakr.c | 13/47 | 2959/12038 | 8.9 K | P | screens |
| intrface.c | 2/39 | 427/9489 | 8.8 K | P | HUD screens |
| click.c | 30/71 | 7729/16381 | 8.4 K | M/P | screens; 5FE55's rolls aimed open (§5) |
| sheet.c, note.c, options.c | 5/109 | 1687/22240 | 20.1 K | P | |
| support.c | 36/86 | 7243/14162 | 6.8 K | M/P | the message line (P), small helpers |
| init.c | 8/29 | 2543/9080 | 6.4 K | M | data loading 4ED36 (XnGine set-up), shutdown 4F5F3 |
| sky.c | 1/16 | 275/5801 | 5.4 K | P | sky drawing |
| args.c | 9/12 | 3429/8885 | 5.3 K | P | debug/cheat keys 830C7 |
| custom.c, generate.c | 44/93 | 9728/19936 | 10.0 K | P | class screens |
| kludge.c | 4/28 | 654/5692 | 4.9 K | - | debug kits (dead) |
| profile, pflc, intro, char, question, logbook, book, icons, sosez, inpstr | | | ~33 K | P | |
| sound.c | 1/24 | 149/4854 | 4.6 K | P | the sound driver |
| inven.c | 82/101 | 24542/28791 | 4.1 K | P/M | the transport screen 98651.., pictures |
| objlib.c | 7/24 | 2243/6279 | 3.9 K | P | 85407 model cache, 86149 camera light |
| talk.c | 70/97 | 23201/27230 | 3.9 K | M/P | topic redraw 15176 (P), crime_seen's 41347 (wiring) |
| bank.c | 19/30 | 2392/6109 | 3.6 K | P | amount input, confirm |
| equip.c | 28/46 | 12663/16037 | 3.3 K | P | item pictures |
| potions.c, loadsave.c | 34/57 | 12667/18520 | 5.7 K | P | the potion maker and save-list screens |
| mplace.c | 4/11 | 1595/3902 | 2.3 K | E | placing in blocks 25BDD |
| disease, guilds, picklist, qcom, spells, damage, tavern | | | 1.7-2.5 K each | M/P | small leftovers, mostly screens |

Of the 311 KB left: **~55-60 KB in G/M modules** (down from ~75; most of
it now judged screens inside mixed modules), ~150 KB P, ~63 KB C runtime,
~14 KB engine, plus XnGine's 81 KB.

## 2. Hooks still standing

**90 unported routines (26.7 KB)** are named in hook traits (95 / 26.2 KB
at audit 6: 41347, 13F4B, 2F72F, 17A61, 3E7D7 left the list; a few
screen callees joined with new traits); **127 ported routines (49.0 KB)**
are still named in some trait (an adapter's forward or a by-address
default, §3) - up from 110, since each wiring round adds a default rather
than deleting a method. Most named unported:

| routine | traits | what | kind |
|---|---|---|---|
| 69938 | 12 | sound | P |
| 7CA1F, 12B136, 7CB4F, 12DB50, 728D2 | 4-5 | pick lists, input, question box, weapon pictures | P |
| 3EDF4, 7DE23 | 4 | message windows | P |
| 20057 | 3 | terrain at a map square (qcom, travel, tree load): wraps the ported 2010F | G, wiring only |
| 23C72 | 3 | line of sight (ai, attack, missile) | E |
| 58E15, 7D3CA, 7D62B | 3 | the paper doll, recipe/effect screens | P |
| 135E39, 144FB4 | 3 | XnGine pictures | E/P |
| 77960, 14B45B | 2 | creature place, ground height (guards, town) | M/E |
| 9A6D0, 59973, 92349, 4F3F6 | 2 | marker, talk/click screens, shelf, break | M/P |
| C2000, C2043, C2D81, C2FF5, C7F07, 135D00, 135DE4, 85163, CD20E, 12B49E | 2 | XnGine heading/step, block lookup, matrices, pictures, models, mouse | E/P |
| 26904 | 1 | 1161 bytes, InputHooks (the input's automap/map screen) | P |

## 3. Wireable now: ported routines still reached by a hook or by address

From the "left / still by address / not wired" items of audit 6 §9-§16
and what audit 6 §3 still lists:

- **The links' kinds' callees (§16)**: 99922 (doors, attack.rs), 2E914
  (damage), 65A8C/65937 (curses, diseases), 5AAE4 (spells), 89035
  (effects) are ported but answered through LinkHooks::call in
  gen_linkframe and gen_frame; gen_frame's links block also leaves out the
  kinds calling 3F09F/65937 (logged there with fewer arguments, §5).
- **Damage leftovers (§9)**: 2F369 black-out from monster_hit (needs two
  weeks of time passing: monhit/blow/attack have no time session);
  5A9F8 strike_cast from strike_effects (needs EffectHooks in the damage
  generators); 20057 in save, qcom, travel (their generators patch a
  terrain formula; the real 2010F needs a RegionWorld with CLIMATE); talk
  and crime still stub 342E3 their own way.
- **Who sees / pick / knock-back (§15)**: 13F4B's callers (attack's
  AttackHooks::pick, the frame's three, automap's 274B7) - needs XnGine's
  pick record and matching objects planted; 41347 in enter (876AD's door;
  gen_enter at ~57 s), converse 14AE8 and talk's crime_seen; 2F72F in
  missile.rs (missilestubs) and frame.rs (by address).
- **876AD area entry (audit 6 §3, wiring 4c §15 of audit 5)**: only qmisc
  319B6 is real; crime (no object system), disease (the burial after ~21
  days), save (load_game on a real region), qcom's Loader (87F76/1E3D3/
  86397 by address), guildsvc. Each needs a new session.
- **Wiring 5 leftovers**: 74024 the held spell on a real missile object;
  frame/attack's stubs of 7FA4B/87281/28C72; attack/damage's 2F490;
  frame's 92903 (gen_frame's worlds lack the window's pictures and hit
  map); guildsvc's and qcom's 922F6.
- **Main's loop (§14)**: the boot and the twelve world updates before the
  loop (19676 is ported; the frame worlds don't hold a world it can run
  on); custom.rs's hook of 425F2 (gen_custom has no pool session).
- **The sweep (§12)**: the frame adapter's create with 78566 real ends in
  its fatal box in the frame worlds (no monster/texture data), so the
  class word and collide flag go untested there; 7DC28's other caller
  automap 29670 (unported, P).
- **287BD's other callers (audit 6 §10)**: talk's reveal (no map in
  talk's session), arrive's guild_marks (EnterHooks lacks TextHooks;
  unreachable with shipped RMB data), attack.rs's.
- **RumourHooks::quest_message (§11)**: 1D766 still a hook (gen_rumour
  writes a synthetic message).

## 4. Ranked queue

By game-state value per byte; S (<2 KB or a few generators), M, L. The
port is at the method's estimated end (§7): new bytes are few, so the
queue is mostly verification and wiring.

1. **Fault lines that compare state (M, running)**: finish it, then
   re-sweep the fault-path mutants it may now catch (§5's "may settle"
   rows) - the single largest gain in what the vectors prove.
2. **Verification debt (S/M)**: §5's open rows - gen_frame's links block
   with full argument lists for 3F09F/65937; the frame adapter's 78566
   (monster and texture data in a frame world, or a gen_sweep block with
   78566 real); 5FE55's rolls and start_held's stale ^ 1 (two-pass
   captures landing the roll on the value); talk's font words in the
   digests; the latch twin through townblock's INVALID box;
   gen_diseaseday's curse loops under LEAKCHECK.
3. **The links' callees for real (S/M)**: 99922, 2E914, 65A8C, 65937,
   5AAE4, 89035 from gen_linkframe's session (each a session need: the
   pool is there; curses/diseases need the player's records, spells the
   book) - all ported code, run from a new real caller.
4. **Damage and pick wiring (M)**: 2F369 with a time session (or an aim
   block starting near the end of the black-out), 5A9F8 with EffectHooks,
   20057 on RegionWorld+CLIMATE in save/qcom/travel, 41347 in enter/
   converse/crime_seen, 2F72F in missile/frame, 13F4B's callers.
5. **Wiring 4d: sessions for the area-entry callers (L)**: save on a real
   region, qcom's Loader on regionworld with monster and class files,
   crime with an object system, disease's burial as an aim block near the
   event, guildsvc.
6. **Wiring 5 leftovers (M)**: 74024 on a real missile object,
   frame/attack's 7FA4B/87281/28C72 and 2F490 stubs, guildsvc/qcom 922F6,
   frame's 92903 once gen_frame's worlds hold the window's pictures.
7. **Main loop's surroundings (M)**: the twelve world updates (19676 on a
   world the main-loop worlds hold), custom.rs's 425F2 on a pool session.
8. **Hang lines (M)**: classify and, where the cause is game state,
   compare - dungeonblock 83 (kept-bug chains), tavern 47 and restloop
   28 (step budget, unclassified), story 26, qinit 26, textrsc 21, world
   17.
9. **Small wiring (S)**: 287BD from talk's reveal and attack,
   RumourHooks::quest_message on a real QRC, talk/crime's own 342E3
   stubs.
10. **Generator budget (S)**: §8.

Not queued (presentation, engine or C runtime): the screens listed in §1,
colstuff's collision, mplace 25BDD, init 4ED36/4F5F3, args 830C7, the
sound driver, xxdef/xerftrc.

## 5. Verification debt

Classes as in audit 6 (**stale**, **env**, **gap**). "Fault round" marks
rows the fault-line state-comparison round (running) may settle: today a
fault line compares the result only, so a port that writes or calls
differently before its fault point passes.

| item | where | class | note |
|---|---|---|---|
| Machine::fatal_box's 'return false' twin | machine.rs | gap | open since audit 6 §5: shows only where the box's caller makes a hook call after it; candidates townblock's INVALID box ([[LOCATION]+2Bh] off memory), the frame's refused-door box (135E39 next). **Fault round** may settle (calls after the latch become visible on fault lines) |
| gen_frame's links block leaves out the kinds calling 3F09F / 65937 | gen_frame | gap | gen_frame logs those callees with fewer arguments than 6480F passes (§16). SETTLED (audit 7 round 3, §9): gen_frame logs 3F09F (id, 1) and 65937 (target, 0, which, 0) whole when 6480F calls them, its links block plants kinds 0Bh/1Bh and the trap countdown (5 messages, 4 diseases reached); tests/frame unchanged |
| start_held's stale word ^ 1 | effect.rs | gap | reachable, not aimed: shows only when the 1-100 roll lands exactly on the value (two-pass capture) |
| 5FE55's chance roll at equality, and 1..100 < 4 at 4 | click.rs | gap | reachable, not aimed: needs the roll's own value (two-pass capture) (audit 6 §10) |
| the restore of the font words [142940]/[142948] | talk.rs | gap | below DGROUP, outside gen_talk's digests (audit 6 §10) |
| seen's fault check before a line of sight | guards.rs | gap | missed because fault lines compare the result only (§15). **Fault round** should settle |
| the frame adapter's 78566 class word and collide flag | frame.rs | gap | 78566 ends in its fatal box in every frame world (no monster/texture data), so 2599F never reaches 2257C there (§12). SETTLED in audit 8 §13 |
| gen_diseaseday's curse loops not under LEAKCHECK | gen_diseaseday | gap | restored to the first case, the next case's free faults in the pool: state the restore doesn't reach, unfound (HARNESS.md restore contract) |
| XnGine data interleaved with code below 170000h | all LEAKCHECK pairs | env | the full restore skips code pages (rewriting them made unicorn retranslate; gen_effect passed its 3 GB cap) - XnGine's data there is outside the check by construction |

Settled since audit 6: click's five misses, building's load_automap,
qinit's tries, newgame's -1 vs 0, quest's RealSymbols (unobservable),
gen_enter's builders, gen_effect's unused strike ids, gen_itemgen's hang
lines, gen_world's self-enemy (a real port crash), diseaseday's held
spells, the four text adapters' 342E3 (two caught, two unobservable), the
latch guard itself, the "unterminated name" and "quest message"
divergences (both state leaking between cases), the garble runaway's
extent (the generator's step budget: env, nothing to model).

Counts at audit 7: **8 gap, 1 env, 0 stale** (audit 6: 10 gap, 2 env, 0
stale; all twelve of those settled, nine new). Two of the eight are
marked for the fault round. Not counted (scope choices, nothing steered):
digests leaving out boot residue below the start-up stack (gen_talk,
gen_travel); the deliberate sequences LEAKCHECK leaves out (gen_maps,
gen_area, gen_names, gen_effect's strike3 block, region's first and last
lines).

## 6. Leak-check coverage and skipped/fault-only lines

Covered by LEAKCHECK=1 (both checks pass): every pair restoring through
dos.Snapshot / common::PoolWorld (incl. frame, frame2, mainloop, sweep,
seen, linkframe), and the 39 generators / 52 tests that reset by hand
through harness/leakcheck.py / common::leak_case or fresh_case. Tests that
boot fresh or copy all of memory each case can't leak. Not covered:
gen_diseaseday's curse loops and XnGine's data below 170000h (§5), and the
deliberate sequences above.

| test | lines | why |
|---|---|---|
| dungeonblock | 83 hang | synthetic chain records of no type loop forever (kept bug, None in the port) |
| tavern | 47 hang | step budget; cause not classified |
| restloop | 28 hang | step budget; cause not classified |
| qinit, story | 26, 26 hang | qinit: places that fit nowhere (down from 57); story: a question not there |
| textrsc | 21 hang | a scan going round forever |
| world | 17 hang | self-enemy factions (constructed, aim block 1) |
| frame, frame2, mainloop, invwin, keep | 6, 2, 2, 5, 2 hang | runaway walks (kept bugs) |
| all tests | fault lines | result (and exit_code) only, until the fault round lands. Words "fault" per file: text 444, monster 322, effect 278, time 260, frame 251, frame2 243, click 210, career 206, stock 203, spellbook 158, qinit 138, building 135, mainloop 129, restloop 126, moon 100, textnames 94, diseaseday 94, creature 89, linkframe 80, config 74, custom 68, tavern 64 |

## 7. End state

Audit 6 put the end of the method at 355-365 KB. The port is at 362 KB:
inside that range. What reachable state is left is small: talk's
crime_seen and converse's 41347 (wiring), automap 29670's walk (if not
screen), support/objlib odds and ends - an estimated **3-8 KB**, so the
end is about **365-370 KB of 673 KB (54-55%)**. Everything else left is
screens (~150 KB), the C runtime (~63 KB), engine-side 3D (~14 KB) and
XnGine (81 KB). From here the value is in wiring (§3: ported routines
still reached through hooks) and verification (§5, §6: fault lines, hang
lines, the last aimed edges), which add no bytes but turn stubbed or
uncompared paths into checked ones.

## 8. Generator budget

regen_check (FULL=1, JOBS=4) at cea6122: **all 106 generators
reproduce** (1476 s, at a load average of 9-11 from a parallel round).
Slowest under four jobs: progress 399, diseaseday 191, crime 187,
monster 148, bank 133, effect 131, qinit 130, restloop 120, diseasespell
117, arriveblocks 111 (s) - inflated by the load.

Alone (one at a time, output compared with the vectors: all the same):

| generator | alone | load then |
|---|---|---|
| progress | **143 s** | 7.9 |
| monster | 57 s | 1.7 |
| crime | 55 s | 2.7 |
| diseaseday | 50 s | 4.6 |
| bank | 31 s | 1.3 |

Over ~60 s alone: **progress** only. It was not among the slow ones at
audit 6; the hand-reset leak round moved it to a full per-case reset
(`leakcheck.fresh`: low memory, the image, 300000h..3E0000h, the stack
page and the arena every case), and progress runs thousands of short
cases, so the reset dominates. Speed idea: restore only the pages a case
dirtied (track writes with a UC_HOOK_MEM_WRITE page set, or compare a
cheap per-page hash) instead of copying every range per case, keeping
the same contract; the same would help every `fresh` pair. monster and
crime are within 5 s of the limit (neither uses `fresh`: their time is
emulation - crime's long sentences, monster's 3000 cases).

**Done (after audit 7): progress 143 s -> 39 s alone**, vectors
byte-identical (also under LEAKCHECK=1). Profile: `fresh` took 89 s of
~130, nearly all in `e.read` copying ~3 MB out through uc_mem_read per
case (29000 cases) just to compare it. `harness/leakcheck.py` now
compares in place with libc memcmp against `e.ram` (the host mapping) -
a whole range, then 4 KB pages only where it differs - and rewrites only
the differing pages; the LEAKCHECK path (`_case`) does the same for its
8 KB pages. The contract is unchanged (same ranges, same pages
restored). Every `fresh` user, alone, at load ~1.5, all output
byte-identical: disease 13.4 -> 11.9, magicitem 17.6 -> 10.9, save 3.0
-> 2.6, region 9.2 -> 5.3, printf 15.1 -> 9.0, custom 19.2 -> 9.4, quest
12.7 -> 6.7, spell 26.2 -> 7.9, text 26.2 -> 18.7 (s). tests/progress
takes 8 s (common::fresh_case already restores natively); unchanged.

## 9. Audit 7 round 3 status: the links' callees for real

Wired (src/linkframe.rs): LinkHooks gains door (99922,
attack::set_moving), damage (2E914, damage::apply_damage), special and
disease (65A8C/65937, disease::catch_special/catch_disease) and apply
(89035, effect.rs's damage applier, now pub(crate) over DamageHooks),
each defaulting to the port. Their unported callees go back to `call`
by address through `Via` (HitHooks, DamageHooks, BlowHooks,
AttackHooks), with the original's argument lists and nothing called
once the original has stopped; 40AFD, 40FC1 (the player's death 2ECBE)
and 2F3FA run for real as DamageHooks' defaults. frame.rs's Links
adapter answers the five by address (gen_frame stubs them), so the
frame's vectors don't move for this. 5AAE4 (a spell cast) stays by
address: it is the whole effect runtime (cast, appliers, missiles,
area spells), gen_effect's harness in full.

Cases: gen_linkframe runs the five for real and stubs what Via passes
by address (6328F answered from a queue). Its first 2300 lines are
byte-identical. Aim block 2 (own stream, seed*1000+2, 300 lines): guards
about (40AFD's people list, also the creatures 99922's alert walks), the
class's immunity bits, the diseases' saving-throw modifiers
[18DDD4]/[18DDE0] and the player's resistances (the session's +230h.. =
00 00 13 27: +233h's bit 4 resisted every special disease outright - 37
of 39 before), the absorbing pool (+8Bh bit 40h, +219h) at its edge for
an effect's known magnitude, a damage of 0 (the trap at level 0), the
cheat and [1962B2] bytes, the door's flags (+2Eh, +15h), the area kind
and [196297], creatures hearing (6328F's answers), and the player object
past memory (a fault inside the damage). Entries reached in the 2000
random cases: 2E914 455, 2ECBE 311, 2F3FA 332, 89035 377, 99922 69,
63DDC 42, 65937 16, 65A8C 11. tests/linkframe now compares state and
calls on latched fault lines. Both pass LEAKCHECK=1 (gen_linkframe byte
for byte).

gen_frame (the §5 debt row): 3F09F and 65937 logged with the arguments
6480F passes (2 and 4) when it calls them, the frame's other callers'
1 and 2 otherwise; the links block plants kinds 0Bh and 1Bh again, and
the traps' countdown (5 messages, 4 diseases reached). Lines 1-750
byte-identical.

Mutations (tools/mutate.py, final vectors): linkframe.rs 15/22 against
tests/linkframe; the reached paths attack.rs (set_moving, alert) 6/6,
disease.rs 2/2, damage.rs (apply_damage) 4/4, effect.rs 2/3; from
tests/frame: the frame adapter's disease argument and two linkframe
mutants (the message's flag, the disease roll) caught. Misses, none
reachable as a difference here:
- ported()'s fault check before and after the callee, and the
  callees' None swallowed (`.or(Some)`, `.unwrap_or` at damage and
  apply): their None is a latched fault (no fatal box is reachable from
  the player's damage), and after one every write is rolled back and
  Via calls nothing - the line compares the same state and calls;
- Via's sound volume forced to 100 and `infected` answering 1: every
  sound reachable here passes 100 (set_moving, the player's death), and
  `infected` is asked only when someone other than the player dies
  (die's guild count), while every link targets the player;
- effect.rs's fatigue branch (subtype 1): 6546F always writes +1 = 0;
- frame.rs's door override with `closing` 0: no frame-world door has
  +15h bit 100h, so 99922(door, 1) isn't reached from tests/frame
  (tests/linkframe catches the same argument).

Left: 5AAE4 from the links (gen_effect's stubs, the spellbook and the
stale word 5B408 reads, planted as gen_effect does); the frame keeps the
five by address (its worlds would need the people list, the class and
the player's resistances to run them).

## 10. Audit 7 round 7 status: the main loop's surroundings (partial)

Ported (src/mainloop.rs): `world_updates`, 10133..10178 - the twelve
world updates main runs before its loop: [1962A5] = (i == 11), 19676(1)
(returns at once), 19676(2) (the full update), all through the real
world::update, stopping where an update stops (a fault, or a faction made
its own enemy). Nothing in the port calls it yet: the boot before it
(the C runtime, XnGine, the configuration, the files, 5A661, 4FDB8,
44D03, 4ED36, 4FF11, 4BA70, 3A325) is not ported.

Cases: gen_world's aim block 2 (own stream seed*1000+2, 150 'boot'
lines, after the 4300 earlier lines, byte-identical) runs the original's
10133..10178 in 10010's frame on gen_world's random worlds; 30% put the
player past memory (0x7FFF0000), and 15 of those fault reading its ties
in 1CBBD, so the sequence must stop there; 135 compare state.
tests/world's `boot` test replays them (about 1 s more for the generator).

Generator bug fixed: after a fault gen_world restored memory from its
pristine copy before reading the stack canary, which the restore had
just overwritten, so every fault was labelled 'hang'. The canary is now
read first. None of the 4300 earlier lines was a fault, so none changed;
the 17 hang lines are genuine.

Mutations: 8/9. The miss swaps 19676(1) and 19676(2) - kind 1 returns
at once, so the order is unobservable.

Not done: custom.rs's hook of 425F2. In the custom-class screens the
booted DGROUP leaves [196272]/[196274] at 0, so the original's 425F2 runs
its whole body there: running it for real needs (1) gen_custom's input
callees (the 22 of gen_frame's input_only list) stubbed only inside
425F2, with planted bindings, key states and latches per case; (2) a
pool session and a spellbook in gen_custom, for the held spell's let-go
(delete_tree) and the recast (5B206's search) - gen_custom is a bare
booted session; (3) CustomHooks::frame returning Option, since 425F2 can
fault: that runs through choose -> pick_skill -> the class screens and
menu_choice -> pick and its callers. A round of its own; the input is
verified on its own (tests/spellbook's input test, gen_mainloop).

## 11. Audit 7 round 4 status: damage and pick wiring (partial)

Real now:
- 2F72F knock-back from the area spell 5C6A2 (MissileHooks::knock_back,
  default damage::knock_back; area stops where the original faults in
  it). gen_missile, gen_effect and gen_diseaseday stop stubbing 2F72F:
  missile's 106 and effect's 67 lines that reached it lose the stub's
  call and carry the creatures' new speed, heading and +40h/+1F8h in
  their digests. Mutations 4/6; the misses can't change anything (a
  second knock_back always returns at once - the first left +1F8h 10h or
  returned for a reason that still holds; the fault check only skips
  work the rollback undoes).
- 13F4B the cursor pick from the swing 733AD (AttackHooks::pick defaults
  to attack::cursor_pick: the buffer [ebp-58h] and the two dwords the
  caller's stack held there from pick_buffer - below the view 13F4B
  leaves them and 733AD reads them - XnGine's 12A608 from screen_pick;
  flags/object read back from the buffer). gen_attack's loop is
  case(n, r, real) (2000 lines identical) plus a pick block (own stream
  seed*1000+1, 300 swings): a planted record (the door's model as kind
  6/20h, a flat record the door carries at frame [1959AC], nothing, a
  model nobody holds), the stub captures the buffer and its stack dwords
  (half planted: an odd flags word and an object), half put the view's
  edge at y = 100 (full-screen bit off, height 0..150). 247 reach
  12A608, 60 take the below-the-view path. 7/8 mutants; the miss is the
  fault check after the pick (None either way).
- 41347 who sees, from converse 14AE8 (TalkHooks::crime_seen defaults to
  talk::crime_seen with a line_of_sight hook, Option) and from the
  break-in at 876AD's door (EnterHooks::seen, its lines of sight through
  call(23C72)). gen_talk block 6 (own stream, 200 conversations, the
  faction a guard's, the area's people planted): 76 ask lines of sight;
  the test tells a stubbed 41347 (G) from a real one by the log's next
  call. gen_enter/gen_keep/gen_building stub 23C72 (LOS) answering what
  each case drew for 41347 (streams and line format unchanged): enter's
  39 and keep's 8 lines change, 18 enter lines ask lines of sight;
  enterregion and building identical. Mutations: talk 2/2, converse 2/3,
  enter 5/6; each miss swaps a ? for unwrap_or(0) under a guard (None
  either way).

Still hooked:
- 13F4B from the automap 274B7: its caller (automap.c) isn't ported -
  nothing to wire.
- 2F369 black-out from monster_hit: HitHooks::black_out(target) has no
  time or screen hooks (damage::black_out needs TimeHooks + ScreenHooks:
  two weeks of 4AB2F), so a default needs HitHooks to grow those for
  every implementor (tests monhit/blow/attack/death/enchant/effect,
  frame, click, links); one blow line reaches it.
- 5A9F8 strike_cast from strike_effects: effect::strike_cast needs
  EffectHooks (spells, missiles, items, the stale word) and the damage
  generators (blow, death, attack, enchant) run none of the effect
  runtime; gen_effect already runs it for real with its own setup.
- 20057 in qcom, save and travel: gen_qcom/gen_qinit patch 20057 with a
  formula and gen_saveload stubs it; the real terrain_at needs the
  region's CLIMATE/map tables (only gen_region's session has them, where
  map::RealTerrain already runs travel on real terrain). Each needs a
  RegionWorld(tables) session or an aim block on one.
- The frame's 2F72F and 13F4B call sites (skipped: a main-loop round
  edited gen_frame in parallel).

## 12. Audit 7 round 6 status: wiring 5 leftovers and the frame's sites (partial)

Real now:
- The frame's swing (733AD from 72E85): the cursor pick 13F4B is
  AttackHooks' default cursor_pick (frame.rs no longer answers it by
  call_out): 733AD's buffer and the two dwords its stack held there come
  back through FrameHooks::stale(13F4B) (three words a call, kept by
  gen_frame's pass-through stub), XnGine's 12A608 through call (answered
  from the objects each case already drew for the old stand-in - no new
  draws). A hurt person's flash 2F490 runs missile::flash, from 2E914's
  DamageHooks::hurt_effect and the swing's 2F490(p, 0, -1) by address
  (C808D and CE70D run inside it in gen_frame). BlowHooks::splash is its
  default (damage::knock_back). Every frame/frame2/mainloop line's
  answers and stale fields gain 12a608/13f4b; writes are unchanged;
  outcomes change where the pick or the flash is reached (frame 19,
  frame2 15, mainloop 13). Mutations 4/9: caught the stale dwords
  (swapped, zeroed) and the flash's frame and alt; missed - the buffer
  moved by 4 (733AD's stack frame isn't compared, and both sides read
  the same moved buffer back), 12A608's arguments swapped (never reached:
  every frame world's view is lower than the cursor's y = 100, so 13F4B
  returns before asking XnGine; gen_attack and gen_seen cover it), the
  swing's 2F490 by address (no person is struck in the frame worlds),
  hurt_effect's fault check (the flash never faults there). 2F72F is not
  reached in the frame worlds (gen_blow/gen_missile cover it).
- Guild services' 922F6 (identify, recharge, the shop, a given basket,
  the 2/6 and 4/8 services) and qcom's 922F6(last, 0, 6) run
  invwin::open_over through building::ByCall over their hooks (92349 and
  12B136 by address; 12B136 lets the button go on both sides). guildsvc:
  the 108 lines that reached it change (104 refused: the player's +43h
  fill is over 8); aim block 1 (own stream, 300 cases: sell, goods,
  services, +43h planted <= 8) opens it in 140. Mutations 6/9: missed -
  the ? after the window (a fault inside is rolled back), the kind/
  picture of the given basket (0/6) and of service 321h (4/8): neither
  path reaches an opened window in the cases. qcom: 328 lines change -
  316 refused, of which 303 fault deleting the session's synthetic quest
  lists (the refusal box is the last call before the fault in every
  one), 12 open. 922F6 is qcom's last call there. Mutations 4/5; the
  miss drops the ? on the last statement.
- The held spell at 74024: missile::area + cast_queued (type 3) or
  missile::let_go, through building::ByCall's new MissileHooks. gen_building
  stubs their XnGine callees as missilestubs.py (23EC2/219B8 answered from
  queues only in aim 7; [195C48] = 1234h) and lets C7FD9 run inside
  5BCDE..5CB47; tests/building answers through common::MissileAnswers.
  Two random lines change; aim 7 (own stream, 120): a held spell (the
  fill or a fresh pool object with type, element, record and caster
  planted), about 44 take the held path. Mutations 7/8; the miss drops
  the ? after cast_queued (one write after it, rolled back on a fault).

Still hooked:
- frame's 92903 (the inventory window's frame): in gen_frame's worlds
  the window draws from pictures a booted session never loads, and a
  click dispatches to ~20 unported button handlers gen_frame doesn't
  stub; needs those stubs and planted pictures.
- 87281 from the attack's door (attack.rs by address): unreached in the
  frame worlds; gen_attack reaches it 4 times, but AttackHooks has no
  EnterHooks to run keep::front_door with - needs a hook method whose
  frame implementation runs it.
- frame/attack's 7FA4B and 28C72: not reached from the frame's or the
  attack's paths in any vector (enter.rs runs them for real where reached).
- attack.rs's 2F490 by address in gen_attack: unreached (no attack
  line calls it); the frame's runs for real now.

## 13. Audit 7 round 7b status: the custom screens' per-frame input

Real now: custom.rs's per-frame input (§10's "not done"). `CustomHooks::
frame` defaults to the ported 425F2 (`custom::frame_input`, through
`custom::Via`, which answers the input's own callees by address through
the new `CustomHooks::input` - mainloop's Via addresses) and returns
Option; choose 540F9, pick_skill, menu_choice 54484, pick and
specials_page stop where the input faults (the menu loops' `?`).

Cases: gen_custom.py PART 'input' (gen_custominput.py, custominput.txt,
tests/custom.rs's `custom_input_matches_original`, 6 s): a pool world
(the player, a spellbook holding one spell) and the input's state
(harness/inputcase.py, moved out of gen_frame.py; frame/frame2/mainloop
unchanged), then a skill slot's menu or the specials page's pick, 425F2
running each frame. Its callees are stubbed inside 425F2 only (a flag set
at its entry, cleared at the two menu loops' returns 541A8/54497 and at
each case's start). 300 random cases (recast key through the book, a
screen-up flag for the early return, held spells to let go - a third
past memory, faulting inside the input) plus an aim block (own stream
seed*1000+2, 120): the second menu's fault ("let go" bound to the
mouse's bit 1, set by the mouse only after the first menu), and the
werebeast's change 5Ch through the recast key (state, last change
relative to the clock, nothing or the book worn with 1Ah(3) or a near
miss, half a lycanthropy child 65h/66h): 81 compared, 39 faults, notice
4, paper doll/hands 36. custom.txt byte-identical; custominput.txt
byte-identical under LEAKCHECK=1. tests/custom.rs's two recorders come
from one macro: `Rec` (425F2 the generator's stub 'F', custom.txt) and
`Real` (the trait's default).

Mutations: 13/22. Caught: the default's call, both frame `?`s, both
menu_choice `?`s, pick's `?` in specials_page, say/notice/paper doll/
hands/broadcast/cast and InputHooks::call forwarding. Unobservable: the
`?` after choose in pick_skill (after a fault the one write it skips is
rolled back by the journal, and the guard gives None either way); and
eight adapter methods 425F2 never reaches - ScheduleHooks::message and
BookHooks' open, picture, text, font, poll, show and sound (the input
reaches only say/broadcast/cast through recast and ready, and notice/
paper doll/hands through shapechange); they exist to satisfy the traits.

Surprise: my first generator rebound COUNT (the class counts' address)
to the number of cases, so the counts went to address 1 and the port
and original disagreed on the advancement multiplier through a junk
cost read at BB03EEh - a harness bug, not a divergence.

## 14. Audit 7 round 5 status: area entry from its remaining callers (partial)

Approach: each caller's own few instructions around its 876AD run as a
slice of the original in the caller's frame on regionworld sessions
(17, 23, 5, POLITIC/CLIMATE loaded), 876AD's unported callees and the
block builders stubbed as gen_enter stubs them (entercase); the port
side is the caller's code factored into a function, its hook now a
default calling enter::relocate through a per-trait adapter (the
unported callees by address, the fatal box as 50069, 1DF7F by address,
86314 ported, the builders through overridable methods). One generator,
harness/gen_burial.py, with PARTs (gen_loadarea.py, gen_court.py); one
test file, tests/burial.rs (three tests).

Now real:
- **disease's burial** (66352's 663CC..6643F, disease::burial): 1E34D
  = area::dungeon_of_kind(area, 0, index), 876AD, 9A0A0 =
  objcode::nth, 86397 = area::free; 9A6D0 by address. CurseHooks'
  load_location/place/place_flag/free_location take the work area and
  default to those (CurseEnter). burial.txt: 300 random + aim 1 (120, own
  stream: kind-22h markers word 638Bh and near misses - 56 cases clear
  one): 287 ok, 74 faults, 59 exits. Mutations 18/24.
- **guildsvc's and qcom's CurseHooks** (Via, Ports) now use those
  defaults; their cures never reach the burial (only 66352 does), so the
  change is unreached there.
- **save's area load** (7A983's tree section header 7AB25..7AC54,
  save::load_header; load_trees calls it): TreeLoadHooks::load_area
  returns Option and defaults to relocate (TreeEnter, area_call).
  loadarea.txt 300: the loader sets the region byte to FFh first, so
  876AD always changes region (215 ask 1DF7F); 172 take the camera path;
  258 ok, 18 faults, 24 exits. Mutations 11/14.
- **crime's court** (20D09..20D33 in 20C87, crime::to_court):
  CrimeHooks::leave_building returns Option, defaults to relocate
  (CrimeEnter). court.txt 300, all ok (67 change region). Mutations 9/13.

Misses (none observable from these callers): the ? after the hook and
the stop checks after it where no case faults or ends the game there
(and after a latched fault everything is rolled back); the adapters'
MapHooks::save_bits and location_id (MapHooks is only asked by 1DD39,
map::load_region, which 876AD never runs - it asks 1DF7F by address);
town_blocks forwards (the burial loads dungeons only; no load or court
case builds a town); the court adapter's 50069 (a kind-1 relocation
never shows the box here); BURIAL_AREA's offset (scratch, not compared).

Still hooked: **qcom's Loader** (quest set-up's 87F76/1E3D3/86397 by
address): no qcom vector reaches a quest place record's area load, and
reaching one needs gen_qcom's quest session rebuilt on a region with
MONSTER.BSA and the class files (qinit's own tests run those routines
for real). The callers' own generators (gen_saveload, gen_loadtree,
gen_crime, gen_diseaseday) still stub 876AD whole; their tests keep
stand-ins.

## 15. Audit 7 round 8 status: hang lines

Every spent budget in the vectors was classified with HANGPROBE=1
(harness/hangprobe.py; HARNESS.md "Hang lines") and by reading the loop.
Classes: (a) an endless loop of the original's, a kept bug; (b) a finite
run over the budget; (c) a harness artefact.

| file | hangs | class | now |
|---|---|---|---|
| rest | 40 | (a) the pass-out recursion (7242F: STR+END not positive; message 42Fh, an hour, rested, out again). The probe saw 'budget' - the original 'returned' after 29,000 levels only because its stack ran down through the game's memory | 40 `bound` (depth 64 at 724DC) |
| restloop | 28 | 25 (a) the same recursion; 3 (c) key waits at 71B62/71D59 | 25 `bound`, 3 compared (the interrupt's release) |
| frame / frame2 / mainloop | 6 / 2 / 2 | (a) the same recursion (through 72360) | all `bound` |
| tavern | 47 | (c) key waits at 1F107 ([142309]) and 1F1AA ([142324]) | all compared |
| spellmaker | 1 | (c) key wait at 37740 | compared |
| invwin | 5 | 4 (a) 92BF7's pile walk round a cycle; 1 (a) 96AB4's settling walks (items met again) | 4 `bound` (first pile met twice, 92D42); 1 `hang` (the port's 100000-visit bound runs on without acting: no single stop point) |
| dungeonblock | 83 | (a) 36AA7's chain: a record of another type keeps the link, or links close a cycle | all `bound` (first link met twice at 36B43) |
| textrsc | 21 | 18 (a) 3D412's FEh scan, 16-bit index wrapping; 3 (a?) the expander 4633F's own scans (4640C/463FD), not looked into | 18 `bound` (index back at 0, 3D5F9); 3 `hang` |
| keep | 2 | (a) 3D412's scan (through 287BD) | 2 `bound` |
| qinit | 26 | (a) a place fitting no location: the picker 87E68 draws for ever (stubbed answers in the cycle) | `hang` - bounding it needs the picker's draw count matched |
| story | 26 | open: A1088 is memchr's `repne scasb` (A1079) with a huge count - one long scan; whether finite was not settled | `hang` |
| world | 17 | (a) a faction made its own enemy: the tree's walks recurse until the stack overruns (deep or canary) - the end is the emulator's layout | `hang` (could be bounded like the pass-out recursion) |
| death | 6 | open: 2E2CF's loop at 2E30F/2E550 (a counter to 10 at [EBP-14h] that something resets; some cycles pass 5AAE4) | `hang` |
| talk | 7 | not touched (outside this round) | `hang` |

Before: 319 hang lines. After: 233 compare state and calls - 51
outright (the key waits: tavern 47, restloop 3, spellmaker 1) and 182 as
`bound` (rest 40, restloop 25, frame 6, frame2 2, mainloop 2, invwin 4,
dungeonblock 83, textrsc 18, keep 2) - and 86 are still `hang` (qinit
26, story 26, world 17, talk 7, death 6, textrsc 3, invwin 1).

Port changes: Machine::bound_stop / bounded / nest_enter / nest_exit;
rest.rs's pass-out depth counts nesting across chains (a pass-out inside
the hour's time passing, through 72360, nests in the outer one - the
restloop test's 72360 adapter swallowed the inner chain's None and the
port went 128 deep where the original stopped at 64); dungeonblock's
chain goes round once more on another-type record instead of returning
at once (as the original), its WALK bound kept for long acyclic chains;
tavern/rest/spellmaker key waits call a hook; invwin's and text.rs's
bounds call bound_stop. Harness: bound.py, hangprobe.py, emu.Bound,
Emu.begin_bound/flush_logs. gen_rest's budget 300k -> 20M (depth 64
needs a few million instructions).

Mutants (tools/mutate.py): rest's bound 5/5; rest's key waits 4/4;
tavern's key waits 4/5 (miss: 'still down after the hook' can't occur -
the harness's interrupt always clears); spellmaker 1/1; invwin 2/2;
dungeonblock 3/3; text.rs's scan bound 1/2 (miss: stopping one step later
is equivalent - the scan writes nothing).

Left: qinit's picker, world's self-enemy recursion and textrsc's expander
scans can take the same `bound` design; story's memchr and death's loop
need their cause established first.

## 16. Audit 7 round 9 status: small wiring

- **talk's keeper (342E3): real.** gen_talk lets it run (logged "B
  building", the old answer still drawn so the stream holds as far as it
  can); tests/talk calls quest::building_keeper. Block 2 moves from line
  2989 (the real answers change later draws). Mutations: the keeper's
  answer -> 0 caught; dropping the stopped check missed (after a latched
  fault its writes are rolled back and later calls dropped).
- **crime's keeper: real, unreached.** tests/crime's time adapter runs
  building_keeper; crime.txt is unchanged - its time passing stubs the
  rumours (real_rumours false), the only path to 342E3 (a probe counted 0
  calls in 5600 lines). The mutant (-> 0) is missed for that reason.
- **RumourHooks::quest_message (1D766's 4A748): real.** Defaults to
  text::quest_message at width 0 (1D766's xor ecx,ecx) and returns
  Option; qcom's ByCall keeps the address. gen_rumour's aim block (seed *
  1000 + 1, 300 'Q' lines; the 2000 earlier lines byte-identical): quests
  named after real QRCs, 286 reach 4A748 (267 ok, 17 exits, 14 faults).
  Found: tests/rumour never cleared the quest symbols' record at 3F0200h
  (gen_rumour's snapshot does) - an earlier case's bytes leaked into a
  real expansion; cleared now. Mutations: 1D766's `?` caught, the real
  call caught; the width (0 -> 40h) missed - 3E7D7 passes flags 0, so
  the width is never read; Rec's keeper -> 0 missed - rumour's synthetic
  quests have no people or places sections, so the keeper answers 0.
- **talk's map note (287BD from 166C5): real.** TalkHooks::reveal
  defaults to keep::mark_place; 166C5 (talk::answer) returns Option<u32>
  and 1664A's hint passes the None on. gen_talk runs 287BD and its 6CB53
  load for real; lines may carry ' | note:', ' | stale:' (3D412's stale
  words, captured at 3D43Ah, fed through dir_stale) and ' | files:' (the
  DOS model after 287BD). Block 1 moves from its first reveal (case 20:
  the real 8BD50 reaches the keeper stub, which draws). Block 7 (seed *
  1000 + 7, 200 lines): asked where, outdoors, near or on the roll,
  roots and notes files varied; 151 run 287BD, 76 stale words, 2 exits.
  Mutations 5/5 on the call site, the default, the record and the answer
  word but the hint's `?` (never reached with a failing reveal);
  mark_place's body from talk 4/7 - its memset size, the location's +21h
  byte and the loaded notes' clock are missed there (talk's session
  clears the buffer and has no location record or clock; keep's test
  covers each); the stale-word feed is missed (talk's directory buffer
  holds the real directory, so both sizes find the record; keep's aim 2
  catches the feed).
- **attack's map note (287BD from 7425E): real.** AttackHooks::mark_place
  defaults to keep::mark_place through AttackText (2CE9E and 50069 by
  address, the keeper real, dir_stale from AttackHooks); frame's, click's
  and linkframe's adapters keep the address (their generators stub it).
  gen_attack's tail adds files and stale words where 287BD ran; 'exit'
  lines compare the game's end with its state. 4 lines reach it (cases
  59, 525, 1212, 1834). Mutations 2/5: the call and its record caught;
  OPEN (reachable, unaimed): the `?` after it (none of the four faults or
  exits inside 287BD), AttackText's keeper and box (no name reaching
  342E3, no load error) - an aim block of bashed front doors with a work
  buffer, roots and notes files would take them.

Left: the attack aim block above; click's two 287BD lines still by
address.

# Coverage audit 8 (master 34fcaf3)

tools/coverage.py: **1480 of 3056 game functions, 362281 of 673012 bytes
(53.8%)**, plus 15 XnGine routines (702 bytes) - unchanged since audit 7.
Every round since was wiring or verification: the links' callees (§9),
main's twelve world updates (§10), damage and pick wiring (§11), wiring 5
leftovers and the frame's sites (§12), the custom screens' input (§13),
area entry from its remaining callers (§14), hang lines (§15), small
wiring (§16), the restore speed-up (§8 of audit 7), and the last two
rounds of the fault-line state comparison (audit 6 §17). The port gained
no bytes and lost no ground: what changed is how much of it runs from
its real callers and how much of each vector line is compared.

## 1. Remaining per module

Unchanged from audit 7 §1 (no routine was ported since): 311 KB left -
~55-60 KB in G/M modules (nearly all screens inside mixed modules), ~150
KB presentation, ~63 KB C runtime, ~14 KB engine-side 3D, plus XnGine's
81 KB. The largest: xxdef.c 52.5 K (C), travel.c 25.5 K (P, the travel
map), xerftrc.c 10.6 K, colstuff.c 9.7 K (E), text.c 9.3 K (P), automap.c
9.1 K (P), itemmakr.c 8.9 K, intrface.c 8.8 K, click.c 8.4 K (M/P).

## 2. Hooks still standing

Counted as in audit 7 (function entries cited inside a `pub trait`):
**90 unported routines (26.7 KB)** named in hook traits - the same set as
audit 7: no unported routine left or joined a trait, since the rounds
wired ported code. **132 ported routines (50.5 KB)** are still named in
some trait (127 / 49.0 KB at audit 7): each wiring round adds a default
that calls the port and keeps the method for the generators that still
stub it. Most named unported (traits naming it):

| routine | traits | what | kind |
|---|---|---|---|
| 69938 | 12 | sound | P |
| 23C72 | 5 | line of sight (ai, attack, enter, missile, talk) | E |
| 7CA1F, 12B136, 12DB50, 7CB4F, 728D2 | 4-5 | pick lists, input, question box, weapon pictures | P |
| 3EDF4, 7DE23 | 4 | message windows | P |
| 58E15, 7D3CA, 7D62B | 3 | paper doll, recipe/effect screens | P |
| 20057 | 3 | terrain at a map square (qcom, travel, tree load): wraps the ported 2010F | G, wiring only |
| 135E39, 144FB4, C2D81 | 3 | XnGine pictures, block lookup | E/P |
| 59973, 3F358, 14B45B, 92349, 12A608, 135D00, C2FF5, 85163, 77960 | 2 | screens, ground height, shelf, screen pick, models, creature place | M/P/E |

## 3. Wireable now: ported routines still reached by a hook or by address

From §9-§16's "still hooked / by address / unreached":

- **5AAE4 (a spell cast) from the links (§9)**: it is the whole effect
  runtime; gen_linkframe would need gen_effect's stubs, the spellbook and
  the stale word 5B408 reads.
- **The frame's links callees (§9)**: frame.rs's Links adapter answers
  99922/2E914/65A8C/65937/89035 by address (the frame worlds would need
  the people list, the class and the player's resistances).
- **2F369 black-out (§11)**: HitHooks has no time or screen hooks; a
  default needs HitHooks to grow TimeHooks + ScreenHooks for every
  implementor; one blow line reaches it.
- **5A9F8 strike_cast (§11)**: needs EffectHooks in the damage generators
  (blow, death, attack, enchant); gen_effect runs it for real.
- **20057 (§11)**: qcom, travel, tree load patch a formula or stub it; the
  real terrain_at needs a RegionWorld with CLIMATE (gen_region's session).
- **qcom's Loader (§14)**: quest set-up's 87F76/1E3D3/86397 by address;
  needs gen_qcom on a region with MONSTER.BSA and the class files. Also
  the callers' own generators (saveload, loadtree, crime, diseaseday)
  still stub 876AD whole (gen_burial covers the routines in their frames).
- **87281 from the attack's door (§12)**: AttackHooks has no EnterHooks;
  gen_attack reaches it 4 times.
- **frame's 92903 (§12)**: the inventory window's frame needs its
  pictures and ~20 button handlers stubbed in gen_frame (presentation-heavy).
- **frame/attack's 7FA4B, 28C72 and attack's own 2F490 (§12)**: unreached
  in every vector from those callers (enter.rs runs them where reached).
- **13F4B from the automap 274B7 (§11)**: its caller is unported - nothing
  to wire.
- **287BD from click (§16)**: click's two lines still by address.
- **crime's keeper (§16)**: real but unreached (crime's time passing stubs
  the rumours, the only path to 342E3).
- **the sweep's create (audit 6 §12)**: 78566 real ends in its fatal box
  in every frame world (no monster/texture data).

## 4. Ranked queue

The port is at the method's end (§7): new bytes are 3-8 KB at most, so
value per effort is now mostly verification strength (what a vector line
proves) and the last wiring. S (one generator, a few blocks), M, L.

1. **Bound the remaining hang lines (M)**: qinit 26 (the picker 87E68
   drawing forever: match the draw count), world 17 (the self-enemy
   recursion: a depth bound like the pass-out recursion's), textrsc 3 (the
   expander's own scans 4640C/463FD); classify story 26 (memchr's long
   `repne scasb`), death 6 (2E2CF's loop) and talk 8 (untouched) first.
   87 lines move from result-only toward compared state.
2. **Aimed debt blocks (S/M)**: attack's map note (bashed front doors
   with a work buffer, roots and notes files: 3 open mutants), crime's
   keeper (an aim block with real rumours in crime's time passing),
   guildsvc's given basket and service 321h windows (2 unreached kind/
   picture mutants), the two-pass roll captures (5FE55's equality and <4,
   start_held's stale ^ 1), talk's font words in the digests, the
   arena-top restore (a fault line that allocates after its fault).
3. **Creature making in the frame worlds (M)**: monster and texture data
   in a frame world, or a gen_sweep block with 78566 real - settles the
   frame adapter's class word and collide flag (audit 7 §5).
4. **gen_diseaseday's curse loops under LEAKCHECK (S/M)**: find the state
   the restore doesn't reach (the second case's free faults in 8DA91).
5. **qcom's Loader on a region (L)**: the last area-entry caller; plus
   letting saveload/loadtree/crime/diseaseday run 876AD where gen_burial's
   slices already prove it.
6. **5AAE4 from the links and the frame's links callees (M)**: all ported
   code, new real callers.
7. **2F369 and 5A9F8 in the damage generators (M)**: HitHooks grows time
   and screen hooks; the damage generators gain EffectHooks.
8. **20057 on RegionWorld+CLIMATE (M)**: qcom, travel, tree load.
9. **87281 from the attack (S)**: an AttackHooks method whose default runs
   keep::front_door; click's 287BD lines.
10. **Generator budget (S)**: §8.

Not queued (presentation, engine-side 3D, C runtime, or unreachable):
the screens of §1, frame's 92903, colstuff's collision, mplace 25BDD,
init 4ED36/4F5F3, args 830C7, the sound driver, xxdef/xerftrc, the
automap's 274B7.

## 5. Verification debt

Classes as before: **stale** (an uninitialised local the port doesn't
model), **env** (depends on the emulator's own layout), **gap** (a gap in
the cases or the port).

| item | where | class | note |
|---|---|---|---|
| fatal_box's 'return false' twin | machine.rs | - | SETTLED (audit 6 §17 round 3): unobservable under the fault model - after the latch every write is rolled back and calls dropped |
| seen's fault check before a line of sight | guards.rs | - | SETTLED (same): its call and write come after the fault, which the model discards |
| gen_frame's links block (3F09F/65937 kinds) | gen_frame | - | SETTLED (audit 7 §9) |
| start_held's stale word ^ 1 | effect.rs | - | SETTLED (§9): **caught** - gen_diseasespell's block 6 lands 5B408's first roll on the stale word's odd neighbour (two-pass seed) |
| 5FE55's roll at equality and < 4 at 4 | click.rs | - | SETTLED (§9): **caught** (and the < 2 roll) - gen_click's block 6, two-pass seed |
| the font words [142940]/[142948] restored | talk.rs | gap | below DGROUP, outside gen_talk's digests |
| the frame adapter's 78566 class word and collide flag | frame.rs | gap | SETTLED (§13): gen_frame2's creature block runs 78566 through with the monster data; class word (-> 0, ^ 1) and collide flag (0 -> 1) caught by tests/frame |
| gen_diseaseday's curse loops under LEAKCHECK | gen_diseaseday | gap | SETTLED (§10): the state was low memory - LEAKCHECK's full restore skipped everything below 170000h, and a page-0 record an earlier case left was read back by a later 8DA91; leakcheck._case now puts back 0..10000h. The loops themselves were order-dependent (each case on the pool the last one left): they now `fresh` every case, both sides (970 lines changed); equal to their LEAKCHECK run |
| crime's keeper (342E3) | crime.rs | - | SETTLED (§9): **unobservable** - no port code calls 342E3 by address any more; time passing reaches the keeper only through World::building_npc (the real routine, caught by gen_time's keeper block) and only with real rumours, which gen_crime (no game files) stubs - tests/crime's call(0x342E3) branch is dead |
| attack's map note: the `?`, AttackText's keeper and box (3 mutants) | attack.rs | - | SETTLED (§9): keeper **caught** (gen_attack's note block); the `?` and the error box **unobservable** from the attack (see §9: no box is reachable inside 287BD there; its other None is a latched fault, rolled back) |
| guildsvc's given basket (0/6) and service 321h (4/8) window kinds | guildsvc.rs | - | SETTLED (§9): **caught** (4/4) - gen_guildsvc's aim block 2 |
| the arena-top restore after a fault | machine.rs | gap | still OPEN (§9): needs a latched fault followed, in the same outermost guard, by a heap allocation that grows the heap (heap::grow -> dpmi_alloc moves the top) - candidates load_record's buffers, build_tables' 100 KB block; none found |
| qinit's picker, 26 hang lines | gen_qinit | gap | NEW (§15): (a) a kept-bug loop; bound it by the picker's draw count |
| story's memchr, 26 hang lines | gen_story | gap | NEW (§15): cause not settled (one long `repne scasb`, finite or not) |
| death's 2E2CF loop, 6 hang lines | gen_death | gap | NEW (§15): cause not settled (a counter to 10 at [EBP-14h] something resets) |
| talk's 8 hang lines | gen_talk | gap | NEW: not classified (outside §15) |
| textrsc's expander scans, 3 hang lines | gen_textrsc | gap | NEW (§15): (a?) 4640C/463FD, not looked into |
| invwin's settling walk, 1 hang line | gen_invwin | gap | NEW (§15): the port's visit bound runs on without acting - no single stop point to compare |
| world's self-enemy recursion, 17 hang lines | gen_world | env | NEW (§15): the original's end is where the recursion overruns the emulator's stack; a port-side depth bound (as the pass-out recursion's) would turn it into compared `bound` lines |
| XnGine data interleaved with code below 170000h | all LEAKCHECK pairs | env | by construction (rewriting code pages made unicorn retranslate) |
| a hanging case dropped instead of recorded (block 1, case 1748) | gen_guildsvc | gap | SETTLED (§10): class (b), finite - 7000C's threshold scan with a skill of 100h+ walks to the top of memory and faults (70079, ~200M instructions); budget 5M -> 250M makes it a compared fault line. A PORT bug with it: threshold() never checked the latch and would spin forever (fixed, caught). Hangs are now printed as result-only lines, never dropped |
| guildsvc's fault lines compare the result only (F) | tests/guildsvc | gap | SETTLED (fault-branch check, §11): gen_guildsvc writes `fault` with the calls and digests at the fault; tests/guildsvc runs the call under common::run, logs through common::log and compares both on fault lines (2 lines changed) |
| world's fault lines compare the result only | tests/world | gap | OPEN (fault-branch check, §12): its 15 fault lines pass with every digest changed - convert with the hang round, which owns world. SETTLED (§13): gen_world took a fault line's digests after restoring memory; it now takes them and the calls before, and tests/world compares them (tools/faultcheck.py: world fails as it should) |

Counts at audit 8: **15 gap, 2 env, 0 stale** (audit 7: 8 gap, 1 env, 0
stale). Three of audit 7's rows settled (two under the fault model, one by
the links round); the rise is new rows, mostly the 87 hang lines §15
classified but left result-only, which audit 7 counted under §6 rather
than as debt. Not counted (scope choices, nothing steered): digests
leaving out boot residue below the start-up stack; LEAKCHECK's deliberate
sequences (gen_maps, gen_area, gen_names, gen_effect's strike3 block,
region's first and last lines).

## 6. Verification strength

- **Fault lines compare state** (calls and digests up to the original's
  faulting instruction; journal/rollback in Machine) in every test since
  audit 6 §17's third round: 4,819 fault lines across 53 vector files
  (text 444, monster 322, qcom 316, effect 278, time 260, frame 253,
  frame2 243, click 210, career 206, stock 203 ...). Still result-only by
  design: modelled stops that aren't the original's fault (text's 393
  lines naming an unported code, config's token overrun), `garbage` lines,
  and hangs.
  CORRECTED (§11, fault-branch check): not every test - tests/guildsvc
  (2 `F` lines, no digests) and tests/world (15 fault lines that pass with
  every digest changed) never compared state, and tests/guards and
  tests/newgame skipped the comparison on fault lines they don't have yet
  (gen_newgame wrote fault lines without state; gen_guards labelled a
  spent budget `fault`). `tools/faultcheck.py` now checks this
  mechanically: it changes every digest on every fault line of each
  vector file and runs the test that reads it. guildsvc, guards and
  newgame are converted; world is left to the hang round (queue 1).
- **Hang lines**: of 319 at audit 7, 233 now compare state (51 as answered
  key waits, 182 as `bound` lines stopping the original where the port
  bounds its loop); **87 are result-only** (qinit 26, story 26, world 17,
  talk 8, death 6, textrsc 3, invwin 1) - queue 1.
- **LEAKCHECK=1** passes on both sides for every Snapshot/PoolWorld pair
  and the 39 generators / 52 tests that reset by hand; gaps: gen_diseaseday's
  curse loops, XnGine data below 170000h, the deliberate sequences.
- **Mutation misses** recorded in §9-§16: about 45 proven unobservable
  (mostly a `?` or stop check whose only None is a latched fault, which
  the rollback makes invisible; adapter methods a path never reaches;
  constants the data never distinguishes), about 8 unreached from one
  test but caught by another, and 8 open (§5: crime keeper 1, attack map
  note 3, guildsvc windows 2, arena-top 1, plus start_held ^1).
- **Fault-model blind spot** (new class of equivalence): a fault check
  dropped where the only effect after it is rolled back is unobservable
  by construction. That is right for the vectors (the original never runs
  past its fault), but it means "a `?` is missing" is no longer a
  catchable mistake on fault paths - only on paths where the None isn't
  a latched fault (fatal boxes, modelled stops).

## 7. End state

Unchanged estimate: the method ends at about **365-370 KB of 673 KB
(54-55%)**; the port is at 362 KB, with 3-8 KB of reachable state left
(automap 29670's walk if it is state, support/objlib odds and ends). What
the rest of a playable port would need, none of it portable by this
method (no bit-exact state to compare):

| part | where in the original | size | what |
|---|---|---|---|
| renderer | XnGine (C0000h object) + engine-side game code (colstuff, mplace, sky, the view copy) | ~81 KB XnGine + ~20 KB | the 3D world, models, flats, sky, palette, the view |
| screens | travel, text, automap, itemmakr, intrface, sheet/note/options, custom/generate, inven's transport, bank, equip, potions/loadsave, profile.. | ~150 KB | menus, windows, maps, the HUD's drawing |
| input | XnGine's keyboard/mouse (12B136, 12B49E, 12AC00 page), xxdef's BIOS/DOS calls | a few KB + C runtime | the raw devices 425F2 reads through hooks |
| audio | sound.c + the driver (69938, the music) | ~5 KB + driver | sound effects, music |
| collision and movement | colstuff 2294E/2455D/2257C, XnGine's step/heading | ~10 KB + XnGine | moving through the world |
| C runtime | xxdef.c, xerftrc.c | ~63 KB | x87 float, stdio, DOS calls, error reporting (most needed only as std equivalents) |

The game-logic core (everything the state vectors compare) is the part
that can't be rebuilt from observation alone; it is essentially done.

## 8. Generator budget

regen_check (FULL=1, JOBS=4) at 34fcaf3: **all 110 generators reproduce**
(about 9 minutes at a load average of 3-4). Slowest under four jobs:
diseaseday 67, monster 59, crime 59, qinit 55, progress 52, arriveblocks
50, click 48, enter 43, career 42, keep 41 (s).

Alone (one at a time, output compared with the vectors: all the same):

| generator | alone | load then |
|---|---|---|
| diseaseday | **64 s** | 2.0 |
| monster | 58 s | 1.4 |
| crime | 55 s | 1.2 |
| qinit | 51 s | 1.1 |
| progress | 38 s | 1.3 |

Over ~60 s alone: **diseaseday** only (50 s at audit 7; the held-spell,
fault-state and area-entry rounds each added fields or cases). Speed idea:
its cost is emulating 21 game days per case, so split it like gen_enter
(the random stream and the aim blocks into two files run in parallel),
as its held-spell block already runs apart (gen_diseasespell, PART
'spell'). monster and crime stay
within 5 s of the limit (emulation-bound: monster's 3000 cases, crime's
long sentences).

## 9. Round 2 status: aimed debt blocks

Five §5 rows settled, one still open (the arena top).

- **attack's map note** (gen_attack's note block, own stream seed * 1000 +
  2, 200 swings; the first 2300 lines byte-identical): a swing that
  strikes nobody picks a bashed house door (kind 2Bh, +15h bit 0, record
  +1Bh) in a town whose location word gives 74, the roll aimed under 10,
  so 287BD runs for real (187 of 200). The record spans table-built,
  owned, TEXT.RSC-named (TEXT.RSC opened on both sides, a line's
  ` | rsc`) and house kinds; a running quest's person keeps the house in
  two thirds; a notes file of the world's kind (or another's) is planted
  (` | note:`). 2CE9E is stubbed in the generator as the test's recorder
  answers it. **AttackText's keeper -> 0: caught.** The `?` after 287BD,
  the adapter's error box and its quest-symbol forward: **unobservable
  from the attack** - mark_place's None is either a latched fault (rolled
  back) or a fatal box, and none is reachable there: load_file's
  can't-open can't follow exists_hd (for an .atf both build HD_PATH +
  name), no-memory needs [195C44] = 0 and a full heap, a short read a
  short host file; the expander's no-text box is reached by no TEXT.RSC
  record from here (a throwaway sweep of all 1409 as house names through
  287BD: 1320 reached it, 0 boxes, 0 exits; TEXT.RSC holds no quest
  symbols, so the quest-symbol forward is never asked).
- **crime's keeper: unobservable** - nothing in the port calls 342E3 by
  address; time passing reaches the keeper only through
  World::building_npc (caught by gen_time's keeper block) and only with
  real rumours, which gen_crime stubs. tests/crime's call(0x342E3) arm is
  dead code.
- **guildsvc's windows** (gen_guildsvc aim block 2, own stream seed * 1000
  + 2, 160 'g' cases, the player's +43h at most 8; the first 1999 lines
  byte-identical): the Mages Guild's service 321h for a non-member (82
  open the 4, 8 window) and a guild-3 promotion that gives an item
  followed by a guild-3 service that leaves the basket alone (the basket
  offered on leaving, 0, 6). **4/4 caught.** (gen_guildsvc still drops a
  case that hangs - one in block 1, case 1748: a pre-existing avoidance,
  not looked into.)
- **5FE55's roll edges** (gen_click block 6, own stream seed * 1000 + 6,
  160 chests on tables 9..0Eh, chance 1..99; the first 6980 lines
  byte-identical): **two-pass seed** - a code hook at 7D6AE notes the seed
  before each roll whose return address lies in 5FE55; a measuring run
  finds it and the number of draws from the case's seed; the case's seed
  is chosen by running the LCG backwards from a state whose roll is the
  edge (the chance for <=, 4 for < 4), checked by another measuring run
  (up to 8 tries), then printed. 29 of 80 chance rolls and 21 of 80 < 4
  rolls land on the edge. **<= chance, < 4 and < 2: caught.** gen_click
  57 s alone.
- **start_held's stale word** (gen_diseasespell block 6, gen_diseaseday's
  stream seed * 1000 + 6, 60 cases; the first 300 lines byte-identical):
  block 5's own-record landings with the stale word 50 or 30h (whose ^1
  differs below 101), 5B408's first roll landed on the odd neighbour (51
  or 31h) by the same two-pass seed; 19 of 60 land. **stale ^ 1 and -> 0:
  caught.** gen_diseasespell 51 s alone.
- **the arena-top restore: still open** - catching it needs a latched
  fault followed, in the same outermost guard, by a heap allocation that
  grows the heap (heap::grow -> dpmi_alloc is the only thing that moves
  the top): load_record's buffers or build_tables' 100 KB block after a
  guarded wild read. No such case found.

Counts after this round: **10 gap, 2 env, 0 stale** (audit 8: 15 gap).

Two-pass seed recipe (for any roll edge): hook 7D6AE, keep the seed when
the return address is in the routine; k = draws from the case's seed to
that seed (step the LCG); pick x with roll(x) = edge, seed = LCG^-k(x)
(a^-1 = pow(41C64E6Dh, -1, 2^32)); rerun to check (a draw before it may
move with the seed).


## 10. Round 4 status: diseaseday's curse loops, its budget, guildsvc's dropped hang

- **Curse loops under LEAKCHECK.** The "state the restore doesn't reach"
  was low memory: `leakcheck._case` restored only from 170000h up, and a
  page-0 record one curse case left was read back by case 115's final
  8DA91 (the fault). `_case` now also puts back 0..10000h (data, as
  `dos.Snapshot` and `fresh` already did). With that, the loops were
  still order-dependent by design - each case ran on the pool the previous
  case's tree had been built and deleted in - so all three loops now call
  `leakcheck.fresh(e, d)` through one call site (`curse_fresh`; `fresh`
  keys its picture by caller and the three blocks must share the set-up
  picture), and tests/diseaseday's curse lines `fresh_case` their session.
  970 curse lines change (order dependence only; 94 fault lines before and
  after); the file equals its LEAKCHECK=1 run, the test passes with and
  without LEAKCHECK, and dropping the test's `fresh_case` is caught.
- **Budget.** gen_diseaseday: 64 s -> 51 s alone (load ~2): the pool no
  longer grows and fragments over 1,100 cases. Under ~60 s; no split needed.
  gen_diseasespell (PART 'spell') is untouched.
- **gen_guildsvc case 1748.** HANGPROBE: `budget n=4 (fault) head=70073`,
  class (b). 7000C's threshold scans walk 186F08/186F12 while a byte is
  below the guild skill's value; a skill of 100h+ meets none, so the scan
  runs to the top of memory and faults at 70079 (~200M instructions). The
  port's `guild::threshold` never checked the latch - past the top a
  guarded read gives 0, so it would have spun forever: fixed (stops at
  `m.faulted()`; dropping the check hangs the test - caught). gen_guildsvc's
  budget 5M -> 250M (32 s alone) makes it a compared fault line (one line
  added; all others byte-identical); a spent budget now prints a
  result-only `hang` line instead of dropping the case.

## 11. Audit 8 round 1 status: the result-only hang lines

Of the 87 result-only hang lines, 81 are now 'bound' lines (compared
like fault lines: calls and state at the stop), 5 are compared fault
lines, and 1 stays result-only. In each bound line the port and the
generator stop at the same point; the port's limit is a bound stop
(Machine::bound_stop, which now takes &self), so a test can tell it
from a latched fault.

| file | lines | class | handling | lines changed |
|---|---|---|---|---|
| qinit | 26 | (a) a place fitting no location draws (87E68) for ever | bound at the run's 301st draw: area::DRAW_LIMIT, the new Machine::count_bound (visits per run, cleared at the outermost guard's end), gen_qinit's draw stub setting Emu.bounded | 26 |
| world | 17 | (a) self-enemy cycles: 10 child cycles (19323 recursing until the stack ran down - layout-dependent), 2 sibling cycles in 19323, 5 parent cycles in 1B06F | faction.rs's runaway (WALK_DEPTH/WALK_STEPS) and politics::search's limits are bound stops; gen_world stops 19323 at loop head 19336 with WALK_DEPTH+1 active (bound.install; 4097 frames of 40 bytes end at 3C8000h, above everything compared), and the read-only cycles at the first node met again in the same activation (per frame) | 17 |
| textrsc | 3 | 2 (a) the expander's name copy past its 400h-byte frame buffer (16-bit index onto the source pointer); 1 (a) nested expansion recursing until a smashed return jumps to 21F40004 | the 2: bound at the store paths 4641D/46480 with the index at 400h - a 401st byte that is no terminator (text.rs FRAME, both copies), now shared as bound.text(e); case 978: result-only - the port stops earlier with a modelled None (neither bounded nor latched) at a point not identified | 2 |
| story | 26 | (a) a missing question: memchr gives 0, the walk restarts at 1 and repeats itself | character.rs's restart and WALK_LIMIT stops are bound stops; gen_story stops 2487C at 248BA and 248FE at 2495F/249A2/249BD, counted per call where the port counts | 26 |
| death | 6 | (a) the drain bug's enchantment list round for ever (2E2CF) | bound at the 100001st round's body entry 2E322 (per frame); budget 400M | 6 |
| talk | 8 | 3 (a) 3D412's FEh scan going round; 5 (b) an unterminated word's strcat running to memory's end (~155M instructions) | the 3: bound.text(e) in gen_talk; the 5: garble's budget 200M - compared fault lines | 8 |
| invwin | 1 | (a) 96AB4's settling walks meeting moved items again | bound at the 20001st walker callback (92013/9219A entered from 8E37F), counted across both walks per 96AB4 call; the port's VISITS lowered 100000 -> 20000 (real inventories are tens of items; 100000 would cost ~140M instructions); budget 40M | 1 |

The read-only cycles (world's sibling/parent cycles, story's 2487C
loop) write nothing and call nothing inside the loop, so the stop point
inside them leaves the same compared state and calls on both sides even
where the counts differ (the generator stops at the first repeat, the
port after WALK_STEPS/WALK_LIMIT steps). Loops that write or call
(death's rounds, 248FE's outer loop, invwin's walk, qinit's draws) stop
at the exact same visit.

Port bugs: none found - every limit already sat where it should; they
were modelled stops, now bound stops.

Mutations (tools/mutate.py), 26 written, 16 caught:
- caught: DRAW_LIMIT 299/301; count_bound's `>=`, its count kept one
  short, its count not cleared; faction's runaway without the bound
  stop; text's frame bound stop removed (both forms); story's
  find_question second-restart stop removed; death's rounds 99999/100001
  and its stop removed; invwin's VISITS 19999/20001 and its stop removed.
- unobservable: area's `return None` after count_bound (the stop is
  already set: what follows only writes, rolled back, and its loops
  return at faulted()); WALK_DEPTH 4095/4097 (the recursion only reads:
  the same state at any depth); story's restarts 3 (two forms: one more
  read-only lap).
- not reached: story's WALK_LIMIT stops (two) and 248FE's second-restart
  stop (every story bound line stops in 2487C); text's FRAME 3FFh/401h
  (needs a name of exactly 400h bytes followed by a terminator - the
  case where the original finishes normally; the bound now sits at a
  401st byte that is no terminator, on both sides, where before both
  stopped at 400h regardless).

Budget: gen_talk now takes ~83 s alone (load ~3; under 38 s before):
the five runaway copies cost ~45 s. A native strcat fast path (fastobj-
style, with the original's exact fault point) would bring it back.

## 12. Fault-branch check: every test's fault lines compare state

`tools/faultcheck.py` checks mechanically what audit 8 §6 claimed: for
each vector file with fault lines (a field whose first word is `fault` or
`F`) it changes the last digit of every 8-hex-digit token (a digest) in
that field and after, runs the test that reads the file, and puts the
file back. A test that still passes doesn't compare state on its fault
lines; a file whose fault lines carry no digest is reported `no-digests`.
It respects target/mutate.lock. Limits: one changed digest per line
suffices to fail a test, so a test that compares state on some fault
lines but not others (one op converted, another not) can pass the check
for the file; and files with no fault lines today are not exercised (so
the generators were also read for fault/hang labels and dropped cases).

Result at the start of this round: 55 files with fault lines; 53 fail
when their fault digests change (state compared); **guildsvc**
(no-digests: gen_guildsvc wrote `F -`) and **world** (passes with all 60
digests changed) don't. Reading the generators found two more latent
gaps with no fault lines today: gen_newgame wrote `| - | fault | -` (no
calls, no state) and tests/newgame skipped its fault lines; gen_guards
labelled a spent budget `fault` and tests/guards skipped its fault lines.

Converted:
- **guildsvc**: gen_guildsvc writes `fault` with the calls made before
  the fault and the digests at it; tests/guildsvc runs the call under
  `common::run`, logs through `common::log`, asserts a latched fault and
  compares calls and digests. 2 vector lines changed (d 1086, g 1748); no
  divergence.
- **newgame**: gen_newgame writes its fault lines like ok lines (calls,
  `fault`, digests); tests/newgame runs under `common::run`, logs through
  `common::log`, asserts a latched fault and compares. No vector line
  changed (no fault lines).
- **guards**: gen_guards labels a spent budget `hang` (result only), not
  `fault`; tests/guards runs every op under one `common::run` (free_spot
  and dress lose their own guards), logs through `common::log`, and
  compares calls and digests on fault lines. No vector line changed.
- **world**: not touched (the hang round owns it) - §5 row.

Mutants on guildsvc: the threshold scan stopping at 100h instead of the
fault latch is caught. Disabling the journal (note_write), `stopped()`
answering false, and logging calls after the stop in the test are
missed: in both fault cases the port faults on a read and returns - no
write or call follows the fault, so there is nothing to roll back or
drop. faultcheck on guildsvc now fails (state compared).

## 13. world's fault lines, gen_talk's budget, textrsc case 978

**world** (078d190): gen_world restored memory from its pristine copy
before printing a fault line's digests, so its 15 fault lines (the boot
block's 1CBF9 faults, the player past memory) carried the pristine
image's digests and no calls. The digests and the call log are now taken
before the restore (hang lines keep the restored memory's digests), and
tests/world compares them like a bound line, the call under common::run
and the stop required to be latched. Only those 15 lines changed; no
port divergence. tools/faultcheck.py now reports world compared. Two
mutants (dropping 1CB3C's writes before the faulting read) are caught,
but also by ok lines: no mutant only a fault line can see was found.

**gen_talk** (ed48e4a): 83 s -> 45 s alone (load 2-4), talk.txt
byte-identical. The five garble cases copy a word onto itself 32h bytes
on through all memory (B2F57 strcat's pair loop, ~45 s emulated).
harness/fastcopy.py, opt-in (gen_talk only), hooks B2F69 once per call
and copies whole pairs without a zero byte at host speed - in chunks no
longer than the gap when dst > src, then as the first gap bytes repeated
once every read is of a byte the copy wrote; a memmove when dst <= src -
stopping 40h below MEM_TOP; the pair with the zero, and the last pairs to
the faulting access, are emulated, so the stop and the fault are the
original's. It stands aside for a destination below 170000h (the copy
would run over the code) and a gap of 1.

**textrsc case 978** (7f02cc0): `%n` with [195F5C] naming a record that
holds `%n` nests 4633F without end. The port had no limit: it nested 2046
deep until the arena ran out, a load gave 0 and expanding address 0 gave
an unlatched, unbounded None. The original recursed (~580h bytes of
stack a level) until it smashed its return address. Now the port gives up
entering the 33rd level (text.rs EXPAND_DEPTH, Machine::text_enter /
text_exit - its own counter, not the pass-out recursion's), and
bound.text stops the original at 4633F with 32 levels active, its stack
still its own (3EF99C at depth 3). The line is a bound line and matched
as it stood. Every generator running bound.text gets the bound; no other
vector changed (no other text nests past 4). gen_textrsc's loop is now
case(n, aim) (first 1000 lines unchanged but 978) plus aim block 1 (own
stream seed*1000+1, 40 texts of 33..40 %n on a real record, budget 300M):
many sequential expansions in one run. Mutants 5/5 (31, 33, `>` for
`>=`, the stop dropped, the exit dropped - the last only by the aim
block). Result-only hang lines left: none.

## 14. Audit 8 round 3 status: creature making in the frame worlds

78566 (creature making) ran whole in the frame worlds but always ended in
its fatal box: no MONSTER.BSA, no texture record. So the sweep's 2599F
never reached 2257C, and the frame adapter's class word and collide flag
were untested (audit 6 §12).

gen_frame.py, PART 2 only (gen_frame2.py, frame2.txt): the monster
session - MONSTER.BSA and CLASS00..18.CFG in the disk tables, MONSTER.BSA
open at [195AC8], as gen_creature.py's - is made once before any stub
(the path builder 6D13E is one) and kept as a second snapshot. A new aim
block (its own stream, seed * 1000 + 12, 120 cases after the 750 random
ones) restores it and, every case: a creature's marker where the camera
stands (monsters, kinds 2Bh..7Fh, classed people); 135D00 answering a
zeroed texture record at 370000h after 0-2 waits; 78566's class word
planted at its entry (every word found in these worlds was 0, so
`stale = 0` was equivalent until planted) - a class index 0..12h, or 13h
(no such file); the guards' countdown [178A14] at 0/1/-1, so 40F7F sends
them (none out of sight: 2..5 new guards, kind 92h, CLASS18.CFG). 135D00
is a Python stub answering its queue now (the same line and 0 default as
the native stub it replaces). 6CB53 runs for real when 78566 calls it
(CLASSnn.CFG; the port's disk::load_file), and so does 6D13E when that
load's finder 6CD6E calls it; every other caller's load stays a stub.
Such lines' writes start with `monster`; tests/frame.rs makes the same
session with the port's disk::add_file / archive::open after its restore.

Lines: frame2.txt's first 750 byte-identical (frame.txt, mainloop.txt
unchanged); the block 57 ok, 36 faults (garbage pointers in the AI and
damage, as elsewhere in the frame), 27 game exits (a class word naming
no file; a texture still 0 after its one wait - the original's
"Insufficient texture memory"). 55 cases complete a creation (4D195),
39 place guards (149 calls to 77960), about 500 2257C calls. gen_frame2
19 s alone (load 8.6); byte-identical under LEAKCHECK=1; faultcheck:
frame, frame2 and mainloop compare state.

Mutations against tests/frame alone, final vectors: 17 of 17 caught -
frame.rs: the class word (-> 0, ^ 1), the collide flag (0 -> 1),
create's result dropped; creature.rs: the class index (stale ^ 1),
idx == 12h, the class file's index, the texture wait, extra pictures,
the guard's level roll (kind 92h, range(3, 6)); guards.rs: sent == 0,
range(2, 5), kind 92h, +270h, place_guard's 0, the countdown's t > 0.
Settles the frame adapter's row (§5).

