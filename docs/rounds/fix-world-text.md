# fix-world-text

Three of the catalogue's confirmed bugs (docs/fixes-catalogue.md), each
behind its fix bit (src/fixes.rs), off by default. Test:
tests/fixes_world_text.rs runs every case both ways.

## The original first

`harness/confirm_fixes.py FALL.EXE holiday guild_byte date_suffix`, re-run:

    holiday: answers over 62 regions x 4 days: {0: 248}; the list's first region byte ff, 38 regional entries never named
    guild byte: a membership with the guild byte asked for - guild 11: found | guild 91: not found (0) | guild 95: not found (0)
    date suffix: 1st of Morning Star | 2nd ... | 21th of Morning Star | 22th of Morning Star | 23th of Morning Star

## DateSuffix (4AA7D, calendar.rs `date_string`)

The suffix ("st", "nd", "rd", "th" at 17CBE3) is indexed by the 0-based
day capped at 3. With the fix on, it's indexed by the day's last digit,
with 11th..13th as "th".

- Off: all 2000 recorded `date` cases of calendar.txt, replayed and equal
  to the original's text, including its "21th", "22th" and "23th" (for
  example `date db0c3c88`, "22th of Sun's Dawn").
- On: 1st, 2nd, 3rd, 4th, 11th, 12th, 13th, 20th, 21st, 22nd, 23rd, 24th,
  30th.

## HolidayNeverNamed (4A8DB, calendar.rs `holiday_index`)

The search stops at the first entry whose region byte is FFh, taking it
for the list's end. But FFh marks an everywhere-holiday, and the shipped
list's first entry is one (New Life), so the answer is always 0 and %hol
(4AA47) always names New Life.

The list (53 entries, 35h, in day order) interleaves the regions' own
holidays with the everywhere ones. With the fix on, the routine walks
the 35h entries as 4A98C does, taking FFh as everywhere, and answers the
latest entry of the region or everywhere on or before today. A first
match would always be New Life, so the latest is the only reading that
names a holiday. The original's bound (past day 163h, 0) is kept.

- Off: all 4000 recorded `hindex` cases answer 0, as the original's do.
- On: region 2 (everywhere only) gives New Life, Hearts Day, First
  Harvest and North Wind's Festival through the year. Region 0 gives
  Ovank'a, Festival of Blades and Baranth Do. Region 18h gives Scour Day,
  Mad Pelagius and Flower Day. Region 17h gives Saturalia.

## GuildByteSign (70191, guild.rs `visit_guild`)

The key is compared sign-extended with the membership's zero-extended
guild byte, so a key from 80h never matches.

**Reachable on the shipped game.** 70EC0 (guildsvc.rs `guild_of`) gives
each temple a guild value from 8Eh to 95h. Joining at the temple's hall
(6D91A, guildsvc.rs `standing`) writes that value as the new membership's
guild byte. So every temple member holds a byte from 80h up:

- 91h is faction 1Ah/5Ch, Akatosh (FACTION.TXT #26).
- 95h is faction 23h/24h, Kynareth (#35).

The breath bonus (rest.rs, 702A0(95h)) and the journey's discount
(travel.rs, 702A0(91h)) ask for exactly these, and never find them in
the original. Quest checks that pass a temple's number (qinit.rs) are
affected the same way.

With the fix on, the key is compared zero-extended, except FFh. That is
70239's "no guild" key (`membership_of_faction`), which must still match
no guild byte, or a membership made with guild_of's -1 would match it.

- Off: 11h found; 91h and 95h not found (as confirm_fixes.py).
- On: 11h, 91h, 95h and 8Eh found. A membership with byte FFh is found by
  its faction word only, both ways.

UESP describes Kynareth's breath bonus as working. In FALL.EXE 1.07.213
it doesn't: the lookup never finds the membership, as run above.

## Checks

- tools/quick.sh calendar guild guildsvc rest travel text fixes_world_text
- LEAKCHECK=1 on fixes_world_text
- cargo clippy, for the crate and for view/ with `--features audio`
