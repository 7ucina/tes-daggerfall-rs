//! The original's bugs that Daggerfall Unity corrects and the port's fixes
//! lacked (docs/fixes.md, 2026-12-29), each on the case
//! harness/confirm_fixes.py runs on FALL.EXE: with the fix off the port gives
//! the original's result (quoted from its output), with it on the corrected
//! one.
use daggerfall::attack::{AttackHooks, judge_lock, use_door};
use daggerfall::combat::BlowHooks;
use daggerfall::crime::{self, CrimeHooks};
use daggerfall::damage::{HitHooks, ScreenHooks};
use daggerfall::engine::{Engine, Options};
use daggerfall::exe::Image;
use daggerfall::fixes::{self, Fix};
use daggerfall::itemgen::ItemHooks;
use daggerfall::machine::Machine;
use daggerfall::monster::{self, MonsterHooks};
use daggerfall::rest::{RestHooks, recover_hour};
use daggerfall::text::{TextHooks, expand};
use daggerfall::time::TimeHooks;
use daggerfall::{converse, names, qinit, rumour, world};
#[macro_use]
mod common;

const PLAYER: u32 = 0x19_5BE0;
const PLAYER_OBJECT: u32 = 0x19_5AA0;
const REGION: u32 = 0x19_6268;
const P: u32 = 0x30_0000;
const SEED: u32 = 0x18_89F0;

fn mask(f: &Fix, on: bool) -> u64 {
    if on { 1 << f.bit } else { 0 }
}

/// A block of the case area, zeroed.
fn clear(m: &mut Machine, at: u32, n: u32) {
    m.mem[at as usize..(at + n) as usize].fill(0);
}

fn cstr(m: &Machine, a: u32) -> String {
    m.mem[a as usize..].iter().take_while(|&&b| b != 0).map(|&b| b as char).collect()
}

/// Everything asked for outside answered 0; the reputation events, the lines
/// said (7CB4F) and the walk of the dungeon's doors noted.
#[derive(Default)]
struct Rec {
    favour: Vec<i32>,
    said: Vec<u32>,
    dmg: common::DmgAnswers,
    calls: Vec<String>,
}

damage_hooks!(Rec);

impl HitHooks for Rec {
    fn disease(&mut self, _: &mut Machine, _: u32, _: u32) {}
    fn has_effect(&mut self, _: &mut Machine, _: u32, _: u32) -> u32 {
        0
    }
    fn add_effect(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) {}
    fn black_out(&mut self, _: &mut Machine, _: u32) {}
}

impl BlowHooks for Rec {
    fn wear(&mut self, _: &mut Machine, _: u32, _: i32) {}
}

impl TimeHooks for Rec {
    fn call(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
        0
    }
    fn real_rumours(&self) -> bool {
        false
    }
}

impl ScreenHooks for Rec {
    fn screen(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
        0
    }
}

impl CrimeHooks for Rec {
    fn load_image(&mut self, _: &mut Machine, _: u32, _: u32) -> u32 {
        0
    }
    fn show(&mut self, _: &mut Machine, _: u32) {}
    fn message(&mut self, _: &mut Machine, _: u32, _: u32) {}
    fn after_walk(&mut self, _: &mut Machine) {}
    fn ask(&mut self, _: &mut Machine, _: [u32; 7]) {}
    fn faction_event(&mut self, _: &mut Machine, _: u32, delta: u32) {
        self.favour.push(delta as i32);
    }
    fn release(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) {}
    fn delete_object(&mut self, _: &mut Machine, _: u32) {}
}

impl RestHooks for Rec {
    fn message(&mut self, _: &mut Machine, _: u32) {}
    fn notice(&mut self, _: &mut Machine, _: u32, _: u32) {}
    fn sound(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) {}
    fn draw_breath(&mut self, _: &mut Machine, _: u32, _: u32, _: u32, _: u32) {}
    fn building(&mut self, _: &mut Machine, _: u32) -> u32 {
        0
    }
    fn warn(&mut self, _: &mut Machine, _: u32) {}
    fn load_image(&mut self, _: &mut Machine, _: u32) -> u32 {
        0
    }
}

