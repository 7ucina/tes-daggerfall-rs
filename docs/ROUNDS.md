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