impl AttackHooks for Rec {
    fn call(&mut self, _: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if addr == 0x7_CB4F {
            self.said.push(args[0]);
        }
        0
    }
    fn heading(&mut self, _: &mut Machine, _: u32, _: u32, _: u32, _: u32) -> u32 {
        0
    }
    fn ahead(&mut self, _: &mut Machine, h1: u32, h3: u32, _: u32) -> [u32; 3] {
        [h1, h3, 0]
    }
    fn aim(&mut self, _: &mut Machine, _: u32, _: [u32; 3], _: u32) {}
    fn stale(&mut self, _: &mut Machine) -> i32 {
        0
    }
}

impl ItemHooks for Rec {
    fn magic_item(&mut self, _: &mut Machine, _: u32, _: u32) {}
    fn artifact(&mut self, _: &mut Machine, _: u32, _: u32) {}
    fn book(&mut self, _: &mut Machine, _: u32, _: u32) {}
}

impl MonsterHooks for Rec {
    fn outfitted(&mut self, _: &mut Machine, _: u32) {}
}

impl TextHooks for Rec {
    fn quest_symbol(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) -> Option<u32> {
        None
    }
    fn building_npc(&mut self, _: &mut Machine, _: u32) -> u32 {
        0
    }
}

/// The court from `step` to its end, the player with 1 of 100 health, gold
/// `gold` and a legal reputation of -40 after a crime that cost 40: the
/// health, the legal reputation and what the region's people are told.
fn court(m: &mut Machine, fixes: u64, step: u8, defence: u8, fine: u32, days: u16, gold: u32) -> (u16, i16, Vec<i32>) {
    let (scr, img, obj) = (0x31_0000u32, 0x33_0000u32, 0x34_0000u32);
    m.fixes = fixes;
    common::faction_tree(m, "f.11.1.ffff.0.32.1ff.0");
    clear(m, P, 0x400);
    clear(m, obj, 0x400);
    clear(m, scr, 64000);
    clear(m, img, 64000);
    for (off, v) in [(0x7C, 1), (0x7E, 100), (0x20, 50), (0x28, 50), (0x2A, 50), (0xA3, 50)] {
        m.w16(P + off, v);
    }
    m.w32(P + 0x85, gold);
    for (at, v) in [(PLAYER_OBJECT, obj), (PLAYER, P), (crime::WORLD, obj), (crime::SCREEN, scr), (crime::IMAGE, img)] {
        m.w32(at, v);
    }
    m.w8(crime::MODE, 0x15);
    m.w8(crime::STEP, step);
    m.w8(crime::PLEA, 1);
    m.w8(crime::DEFENCE, defence);
    m.w32(crime::FINE, fine);
    m.w16(crime::DAYS, days);
    m.w32(crime::SEVERITY, 20);
    m.w8(0x19_62B0, 1); // (the days don't wear reputations away)
    m.w8(REGION, 0x11);
    let rep = crime::REGIONS + 2 + 0x11 * 0x50;
    m.w16(rep, -40i16 as u16);
    let mut h = Rec::default();
    for _ in 0..40 {
        if m.r8(crime::MODE) != 0x15 {
            break;
        }
        crime::court_step(m, &mut h).expect("the court goes on");
    }
    assert_eq!(m.r8(crime::MODE), 0, "the court ended");
    (m.r16(P + 0x7C), m.r16(rep) as i16, h.favour)
}

/// confirm_fixes.py `court_ways`: "a fine alone, paid: health 1, legal -21,
/// people [-9] | acquitted: health 1, legal -40, people [] | banished:
/// health 1, legal -40, people [] | guilty, fine and prison: health 100,
/// legal -2, people [-9, -9] | guilty, too poor: (the same) | found guilty:
/// health 100, legal -21, people [-9]".
#[test]
fn the_ways_out_of_court() {
    if common::machine().is_none() {
        return;
    }
    let (vitals, favour) = (mask(&fixes::COURT_VITALS, true), mask(&fixes::SENTENCE_FAVOUR, true));
    // step, defence, fine, days, gold; the original's; with SentenceFavour
    type Way = (&'static str, (u8, u8, u32, u16, u32), (u16, i16, Vec<i32>), (i16, Vec<i32>));
    let ways: [Way; 6] = [
        ("a fine alone", (1, 2, 80, 0, 1000), (1, -21, vec![-9]), (-21, vec![9])),
        ("acquitted", (9, 2, 80, 6, 1000), (1, -40, vec![]), (-21, vec![9])),
        ("banished", (1, 0, 80, 6, 1000), (1, -40, vec![]), (-40, vec![])),
        ("fine and prison", (1, 2, 80, 6, 1000), (100, -2, vec![-9, -9]), (-21, vec![9])),
        ("too poor", (1, 2, 800, 6, 10), (100, -2, vec![-9, -9]), (-21, vec![9])),
        ("found guilty", (2, 2, 0, 6, 1000), (100, -21, vec![-9]), (-21, vec![9])),
    ];
    for (name, (step, defence, fine, days, gold), original, (legal, people)) in ways {
        let run = |fixes: u64| court(&mut common::machine().unwrap(), fixes, step, defence, fine, days, gold);
        assert_eq!(run(0), original, "off: {name}");
        assert_eq!(run(vitals), (100, original.1, original.2.clone()), "healed: {name}");
        assert_eq!(run(favour), (original.0, legal, people), "the standing: {name}");
    }
}

/// confirm_fixes.py `endurance`: "10: 2 | 35: 5 | 41: 6 | 45: 6 | 49: 6 |
/// 50: 6 | 60: 7".
#[test]
fn low_endurance_rests_badly() {
    let Some(mut m) = common::machine() else { return };
    for (end, original, fixed) in [(10, 2, 2), (35, 5, 4), (41, 6, 5), (45, 6, 5), (49, 6, 5), (50, 6, 6), (60, 7, 7)] {
        for on in [false, true] {
            m.fixes = mask(&fixes::LOW_ENDURANCE_REST, on);
            clear(&mut m, P, 0x400);
            m.w16(P + 0x47 + 0x7C, 10);
            m.w16(P + 0x47 + 0x7E, 100);
            m.w16(P + 0x47 + 0x28, end);
            // (not tired: no fall asleep)
            m.w16(P + 0x47 + 0x20, 50);
            m.w16(P + 0x47 + 0x9B, 2000);
            m.w32(PLAYER, P + 0x47);
            m.w32(PLAYER_OBJECT, P);
            recover_hour(&mut m, &mut Rec::default(), P).expect("an hour's rest");
            assert_eq!(m.r16(P + 0x47 + 0x7C) - 10, if on { fixed } else { original }, "endurance {end}, fix {on}");
        }
    }
}

/// confirm_fixes.py `greeting`: "-50: 20 (relation 3) | 0: 20 (relation 3) |
/// 50: 20 (relation 3)".
#[test]
fn an_enemy_guild_is_no_help() {
    let Some(mut m) = common::machine() else { return };
    const STANDING: u32 = 0x19_66AC;
    let (obj, card) = (0x30_0000u32, 0x30_1000u32);
    common::faction_tree(&mut m, "2.ff.1.ffff.0.32.29.0;2.ff.2.ffff.0.32.2a.0");
    let mine = daggerfall::faction::find(&m, 0x29);
    let them = daggerfall::faction::find(&m, 0x2A);
    m.w32(mine + 0x44, them);
    clear(&mut m, obj, 0x400);
    clear(&mut m, card, 0x100);
    m.w8(card, 0xA);
    m.w16(card + 0x4A, 0x29);
    m.w32(obj + 0x3F, card);
    m.w32(PLAYER_OBJECT, obj);
    for before in [-50i16, 0, 50] {
        for on in [false, true] {
            m.fixes = mask(&fixes::ENEMY_GUILD_GREETING, on);
            m.w16(STANDING, before as u16);
            assert_eq!(converse::relation(&mut m, 0x2A), 3);
            assert_eq!(m.r16(STANDING) as i16, if on { before - 20 } else { 20 }, "from {before}, fix {on}");
        }
    }
}

/// confirm_fixes.py `lock_hint`: "skill 30, level 1, lock 10 (chance 5):
/// This lock has nothing to fear from you... | skill 30, level 20, lock 10
/// (chance 80): This lock has nothing to fear from you... | skill 100, level
/// 1, lock 1 (chance 95): This is a magically held lock... | (level 10: the
/// same) | skill 30, level 1, lock 20 (chance none): This is a magically
/// held lock...". The door is one inside, looked at (7425E).
#[test]
fn a_lock_looks_as_hard_as_it_is() {
    let Some(mut m) = common::machine() else { return };
    let (door, building) = (0x30_2000u32, 0x30_3000u32);
    clear(&mut m, P, 0x400);
    m.w32(PLAYER, P);
    let hopeless = "This lock has nothing to fear from you...";
    let held = "This is a magically held lock...";
    let line = |m: &Machine, i: u32| cstr(m, m.r32(0x18_3264 + 4 * i));
    // (skill, level, lock), the original's, the fix's at a door inside
    let cases = [
        ((30, 1, 10), hopeless.to_string(), hopeless.to_string()),
        ((30, 20, 10), hopeless.to_string(), line(&m, 7)), // 80
        ((100, 1, 1), held.to_string(), line(&m, 9)),
        ((100, 10, 1), held.to_string(), line(&m, 9)),
        ((60, 1, 1), line(&m, 2), line(&m, 3)), // 55 judged, 60 rolled
        ((30, 1, 20), held.to_string(), held.to_string()),
    ];
    for ((skill, level, lock), original, fixed) in cases {
        for on in [false, true] {
            m.fixes = mask(&fixes::LOCK_HINT, on);
            m.w16(P + 0xEB, skill);
            m.w8(P + 0x81, level);
            m.w32(P + 0x74, 0x1234);
            clear(&mut m, door, 0x100);
            clear(&mut m, building, 0x100);
            m.w16(door + 0x17, lock);
            m.w32(daggerfall::attack::BUILDING, building);
            m.w32(PLAYER_OBJECT, 0x30_4000);
            clear(&mut m, 0x30_4000, 0x100);
            m.w8(0x17_89FA, 3);
            let mut h = Rec::default();
            use_door(&mut m, &mut h, door, 0).expect("the door");
            let said: Vec<String> = h.said.iter().map(|&a| cstr(&m, a)).collect();
            assert_eq!(said, [if on { &fixed } else { &original }.clone()], "skill {skill}, level {level}, lock {lock}, fix {on}");
        }
    }
    // a house's front door is picked without the level (135E6): only the
    // table's end is mended there
    for (on, want) in [(false, held.to_string()), (true, line(&m, 9))] {
        m.fixes = mask(&fixes::LOCK_HINT, on);
        m.w16(P + 0xEB, 100);
        let mut h = Rec::default();
        judge_lock(&mut m, &mut h, 1);
        assert_eq!(cstr(&m, h.said[0]), want, "fix {on}");
    }
}

/// confirm_fixes.py `armour_cap`: "enemy armour 20 50 51 55 60 65 100: [20,
/// 50, 60, 60, 60, 60, 60]".
#[test]
fn an_enemys_armour_keeps_its_value() {
    let Some(mut m) = common::machine() else { return };
    let c = 0x30_1000u32;
    for (on, want) in [(false, [20, 50, 60, 60, 60, 60, 60]), (true, [20, 50, 51, 55, 60, 60, 60])] {
        m.fixes = mask(&fixes::ENEMY_ARMOUR_CAP, on);
        clear(&mut m, P, 0x400);
        clear(&mut m, c, 0x400);
        m.w8(P + 0x81, 1);
        m.w32(PLAYER, P);
        for (i, v) in [20, 50, 51, 55, 60, 65, 100].into_iter().enumerate() {
            m.w8(c + 0x47 + 0x44 + i as u32, v);
        }
        monster::equip(&mut m, &mut Rec::default(), c, c + 0x47, 3).expect("outfitted");
        let got: Vec<u8> = (0..7).map(|i| m.r8(c + 0x47 + 0x44 + i)).collect();
        assert_eq!(got, want, "fix {on}");
    }
}

fn game(img: &Image, fixes: u64, region: u8) -> Engine {
    let start = Options { fixes, region: Some(region), clock: Some(763_926), dungeon: Some(false), ..Options::default() };
    Engine::new_game(img, &start).expect("new game")
}

/// confirm_fixes.py `province`: "region 17 (race 0): High Rock, not
/// Hammerfell | region 1 (race 1): High Rock, not Hammerfell". And the shops:
/// their owners' names (%ef) are of Breton first names everywhere.
#[test]
fn hammerfell_has_its_own_names() {
    let Some(img) = common::image() else { return };
    let say = |e: &mut Engine, code: &str, seed: u32| -> String {
        let (src, dst) = (0x30_7000u32, 0x30_7100u32);
        clear(&mut e.m, src, 0x200);
        for (i, b) in code.bytes().enumerate() {
            e.m.w8(src + i as u32, b);
        }
        e.m.w32(SEED, seed);
        expand(&mut e.m, &mut Rec::default(), src, dst).expect("the code expands");
        cstr(&e.m, dst)
    };
    let mut e = game(&img, 0, 1);
    let mut names = |fixes: u64, region: u8| -> (String, Vec<String>) {
        e.m.fixes = fixes;
        e.m.w8(REGION, region);
        (say(&mut e, "%lp", 1), (0..20).map(|s| say(&mut e, "%ef", 977 * s + 5)).collect())
    };
    let on = mask(&fixes::REGION_NAMES, true);
    let breton = names(0, 17);
    assert_eq!(breton.0, "High Rock");
    assert_eq!(names(0, 1), breton, "off: Dragontail's are Daggerfall's");
    assert_eq!(names(on, 17), breton, "on: High Rock's own stay");
    let redguard = names(on, 1);
    assert_eq!(redguard.0, "Hammerfell");
    let of_set = |e: &mut Engine, set: u8| -> Vec<String> {
        (0..20)
            .map(|s| {
                e.m.w32(SEED, 977 * s + 5);
                daggerfall::random::rand(&mut e.m); // (the text code's own)
                let at = names::make_name(&mut e.m, set, 0).expect("a name");
                cstr(&e.m, at).split(' ').next().unwrap().to_string()
            })
            .collect()
    };
    assert_eq!(redguard.1, of_set(&mut e, 1), "on: Redguard first names");
    assert_eq!(breton.1, of_set(&mut e, 0));
}

/// confirm_fixes.py `vampire_clan`: "1961A asked for type 6, gives 96 97 98
/// 99 9a 9b 9c 9d 9e". Daggerfall's (region 17) clan is the Vraseth, 96h.
#[test]
fn a_quests_vampires_are_of_a_clan_near() {
    let Some(img) = common::image() else { return };
    let mut e = game(&img, 0, 17);
    let quest = 0x30_8000u32;
    e.m.w32(daggerfall::quest::CURRENT, quest);
    let mut clans = |on: bool, name: &str, vampire: Option<u8>| -> Vec<u16> {
        e.m.fixes = mask(&fixes::QUEST_VAMPIRE_CLAN, on);
        clear(&mut e.m, quest, 0x40);
        for (i, b) in name.bytes().enumerate() {
            e.m.w8(quest + 6 + i as u32, b);
        }
        let p = e.m.r32(PLAYER);
        e.m.w8(p + 0x43, if vampire.is_some() { 8 } else { 0 });
        e.m.w8(p + 0x21D, vampire.unwrap_or(0));
        let mut got: Vec<u16> = (0..60)
            .map(|s| {
                e.m.w32(SEED, 7919 * s + 1);
                let f = qinit::faction_of_kind(&mut e.m, 6).expect("a clan");
                e.m.r16(f + 0x21)
            })
            .collect();
        got.sort();
        got.dedup();
        got
    };
    let any: Vec<u16> = (0x96..=0x9E).collect();
    assert_eq!(clans(false, "B0B00Y00", None), any, "off: any clan");
    assert_eq!(clans(false, "P0B00L01", Some(0x9A)), any, "off: any clan for a vampire too");
    assert_eq!(clans(true, "B0B00Y00", None), [0x96], "on: the region's");
    assert_eq!(clans(true, "P0B00L01", Some(0x9A)), [0x9A], "on: the player's");
    assert_eq!(clans(true, "$CUREVAM", Some(0x9A)), [0x9A], "on: the player's, for the cure");
    assert_eq!(clans(true, "B0B00Y00", Some(0x9A)), [0x96], "on: another's quest is the region's");
    // a region with no clan of its own: any, as before
    let family = daggerfall::politics::region_faction(&mut e.m, 17, 7).unwrap();
    e.m.w16(family + 0x23, 0);
    e.m.fixes = mask(&fixes::QUEST_VAMPIRE_CLAN, true);
    assert_ne!(qinit::faction_of_kind(&mut e.m, 6), Some(0));
    // the other types are untouched
    e.m.w32(SEED, 5);
    let a = qinit::faction_of_kind(&mut e.m, 9);
    e.m.w32(SEED, 5);
    assert_eq!(a, daggerfall::faction::random_of_kind(&mut e.m, 9));
}

/// The quests that ask for a vampire's clan still start with the fix on.
#[test]
fn vampire_quests_start() {
    let Some(img) = common::image() else { return };
    for name in ["$CUREVAM.QBN", "P0B00L01.QBN", "P0B10L10.QBN", "R0C60Y24.QBN"] {
        let mut e = game(&img, fixes::all(), 17);
        let p = e.m.r32(PLAYER);
        e.m.w8(p + 0x43, 8);
        e.m.w8(p + 0x21D, 0x9A);
        e.start_quest(name);
        assert!(e.h.errors.is_empty(), "{name}: {:?}", e.h.errors);
        assert_eq!(e.m.exit_code, None, "{name}");
    }
}

/// confirm_fixes.py `regional_news`: "crime wave of region 5, in 5: 1 | crime
/// wave of region 5, in 17: 1 | war of region 5, in 5: 1 | war of region 5,
/// in 17: 1".
#[test]
fn a_crime_wave_is_its_regions_news() {
    let Some(mut m) = common::machine() else { return };
    let r = 0x30_0000u32;
    let mut told = |on: bool, event: u32, flags: u8, quest: bool, here: u8| -> bool {
        m.fixes = mask(&fixes::REGIONAL_NEWS, on);
        clear(&mut m, r, 0x40);
        m.w32(r + 4, event);
        m.w8(r + 8, 5);
        m.w8(r + 9, flags);
        m.w8(r + 0xB, if quest { b'B' } else { 0 });
        m.w8(REGION, here);
        rumour::tellable(&m, r, false, 50)
    };
    for event in [0, 0xB] {
        assert!(told(false, event, 8, false, 5) && told(false, event, 8, false, 17), "off: event {event} everywhere");
        assert!(told(true, event, 8, false, 5), "on: event {event} at home");
        assert!(!told(true, event, 8, false, 17), "on: event {event} not elsewhere");
        assert!(told(true, event, 4, true, 17), "a quest's rumour is told as before");
    }
    // a new ruler and the great news are the whole Bay's
    assert!(told(true, 0xC, 8, false, 17) && told(true, 100, 8, false, 17));
}

/// confirm_fixes.py `shared_ties`: "five in common, counter 0: 0 | five in
/// common, counter 7: 7 | none, counter 0: 0 | none, counter 7: 7".
#[test]
fn common_friends_count() {
    let Some(mut m) = common::machine() else { return };
    let spec: Vec<String> = (0..8).map(|i| format!("7.{i:x}.1.ffff.0.32.{:x}.0", 0x100 + i)).collect();
    common::faction_tree(&mut m, &spec.join(";"));
    let f: Vec<u32> = (0..8).map(|i| daggerfall::faction::find(&m, 0x100 + i)).collect();
    for (ties, shared) in [(true, 5), (false, 0)] {
        for left in [0, 7] {
            for a in &f[..2] {
                for i in 0..3 {
                    m.w32(a + 0x38 + 4 * i, if ties { f[2 + i as usize] } else { 0 });
                    m.w32(a + 0x44 + 4 * i, if ties && i < 2 { f[5 + i as usize] } else { 0 });
                }
            }
            m.w32(daggerfall::faction::WALK, left);
            for on in [false, true] {
                m.fixes = mask(&fixes::SHARED_TIES, on);
                assert_eq!(world::affinity(&m, f[0], f[1]), if on { shared } else { left }, "ties {ties}, counter {left}, fix {on}");
            }
        }
    }
}
