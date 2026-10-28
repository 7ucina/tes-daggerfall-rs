//! Routines the Engine answers with their ports when the game reaches
//! them by address (src/engine.rs `Defaults::answer`): minutes passing
//! 4AB2F (time.rs), the chosen item used 94FA8 (invuse.rs), and the
//! spellmaker's spin on its closing key 37740 (the key let go); a step
//! of the trail 76DB9, the arrow 8059B / 80637, the ongoing effects 67D4F
//! with a condition's bonus (67A1D), the room notice 80051 (8BD50) and the
//! swing's pick buffer; XnGine's heading C808D (text.rs).
mod common;

use daggerfall::engine::{Engine, Input, Options};

fn new_game() -> Option<Engine> {
    let img = common::image()?;
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.turn(&Input::default()).expect("a turn in the world");
    Some(e)
}

fn answer(e: &mut Engine, addr: u32, args: &[u32]) -> u32 {
    let mut h = std::mem::take(&mut e.h);
    let r = h.answer(&mut e.m, addr, args);
    e.h = h;
    r
}

/// 72360, a moment's fatigue (rest::tick_fatigue): 11 points (64ths) off
/// in play, nothing while resting (mode 10h).
#[test]
fn a_moment_tires() {
    let Some(mut e) = new_game() else { return };
    let p = e.m.r32(0x19_5BE0);
    e.m.w8(0x19_6274, 0);
    let before = e.m.r16(p + 0x9B);
    answer(&mut e, 0x7_2360, &[]);
    assert_eq!(e.defaulted().get(&0x7_2360), None, "72360 runs for real");
    assert_eq!(e.m.r16(p + 0x9B), before - 11, "a moment's fatigue");
    e.m.w8(0x19_6274, 0x10);
    answer(&mut e, 0x7_2360, &[]);
    assert_eq!(e.m.r16(p + 0x9B), before - 11, "none while resting");
}

/// 4AB2F(minutes): the game's clock (minutes) moves on by them.
#[test]
fn minutes_pass() {
    let Some(mut e) = new_game() else { return };
    let before = e.m.r32(daggerfall::calendar::CLOCK);
    answer(&mut e, 0x4_AB2F, &[90]);
    assert_eq!(e.m.r32(daggerfall::calendar::CLOCK), before + 90);
    assert_eq!(e.defaulted().get(&0x4_AB2F), None, "4AB2F runs for real");
}

/// 94FA8: the chosen item ([1AA55C]) used: it is marked used (+47h+2Bh
/// bit 1) before anything else is tried.
#[test]
fn the_chosen_item_is_used() {
    let Some(mut e) = new_game() else { return };
    let player = e.m.r32(0x19_5AA0);
    let item = daggerfall::object::create_child(&mut e.m, player, 0, 0x70).expect("an item");
    e.m.w8(item, 2);
    e.m.w32(daggerfall::invuse::SELECTED, item);
    answer(&mut e, 0x9_4FA8, &[]);
    assert_eq!(e.m.r8(item + 0x47 + 0x2B) & 2, 2, "the item is marked used");
    assert_eq!(e.defaulted().get(&0x9_4FA8), None, "94FA8 runs for real");
}

/// 37740: the spellmaker spins there until its closing key is up; with no
/// feed the Engine lets it go at once.
#[test]
fn the_spellmakers_key_is_let_go() {
    let Some(mut e) = new_game() else { return };
    e.m.w8(daggerfall::input::KEYS + 1, 1);
    answer(&mut e, 0x3_7740, &[]);
    assert_eq!(e.m.r8(daggerfall::input::KEYS + 1), 0);
}

/// The frame's screens that draw with the Engine's own drawing and take
/// its input (`FrameHooks::screen` true): the spellbook, options, the item
/// maker, the magic-item list, click.c's three and their pick popup, the
/// conversation; the spellmaker draws through the frame's adapter.
#[test]
fn the_engine_runs_the_frames_screens_itself() {
    use daggerfall::frame::FrameHooks;
    let Some(mut e) = new_game() else { return };
    for a in [0x4_193C, 0x4_33DA, 0x5_6004, 0x5_D876, 0x7_5968, 0x7_5BF2, 0x7_6826, 0x7_5101, 0x1_4EA8] {
        assert!(e.h.screen(&mut e.m, a), "{a:X}");
    }
    assert!(!e.h.screen(&mut e.m, 0x3_7014));
}

/// 76DB9 by address: the camera's place into the trail at its index, the
/// index on (wholeframe-3: ambient.rs).
#[test]
fn the_trail_steps() {
    let Some(mut e) = new_game() else { return };
    e.m.w32(0x1A_4FB8, 5);
    e.m.w8(0x19_6277, 0);
    let cam = e.m.r32(0x19_5AA4);
    answer(&mut e, 0x7_6DB9, &[]);
    assert_eq!(e.m.r32(0x1A_4CA0 + 5 * 0xC), e.m.r32(cam + 7));
    assert_eq!(e.m.r32(0x1A_4CA0 + 5 * 0xC + 8), e.m.r32(cam + 0xF));
    assert_eq!(e.m.r32(0x1A_4FB8), 6);
}

/// 8059B: what is under the arrow saved (10x10 at 1A5A68) before it is
/// drawn; 80637 puts the save back.
#[test]
fn the_arrow_saves_and_restores_under_it() {
    let Some(mut e) = new_game() else { return };
    let scr = e.m.r32(0x14_3550);
    e.m.w16(0x12_AC04, 40);
    e.m.w16(0x12_AC06, 30);
    for y in 0..10 {
        for x in 0..10 {
            e.m.w8(scr + (30 + y) * 320 + 40 + x, (y * 10 + x + 1) as u8);
        }
    }
    answer(&mut e, 0x8_059B, &[]);
    assert_eq!(e.m.r8(0x1A_5A68), 1, "the save's first byte");
    assert_eq!(e.m.r8(0x1A_5A68 + 99), 100, "the save's last byte");
    assert_eq!((e.m.r32(0x1A_5B14), e.m.r32(0x1A_5ACC)), (40, 30));
    for y in 0..10 {
        for x in 0..10 {
            e.m.w8(scr + (30 + y) * 320 + 40 + x, 0);
        }
    }
    answer(&mut e, 0x8_0637, &[]);
    assert_eq!(e.m.r8(scr + 30 * 320 + 40), 1, "put back");
    assert_eq!(e.m.r8(scr + 39 * 320 + 49), 100, "put back");
}

/// 67D4F with an equipped item of a condition's bonus (kind 3, argument 4:
/// the day counters at 0): 67A1D's 4Bh goes into the health's +8Fh.
#[test]
fn an_items_condition_bonus_counts() {
    let Some(mut e) = new_game() else { return };
    let player = e.m.r32(0x19_5AA0);
    let item = daggerfall::object::create_child(&mut e.m, player, 0, 0x70).expect("an item");
    let block = item + 0x47;
    e.m.w16(block + 0x43, 3);
    e.m.w16(block + 0x45, 4);
    e.m.w16(block + 0x47, 0xFFFF);
    let rec = e.m.r32(0x19_5BE0);
    e.m.w32(rec + 0x16F, item);
    e.m.w8(0x19_5F24, 0);
    let before = e.m.r16(rec + 0x8F);
    answer(&mut e, 0x6_7D4F, &[]);
    assert_eq!(e.m.r16(rec + 0x8F), before.wrapping_add(0x4B), "the bonus");
    assert_eq!(e.m.r32(0x19_5AA8), item, "the item's enchantments ran");
}

/// 80051 run out: a rented tavern room is noted, its name through 8BD50
/// (names.rs) and the hours left.
#[test]
fn a_rented_room_is_noted() {
    let Some(mut e) = new_game() else { return };
    let now = e.m.r32(daggerfall::calendar::CLOCK);
    let loc = e.m.r32(0x19_5BDC);
    let rec = 0x3E_0400;
    e.m.mem[rec as usize..rec as usize + 0x1A].fill(0);
    e.m.w8(rec + 0x18, 0xF);
    e.m.w8(rec + 0xF, 2);
    e.m.w32(rec + 2, now + 120);
    e.m.w16(loc + 0x29, 1);
    e.m.w32(loc + 0x2B, rec);
    e.m.w32(0x1A_59D4, 0);
    e.h.messages.clear();
    answer(&mut e, 0x8_0051, &[]);
    assert_eq!(e.m.r32(0x1A_59D4), 0xFFFF_FFFF, "the countdown is spent");
    let msg = e.h.messages.last().cloned().unwrap_or_default();
    assert!(msg.starts_with("You have a room at ") && msg.ends_with(" for 3 hours."), "{msg:?}");
    assert!(msg.len() > "You have a room at  for 3 hours.".len(), "the inn is named: {msg:?}");
}

/// The swing's pick buffer (13F4B's stale words, FrameHooks::stale): the
/// click's buffer, then the two dwords held there.
#[test]
fn the_swings_pick_has_a_buffer() {
    use daggerfall::frame::FrameHooks;
    let Some(mut e) = new_game() else { return };
    let buf = daggerfall::walk::CLICK_BUF;
    e.m.w32(buf, 0x1234);
    e.m.w32(buf + 4, 0x5678);
    let got: Vec<u32> = (0..3).map(|_| e.h.stale(&mut e.m, 0x1_3F4B)).collect();
    assert_eq!(got, vec![buf, 0x1234, 0x5678]);
}

/// C808D(x0, z0, x1, z1): XnGine's heading from a point to another
/// (text::heading), not a default 0: due east, west and south differ.
#[test]
fn headings_are_measured() {
    let Some(mut e) = new_game() else { return };
    let east = answer(&mut e, 0xC_808D, &[0, 0, 0x1000, 0]);
    let west = answer(&mut e, 0xC_808D, &[0x1000, 0, 0, 0]);
    let south = answer(&mut e, 0xC_808D, &[0, 0x1000, 0, 0]);
    assert_eq!(east, daggerfall::text::heading(&e.m, 0, 0, 0x1000, 0).unwrap());
    assert_eq!(west, daggerfall::text::heading(&e.m, 0x1000, 0, 0, 0).unwrap());
    assert!(east != west && east != south && west != south, "{east:x} {west:x} {south:x}");
    assert_eq!(e.defaulted().get(&0xC_808D), None, "C808D runs for real");
}

/// The ported routines wholeframe-5 routed run for real, not answered by
/// default: XnGine's view, focal lengths and drawers, the logbook tidied,
/// a person's name, the moving links, a book's number, damage dealt, a
/// hit's flash and the sound channels and music (whose effects the
/// routines' own vectors check).
#[test]
fn ported_routines_run() {
    let Some(mut e) = new_game() else { return };
    let player = e.m.r32(0x19_5AA0);
    let obj = e.m.r32(0x19_5AA4);
    let item = daggerfall::object::create_child(&mut e.m, player, 0, 0x70).expect("an item");
    let calls: [(u32, Vec<u32>); 15] = [
        (0x12_A2D0, vec![0xA0, 0x64, 0x140, 0xC8]),
        (0x12_A274, vec![0x100, 0x100]),
        (0x12_A254, vec![0]),
        (0x6_B2E2, vec![]),
        (0x8_B48B, vec![obj]),
        (0x6_57B2, vec![obj]),
        (0x6_4589, vec![obj, 2]),
        (0x5_F75B, vec![item, 1]),
        (0x2_E914, vec![obj, 0, 0]),
        (0x2_F490, vec![obj, 0, 0xFFFF_FFFF]),
        (0x6_8C06, vec![]),
        (0x6_974E, vec![0x17_0000]),
        (0x6_96A3, vec![0]),
        (0x6_987B, vec![]),
        (0x6_98AF, vec![0x40]),
    ];
    for (addr, args) in calls.iter().chain([(0x6_98EC, vec![])].iter()) {
        answer(&mut e, *addr, args);
        assert_eq!(e.defaulted().get(addr), None, "{addr:x} runs for real");
    }
}

/// The routines defaults-2 routed (src/objwalk.rs, damage.rs, image.rs)
/// run for real: an object shown (7E31C), an item repaired (96ECC) and
/// the tree walk over the repair (8E3F7), guards about (40AFD), the hurt
/// flash (2F3FA: the view's shake set; XnGine's red sieve CD53C under
/// it), a CIF frame and its mirror
/// (CDB7A, a real casting animation).
#[test]
fn defaults2_routines_run() {
    let Some(mut e) = new_game() else { return };
    let player = e.m.r32(0x19_5AA0);
    // 7E31C: +13h the clock / 32, +17h cleared
    let obj = daggerfall::object::create_child(&mut e.m, player, 0, 0x70).expect("an object");
    e.m.w32(0x13_43C0, 0x1234_5678);
    e.m.w16(obj + 0x17, 0xBEEF);
    answer(&mut e, 0x7_E31C, &[obj]);
    assert_eq!((e.m.r16(obj + 0x13), e.m.r16(obj + 0x17)), ((0x1234_5678i32 >> 5) as u16, 0));
    // 96ECC and 8E3F7 over it: unidentified items at 10 of 40
    let item = daggerfall::object::create_child(&mut e.m, player, 0, 0x90).expect("an item");
    let item2 = daggerfall::object::create_child(&mut e.m, player, 0, 0x90).expect("an item");
    for (i, it) in [item, item2].into_iter().enumerate() {
        e.m.w8(it, 2);
        e.m.w32(it + 0x37, if i == 0 { item2 } else { 0 });
        e.m.w32(it + 0x3F, 0);
        e.m.w16(it + 0x47 + 0x20, 1);
        e.m.w16(it + 0x47 + 0x43, 0xFFFF);
        e.m.w16(it + 0x47 + 0x2C, 10);
        e.m.w16(it + 0x47 + 0x2E, 40);
    }
    e.m.w32(daggerfall::objwalk::REPAIR, 7);
    answer(&mut e, 0x9_6ECC, &[item]);
    assert_eq!((e.m.r16(item + 0x47 + 0x2C), e.m.r32(daggerfall::objwalk::REPAIR)), (17, 0));
    e.m.w32(daggerfall::objwalk::REPAIR, 5);
    answer(&mut e, 0x8_E3F7, &[item, 0x9_6ECC]);
    // the first repaired spends the strength; the second gets none
    assert_eq!((e.m.r16(item + 0x47 + 0x2C), e.m.r16(item2 + 0x47 + 0x2C)), (22, 10));
    // 40AFD: the port's answer
    let want = daggerfall::damage::guards_near(&mut e.m);
    assert_eq!(answer(&mut e, 0x4_0AFD, &[]), want);
    // 2F3FA: the shake's amount (clamped to 4, times 8, halved) and length
    e.m.w32(0x18_DC18, 0);
    answer(&mut e, 0x2_F3FA, &[3]);
    assert_eq!((e.m.r32(0x18_DC00), e.m.r32(0x18_DC18)), (0x10, 0x3C));
    // CDB7A: a casting animation's frame drawn into the screen
    let exe = daggerfall::exe::Image::path();
    let cif = std::fs::read(exe.parent().unwrap().join("ARENA2").join("FIRE00C6.CIF")).expect("FIRE00C6.CIF");
    let at = 0x30_0000usize;
    e.m.mem[at..at + cif.len()].copy_from_slice(&cif);
    let scr = e.m.r32(daggerfall::screen::SCREEN) as usize;
    e.m.mem[scr..scr + 64000].fill(0);
    answer(&mut e, 0x2_F3FA, &[3]);
    answer(&mut e, 0xC_DB7A, &[at as u32, 0, 0]);
    let drawn = e.m.mem[scr..scr + 64000].iter().filter(|&&b| b != 0).count();
    assert!(drawn > 100, "{drawn} pixels drawn");
    // CD53C (under 2F3FA): the clip's rows sieved in colour F6h
    assert!(e.m.mem[scr..scr + 64000].iter().filter(|&&b| b == 0xF6).count() > 1000, "the red sieve");
    // 8523E: the id through the model cache (85163, the port), the same
    // model as asked by id; 6B7EE: an object not on sale left unlisted
    let by_parts = answer(&mut e, 0x8_523E, &[0x1D, 0x10, 0]);
    assert_eq!(by_parts, answer(&mut e, 0x8_5163, &[0x1D * 100 + 0x10]));
    let n = e.m.r8(0x1A_41F3);
    answer(&mut e, 0x6_B7EE, &[item]);
    assert_eq!(e.m.r8(0x1A_41F3), n, "an item is no building on sale");
    for a in [0x7_E31C, 0x9_6ECC, 0x8_E3F7, 0x4_0AFD, 0x2_F3FA, 0xC_D53C, 0xC_DB7A, 0x8_523E, 0x6_B7EE] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// 26565, a minute's encounter roll (spawn.rs): outside a town's area,
/// `now`, a creature is made 400h ahead of the camera and [196299] set;
/// with encounters off ([1962A0]) nothing happens.
#[test]
fn an_encounter_comes() {
    let Some(mut e) = new_game() else { return };
    let world = e.m.r32(0x19_5AC4);
    e.m.w8(0x17_89FA, 1);
    e.m.w16(world + 0x1B, 0xFFFF);
    e.m.w8(0x19_62A0, 1);
    e.m.w8(0x19_6299, 0);
    let seed = e.m.r32(daggerfall::random::SEED);
    answer(&mut e, 0x2_6565, &[0x200, 1]);
    assert_eq!((e.m.r8(0x19_6299), e.m.r32(daggerfall::random::SEED)), (0, seed), "encounters off");
    e.m.w8(0x19_62A0, 0);
    // day (a town's streets have no creatures at night)
    e.m.w32(0x19_9808, 0);
    let children = |e: &Engine| {
        let mut v = Vec::new();
        let mut c = e.m.r32(world + 0x3F);
        while c != 0 {
            v.push(c);
            c = e.m.r32(c + 0x37);
        }
        v
    };
    // not `now`, and not a twelfth minute: no roll
    answer(&mut e, 0x2_6565, &[0x201, 0]);
    assert_eq!((e.m.r8(0x19_6299), e.m.r32(daggerfall::random::SEED)), (0, seed), "minute 201h rolls nothing");
    let before = children(&e);
    answer(&mut e, 0x2_6565, &[0x200, 1]);
    assert_eq!(e.defaulted().get(&0x2_6565), None, "26565 runs for real");
    assert_eq!(e.m.r8(0x19_6299), 1, "an encounter spawned");
    let made: Vec<u32> = children(&e).into_iter().filter(|c| !before.contains(c)).collect();
    assert_eq!(made.len(), 1, "a new child of the world");
    assert_eq!((e.m.r8(made[0]), e.m.r8(made[0] + 0x270)), (0x12, 1), "a creature, +270h set");
}

/// 5A72F, a minute of a creature's effects (effect::tick_effects): a
/// timed record (kind 13h) under it counts down.
#[test]
fn effects_count_down() {
    let Some(mut e) = new_game() else { return };
    let world = e.m.r32(0x19_5AC4);
    let c = daggerfall::object::create_child(&mut e.m, world, 0, 0x100).unwrap();
    let t = daggerfall::object::create_child(&mut e.m, c, 0, 0x40).unwrap();
    e.m.w8(t, 0x13);
    e.m.w16(t + 0x1D, 5);
    answer(&mut e, 0x5_A72F, &[c]);
    assert_eq!(e.defaulted().get(&0x5_A72F), None, "5A72F runs for real");
    assert_eq!(e.m.r16(t + 0x1D), 4, "a minute off");
}

/// 3F09F under a feed (msgbox::open_record): TEXT.RSC's record shown in
/// the box, its frames fed until Enter closes it.
#[test]
fn a_record_box_is_shown_under_a_feed() {
    let Some(mut e) = new_game() else { return };
    let frames = std::rc::Rc::new(std::cell::Cell::new(0u32));
    let f = frames.clone();
    e.h.feed = Some(Box::new(move |_| {
        f.set(f.get() + 1);
        assert!(f.get() < 10_000, "the box never closed");
        daggerfall::engine::Input {
            keys: if f.get() % 2 == 1 { vec![0x1C] } else { Vec::new() },
            ..daggerfall::engine::Input::default()
        }
    }));
    answer(&mut e, 0x3_F09F, &[0x42F, 1]);
    assert!(frames.get() > 0, "the box's frames were fed");
}

/// STATUS.md's round 2 (enginerare.rs): a creature's armour values 4D195,
/// the treasure extra 614FB, a climbable floor 82609, a door set moving
/// 99922, the shake's sine CE6D4 and the point ahead CE70D, the quest
/// events 2C406/31843, the guards 40C87, an item breaking 96F95 and a
/// sound from an object 68F5E run their ports.
#[test]
fn rare_routines_run() {
    use daggerfall::frame::FrameHooks;
    let Some(mut e) = new_game() else { return };
    let world = e.m.r32(0x19_5AC4);
    let player = e.m.r32(0x19_5AA0);
    // 82609: kinds 0 and FBh..108h climbable
    let climb: Vec<u32> = [0, 0xFA, 0xFB, 0x108, 0x109].iter().map(|&w| answer(&mut e, 0x8_2609, &[w])).collect();
    assert_eq!(climb, [1, 0, 1, 1, 0]);
    // CE6D4 and CE70D: the tables' products
    let want = daggerfall::xnvec::sine_times(&e.m, 0x40, 0x123);
    assert_eq!(answer(&mut e, 0xC_E6D4, &[0x40, 0x123]), want);
    let mut out = [0; 3];
    e.h.call_out(&mut e.m, 0xC_E70D, &[0x100, 0x200, 0x400], &mut out);
    let at = 0x3E_F100;
    e.m.mem[at as usize..at as usize + 12].fill(0);
    daggerfall::missile::ahead(&mut e.m, 0x100, 0x200, 0x400, at);
    assert_eq!(out, [0, 4, 8].map(|i| e.m.r32(at + i)));
    assert_ne!(out, [0; 3], "a step ahead");
    // 4D195: a creature with nothing on has 100 everywhere
    let cre = daggerfall::object::create_child(&mut e.m, world, 0, 0x300).expect("a creature");
    for i in 0..0x1C {
        e.m.w32(cre + 0x47 + 0x16F + 4 * i, 0);
    }
    answer(&mut e, 0x4_D195, &[cre]);
    assert_eq!((0..7).map(|p| e.m.r8(cre + 0x47 + 0x44 + p)).collect::<Vec<_>>(), [100; 7]);
    // 614FB: a kind-2 child carrying a kind-1Fh record
    e.m.w32(cre + 0x3F, 0);
    answer(&mut e, 0x6_14FB, &[cre]);
    let extra = e.m.r32(cre + 0x3F);
    assert_eq!(e.m.r8(extra), 2, "the treasure extra");
    assert_eq!(e.m.r8(e.m.r32(extra + 0x3F)), 0x1F, "its record");
    // 99922: a shut door opens, stamped and listed
    let door = daggerfall::object::create_child(&mut e.m, world, 0, 0x80).expect("a door");
    e.m.w8(door + 0x2E, 0);
    for i in 0..4 {
        e.m.w32(daggerfall::attack::MOVING + 4 * i, 0);
    }
    answer(&mut e, 0x9_9922, &[door, 0]);
    assert_eq!(e.m.r32(door + 0x2B) & 0xC000_0000, 0xC000_0000);
    assert_eq!(e.m.r32(daggerfall::attack::MOVING), door);
    // 96F95: an item breaks to condition 0
    let item = daggerfall::object::create_child(&mut e.m, player, 0, 0x90).expect("an item");
    e.m.w8(item, 2);
    e.m.w16(item + 0x47 + 0x2C, 30);
    e.m.w16(item + 0x47 + 0x43, 0xFFFF);
    answer(&mut e, 0x9_6F95, &[item]);
    assert_eq!(e.m.r16(item + 0x47 + 0x2C), 0, "broken");
    // 2C406 / 31843 / 40C87 / 68F5E: run (no quest takes them here)
    assert_eq!(answer(&mut e, 0x2_C406, &[5]), 0);
    e.m.w8(0x19_62A9, 1);
    assert_eq!(answer(&mut e, 0x3_1843, &[1, cre, 0]), 0);
    answer(&mut e, 0x4_0C87, &[0]);
    answer(&mut e, 0x6_8F5E, &[0, 0, 0, 0]);
    for a in [0x8_2609, 0xC_E6D4, 0x4_D195, 0x6_14FB, 0x9_9922, 0x9_6F95, 0x2_C406, 0x3_1843, 0x4_0C87, 0x6_8F5E] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// The per-turn routines (engineturn.rs) run their ports: the night's
/// events set the next time (26476), a pick popup's answer ends the
/// wait (44E89), a guild hall is noted (4BAE2), the bottom click with no
/// arrow up takes the click (5DA1D), a haggling frame's offer shown
/// (685EC), the town's people kept (3FCBD) and made up (3FC4B), the
/// sheet's key forced (4259C) and the mouse read (7EED8); none of them
/// answered by default.
#[test]
fn per_turn_routines_run() {
    let Some(mut e) = new_game() else { return };
    // 26476: outside a dungeon, due: the next time 1400..1700 on
    e.m.w8(0x17_89FA, 2);
    e.m.w32(0x19_599C, 0);
    let now = e.m.r32(0x19_5BF4);
    answer(&mut e, 0x2_6476, &[]);
    let next = e.m.r32(0x19_599C).wrapping_sub(now);
    assert!((0x578..=0x6A4).contains(&next), "the next night's events {next:x}");
    // 44E89: no popup answer by default (392AD answers): the wait kept or
    // ended as its answer says; [199728] off means nothing at all
    e.m.w8(0x19_9728, 0);
    e.m.w8(0x19_6274, 7);
    answer(&mut e, 0x4_4E89, &[]);
    assert_eq!(e.m.r8(0x19_6274), 7, "no popup waiting");
    // 4BAE2: a hall (kind 0Eh) as the world's first child
    let world = e.m.r32(0x19_5A00);
    let hall = daggerfall::object::create_child(&mut e.m, world, 0, 0x70).expect("a hall");
    e.m.w8(hall, 0xE);
    e.m.w8(0x19_62A9, 0);
    e.m.w32(0x19_976C, 0);
    answer(&mut e, 0x4_BAE2, &[]);
    assert_eq!(e.m.r32(0x19_5D00), hall);
    assert_eq!(e.m.r32(0x19_9780), hall + 0x47);
    assert_ne!(e.m.r32(0x19_976C), 0, "the first block noted");
    // 5DA1D: a click below row 9Ah, the mouse-look off, no arrow up: taken
    e.m.w16(0x12_AC06, 0xA0);
    e.m.w8(0x19_6272, 0);
    e.m.w8(0x19_5E7A, 0);
    e.m.w8(0x12_AC00, 0);
    e.m.w8(0x19_6279, 0);
    let iface = e.m.r32(0x19_5BF8);
    e.m.w16(iface, e.m.r16(iface) & !1);
    e.m.w16(0x1A_5B32, 0xFFFF);
    let took = answer(&mut e, 0x5_DA1D, &[]);
    let arrow = e.m.r16(0x1A_5B32);
    assert_eq!(took, (arrow == 0xFFFF) as u32, "taken where no arrow is up");
    e.m.w16(0x12_AC06, 0x50);
    assert_eq!(answer(&mut e, 0x5_DA1D, &[]), 0, "not at the bottom");
    // 685EC: haggling, button 3: the offer shown
    e.m.w8(0x19_6274, 0xD);
    e.m.w8(0x19_0D63, 0);
    e.m.w8(0x19_6271, 3);
    answer(&mut e, 0x6_85EC, &[]);
    assert_eq!(e.m.r8(0x19_0D63), 1, "the offer up");
    assert_eq!(e.m.r8(0x12_B508), 0x92);
    e.m.w8(0x19_6274, 0);
    // 3FCBD: a person too far with more about than wanted: deleted
    let p = daggerfall::object::create_child(&mut e.m, world, 0, 3).expect("a person");
    let cam = e.m.r32(0x19_5AA4);
    e.m.w32(p + 7, e.m.r32(cam + 7).wrapping_add(0x10_0000));
    e.m.w32(p + 0xF, e.m.r32(cam + 0xF));
    e.m.w32(0x19_9670, p);
    e.m.w32(0x19_96F4, 1);
    e.m.w32(0x19_96E8, 0);
    e.m.w32(0x19_96F0, 0xC1C);
    answer(&mut e, 0x3_FCBD, &[]);
    assert_eq!(e.m.r32(0x19_9670), 0, "the far person dropped");
    e.m.w32(0x19_96F4, 0);
    // 4259C(1): forced with a screen up: the sheet shown regardless
    e.m.w8(0x12_B508, 0);
    e.m.w8(0x19_6274, 7);
    answer(&mut e, 0x4_259C, &[1]);
    assert_eq!(e.m.r8(0x12_B508), 0x92, "the sheet forced");
    e.m.w8(0x19_6274, 0);
    for a in [0x2_6476, 0x3_FCBD, 0x3_FC4B, 0x4_259C, 0x4_4E89, 0x4_BAE2, 0x5_DA1D, 0x6_85EC, 0x7_EED8] {
        if a == 0x3_FC4B {
            answer(&mut e, a, &[]);
        }
        if a == 0x4_259C {
            answer(&mut e, a, &[1]);
        }
        if a == 0x7_EED8 {
            answer(&mut e, a, &[]);
        }
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs its port");
    }
}

/// 99922(door, closing), a door started (attack::set_moving): an object
/// not already moving joins the moving list [1AA604] and the route says
/// it moves; a closing one is stamped with the ticks | 40000000h when
/// open (+2Eh bit 7).
#[test]
fn a_door_starts_moving() {
    let Some(mut e) = new_game() else { return };
    let world = e.m.r32(0x19_5AC4);
    let d = e.m.r32(world + 0x3F);
    e.m.w8(d + 0x2E, 0x80);
    let moving = |m: &daggerfall::machine::Machine| (0..64).map(|i| m.r32(0x1A_A604 + 4 * i)).take_while(|&o| o != 0).collect::<Vec<_>>();
    assert!(!moving(&e.m).contains(&d));
    assert_ne!(answer(&mut e, 0x9_9922, &[d, 1]), 0, "it moves");
    assert!(moving(&e.m).contains(&d), "{:x?}", moving(&e.m));
    assert_eq!(e.m.r32(d + 0x2B) >> 30, 1, "stamped closing");
}

/// 82609 (walk::climbable: the wall-climb test's texture word) and C7FD9
/// (attack::across) run for real: by default both answered 0, every wall
/// unclimbable.
#[test]
fn walls_and_distances_answer() {
    let Some(mut e) = new_game() else { return };
    assert_eq!(answer(&mut e, 0x8_2609, &[0x100]), 1);
    assert_eq!(answer(&mut e, 0x8_2609, &[0x10]), 0);
    assert_eq!(answer(&mut e, 0xC_7FD9, &[0, 0, 10, 4]), 12);
}

/// CB381 and CB39A (xnhand.rs, a swing's frame picked and drawn) run
/// for real: a one-pixel frame at row 5 (offset 3 more), x 7, through the
/// light table, lands on the screen; frame 1 is reached through +4Ah.
#[test]
fn a_swing_frame_is_drawn() {
    let Some(mut e) = new_game() else { return };
    let at = 0x38_0000;
    for (k, v) in [(0u32, 1u16), (2, 1), (6, 7), (8, 5), (0xC, 0x0E)] {
        e.m.w16(at + k, v);
    }
    // one literal byte, 3Ch
    e.m.w8(at + 0xE, 0);
    e.m.w8(at + 0xF, 0x3C);
    let page = e.m.r32(0x19_5B80) & 0xFFFF_FF00;
    let want = e.m.r8(page | 0x3C);
    let scr = e.m.r32(0x14_3550);
    let row = e.m.r32(0x14_2950 + 4 * 8);
    e.m.w8(scr + row + 7, want ^ 0xFF);
    answer(&mut e, 0xC_B39A, &[at, 0, 3, 0]);
    assert_eq!(e.m.r8(scr + row + 7), want, "the pixel drawn at row 5 + 3, x 7");
    let rec = 0x38_1000;
    e.m.w16(rec + 0xA, 0x10);
    e.m.w16(rec + 0xC + 0x10 + 0x4A, 0x20);
    assert_eq!(answer(&mut e, 0xC_B381, &[rec, 1]), rec + 0xC + 0x10 + 0x20);
}

/// The options screen's buttons (optscreens.rs): a slider set from the
/// mouse's x ((x * 80h - 2D80h) / 6Ch), the second check box toggled, the
/// first toggled with XnGine's view set.
#[test]
fn options_buttons_run() {
    let Some(mut e) = new_game() else { return };
    let set = e.m.r32(0x19_5BF8);
    e.m.w16(0x12_AC04, 0x9B);
    answer(&mut e, 0x4_37F1, &[]);
    assert_eq!(e.defaulted().get(&0x4_37F1), None, "437F1 runs for real");
    assert_eq!(e.m.r16(set + 2), ((0x9B * 0x80 - 0x2D80) / 0x6C) as u16, "the first slider");
    let before = e.m.r8(set);
    answer(&mut e, 0x4_3958, &[]);
    assert_eq!(e.m.r8(set), before ^ 2, "the second check box");
    answer(&mut e, 0x4_38DF, &[]);
    assert_eq!(e.m.r8(set), before ^ 3, "the first check box");
    e.m.w16(0x12_AC04, 0x10);
    answer(&mut e, 0x4_384D, &[]);
    assert_eq!(e.m.r16(set) >> 8, 0, "the third slider held at 0");
}

/// defaults-4's routes: each address runs its port in the Engine.
#[test]
fn defaults4_routines_run() {
    let Some(mut e) = new_game() else { return };
    // 152D00: a stick present, x at 50 of a -100..100 range round 0 -
    // a deflection of 800h; the second stick's two zeroed
    let j = 0x15_2A00;
    e.m.w8(j + 1, 1);
    e.m.w8(j + 2, 0);
    for (o, v) in [(0x04, 0), (0x08, 0), (0x0C, 0), (0x10, -100i32 as u32), (0x14, 100), (0x18, 0), (0x1C, 0), (0x28, 50), (0x2C, 0), (0x50, 7)] {
        e.m.w32(j + o, v);
    }
    answer(&mut e, 0x15_2D00, &[]);
    assert_eq!((e.m.r32(j + 0x20), e.m.r32(j + 0x24), e.m.r32(j + 0x50)), (0x800, 0, 0));
    // 4F3F6: INFO00I0.IMG loaded, shaded on, freed and marked (the
    // doll consumes [1940D8]'s bit 8 the screen sets)
    e.m.w32(daggerfall::charsheet::INFO_PIC, 0);
    answer(&mut e, 0x4_F3F6, &[]);
    assert_eq!(e.m.r32(daggerfall::charsheet::INFO_PIC), 0x9797_9797);
    // 7CA1F with its five arguments: the text drawn in its colours
    let text = 0x30_0000;
    for (i, b) in b"HELLO\0".iter().enumerate() {
        e.m.w8(text + i as u32, *b);
    }
    let scr = e.m.r32(daggerfall::screen::SCREEN) as usize;
    e.m.mem[scr..scr + 64000].fill(0);
    answer(&mut e, 0x7_CA1F, &[text, 20, 20, 0x77, 0x11]);
    let fg = e.m.mem[scr..scr + 64000].iter().filter(|&&b| b == 0x77).count();
    let sh = e.m.mem[scr..scr + 64000].iter().filter(|&&b| b == 0x11).count();
    assert!(fg > 20 && sh > 20, "drawn: {fg} {sh}");
    // 7EE38: the screen's every fourth pixel and row into [147954] + 5DC0h
    let thumb = 0x31_0000;
    e.m.w32(0x14_7954, thumb);
    e.m.w8(scr as u32 + 4 * 0x140 + 8, 0x5A);
    answer(&mut e, 0x7_EE38, &[]);
    assert_eq!(e.m.r8(thumb + 0x5DC0 + 80 + 2), 0x5A);
    // 9D986: the map copied back and "Days left: 3" printed
    e.m.w32(0x1A_A690, 0x32_0000);
    e.m.mem[0x32_0000..0x32_0000 + 0xFA00].fill(0);
    answer(&mut e, 0x9_D986, &[3 * 0x5A0 + 7]);
    let shown: Vec<u8> = (0..13).map(|i| e.m.r8(0x19_03A4 + i)).collect();
    assert_eq!(&shown, b"Days left: 3\0");
    let scr = e.m.r32(daggerfall::screen::SCREEN) as usize;
    assert!(e.m.mem[scr..scr + 64000].contains(&0x91), "the days drawn");
    // 12B3ED: the pointer shown once ([147964] bit 0), its place kept
    e.m.w16(0x14_7964, 0);
    e.m.w16(0x12_AC04, 100);
    e.m.w16(0x12_AC06, 50);
    answer(&mut e, 0x12_B3ED, &[]);
    assert_eq!(e.m.r16(0x14_7964) & 1, 1);
    assert_eq!(e.m.r32(0x12_AF1C), 100u32.wrapping_sub(e.m.r16(0x12_AF18) as i16 as u32));
    // 78B8A: a creature's ASCR0000.ANC read again from the archive
    let world = e.m.r32(0x19_5AC4);
    let c = daggerfall::object::create_child(&mut e.m, world, 0, 0x300).expect("an object");
    e.m.w8(c, 0x12);
    e.m.w8(c + 0x47 + 0x1F7, 0);
    e.m.w8(c + 0x47 + 0x4B, 0x7F);
    e.m.w32(c + 0x47 + 0x27A + 8, 0);
    answer(&mut e, 0x7_8B8A, &[c]);
    let p = e.m.r32(daggerfall::moninit::PICTURES + 4 * 0x7F);
    assert!(p != 0 && p == e.m.r32(c + 0x47 + 0x27A + 4), "loaded at {p:x}");
    // 78C79: the pictures freed and every creature reloaded (the slot
    // cleared first: only the walk fills it again)
    e.m.w32(daggerfall::moninit::PICTURES + 4 * 0x7F, 0);
    answer(&mut e, 0x7_8C79, &[]);
    let p = e.m.r32(daggerfall::moninit::PICTURES + 4 * 0x7F);
    assert!(p != 0 && p != 0x9797_9797, "reloaded: {p:x}");
    for a in [0x15_2D00, 0x4_F3F6, 0x7_CA1F, 0x7_EE38, 0x9_D986, 0x12_B3ED, 0x7_8B8A, 0x7_8C79] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// defaults-7's routes: an event to every running quest (4BC43), a
/// listed spell cast (5A91A), the left list (95D2C) and an item's cell
/// (934F6) run their ports in the Engine.
#[test]
fn defaults7_routines_run() {
    let Some(mut e) = new_game() else { return };
    // 4BC43: the event's kind and object noted for the quests' actions
    e.m.w16(0x19_97AC, 0xFFFF);
    e.m.w32(0x19_9778, 0);
    let player = e.m.r32(0x19_59B0);
    answer(&mut e, 0x4_BC43, &[0x12, player]);
    assert_eq!((e.m.r16(0x19_97AC), e.m.r32(0x19_9778)), (0x12, player));
    // 5A91A: a one-record spell list, its spell (byte +49h 7) copied into
    // a fresh kind-9 object under the sound source's parent
    let list = 0x33_0000;
    e.m.mem[list as usize..list as usize + 0x59].fill(0);
    e.m.w8(list + 0x2F, b'A');
    e.m.w8(list + 0x49, 7);
    e.m.w32(0x19_5B04, list);
    answer(&mut e, 0x5_A91A, &[7]);
    // 95D2C: the left list built (its count reset, the rows cleared)
    e.m.w16(0x1A_A586, 0xFFFF);
    answer(&mut e, 0x9_5D2C, &[0x18_5B54]);
    assert_ne!(e.m.r16(0x1A_A586), 0xFFFF, "the list's count written");
    // 934F6: the item drawn in its cell is noted as the target
    let item = e.m.r32(player + 0x3F);
    e.m.w32(0x19_5AA8, 0);
    answer(&mut e, 0x9_34F6, &[item, 0, 0x18_5B30]);
    assert_eq!(e.m.r32(0x19_5AA8), item);
    for a in [0x4_BC43, 0x5_A91A, 0x9_5D2C, 0x9_34F6] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// 6ABA8 (logbook::gather) and 3C6F1 (leftbehind::left_behind) run for
/// real: the entries' count recounted, the left-behind codes counted.
#[test]
fn defaults7_gather_and_left_behind() {
    let Some(mut e) = new_game() else { return };
    e.m.w32(0x1A_3FA4, 0);
    e.m.w32(0x1A_3FA8, 0x55);
    answer(&mut e, 0x6_ABA8, &[]);
    assert_ne!(e.m.r32(0x1A_3FA8), 0x55, "the entries recounted");
    assert_eq!(e.m.r8(0x19_6295), 0, "the gathering flag put back");
    e.m.w32(0x19_5B84, 0xFFFF);
    let r = answer(&mut e, 0x3_C6F1, &[]);
    let n = e.m.r32(0x19_5B84);
    assert_ne!(n, 0xFFFF, "the codes counted");
    assert_eq!(r == 0, n == 0, "a text only with codes: {r:x} {n:x}");
    for a in [0x6_ABA8, 0x3_C6F1] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// defaults-8's routes (enginelast.rs) run their ports: a tree deleted
/// gives the next sibling (8DA91), the axis split written (42E8C), a key
/// binding held read from the key states (42F0F), a table's entries
/// marked (CDC99), a recipe with nothing chosen not ready (9046D), the
/// left-behind notice (3C4DE), a guild hall's quest pass (29958), the
/// counter offer's text in the box (687C5) and an encounter's creature
/// (25BDD), the quest pass's tasks cleared (29958), the number field
/// (8C4E4) and a mark and an item picture drawn (93DCB, 93A6A); none
/// answered by default.
#[test]
fn defaults8_routines_run() {
    let Some(mut e) = new_game() else { return };
    let world = e.m.r32(0x19_5AC4);
    // 8DA91: a child with a grandchild deleted; its next sibling answered
    let a = daggerfall::object::create_child(&mut e.m, world, 0, 0x60).expect("a");
    let b = daggerfall::object::create_child(&mut e.m, world, 0, 0x60).expect("b");
    daggerfall::object::create_child(&mut e.m, a, 0, 0x60).expect("a's child");
    let next = e.m.r32(a + 0x37);
    assert_eq!(answer(&mut e, 0x8_DA91, &[a]), next);
    let mut o = e.m.r32(world + 0x3F);
    while o != 0 {
        assert_ne!(o, a, "a deleted");
        o = e.m.r32(o + 0x37);
    }
    assert_ne!(b, 0);
    // 42E8C: 100h -> 10h and -10h
    answer(&mut e, 0x4_2E8C, &[0x100]);
    assert_eq!((e.m.r16(0x1A_5B24), e.m.r16(0x1A_5B2C)), (0x10, 0xFFF0));
    // 42F0F: action 3 bound to key 1Eh, held
    e.m.w8(0x19_5EB3, 0x1E);
    e.m.w8(0x14_2308 + 0x1E, 1);
    assert_eq!(answer(&mut e, 0x4_2F0F, &[3]), 1);
    e.m.w8(0x14_2308 + 0x1E, 0);
    assert_eq!(answer(&mut e, 0x4_2F0F, &[3]), 0);
    // CDC99: table 3's two entries marked
    let t = 0x3E_F200;
    e.m.mem[t as usize..t as usize + 0x60].fill(0);
    e.m.w16(t, 2);
    e.m.w32(0x13_2F6C + 4 * 3, t);
    answer(&mut e, 0xC_DC99, &[3]);
    assert_eq!((e.m.r16(t + 0x1A + 0xA), e.m.r16(t + 0x2E + 0xA)), (1, 1));
    // 9046D: nothing chosen - not ready (unless the row is empty)
    e.m.w32(0x1A_A3E4, 0);
    let item = daggerfall::object::create_child(&mut e.m, world, 0, 0x60).expect("item");
    e.m.w8(item + 0x31, 0);
    assert_eq!(answer(&mut e, 0x9_046D, &[item]), (e.m.r8(0x18_0B3A) == 0xFE) as u32);
    // 3C4DE: a notice either way
    let before = e.h.messages.len();
    answer(&mut e, 0x3_C4DE, &[]);
    assert_eq!(e.h.messages.len(), before + 1, "the left-behind notice");
    // 29958: a quest block of no actions: the pass's tasks cleared after
    let q = 0x3E_F400;
    e.m.mem[q as usize..q as usize + 0x200].fill(0);
    for g in [0x19_5984, 0x19_5988, 0x19_598C, 0x19_5990] {
        e.m.w32(g, 7);
    }
    answer(&mut e, 0x2_9958, &[q]);
    assert_eq!(e.m.r32(0x19_9764), q, "the quest run");
    assert_eq!([0x19_5984, 0x19_5988, 0x19_598C, 0x19_5990].map(|g| e.m.r32(g)), [0; 4]);
    // 8C4E4: the number field holds 1234
    answer(&mut e, 0x8_C4E4, &[1234]);
    assert_eq!(&e.m.mem[0x1A_9AA0..0x1A_9AA5], b"1234\0");
    assert_eq!(e.m.r16(0x1A_9AAC), 8);
    // 93DCB: a mark drawn into its cell on the screen
    let scr = e.m.r32(0x14_3550) as usize;
    e.m.mem[scr..scr + 64000].fill(0);
    let cells = 0x3E_F600;
    for (i, v) in [20u16, 20, 80, 80].iter().enumerate() {
        e.m.w16(cells + 2 * i as u32, *v);
    }
    answer(&mut e, 0x9_3DCB, &[0x17C, 5, cells, 0]);
    assert!(e.m.mem[scr..scr + 64000].iter().any(|&b| b != 0), "the mark drawn");
    // 93A6A: an item's picture (the same texture, by its block's +32h)
    e.m.mem[scr..scr + 64000].fill(0);
    let blk = 0x3E_F700;
    e.m.w16(blk + 0x32, (0x17C << 7) | 5);
    answer(&mut e, 0x9_3A6A, &[blk, cells, 0]);
    assert!(e.m.mem[scr..scr + 64000].iter().any(|&b| b != 0), "the item drawn");
    // 25BDD: the port's pick (the seed put back between)
    let seed = e.m.r32(0x18_89F0);
    let got = answer(&mut e, 0x2_5BDD, &[0]);
    e.m.w32(0x18_89F0, seed);
    assert_eq!(got, daggerfall::encounter::creature(&mut e.m, 0).unwrap_or(0));
    // 687C5: the offer's text
    e.m.w32(0x19_5C44, 0x3E_0000 - 0xD6D8);
    answer(&mut e, 0x6_87C5, &[]);
    assert!(e.h.messages.iter().any(|s| s.starts_with("Enter counter offer")), "the offer's box: {:?}", e.h.messages);
    for a in [0x8_DA91, 0x4_2E8C, 0x4_2F0F, 0xC_DC99, 0x9_046D, 0x3_C4DE, 0x6_87C5, 0x2_5BDD, 0x2_9958, 0x8_C4E4, 0x9_3DCB, 0x9_3A6A] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// uisupport-2's routes: the table entry 45E45, the item count 757C9, the
/// view's scale 80727, the wealth 7F558 and a letter 7F4DB, the icons'
/// press 5D2DE, a container opened 7567B and the hot boxes 7EC8F (only
/// with its fifth argument) run their ports.
#[test]
fn uisupport2_routines_run() {
    let Some(mut e) = new_game() else { return };
    let t = 0x1FF_F000;
    // 45E45: three entries, the second with id 1234h
    e.m.w32(0x19_6A90, t);
    e.m.w32(0x19_6A8C, 3);
    for i in 0..3u32 {
        e.m.w16(t + 6 * i + 4, 0x1230 + 4 * i as u16);
    }
    assert_eq!(answer(&mut e, 0x4_5E45, &[0x1234]), t + 6);
    assert_eq!(answer(&mut e, 0x4_5E45, &[0x9999]), 0);
    // 757C9: a kind 2 object counted, others not
    e.m.w32(0x19_0BE4, 5);
    e.m.w8(t + 0x100, 2);
    answer(&mut e, 0x7_57C9, &[t + 0x100]);
    e.m.w8(t + 0x100, 3);
    answer(&mut e, 0x7_57C9, &[t + 0x100]);
    assert_eq!(e.m.r32(0x19_0BE4), 6);
    // 80727: [C5400] set to 8
    e.m.w32(0xC_5400, 0);
    answer(&mut e, 0x8_0727, &[]);
    assert_eq!(e.m.r32(0xC_5400), 8);
    // 7F558 / 7F4DB: the gold carried counts; no letter worth 1 is found
    let block = e.m.r32(0x19_5BE0);
    let gold = e.m.r32(block + 0x85);
    assert!(answer(&mut e, 0x7_F558, &[]) >= gold, "the wealth");
    e.m.w32(0x19_5AF4, 0);
    answer(&mut e, 0x7_F4DB, &[1]);
    assert_eq!(e.m.r32(0x19_5B84), 1, "the tally set");
    // 5D2DE: a press inside the first icon's box remembers it
    e.m.w8(0x19_5E7A, 0);
    e.m.w16(0x12_AC04, 0x14);
    e.m.w16(0x12_AC06, 0xA8);
    e.m.w8(0x19_9D70, 0xFF);
    answer(&mut e, 0x5_D2DE, &[0]);
    assert_eq!(e.m.r8(0x19_9D70), 0, "the first icon pressed");
    // 7567B: the container's first content flagged, [1940D4] bit 1 off
    e.m.w32(t + 0x200 + 0x3F, t + 0x300);
    e.m.w16(t + 0x300 + 0x15, 0);
    e.m.w8(0x19_40D4, 0xFF);
    answer(&mut e, 0x7_567B, &[0, t + 0x200]);
    assert_eq!(e.m.r16(t + 0x300 + 0x15) & 1, 1);
    assert_eq!(e.m.r8(0x19_40D4) & 2, 0);
    for a in [0x4_5E45, 0x7_57C9, 0x8_0727, 0x7_F558, 0x7_F4DB, 0x5_D2DE, 0x7_567B] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
    // 7EC8F without its texts (four arguments) stays by address
    answer(&mut e, 0x7_EC8F, &[5, 0x16, 0, t]);
    assert!(e.defaulted().get(&0x7_EC8F).is_some(), "7EC8F without its texts is answered by default");
}

/// UI support part 3's routes: the inventory's tabs (97D5A..97DC0), the
/// placers 76FF2 and 77960 for kind 1, 76E98, and 7DE82's box.
#[test]
fn uisupport3_routines_run() {
    let Some(mut e) = new_game() else { return };
    for (a, tab) in [(0x9_7D5A, 1), (0x9_7D7C, 2), (0x9_7D9E, 3), (0x9_7DC0, 4)] {
        e.m.w32(0x19_5D44, 0);
        answer(&mut e, a, &[]);
        assert_eq!(e.m.r32(0x19_5D44), tab, "{a:x}'s tab");
    }
    let t = 0x1FF_F000;
    // 76FF2: the object put near the camera (within 2EFh + [CEA24] across)
    e.m.w32(0xC_EA24, 0x100);
    for k in [7u32, 0xB, 0xF] {
        e.m.w32(t + k, 0x1234_5678);
    }
    assert_eq!(answer(&mut e, 0x7_6FF2, &[t]), 1);
    let cam = e.m.r32(0x19_5AA4);
    let d = daggerfall::attack::across(e.m.r32(cam + 7), e.m.r32(cam + 0xF), e.m.r32(t + 7), e.m.r32(t + 0xF));
    assert!(d <= 0x400, "placed near: {d:x}");
    // 77960, kind 1 with the player's +1Bh FFFFh: 76FF2 through the port
    e.m.w8(0x17_89FA, 1);
    let p = e.m.r32(0x19_5AC4);
    e.m.w16(p + 0x1B, 0xFFFF);
    e.m.w32(t + 7, 0x1234_5678);
    assert_eq!(answer(&mut e, 0x7_7960, &[t, 0, 0]), 1);
    assert_ne!(e.m.r32(t + 7), 0x1234_5678, "moved");
    // 76E98: nothing in front while [19629D] is set
    e.m.w8(0x19_629D, 1);
    assert_eq!(answer(&mut e, 0x7_6E98, &[t]), 0);
    e.m.w8(0x19_629D, 0);
    // ... and something at the camera's own spot, facing the camera's
    // bearing to it, is in front
    let cam = e.m.r32(0x19_5AA4);
    for k in [7u32, 0xB, 0xF] {
        e.m.w32(t + k, e.m.r32(cam + k));
    }
    let (cx, cz) = (e.m.r32(cam + 7), e.m.r32(cam + 0xF));
    let b = daggerfall::text::heading(&e.m, cx, cz, cx, cz).expect("a bearing");
    e.m.w16(t + 3, b as u16);
    assert_eq!(answer(&mut e, 0x7_6E98, &[t]), 1, "in front");
    // 7DE82: the text printed into [195C44] + D6D8h, [12B508] 92h
    let txt = t + 0x400;
    for (i, c) in b"Hi\0".iter().enumerate() {
        e.m.w8(txt + i as u32, *c);
    }
    e.m.w8(0x12_B508, 0);
    answer(&mut e, 0x7_DE82, &[0, txt]);
    assert_eq!(e.m.r8(0x12_B508), 0x92);
    let buf = e.m.r32(0x19_5C44) + 0xD6D8;
    assert_eq!(e.m.r8(buf), b'H', "printed");
    for a in [0x9_7D5A, 0x9_7DC0, 0x7_6FF2, 0x7_7960, 0x7_6E98, 0x7_DE82] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// equipmisc.rs's routes: each runs its port in the Engine.
#[test]
fn equipmisc_routines_run() {
    let Some(mut e) = new_game() else { return };
    let world = e.m.r32(0x19_5AC4);
    let count = |e: &Engine, p: u32| {
        let (mut n, mut o) = (0, e.m.r32(p + 0x3F));
        while o != 0 {
            n += 1;
            o = e.m.r32(o + 0x37);
        }
        n
    };
    let level = e.m.r8(e.m.r32(0x19_5A9C) + 0x19) as u32;
    // 5F1BD: (level / 2 + 1) magic items, the 1Bh/0 item, as many letters
    let shelf = daggerfall::object::create_child(&mut e.m, world, 0, 0x60).expect("shelf");
    answer(&mut e, 0x5_F1BD, &[shelf, 0, 1, 1]);
    assert_eq!(count(&e, shelf), 2 * (level / 2 + 1) + 1, "guild stock");
    // marked (EBX) but no letters (ECX): the magic items' +15h bit 5
    let shelf = daggerfall::object::create_child(&mut e.m, world, 0, 0x60).expect("shelf");
    answer(&mut e, 0x5_F1BD, &[shelf, 0, 1, 0]);
    assert_eq!(count(&e, shelf), level / 2 + 2, "guild stock, no letters");
    let first = e.m.r32(shelf + 0x3F);
    assert_eq!(e.m.r8(first + 0x15) & 0x20, 0x20, "marked");
    // 5F401 alone
    let shelf = daggerfall::object::create_child(&mut e.m, world, 0, 0x60).expect("shelf");
    answer(&mut e, 0x5_F401, &[shelf]);
    assert_eq!(count(&e, shelf), level / 2 + 1, "recharges");
    // 61398: (level + 1) maps, each holding its record
    let shelf = daggerfall::object::create_child(&mut e.m, world, 0, 0x60).expect("shelf");
    answer(&mut e, 0x6_1398, &[shelf]);
    assert_eq!(count(&e, shelf), level + 1, "maps");
    let first = e.m.r32(shelf + 0x3F);
    assert_eq!(e.m.r8(e.m.r32(first + 0x3F)), 0x1F, "a map's record");
    // 61326 and 60100: one child each
    let o = daggerfall::object::create_child(&mut e.m, world, 0, 0x60).expect("o");
    answer(&mut e, 0x6_1326, &[o]);
    assert_eq!(e.m.r8(e.m.r32(o + 0x3F)), 0x14, "an ingredient");
    let o = daggerfall::object::create_child(&mut e.m, world, 0, 0x60).expect("o");
    answer(&mut e, 0x6_0100, &[o]);
    assert_eq!(e.m.r8(e.m.r32(o + 0x3F)), 2, "a random item");
    // 98B20: a ship's world kind
    let k = e.m.r32(world + 0x1F);
    e.m.w32(world + 0x1F, 0x3E1 << 16);
    assert_eq!(answer(&mut e, 0x9_8B20, &[]), 1);
    e.m.w32(world + 0x1F, k);
    assert_eq!(answer(&mut e, 0x9_8B20, &[]), 0);
    // 98941(0): on foot
    let pb = e.m.r32(0x19_5BE0);
    e.m.w8(pb + 0x41, 0xFF);
    answer(&mut e, 0x9_8941, &[0]);
    assert_eq!(e.m.r8(pb + 0x41), 0xF9, "on foot");
    // 92476: a picture freed, then the mark
    let pic = daggerfall::heap::alloc(&mut e.m, 0x40, 0x17_704C, 1);
    assert_ne!(pic, 0);
    e.m.w32(0x1A_A41C, pic);
    e.m.w32(0x19_5D38, 0);
    answer(&mut e, 0x9_2476, &[]);
    assert_eq!(e.m.r32(0x1A_A41C), 0x97979797);
    // 773BE: a kind-12h thing right on top of the object: crowded
    let o = daggerfall::object::create_child(&mut e.m, world, 0, 0x60).expect("o");
    let t = daggerfall::object::create_child(&mut e.m, world, 0, 0x60).expect("t");
    e.m.w8(t, 0x12);
    for k in [7, 0xB, 0xF] {
        let v = e.m.r32(o + k);
        e.m.w32(t + k, v);
    }
    assert_eq!(answer(&mut e, 0x7_73BE, &[o]), 1, "crowded");
    e.m.w8(t, 2);
    // 77639: a row out of range answers 0
    assert_eq!(answer(&mut e, 0x7_7639, &[o, 9, 0, 0x100]), 0);
    // 76F3D: the saved values put back
    e.m.w8(0x19_6277, 0x5A);
    e.m.w32(0x19_5C74, 0x1234_5678);
    e.m.w32(0x3E_F100 + 0x18, 0);
    answer(&mut e, 0x7_6F3D, &[o]);
    assert_eq!(e.m.r32(0x3E_F100 + 0x18), 0x18_7B44, "the move built");
    assert_eq!((e.m.r8(0x19_6277), e.m.r32(0x19_5C74)), (0x5A, 0x1234_5678));
    // 777B8: with no ring and no map, nothing placed
    e.m.w32(0x1A_4FB8, 0);
    let _ = answer(&mut e, 0x7_77B8, &[o, 0, 0x100]);
    for a in [0x5_F1BD, 0x5_F401, 0x6_1398, 0x6_1326, 0x6_0100, 0x9_8B20, 0x9_8941, 0x9_2476, 0x7_73BE, 0x7_7639, 0x7_6F3D,
              0x7_77B8] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// The house block's routes (wholeframe-12) the turns don't tell apart:
/// 3D01C counts a skill's uses as the port does with its own two
/// arguments, and 824C1 ends climbing ([1940DB] bit 5 cleared).
#[test]
fn house_routes_run() {
    let Some(mut e) = new_game() else { return };
    let before = e.m.mem.clone();
    answer(&mut e, 0x3_D01C, &[5, 3]);
    let routed = e.m.mem.clone();
    assert!(routed != before, "3D01C counted the uses");
    e.m.mem.copy_from_slice(&before);
    daggerfall::character::add_skill_uses(&mut e.m, 5, 3);
    assert!(e.m.mem == routed, "3D01C as add_skill_uses(5, 3)");
    e.m.w8(0x19_40DB, e.m.r8(0x19_40DB) | 0x20);
    answer(&mut e, 0x8_24C1, &[]);
    assert_eq!(e.m.r8(0x19_40DB) & 0x20, 0, "824C1 ended the climb");
}

/// startup's routes: the tables 4BA70 (set by the new game's start-up
/// too), the pool release 69F39, and the clean exit 4FF57, which shuts
/// everything down (the region tables freed) and ends the game.
#[test]
fn startup_routines_run() {
    let Some(mut e) = new_game() else { return };
    assert_eq!(e.m.r16(0x19_9788), 0x13, "4BA70 ran at the start-up");
    assert_eq!(e.m.r16(0x19_979A), 8);
    e.m.w16(0x19_979A, 0);
    answer(&mut e, 0x4_BA70, &[]);
    assert_eq!(e.m.r16(0x19_979A), 8);
    // 69F39 on the model pool: its block freed
    let pool = daggerfall::model::POOL;
    assert_ne!(e.m.r32(pool + 4), 0x9797_9797);
    answer(&mut e, 0x6_9F39, &[pool]);
    assert_eq!(e.m.r32(pool + 4), 0x9797_9797);
    // 4FF57: the region tables freed, exit 0
    assert_ne!(e.m.r32(daggerfall::map::POLITIC), 0x9797_9797, "POLITIC.PAK loaded");
    e.m.w32(daggerfall::map::LOCATION_COUNT, 5);
    answer(&mut e, 0x4_FF57, &[0]);
    assert_eq!(e.m.exit_code, Some(0));
    assert_eq!(e.m.r32(daggerfall::map::POLITIC), 0x9797_9797, "the region tables freed");
    assert_eq!(e.m.r32(0x19_5C44), 0x9797_9797, "the work block freed");
    // the shut-down's ported calls (hwlibs): the region's area left
    // (86314: its location table gone), sound.c's shut-down 68B1B
    assert_eq!(e.m.r32(daggerfall::map::LOCATION_COUNT), 0, "86314 cleared the location count");
    // printf (9DAEE) to stdout: "%d.\n" of 1234 is 6 characters; the
    // checker's call-site note 9DA1C
    let fmt = 0x3E_F800u32;
    for (i, b) in b"%d.\n\0".iter().enumerate() {
        e.m.w8(fmt + i as u32, *b);
    }
    assert_eq!(answer(&mut e, 0x9_DAEE, &[fmt, 1234]), 6, "printf's count");
    answer(&mut e, 0x9_DA1C, &[0x5A, 0x17_0000]);
    assert_eq!(e.m.r32(daggerfall::heap::MC_FILE), 0x17_0000, "9DA1C's file");
    assert_eq!(e.m.r32(daggerfall::heap::MC_LINE), 0x5A, "9DA1C's line");
    assert_eq!(e.m.r8(daggerfall::heap::MC_OP), 0xB, "9DA1C's operation");
    for a in [0x8_6314, 0x6_8B1B, 0x9_DAEE, 0x9_DA1C] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// The C runtime's heap walk and checks (heap.rs, hwlibs round): with the
/// heap check on ([187CAD]), 6A54B walks the game's heap to its end (4)
/// rather than spinning on a stand-in's 0 to the bound.
#[test]
fn heap_walk_runs() {
    let Some(mut e) = new_game() else { return };
    e.m.w32(0x18_7CAD, 1);
    let entry = daggerfall::turnmisc::WALK_ENTRY;
    // a stale entry (pointing at a zero length: a bad node) that 6A54B
    // clears before walking
    e.m.w32(entry, entry + 0x100);
    e.m.w32(entry + 0x100, 0);
    answer(&mut e, 0x6_A54B, &[0]);
    assert!(!e.m.stopped(), "no bound: the walk ended");
    assert_eq!(e.m.r32(entry), 0, "the walk at the heap's end clears the entry");
    // a walk from the heap's first block finds a block (0), its size set
    e.m.w32(entry, 0);
    assert_eq!(answer(&mut e, 0xA_2A76, &[entry]), 0);
    let first = e.m.r32(daggerfall::heap::HEAP_FIRST) + 0x2C;
    assert_eq!(e.m.r32(entry), first, "the heap's first block");
    assert_eq!(e.m.r16(entry + 4), 0x10, "its selector");
    assert_eq!(e.m.r32(entry + 6), e.m.r32(first) & !1, "its size");
    assert_eq!(answer(&mut e, 0xA_2A2B, &[]), 0);
    assert_eq!(answer(&mut e, 0xA_29BA, &[0]), 0);
    for a in [0xA_2A76, 0xA_2A2B, 0xA_29BA] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// The services' leftovers (engineservices.rs): the cell byte 96959, the
/// room key 1FBF5, an offer weighed 68845 (the price and the low end a
/// step closer, the step worked out again), the reflexes' numbers 98BE8,
/// a rectangle onto the screen 932C9, a join 705D9; with a feed the
/// bank's yes/no 6C9E2 answered by it.
#[test]
fn services_routines_run() {
    let Some(mut e) = new_game() else { return };
    let buf = 0x3E_F600u32;
    e.m.mem[buf as usize..buf as usize + 0x400].fill(0);
    // 96959: x 2Ch, y 7 is buf + 2 * 7Dh + 3
    e.m.w32(0x19_5B74, buf);
    e.m.w8(buf + 2 * 0x7D + 3, 0x5A);
    assert_eq!(answer(&mut e, 0x9_6959, &[0x2C, 7]), 0x5A);
    // 1FBF5: a parent not '+' is never due
    let world = e.m.r32(0x19_5AC4);
    let parent = daggerfall::object::create_child(&mut e.m, world, 0, 0x60).expect("parent");
    e.m.w8(parent, 0x2A);
    let obj = daggerfall::object::create_child(&mut e.m, parent, 0, 0x6B).expect("obj");
    assert_eq!(answer(&mut e, 0x1_FBF5, &[obj]), 0);
    // ... and one in a '+' parent whose record is the player's own room is
    e.m.w8(parent, 0x2B);
    e.m.w32(parent + 0x1F, 0x1234);
    e.m.w8(obj + 0x26, 0);
    e.m.w32(obj + 0x1F, e.m.r32(world + 0x1F) ^ 0x1_0000);
    let (loc, recs) = (0x3E_FA00u32, 0x3E_FB00u32);
    e.m.mem[loc as usize..loc as usize + 0x200].fill(0);
    e.m.w32(0x19_5BDC, loc);
    e.m.w16(loc + 0x29, 1);
    e.m.w32(loc + 0x2B, recs);
    e.m.w32(recs + 0x14, 0x1234);
    e.m.w8(recs + 0x18, 1);
    let pb = e.m.r32(0x19_5BE0);
    e.m.w32(pb + 0x74, 0x1234);
    assert_eq!(answer(&mut e, 0x1_FBF5, &[obj]), 1, "the player's own room's key is due");
    // 68845: low 100, price 200, step 10: an offer of 150 moves them to
    // 110 and 190 and is not taken
    let put = |m: &mut daggerfall::machine::Machine, a: u32, v: f64| {
        m.w32(a, v.to_bits() as u32);
        m.w32(a + 4, (v.to_bits() >> 32) as u32);
    };
    let get = |m: &daggerfall::machine::Machine, a: u32| f64::from_bits(m.r32(a) as u64 | (m.r32(a + 4) as u64) << 32);
    put(&mut e.m, 0x1A_3AAC, 100.0);
    put(&mut e.m, 0x1A_3AB4, 200.0);
    put(&mut e.m, 0x1A_3AD4, 10.0);
    e.m.w32(0x1A_3ADC, 0);
    let merchant = daggerfall::object::create_child(&mut e.m, world, 0, 0x200).expect("merchant");
    e.m.w32(0x1A_3AE0, merchant + 0x47);
    assert_eq!(answer(&mut e, 0x6_8845, &[150]), 0);
    assert_eq!((get(&e.m, 0x1A_3AAC), get(&e.m, 0x1A_3AB4)), (110.0, 190.0));
    assert_ne!(get(&e.m, 0x1A_3AD4), 10.0, "the step worked out again");
    // 6899B alone: the step worked out from the price and the low end
    put(&mut e.m, 0x1A_3AD4, 12345.0);
    answer(&mut e, 0x6_899B, &[]);
    assert_ne!(get(&e.m, 0x1A_3AD4), 12345.0, "6899B ran");
    // the same offer again: 0, nothing moved
    assert_eq!(answer(&mut e, 0x6_8845, &[150]), 0);
    assert_eq!(get(&e.m, 0x1A_3AB4), 190.0);
    // 98BE8: each reflex byte 50: "10" last written at 190FE4
    let pb = e.m.r32(0x19_5BE0);
    for i in 0..7 {
        e.m.w8(pb + 0x44 + i, 50);
    }
    e.m.w32(0x19_0FE4, 0);
    answer(&mut e, 0x9_8BE8, &[]);
    assert_eq!((e.m.r8(0x19_0FE4), e.m.r8(0x19_0FE5), e.m.r8(0x19_0FE6)), (b'1', b'0', 0));
    // 932C9: rectangle 0 copied from a buffer onto the screen
    let t = 0x18_8425u32;
    let (x0, y0) = (e.m.r16(t) as i16 as i32, e.m.r16(t + 2) as i16 as i32);
    let scr = e.m.r32(0x14_3550);
    let from = 0x3C_0000u32;
    let at = (y0 * 0x140 + x0) as u32;
    e.m.w8(from + at, 0xC3);
    e.m.w8(scr + at, 0);
    answer(&mut e, 0x9_32C9, &[0, from]);
    assert_eq!(e.m.r8(scr + at), 0xC3);
    // 705D9: a membership of faction 6Ch made
    answer(&mut e, 0x7_05D9, &[]);
    let block = e.m.r32(0x1A_4A14);
    assert_eq!(e.m.r16(block + 3), 0x6C);
    for a in [0x9_6959, 0x1_FBF5, 0x6_8845, 0x6_899B, 0x9_8BE8, 0x9_32C9, 0x7_05D9] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
    // 6C9E2 with a feed: its question 7DDC9 shows the yes/no box (kind 5,
    // its buttons' keys Y 15h and N 31h), answered by the key fed
    let n = std::rc::Rc::new(std::cell::Cell::new(0));
    let key = std::rc::Rc::new(std::cell::Cell::new(0x15u8));
    let (seen, k) = (n.clone(), key.clone());
    e.h.feed = Some(Box::new(move |_| {
        seen.set(seen.get() + 1);
        Input { keys: vec![k.get()], ..Input::default() }
    }));
    e.m.w8(0x19_6271, 0);
    assert_eq!(answer(&mut e, 0x6_C9E2, &[0x40]), 1, "yes");
    assert!(n.get() >= 1, "the box's frames fed");
    // (Y let go first: the key table keeps it down otherwise)
    key.set(0x31);
    e.m.w8(daggerfall::input::KEYS + 0x15, 0);
    assert_eq!(answer(&mut e, 0x6_C9E2, &[0x40]), 0, "no");
}

/// The spell shop's routines (engineservices.rs → spellshop.rs): opened
/// it loads its two pictures and lists the spells for sale (6FDBE,
/// guildsvc.rs: none without a spellbook, so it closes again); closing
/// puts the mode back and answers 1; an effect's help button on an empty
/// slot shows nothing.
#[test]
fn spell_shop_routines_run() {
    let Some(mut e) = new_game() else { return };
    e.m.w8(0x19_6274, 0);
    e.m.w32(0x19_5BE8, 0);
    answer(&mut e, 0x6_F73A, &[]);
    assert_eq!(e.m.r8(0x19_6274), 0, "nothing for sale: closed again");
    assert_eq!(e.m.r32(0x19_5BE8), 0x9797_9797, "the background freed");
    e.m.w8(0x19_6274, 5);
    assert_eq!(answer(&mut e, 0x6_F92F, &[]), 1);
    assert_eq!(e.m.r8(0x19_6274), 0);
    let rec = 0x3E_F800u32;
    e.m.mem[rec as usize..rec as usize + 0x60].fill(0xFF);
    e.m.w32(0x17_8A0A, rec);
    let flags = e.m.r8(0x19_40D5);
    answer(&mut e, 0x6_FD7A, &[]);
    assert_eq!(e.m.r8(0x19_40D5), flags, "an empty slot: no help");
    e.m.w8(rec + 2, 3);
    answer(&mut e, 0x6_FD7A, &[]);
    assert_eq!(e.m.r8(0x19_40D5) & 1, 1, "slot 1's help shown");
    for a in [0x6_F73A, 0x6_F92F, 0x6_FD7A, 0x6_FDBE] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
    // with a spellbook (an item, kind 2, 1Bh/0, made the player's first
    // child) some spells are for sale: 6FDBE answers 1
    let player = e.m.r32(0x19_5AA0);
    let book = 0x3E_E800u32;
    e.m.mem[book as usize..book as usize + 0x80].fill(0);
    e.m.w8(book, 2);
    e.m.w16(book + 0x67, 0x1B);
    e.m.w32(book + 0x37, e.m.r32(player + 0x3F));
    e.m.w32(player + 0x3F, book);
    assert_eq!(answer(&mut e, 0x6_FDBE, &[]), 1, "spells for sale with a spellbook");
}

/// world-2's routes (engineworld.rs): the night's spawns 26508 (its
/// rolls drawn, the creatures through spawn.rs), the sky's buffers 3503D
/// and a pool 69F39 freed and marked, haggling's offer 686DA settled
/// against the player's gold and the mode popped.
#[test]
fn world2_routines_run() {
    let Some(mut e) = new_game() else { return };
    let seed = e.m.r32(daggerfall::random::SEED);
    // the creatures made in the object pool (deleted again here: the
    // dungeon has no room 77960 accepts for them)
    let (base, size) = (e.m.r32(0x19_5E1C) as usize, e.m.r32(0x19_5E24) as usize);
    let pool = e.m.mem[base..base + size].to_vec();
    answer(&mut e, 0x2_6508, &[0]);
    assert_ne!(e.m.mem[base..base + size].to_vec(), pool, "the night's creatures made");
    assert_eq!(e.defaulted().get(&0x2_6508), None, "26508 runs for real");
    assert_eq!(e.defaulted().get(&0x2_66C7), None, "its spawns run spawn.rs");
    assert_ne!(e.m.r32(daggerfall::random::SEED), seed, "its rolls drawn");
    for (at, v) in [(0x19_8500u32, 0x30_0000u32), (0x19_8504, 0), (0x19_70E0, 0x9797_9797), (0x19_70E4, 0x30_1000)] {
        e.m.w32(at, v);
    }
    answer(&mut e, 0x3_503D, &[]);
    let got: Vec<u32> = [0x19_8500u32, 0x19_8504, 0x19_70E0, 0x19_70E4].iter().map(|&a| e.m.r32(a)).collect();
    assert_eq!(got, [0x9797_9797, 0, 0x9797_9797, 0x9797_9797], "the set buffers freed");
    let pool = 0x30_2000;
    e.m.w32(pool + 4, 0x30_4000);
    answer(&mut e, 0x6_9F39, &[pool]);
    assert_eq!(e.m.r32(pool + 4), 0x9797_9797, "the pool's block freed");
    let rec = 0x30_3000;
    e.m.w32(0x19_5BE0, rec);
    e.m.w32(rec + 0x85, 100);
    for (v, want) in [(100u32, 100u32), (101, 0), (0xFFFF_FFFF, 0xFFFF_FFFF)] {
        e.m.w16(daggerfall::msgbox::DEPTH, 2);
        answer(&mut e, 0x6_86DA, &[v]);
        assert_eq!(e.m.r32(0x19_5B0C), want, "offer {v:x} against 100 gold");
        assert_eq!(e.m.r16(daggerfall::msgbox::DEPTH), 1, "the mode popped");
    }
    // last: the live object pool's block freed (8D9B9)
    assert_ne!(e.m.r32(0x19_5E1C), 0x9797_9797);
    answer(&mut e, 0x8_D9B9, &[]);
    assert_eq!(e.m.r32(0x19_5E1C), 0x9797_9797, "the object pool freed");
}

/// libs: the file routines hooks reach by address run on the DOS model -
/// a file created on the hard disk (6CE0D), written (A0B42), wound back
/// (A006E), read (A00CB), closed (9DEA7), opened again (6CDAB) and closed
/// (A3917).
#[test]
fn file_routines_run() {
    let Some(mut e) = new_game() else { return };
    let at = daggerfall::disk::SCRATCH + 0xE000;
    let (name, data, back) = (at, at + 0x40, at + 0x80);
    for (i, b) in b"LIBS.TMP\0".iter().enumerate() {
        e.m.w8(name + i as u32, *b);
    }
    for i in 0..10u32 {
        e.m.w8(data + i, 0x30 + i as u8);
    }
    let h = answer(&mut e, 0x6_CE0D, &[name]);
    assert!((h as i32) >= 5, "a handle: {h:x}");
    assert_eq!(answer(&mut e, 0xA_0B42, &[h, data, 10]), 10, "written");
    assert_eq!(answer(&mut e, 0xA_006E, &[h, 3, 0]), 3, "wound to 3");
    assert_eq!(answer(&mut e, 0xA_00CB, &[h, back, 4]), 4, "read");
    assert_eq!((0..4).map(|i| e.m.r8(back + i)).collect::<Vec<_>>(), b"3456", "the bytes from 3");
    assert_eq!(answer(&mut e, 0x9_DEA7, &[h]), 0, "closed");
    let g = answer(&mut e, 0x6_CDAB, &[name]);
    assert!((g as i32) >= 5, "opened again: {g:x}");
    assert_eq!(answer(&mut e, 0xA_00CB, &[g, back, 20]), 10, "all ten bytes");
    assert_eq!(answer(&mut e, 0xA_3917, &[g]), 0, "closed");
    assert_eq!(answer(&mut e, 0xA_00CB, &[g, back, 4]), u32::MAX, "a closed handle reads nothing");
    // 6CD6E: a data file where 6D13E says (ARENA2)
    for (i, b) in b"TEXT.RSC\0".iter().enumerate() {
        e.m.w8(name + i as u32, *b);
    }
    let t = answer(&mut e, 0x6_CD6E, &[name]);
    assert!((t as i32) >= 5, "TEXT.RSC opened: {t:x}");
    assert_eq!(answer(&mut e, 0xA_00CB, &[t, back, 2]), 2, "read from it");
    answer(&mut e, 0x9_DEA7, &[t]);
    for a in [0x6_CE0D, 0xA_0B42, 0xA_006E, 0xA_00CB, 0x9_DEA7, 0x6_CDAB, 0xA_3917, 0x6_CD6E] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// defaults-9's routes: each address runs its port in the Engine.
#[test]
fn defaults9_routines_run() {
    let Some(mut e) = new_game() else { return };
    let world = e.m.r32(0x19_5AC4);
    // 82487: the riding sound's word set to -1
    e.m.w32(0x1A_5AD0, 5);
    answer(&mut e, 0x8_2487, &[]);
    assert_eq!(e.m.r32(0x1A_5AD0), 0xFFFF_FFFF);
    // 4B796: an everywhere-holiday's day told
    let i = (0..0x35u32).find(|&i| e.m.r8(0x17_CA8E + i) == 0xFF).expect("an everywhere holiday");
    let day = e.m.r16(0x17_CA24 + 2 * i) as u32;
    e.m.w32(0x19_5BF4, (day - 1) * 1440 + 5);
    e.m.w8(0x12_B508, 0);
    answer(&mut e, 0x4_B796, &[]);
    assert_eq!(e.m.r8(0x12_B508), 0x92, "the holiday told");
    // 3C8B2: button 15h raises attribute 2 by a point left
    let p = e.m.r32(0x19_5BE0);
    e.m.w8(0x19_40D9, e.m.r8(0x19_40D9) | 4);
    e.m.w32(0x46C, 100);
    e.m.w32(0x19_0BE4, 0);
    e.m.w8(0x19_626C, 2);
    e.m.w16(p + 0x34, 50);
    e.m.w16(p + 0x24, 50);
    e.m.w16(0x19_0D64, 3);
    answer(&mut e, 0x3_C8B2, &[0x15]);
    assert_eq!((e.m.r16(p + 0x34), e.m.r16(p + 0x24), e.m.r16(0x19_0D64)), (51, 51, 2));
    e.m.w8(0x19_40D9, e.m.r8(0x19_40D9) & !4);
    // 6AED1: quest 7's line noted in a fresh logbook
    let lb = 0x3E_E000;
    e.m.mem[lb as usize..lb as usize + 0x1000].fill(0);
    let old = e.m.r32(0x19_59B0);
    e.m.w32(0x19_59B0, lb);
    answer(&mut e, 0x6_AED1, &[7, 0x1234, 2]);
    assert_eq!((e.m.r16(lb + 0x47), e.m.r16(lb + 0x47 + 0x40 + 4)), (7, 0x1234));
    e.m.w32(0x19_59B0, old);
    // 97101: an item given leaves no owner
    let o = daggerfall::object::create_child(&mut e.m, world, 0, 0x6B).expect("an item");
    e.m.w32(o + 0x2F, 0x1234);
    e.m.w16(o + 0x47 + 0x43, 0);
    answer(&mut e, 0x9_7101, &[o]);
    assert_eq!(e.m.r32(o + 0x2F), 0, "no owner");
    // 60430: a magic item made into an item block
    let item = daggerfall::object::create_child(&mut e.m, world, 0, 0x100).expect("a block");
    let before = e.m.mem[item as usize..item as usize + 0x80].to_vec();
    answer(&mut e, 0x6_0430, &[item, 0xFFFF_FFFF]);
    assert_ne!(e.m.mem[item as usize..item as usize + 0x80].to_vec(), before, "the item made");
    // ... and the chosen ones by their number: two give two names
    let name = |m: &daggerfall::machine::Machine, a: u32| (0..0x20).map(|i| m.r8(a + i)).take_while(|&b| b != 0).collect::<Vec<u8>>();
    answer(&mut e, 0x6_0430, &[item, 0]);
    let first = name(&e.m, item);
    answer(&mut e, 0x6_0430, &[item, 1]);
    assert_ne!(name(&e.m, item), first, "magic items 0 and 1");
    // A0024: a block freed
    let b = daggerfall::heap::alloc(&mut e.m, 0x40, 0x17_0C67, 1);
    assert_ne!(b, 0);
    answer(&mut e, 0xA_0024, &[b, 0x17_0C67, 2]);
    assert_eq!(daggerfall::heap::alloc(&mut e.m, 0x40, 0x17_0C67, 3), b, "the block freed and taken again");
    // 3C0D3: the other skills listed for the box
    let list = e.m.r32(0x19_5C44) + 0xD6D8;
    e.m.w8(list, 0);
    answer(&mut e, 0x3_C0D3, &[]);
    assert_ne!(e.m.r8(list), 0, "the list built");
    for a in [0x8_2487, 0x4_B796, 0x3_C8B2, 0x6_AED1, 0x9_7101, 0x6_0430, 0xA_0024, 0x3_C0D3] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// talk's copy to the logbook: the button 15F1E (copying on) appends the
/// text at [147954] + 95000 to copyfile.dat under the hard disk (6B130):
/// the text, its NUL, a space and a NUL; with copying off nothing is
/// written; 6B130 called directly appends again (the install's own
/// copyfile.dat is under them, its length well under the 8000h trim).
#[test]
fn copy_to_logbook_runs() {
    let Some(mut e) = new_game() else { return };
    let work = 0x28_0000;
    e.m.w32(0x14_7954, work);
    let text = b"Ask about the Oracle";
    for (i, b) in text.iter().enumerate() {
        e.m.w8(work + 95000 + i as u32, *b);
    }
    e.m.w8(work + 95000 + text.len() as u32, 0);
    let name = |e: &Engine| {
        e.m.dos.written_files().into_iter().find(|(k, _)| k.ends_with("COPYFILE.DAT")).map(|(_, v)| v.to_vec())
    };
    let mut add = text.to_vec();
    add.extend_from_slice(b"\0 \0");
    e.m.w8(0x19_66BB, 0);
    let before = name(&e);
    answer(&mut e, 0x1_5F1E, &[]);
    assert_eq!(name(&e), before, "copying off: nothing written");
    e.m.w8(0x19_66BB, 1);
    answer(&mut e, 0x1_5F1E, &[]);
    let once = name(&e).expect("copyfile.dat written");
    assert!(once.ends_with(&add), "the text appended");
    answer(&mut e, 0x6_B130, &[work + 95000]);
    let twice = name(&e).unwrap();
    assert_eq!(twice.len(), once.len() + add.len(), "appended again");
    assert!(twice.ends_with(&add));
    for a in [0x1_5F1E, 0x6_B130] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// kludge.c and the screens' leftovers run for real: the debug pick
/// list's key 8 (45B41's toggle of [1940D6] bit 1) through CAE1C, the
/// spell check 45EB1, the trainer's offer 3C9C1 too soon after the last
/// (message FB7h: the offer's mode untouched), the logbook's page buttons
/// 6AB2B / 6AB67 and the biography's line count 2581C.
#[test]
fn kludge_and_screen_leftovers_run() {
    let Some(mut e) = new_game() else { return };
    let d6 = e.m.r8(0x19_40D6);
    answer(&mut e, 0xC_AE1C, &[8]);
    assert_eq!(e.m.r8(0x19_40D6), d6 ^ 1, "45B41's toggle");
    let p = 0x28_0000;
    for i in 0..0x20 {
        e.m.w8(p + i, 0);
    }
    assert_eq!(answer(&mut e, 0x4_5EB1, &[p]), 0, "no race spell");
    let player = e.m.r32(0x19_5BE0);
    e.m.w32(player + 0x209, e.m.r32(0x19_5BF4));
    e.m.w8(0x19_6274, 0);
    answer(&mut e, 0x3_C9C1, &[0x18_6F37]);
    assert_eq!(e.m.r8(0x19_6274), 0, "too soon: no offer");
    e.m.w32(0x1A_3FA0, 1);
    e.m.w32(0x1A_3FA8, 3);
    answer(&mut e, 0x6_AB2B, &[]);
    assert_eq!(e.m.r32(0x1A_3FA0), 0, "a page back");
    for _ in 0..3 {
        answer(&mut e, 0x6_AB67, &[]);
    }
    assert_eq!(e.m.r32(0x1A_3FA0), 2, "on to the last page");
    let text = 0x28_1000;
    for (i, b) in b"ab\0\0cde\0".iter().enumerate() {
        e.m.w8(text + i as u32, *b);
    }
    e.m.w32(0x19_6D6C, text);
    e.m.w32(0x19_6D70, text + 8);
    assert_eq!(answer(&mut e, 0x2_581C, &[]), 3, "three lines");
    for a in [0xC_AE1C, 0x4_5EB1, 0x3_C9C1, 0x6_AB2B, 0x6_AB67, 0x2_581C] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// audit-3's ported-but-unrouted routines: the yes/no question 7DDC9
/// (answered yes without a front end), the bank's screen 6BA50, an item
/// window opened 922F6 and the spellmaker's four-argument hot boxes 7EC8F
/// (its stack texts 1845D0) run their ports.
#[test]
fn audit3_routes_run() {
    let Some(mut e) = new_game() else { return };
    let t = 0x1FF_F000;
    // 7DDC9: the box's state set, and with no feed the answer yes
    e.m.w8(0x19_6271, 0);
    e.m.w8(0x12_B508, 0);
    e.m.w8(0x19_6033, 0);
    answer(&mut e, 0x7_DDC9, &[0x1E1]);
    assert_eq!(e.m.r8(0x19_6271), 1, "answered yes");
    assert_eq!(e.m.r8(0x12_B508), 0x92);
    assert_eq!(e.m.r8(0x19_6033), 0x15);
    // 6BA50: the screen as the bank found it, copied from [1A4144]
    for i in 0..0xFA00u32 {
        e.m.w8(t - 0x10_0000 + i, 0x5A);
    }
    e.m.w32(daggerfall::bankscreen::SAVED, t - 0x10_0000);
    // an empty background record, and page 3 (nothing more drawn)
    for i in 0..0xCu32 {
        e.m.w8(t + 0x400 + i, 0);
    }
    e.m.w32(daggerfall::bankscreen::BACKGROUND, t + 0x400);
    e.m.w8(daggerfall::bank::PAGE, 3);
    let scr = e.m.r32(daggerfall::screen::SCREEN);
    e.m.w8(scr + 0x123, 0);
    answer(&mut e, 0x6_BA50, &[]);
    assert_eq!(e.m.r8(scr + 0x123), 0x5A, "the saved screen copied back");
    // 922F6: the pile noted (the window refused while [195D7C] is set,
    // so its contents are deleted - here none)
    e.m.w32(t + 0x3F, 0);
    e.m.w32(0x19_5D7C, 1);
    e.m.w32(daggerfall::invwin::PILE, 0);
    answer(&mut e, 0x9_22F6, &[t, 1, 4]);
    assert_eq!(e.m.r32(daggerfall::invwin::PILE), t, "the pile noted");
    assert_eq!(e.m.r32(daggerfall::invwin::PILE_ROOT), t);
    e.m.w32(0x19_5D7C, 0);
    // 7EC8F from the spellmaker: the pointer inside the first box draws
    // that box's text
    let boxes = 0x17_B23F;
    let (x1, y1) = (e.m.r16(boxes), e.m.r16(boxes + 2));
    e.m.w16(0x12_AC04, x1.wrapping_add(1));
    e.m.w16(0x12_AC06, y1.wrapping_add(1));
    let before = e.m.mem[scr as usize..scr as usize + 64000].to_vec();
    answer(&mut e, 0x7_EC8F, &[5, 0x16, 0x12, boxes]);
    let four = e.m.mem[scr as usize..scr as usize + 64000].to_vec();
    assert_ne!(four, before, "the tip drawn");
    // the same as the five-argument call with the texts 1845D0
    e.m.mem[scr as usize..scr as usize + 64000].copy_from_slice(&before);
    answer(&mut e, 0x7_EC8F, &[5, 0x16, 0x12, boxes, 0x18_45D0]);
    assert_eq!(&e.m.mem[scr as usize..scr as usize + 64000], &four[..], "1845D0's first text");
    for a in [0x7_DDC9, 0x6_BA50, 0x9_22F6, 0x7_EC8F] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// final-4: the last ported-but-unrouted routines, each run for real:
/// a notice put up 3F181 without a feed, a screen's close 75A75 /
/// 75CFF / 76952, an object's children deleted 8DA1C, a quest's message
/// 4A748, a quest file started 4BDB7, the loader's stack-word question
/// 78566, the checker's site note A0ED9 and XnGine's retrace waits
/// CD308 / CD31A.
#[test]
fn final4_routes_run() {
    let Some(mut e) = new_game() else { return };
    let t = 0x1FF_F000;
    // 3F181: the box up (its kind noted, the box's mode 8)
    e.m.w8(daggerfall::msgbox::KIND, 0);
    answer(&mut e, 0x3_F181, &[0x133, 4]);
    assert_eq!(e.m.r8(daggerfall::msgbox::KIND), 4, "the notice is up");
    assert_eq!(e.m.r8(daggerfall::msgbox::MODE), 8);
    e.m.w8(daggerfall::msgbox::KIND, 0);
    e.m.w8(daggerfall::msgbox::MODE, 0);
    // the closes: the screen's mode and shown flag cleared, its picture
    // freed
    for a in [0x7_5A75, 0x7_5CFF, 0x7_6952] {
        e.m.w8(0x14_2309, 0);
        e.m.w8(0x12_AC00, 0);
        e.m.w8(0x19_6274, 9);
        e.m.w8(0x19_6272, 1);
        let pic = daggerfall::heap::alloc(&mut e.m, 0x40, 0, 0);
        e.m.w32(daggerfall::clickscreen::PICTURE, pic);
        answer(&mut e, a, &[]);
        assert_eq!(e.m.r8(0x19_6274), 0, "{a:x}: the screen down");
        assert_eq!(e.m.r8(0x19_6272), 0, "{a:x}");
        assert_eq!(e.m.r32(daggerfall::clickscreen::PICTURE), 0x9797_9797, "{a:x}: the picture freed");
    }
    // 8DA1C: a container's two children deleted, the container kept
    let player = e.m.r32(0x19_5AA0);
    let bag = daggerfall::object::create_child(&mut e.m, player, 0, 0x70).unwrap();
    daggerfall::object::create_child(&mut e.m, bag, 0, 0x70).unwrap();
    daggerfall::object::create_child(&mut e.m, bag, 0, 0x70).unwrap();
    assert_ne!(e.m.r32(bag + 0x3F), 0);
    answer(&mut e, 0x8_DA1C, &[bag]);
    assert_eq!(e.m.r32(bag + 0x3F), 0, "the children gone");
    assert_eq!(e.m.r32(bag + 0x43), player, "the container kept");
    // 4A748: the quest noted ([199764]) even where its file is missing
    for i in 0..0x10u32 {
        e.m.w8(t + i, 0);
    }
    e.m.w16(t + 4, 0x7FFF);
    answer(&mut e, 0x4_A748, &[t, 0x3E8]);
    assert_eq!(e.m.r32(0x19_9764), t, "the message's quest noted");
    // 4BDB7: a quest file started - its block back with the file's name
    for (i, b) in b"S0000001.QBN\0".iter().enumerate() {
        e.m.w8(t + 0x100 + i as u32, *b);
    }
    let q = answer(&mut e, 0x4_BDB7, &[t + 0x100]);
    assert_ne!(q, 0, "the quest started");
    let name: Vec<u8> = (0..8).map(|i| e.m.r8(q + 6 + i)).collect();
    assert_eq!(&name, b"S0000001");
    // 78566 asked with no arguments: the frame's stack word (0)
    assert_eq!(answer(&mut e, 0x7_8566, &[]), 0);
    // A0ED9: the site noted
    answer(&mut e, 0xA_0ED9, &[0x15D, 0x17_5AD4]);
    assert_eq!(e.m.r32(daggerfall::heap::MC_FILE), 0x17_5AD4);
    assert_eq!(e.m.r32(daggerfall::heap::MC_LINE), 0x15D);
    // the retrace waits come straight back
    answer(&mut e, 0xC_D308, &[]);
    answer(&mut e, 0xC_D31A, &[]);
    for a in [0x3_F181, 0x7_5A75, 0x7_5CFF, 0x7_6952, 0x8_DA1C, 0x4_A748, 0x4_BDB7, 0x7_8566, 0xA_0ED9, 0xC_D308, 0xC_D31A] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// final-2's routes (lastports.rs): the setting page's number box 7CAEB,
/// the list popup 7D62B (the spellmaker's one-argument call filled in), a
/// recipe's ingredients 90572 and the menu's Talk button 769C6.
#[test]
fn final2_routes_run() {
    let Some(mut e) = new_game() else { return };
    let t = 0x1FF_F000;
    // 7CAEB: the number drawn in the box (91h / 9Ch supplied)
    let scr = e.m.r32(daggerfall::screen::SCREEN);
    let before = e.m.mem[scr as usize..scr as usize + 64000].to_vec();
    answer(&mut e, 0x7_CAEB, &[0x40, 0x5E, 0x57, 0x6D, 42]);
    assert_ne!(&e.m.mem[scr as usize..scr as usize + 64000], &before[..], "the number drawn");
    // 7D62B(6ACh): 390D3's colours
    e.m.w8(0x12_AC00, 0);
    answer(&mut e, 0x7_D62B, &[0x6AC]);
    assert_eq!(e.m.r8(0x12_B508), 0x92);
    let set = [e.m.r8(0x19_608F), e.m.r8(0x19_6090), e.m.r8(0x19_6033), e.m.r8(0x19_6034)];
    assert_eq!(set, [0xB, 0xA, 0x65, 0x64]);
    // 90572: recipe 0's name pointer, no ingredients carried
    e.m.w8(t + 0x31, 0);
    e.m.w32(0x1A_A3E4, 0);
    answer(&mut e, 0x9_0572, &[t]);
    assert_eq!(e.m.r32(0x1A_A3E8), 0x18_0B3A + 0x43);
    // 769C6: the menu closed (its picture already freed), then the talk
    // with [1A4C84] begun: its id noted in [195A84]
    e.m.w32(daggerfall::clickscreen::PICTURE, 0x9797_9797);
    e.m.w8(0x19_6274, 5);
    e.m.w8(0x19_6272, 1);
    for i in 0..0x80u32 {
        e.m.w8(t + 0x100 + i, 0);
    }
    e.m.w32(0x1A_4C84, t + 0x100);
    e.m.w32(0x19_5A84, 0xDEAD_BEEF);
    answer(&mut e, 0x7_69C6, &[]);
    assert_eq!((e.m.r8(0x19_6274), e.m.r8(0x19_6272)), (0, 0), "the menu closed");
    assert_ne!(e.m.r32(0x19_5A84), 0xDEAD_BEEF, "756C6 ran");
    for a in [0x7_CAEB, 0x7_CA85, 0x7_D62B, 0x9_0572, 0x7_69C6, 0x7_6952, 0x7_56C6] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// Final 8d's routes, by effect: 2CE9E (a quest symbol's text, the
/// tutorial's messages) and 4BCA6 (the current quest ended, qcom's end
/// action) run for real.
#[test]
fn final8d_routes_run() {
    let Some(mut e) = new_game() else { return };
    let t = 0x1FF_F000;
    // 2CE9E with no current quest: the text "BLANK" (its pointer), not 0
    e.m.w32(0x19_9764, 0);
    let blank = e.m.r32(0x18_467C);
    assert_ne!(blank, 0);
    assert_eq!(answer(&mut e, 0x2_CE9E, &[0x2520, 1, 0]), blank, "the symbol's text");
    // 4BCA6: a started quest ended - its number noted, running cleared
    for (i, b) in b"S0000001.QBN\0".iter().enumerate() {
        e.m.w8(t + i as u32, *b);
    }
    let q = answer(&mut e, 0x4_BDB7, &[t]);
    assert_ne!(q, 0, "the quest started");
    e.m.w32(0x19_9764, q);
    e.m.w32(daggerfall::quests::RUNNING_FLAG, 1);
    e.m.w32(daggerfall::quests::ENDED, 0xFFFF);
    let number = e.m.r16(q) as i16 as i32 as u32;
    answer(&mut e, 0x4_BCA6, &[q]);
    assert_eq!(e.m.r32(daggerfall::quests::ENDED), number, "its number noted");
    assert_eq!(e.m.r32(daggerfall::quests::RUNNING_FLAG), 0, "running cleared");
    for a in [0x2_CE9E, 0x4_BCA6] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// The routes last-4's sweep found unchecked, each answered for real (not
/// the Engine's default): passing's walk handing a record to its two
/// callbacks (8AC9B a drain's drift, 65C38 a disease's day:
/// enginetime.rs's hooks), the quest helpers (enginequest.rs: 4A82A,
/// 33EE7, 30F39, 8824A), the palette and font routines (enginedraw.rs:
/// 12DB50, 12D8BD, 12D851, CD33A), main's palette step 4FF11 and the
/// shut-down's 4F5F3 and 5003D (enginestart.rs).
#[test]
fn last4_routes_run() {
    let Some(mut e) = new_game() else { return };
    // a record object (kind 0Bh, +15h bit 8000h) alone in its list
    let o = 0x3E_E000u32;
    for cb in [0x8_AC9B, 0x6_5C38] {
        e.m.mem[o as usize..o as usize + 0x100].fill(0);
        e.m.w8(o, 0x0B);
        e.m.w16(o + 0x15, 0x8000);
        answer(&mut e, 0x8_A9A3, &[o, cb]);
        assert_eq!(e.defaulted().get(&cb), None, "{cb:x} run by passing's hooks");
    }
    let buf = 0x3E_F000u32;
    let pal = 0x3E_F400u32;
    e.m.mem[buf as usize..buf as usize + 0x800].fill(0);
    for (a, args) in [
        (0x4_A82A, vec![0x3E8, buf]),
        (0x3_0F39, vec![]),
        (0x8_824A, vec![0, 0]),
        (0x3_3EE7, vec![0, 0]),
        (0x12_DB50, vec![0]),
        (0x12_D8BD, vec![pal, 0]),
        (0x12_D851, vec![pal]),
        (0xC_D33A, vec![0, 0, 0]),
        (0x4_FF11, vec![]),
    ] {
        answer(&mut e, a, &args);
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
    for a in [0x4_F5F3, 0x5_003D] {
        let Some(mut q) = new_game() else { return };
        answer(&mut q, a, &[]);
        assert_eq!(q.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// last-1's route: jmem.c's check (6A319) with the checks on and XnGine's
/// flag [18DC24] set runs XnGine's vector check CE8D5 for real - a changed
/// vector found ([CDE2F] its offset) and the kept copy at CDE4F put back
/// over all 256, its box shown (the game ended: [1962AA] clear).
#[test]
fn last1_routes_run() {
    let Some(mut e) = new_game() else { return };
    let (kept, changed) = (0xC_DE4F, 0xC_DE2F);
    for i in 0..0x100u32 {
        e.m.w32(4 * i, 0x1000 + i);
        e.m.w32(kept + 4 * i, 0x1000 + i);
    }
    e.m.w32(changed, 0);
    e.m.w32(0x18_DC24, 1);
    e.m.w8(0x19_62AA, 0);
    // vectors 0, 1 and 8 may differ: nothing found
    for v in [0, 1, 8] {
        e.m.w32(4 * v, 7);
    }
    e.m.w8(0x18_7CAD, 1);
    answer(&mut e, 0x6_A319, &[0x55]);
    assert_eq!(e.m.r32(changed), 0, "the let-differ vectors pass");
    assert_eq!(e.m.r32(0), 7, "nothing put back");
    assert_eq!(e.m.exit_code, None, "no box");
    // vector 21h changed: found, all put back, the box ends the game - and
    // the check with it: the pool's first block, its header broken, is
    // never looked at (its fault would note line 12Ch)
    e.m.w32(4 * 0x21, 0xDEAD);
    e.m.w8(0x18_7CAD, 1);
    let pool = 0x1FF_F000;
    for k in 0..0x100 {
        e.m.w8(pool + k, 0);
    }
    e.m.w32(0x19_5E1C, pool);
    // (the quests' list empty: [195A00] at zeroes, so the walk before the
    // pool's reads no vectors)
    e.m.w32(0x19_5A00, pool + 0x40);
    e.m.w32(0x19_59A8, 0);
    let boxes = e.h.errors.len();
    answer(&mut e, 0x6_A319, &[0x55]);
    assert_eq!(e.m.r32(daggerfall::heap::MC_LINE), 0x118, "the check ended at the box");
    assert_eq!(e.h.errors.len(), boxes + 1, "one box: {:?}", &e.h.errors[boxes..]);
    assert_eq!(e.m.r32(changed), 4 * 0x21, "the changed vector's offset");
    assert_eq!(e.m.r32(4 * 0x21), 0x1021, "the copy put back");
    assert_eq!(e.m.r32(0), 0x1000, "over all 256");
    assert_eq!(e.m.exit_code, Some(10), "the box ended the game");
    assert_eq!(e.defaulted().get(&0xC_E8D5), None, "CE8D5 runs for real");
}

fn c_string(e: &Engine, at: u32) -> Vec<u8> {
    (at..).map(|a| e.m.r8(a)).take_while(|&b| b != 0).take(400).collect()
}

/// last-6's routes: hooks that did nothing. The conversation's answer
/// 1664A (talk::hint) runs for real both by address and as the text
/// expander's %hnt through the Engine's TextHooks - a topic already
/// asked (+4 set) answers TEXT.RSC record 64h, expanded into 190FE4 - and
/// XnGine's pointer moved in the creation screens is drawn (12B2D3:
/// [12AC04/06] the place, [147964] bit 0 shown).
#[test]
fn last6_routes_run() {
    use daggerfall::text::TextHooks;
    let Some(mut e) = new_game() else { return };
    let topic = 0x1FF_F000;
    for i in 0..0x20 {
        e.m.w8(topic + i, 0);
    }
    e.m.w16(topic + 4, 1);
    e.m.w32(daggerfall::talk::TOPIC, topic);
    e.m.w32(daggerfall::talk::ASKING, 2);
    let work = daggerfall::text::WORK;
    e.m.w8(work, 0);
    let mut h = std::mem::take(&mut e.h);
    let want = daggerfall::text::text_record(&mut e.m, &mut h, 0x64, 0, 0).map(|_| ());
    e.h = h;
    assert_eq!(want, Some(()), "record 64h expands");
    let text = c_string(&e, work);
    assert!(!text.is_empty(), "record 64h has text");
    e.m.w8(work, 0);
    assert_eq!(answer(&mut e, 0x1_664A, &[0]), work, "1664A says the answer into 190FE4");
    assert_eq!(c_string(&e, work), text, "the answer's text");
    e.m.w8(work, 0);
    assert_eq!(TextHooks::hint(&mut e.h, &mut e.m, 0), Some(work), "%hnt through the Engine's hooks");
    assert_eq!(c_string(&e, work), text, "%hnt's text");
    assert_eq!(e.defaulted().get(&0x1_664A), None, "1664A runs for real");
    // the questionnaire's pointer: moved and drawn
    let mut q = daggerfall::enginequiz::Quiz::new(&mut e.h, &[]);
    e.m.w16(0x14_7964, 0);
    daggerfall::question::QuestionHooks::show_mouse(&mut q, &mut e.m);
    assert_eq!(e.m.r16(0x14_7964) & 1, 1, "the pointer shown");
    daggerfall::question::QuestionHooks::cursor(&mut q, &mut e.m, 0x55, 0x33);
    assert_eq!((e.m.r16(0x12_AC04), e.m.r16(0x12_AC06)), (0x55, 0x33), "moved there");
    daggerfall::question::QuestionHooks::hide_mouse(&mut q, &mut e.m);
    assert_eq!(e.m.r16(0x14_7964) & 1, 0, "the pointer hidden");
    // and the intro's (moved: hidden and shown there)
    let mut i = daggerfall::enginequiz::Intro {
        h: &mut e.h,
        mouse: Default::default(),
        keys: Default::default(),
        boxes: Default::default(),
        quiz: vec![],
        answers: vec![],
        screens: vec![],
        name: String::new(),
    };
    daggerfall::intro::IntroHooks::cursor(&mut i, &mut e.m, 0x21, 0x12);
    assert_eq!((e.m.r16(0x12_AC04), e.m.r16(0x12_AC06)), (0x21, 0x12), "the intro's pointer moved");
    assert_eq!(e.m.r16(0x14_7964) & 1, 1, "and shown");
    // where the caller stubs it (tests/creation.rs, as gen_creation),
    // nothing
    e.h.stubbed.push(0x12_B2D3);
    let mut q = daggerfall::enginequiz::Quiz::new(&mut e.h, &[]);
    daggerfall::question::QuestionHooks::cursor(&mut q, &mut e.m, 0x40, 0x40);
    assert_eq!((e.m.r16(0x12_AC04), e.m.r16(0x12_AC06)), (0x21, 0x12), "a stubbed pointer stays");
    e.h.stubbed.clear();
    // the fatal box through the Engine's TextHooks: kept as an error
    for (k, b) in b"no text\0".iter().enumerate() {
        e.m.w8(topic + k as u32, *b);
    }
    e.h.errors.clear();
    TextHooks::error(&mut e.h, &mut e.m, topic);
    assert_eq!(e.h.errors, ["fatal: no text"], "the fatal box's text");
    // %sp: the spellmaker's name entry, by address (its box's text)
    assert!(TextHooks::spell_name(&mut e.h, &mut e.m).is_some(), "%sp answered");
}

/// last-5: 24AB1, the click on a background answer, under a feed
/// (biography::click_answer): a click off every box takes nothing, a
/// press on answer 2's box and its release take it (its sound plays
/// through the Engine's sound route). Without a feed the default stands.
#[test]
fn last5_click_answer_runs() {
    let Some(mut e) = new_game() else { return };
    e.m.w16(0x19_0D64, 3);
    let boxes = [[10u16, 10, 30, 30], [40, 40, 60, 60], [100, 100, 120, 120]];
    for (i, b) in boxes.iter().enumerate() {
        let at = 0x17_9F74 + (i as u32 + 1) * 0xC;
        for (k, v) in b.iter().enumerate() {
            e.m.w16(at + 2 * k as u32, *v);
        }
    }
    // up; a click at (200, 150) on no box; one at (110, 105)
    let script = [
        (false, 200, 150),
        (true, 200, 150),
        (false, 200, 150),
        (false, 110, 105),
        (true, 110, 105),
        (false, 110, 105),
    ];
    let frames = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let f = frames.clone();
    e.h.feed = Some(Box::new(move |_| {
        let n = f.get();
        f.set(n + 1);
        assert!(n < 1000, "the click never ended");
        let (left, x, y) = script.get(n).copied().unwrap_or((false, 110, 105));
        Input { left, at: Some((x, y)), ..Input::default() }
    }));
    answer(&mut e, 0x2_4AB1, &[]);
    assert_eq!(e.m.r16(0x19_0D66), 2, "answer 2 taken");
    assert_eq!(frames.get(), 6, "each mouse read a frame");
    assert_eq!(e.defaulted().get(&0x2_4AB1), None, "24AB1 runs for real");
    e.h.feed = None;
    e.m.w16(0x19_0D66, 7);
    answer(&mut e, 0x2_4AB1, &[]);
    assert_eq!(e.m.r16(0x19_0D66), 7, "no feed: the default, nothing taken");
    assert_eq!(e.defaulted().get(&0x2_4AB1), Some(&1), "no feed: by address");
}

/// fin-A: the talk screen's key edge (7D068, input::key_pressed) runs for
/// real: with the "where is" answers up, enter held picks row 0's
/// subject (17348) the first time it is seen down, latching it.
#[test]
fn fina_talk_key_edge_runs() {
    let Some(mut e) = new_game() else { return };
    let keys = daggerfall::input::KEYS;
    let latch = daggerfall::input::LATCH;
    e.m.w8(0x19_66B1, 0); // the category
    e.m.w8(0x19_66AE, 1); // the "where is" page
    e.m.w8(0x19_66B0, 1); // its answers up
    e.m.w32(0x19_65F4, 0);
    e.m.w32(0x19_65B8, 2);
    e.m.w8(0x19_6612, 7);
    e.m.w8(0x19_66B5, 0);
    e.m.w16(0x12_AC06, 0x47);
    e.m.w8(0x12_AC02, 0);
    e.m.w8(keys + 0x1C, 1);
    e.m.w8(latch + 0x1C, 0);
    answer(&mut e, 0x1_7348, &[0]);
    assert_eq!(e.m.r8(0x19_66B5), 7, "enter's edge picks row 0's subject");
    assert_eq!(e.m.r8(0x19_66B0), 0, "the answers put away");
    assert_eq!(e.m.r32(0x19_65E8), 1, "back on row 1");
    assert_eq!(e.m.r8(latch + 0x1C), 1, "the edge latched");
    // held on: no new edge, row 0's answer chosen
    e.m.w8(0x19_66B0, 1);
    e.m.w8(0x19_66B5, 0);
    answer(&mut e, 0x1_7348, &[0]);
    assert_eq!(e.m.r8(0x19_66B5), 0, "a held key is no edge");
    assert_eq!(e.m.r32(0x19_65E8), 7, "row 0's answer chosen");
    assert_eq!(e.defaulted().get(&0x7_D068), None, "7D068 runs for real");
}

/// fin-A: the spell shop's list (6FDBE through engineservices): set up
/// (8CA9A, undrawn, at 1Bh,1Eh 6Fh wide, 83h high) and filled (8CCC8,
/// each spell's name in the order noted at [195C44] + 20000) by
/// picklist.rs, not answered by default.
#[test]
fn fina_spell_list_runs() {
    let Some(mut e) = new_game() else { return };
    let player = e.m.r32(0x19_5AA0);
    let book = 0x3E_E800u32;
    e.m.mem[book as usize..book as usize + 0x80].fill(0);
    e.m.w8(book, 2);
    e.m.w16(book + 0x67, 0x1B);
    e.m.w32(book + 0x37, e.m.r32(player + 0x3F));
    e.m.w32(player + 0x3F, book);
    let list = 0x1A_9AB8u32;
    e.m.mem[list as usize..list as usize + 0x3B].fill(0xEE);
    assert_eq!(answer(&mut e, 0x6_FDBE, &[]), 1, "spells for sale with a spellbook");
    let w = |e: &Engine, at: u32| e.m.r16(list + at);
    assert_eq!(e.m.r8(list), 0, "undrawn");
    assert_eq!((w(&e, 5), w(&e, 7), w(&e, 9), w(&e, 0xB)), (0x1B, 0x1E, 0x6F, 0x83), "the window");
    assert_eq!((w(&e, 0xD), w(&e, 0x23)), (0x90, 0x68), "the list's words");
    assert_eq!((e.m.r8(list + 1), e.m.r8(list + 4)), (0x92, 0x72), "its colours");
    let n = w(&e, 0x25) as u32;
    assert!(n > 0, "spells listed");
    let items = e.m.r32(list + 0x2F);
    let noted = e.m.r32(0x19_5C44);
    for k in 0..n {
        let entry = items + k * 0x2C;
        // the order it came in (sorted lists move entries down)
        let j = e.m.r16(entry + 2) as u32;
        assert!(j < n, "entry {k}'s order");
        let idx = e.m.r8(noted + 20000 + j) as u32;
        let rec = e.m.r32(0x19_5B04) + idx * 0x59;
        let name: Vec<u8> = (0..0x28).map(|i| e.m.r8(rec + 0x2F + i)).take_while(|&b| b != 0).collect();
        let got: Vec<u8> = (0..0x28).map(|i| e.m.r8(entry + 4 + i)).take_while(|&b| b != 0).collect();
        assert_eq!(got, name, "entry {k} is spell {idx:x}");
    }
    for a in [0x8_CA9A, 0x8_CCC8] {
        assert_eq!(e.defaulted().get(&a), None, "{a:x} runs for real");
    }
}

/// How often `a` has been answered by default so far.
fn defaults_of(e: &Engine, a: u32) -> u64 {
    e.defaulted().get(&a).copied().unwrap_or(0)
}

/// fin-C: engine.rs's own routes that no test reached (audit-6's row C,
/// docs/rounds/last-4-routes.txt): each answered by its port, not by
/// default - the pointer moved 12B2D3, the sheet's background's file
/// loaded and shaded 4F3F6 (6CB53, CB552), XnGine's key flush 142790, the
/// ambient loops released 69DAA, the hands' pictures freed 73EDB and a
/// hand drawn 72916, the old map files pruned 28940, the spellbook's and
/// the options' openings 417C8 / 4330A and the options' buttons, the
/// conversation's end, list click and ask, the item maker's close 561D8,
/// the magic-item list's 5D97C, a book's page picture 5A1C8 and its jump
/// 5A3BC, the pick popup's frame 75101.
#[test]
fn fin_c_routes_run() {
    let runs = |e: &mut Engine, a: u32, args: &[u32]| {
        let before = defaults_of(e, a);
        answer(e, a, args);
        assert_eq!(defaults_of(e, a), before, "{a:x} runs for real");
    };
    // 561D8: the item maker opened (55E35, kind 1) and closed: mode 0
    let Some(mut e) = new_game() else { return };
    assert_eq!(answer(&mut e, 0x5_5E35, &[1]), 1, "the item maker up");
    runs(&mut e, 0x5_61D8, &[]);
    assert_eq!(e.m.r8(0x19_6274), 0, "the item maker down");
    // a book's page picture "books\name" (the page's count stepped) and
    // the jump's prompt (the frame to take the page: [190D68] 4)
    let Some(mut e) = new_game() else { return };
    let name = 0x1FF_F000;
    for (i, b) in b"pic.img\0".iter().enumerate() {
        e.m.w8(name + i as u32, *b);
    }
    let count = e.m.r16(0x19_9D5E);
    runs(&mut e, 0x5_A1C8, &[name]);
    assert_eq!(e.m.r16(0x19_9D5E), count.wrapping_add(1), "the page's pictures counted");
    e.m.w16(0x19_0D68, 0);
    runs(&mut e, 0x5_A3BC, &[]);
    assert_eq!(e.m.r16(0x19_0D68), 4, "the jump's field up");
    let Some(mut e) = new_game() else { return };
    // 4F3F6: its picture loaded and shaded by its own calls, not by
    // address
    let (load, shade) = (defaults_of(&e, 0x6_CB53), defaults_of(&e, 0xC_B552));
    answer(&mut e, 0x4_F3F6, &[]);
    assert_eq!(defaults_of(&e, 0x6_CB53), load, "4F3F6's file loaded for real");
    assert_eq!(defaults_of(&e, 0xC_B552), shade, "4F3F6's shading for real");
    for (a, args) in [
        (0x12_B2D3, vec![0x40, 0x30]),
        (0x14_2790, vec![]),
        (0x6_9DAA, vec![]),
        (0x7_2916, vec![0, 0]),
        (0x7_3EDB, vec![]),
        (0x2_8940, vec![]),
        (0x4_17C8, vec![0]),
        (0x4_330A, vec![0]),
        (0x4_374C, vec![0, 0]),
        (0x4_3783, vec![0, 0]),
        (0x4_37B7, vec![0, 0]),
        (0x4_37F1, vec![0, 0]),
        (0x4_3818, vec![0, 0]),
        (0x4_384D, vec![0, 0]),
        (0x4_38DF, vec![0, 0]),
        (0x4_3958, vec![0, 0]),
        (0x4_3978, vec![0, 0]),
        (0x1_5F4E, vec![]),
        (0x1_7348, vec![0]),
        (0x1_625D, vec![]),
        (0x5_D97C, vec![]),
        (0x7_5101, vec![]),
    ] {
        runs(&mut e, a, &args);
    }
}

/// fin-C: click.c's screens by address each run as their own screen -
/// with the screen up and escape down a frame closes it, its picture
/// freed at its own line of click.c (75968 repair 37Bh, 75BF2 the
/// daedra's 3BDh, 76826 the menu 55Ch), and the closes 75A75 / 75CFF
/// likewise.
#[test]
fn fin_c_click_screens_are_their_own() {
    let Some(mut e) = new_game() else { return };
    let title = 0x1FF_F000;
    e.m.w8(title, 0);
    for (a, id, line) in [
        (0x7_5968, 0x1A, 0x37B),
        (0x7_5BF2, 0x1B, 0x3BD),
        (0x7_6826, 0x1C, 0x55C),
        (0x7_5A75, 0x1A, 0x37B),
        (0x7_5CFF, 0x1B, 0x3BD),
    ] {
        e.m.w8(0x19_6274, id);
        e.m.w8(0x19_6272, 1);
        e.m.w8(0x12_AC00, 0);
        e.m.w8(0x14_2309, 1);
        e.m.w32(daggerfall::clickscreen::TITLE, title);
        let pic = daggerfall::heap::alloc(&mut e.m, 0x40, 0, 0);
        for k in 0..0x10 {
            e.m.w8(pic + k, 0);
        }
        e.m.w32(daggerfall::clickscreen::PICTURE, pic);
        e.m.w32(daggerfall::heap::MC_LINE, 0);
        answer(&mut e, a, &[]);
        assert!(!e.m.stopped(), "{a:x}");
        assert_eq!(e.m.r32(daggerfall::clickscreen::PICTURE), 0x9797_9797, "{a:x}: the picture freed");
        assert_eq!(e.m.r32(daggerfall::heap::MC_LINE), line, "{a:x}: its own close");
        assert_eq!(e.m.r8(0x19_6274), 0, "{a:x}: the screen down");
    }
}

/// fin-C: the options' sub-screens 43CD6 (controls), 43F9C (details) and
/// 445B5 (joystick) run for real under a feed: each loads its pictures
/// and takes a frame's input (the run stopped at its first arrow 8059B, or where its drawing
/// faults).
#[test]
fn fin_c_option_screens_run_under_a_feed() {
    for a in [0x4_3CD6, 0x4_3F9C, 0x4_45B5] {
        let Some(mut e) = new_game() else { return };
        let frames = std::rc::Rc::new(std::cell::Cell::new(0u32));
        let f = frames.clone();
        e.h.feed = Some(Box::new(move |_| {
            f.set(f.get() + 1);
            assert!(f.get() < 100, "the screen never stopped");
            Input::default()
        }));
        e.h.stop_at = Some(0x8_059B);
        answer(&mut e, a, &[]);
        assert!(frames.get() > 0, "{a:x}: a frame's input taken");
        assert_eq!(defaults_of(&e, a), 0, "{a:x} runs for real");
        assert_eq!(defaults_of(&e, 0x6_CB53), 0, "{a:x}: its pictures loaded for real");
    }
}

/// fin-C: intro.c's movies by address under a feed - the intro 3A325 and
/// the new game's 3AF3F - played for real, each skipped by a click
/// (without the CD's ARENA2 the test skips, as engine_vid's).
#[test]
fn fin_c_movies_play_by_address() {
    let Some(img) = common::image() else { return };
    let exe = daggerfall::exe::Image::path();
    let cd = exe.parent().and_then(|p| p.parent()).and_then(|r| std::fs::read_dir(r).ok()).is_some_and(|d| {
        d.flatten().any(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case("ARENA2") && e.path().is_dir())
    });
    if !cd {
        eprintln!("skipping: no ARENA2 (the CD's movies)");
        return;
    }
    for a in [0x3_A325, 0x3_AF3F] {
        let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
        let frames = std::rc::Rc::new(std::cell::Cell::new(0u32));
        let f = frames.clone();
        e.h.feed = Some(Box::new(move |_| {
            f.set(f.get() + 1);
            assert!(f.get() < 2000, "the movie never ended");
            Input { left: f.get() % 8 == 4, ..Input::default() }
        }));
        answer(&mut e, a, &[]);
        assert!(frames.get() > 0, "{a:x}: its frames fed");
        assert_eq!(defaults_of(&e, a), 0, "{a:x} runs for real");
        assert_eq!(e.m.r8(daggerfall::vid::DONE), 1, "{a:x}: the movie closed");
    }
}

/// fin2-c (audit-7's R-c): a key held from one turn into the next stays
/// XnGine's last key [142307]. The keyboard handler notes a code only as
/// it changes, over the 80h-byte scan table: a turn with no change keeps
/// it (a loop wider than 80h would read the shift bits and the tables'
/// pointer after the table as keys let go, clearing it).
#[test]
fn fin2c_a_held_key_stays_the_last_key() {
    let Some(mut e) = new_game() else { return };
    let held = Input { keys: vec![0x58], ..Input::default() };
    e.turn(&held).expect("F12 pressed");
    assert_eq!(e.m.r8(0x14_2307), 0x58, "the key pressed is the last key");
    e.turn(&held).expect("F12 held");
    assert_eq!(e.m.r8(0x14_2307), 0x58, "held, it stays the last key");
    e.turn(&Input::default()).expect("F12 let go");
    assert_eq!(e.m.r8(0x14_2307), 0, "let go: none");
}

/// fin2-c: sound.c's shut-down 68B1B with sound on runs for real
/// (soundinit::stop): sosez's shut-down frees the melodic and drum banks
/// (9797_9797h where each pointer was).
#[test]
fn fin2c_the_sound_shut_down_runs_with_sound_on() {
    let Some(img) = common::image() else { return };
    let opts = Options { sound: true, ..Options::default() };
    let mut e = Engine::new_game(&img, &opts).expect("new game");
    assert_eq!(e.m.r8(0x1A_3F5D), 1, "sound on");
    for bank in [0x18_DD48u32, 0x18_DD44] {
        let b = e.m.r32(bank);
        assert!(b != 0 && b != 0x9797_9797, "{bank:x}: the bank loaded");
    }
    answer(&mut e, 0x6_8B1B, &[]);
    for bank in [0x18_DD48u32, 0x18_DD44] {
        assert_eq!(e.m.r32(bank), 0x9797_9797, "{bank:x}: the bank freed");
    }
    assert_eq!(defaults_of(&e, 0x6_8B1B), 0, "68B1B runs for real");
}

/// fin2-c: a werebeast's change of shape cast from the spellbook (spell
/// effect 5Ch, the book's 67027 through engine.rs's `Screens`) turns the
/// player into the beast and redraws the paper doll (58E15: the port
/// takes the pending bit 8 of [1940D8] the change set). enginecast.rs's
/// own `paper_doll` is never reached: `Casting` reaches 67027 only
/// wrapped (damage.rs's `Eff`), see docs/rounds/fin2-c.md.
#[test]
fn fin2c_a_change_of_shape_redraws_the_paper_doll() {
    let Some(mut e) = new_game() else { return };
    let m = &mut e.m;
    let player = m.r32(0x19_5AA0);
    let book = daggerfall::object::create_child(m, player, 0, 0x6B).expect("the book");
    m.w8(book, 2);
    m.w16(book + 0x67, 0x1B);
    m.w16(book + 0x69, 0);
    let spell = daggerfall::object::create_child(m, book, 0, 0x59).expect("the spell");
    m.w8(spell, 9);
    let list = m.r32(0x19_5B04);
    let rec = (0..0x40).map(|i| list + i * 0x59).find(|&r| m.r8(r + 0x2F) != 0).expect("a spell");
    for i in 0..0x59 {
        m.w8(spell + 0x47 + i, m.r8(rec + i));
    }
    m.w8(spell + 0x47 + 0x49, 0x5C);
    m.w8(spell + 0x47 + 7, 0);
    // the lycanthropy (a disease object 0Bh, werewolf 65h) on the player
    let ly = daggerfall::object::create_child(m, player, 0, 0x59).expect("the lycanthropy");
    m.w8(ly, 0xB);
    m.w8(ly + 0x47, 0x65);
    let b = m.r32(0x19_5BE0);
    m.w16(b + 0x8D, 200);
    m.w8(b + 0x43, 0);
    m.w32(b + 0x201, m.r32(0x19_5BF4).wrapping_sub(0x1000));
    let f = e.m.r8(0x19_40D8);
    e.m.w8(0x19_40D8, f & !8);
    let press = e.input_for(&[0x1C]);
    e.turn(&press).expect("the book opens");
    e.turn(&Input { keys: vec![0x1C], ..Input::default() }).expect("Enter on the spell");
    e.turn(&Input::default()).expect("a turn after");
    let b = e.m.r32(0x19_5BE0);
    assert_eq!(e.m.r8(b + 0x43), 9, "the werewolf");
    assert_eq!(e.m.r8(0x19_40D8) & 8, 0, "the paper doll redrawn (its pending bit taken)");
}

/// fin2-c (routing-2's 6B376 `while`, argued only for 12B136's stub):
/// opened forced under a feed with the button held, the bank waits on the
/// mouse until the front end lets it go - each read a frame fed.
#[test]
fn fin2c_the_bank_waits_for_the_button_let_go() {
    let Some(mut e) = new_game() else { return };
    let frames = std::rc::Rc::new(std::cell::Cell::new(0u32));
    let f = frames.clone();
    e.h.feed = Some(Box::new(move |_| {
        f.set(f.get() + 1);
        assert!(f.get() < 50, "the wait never ended");
        Input { left: f.get() < 3, ..Input::default() }
    }));
    e.m.w8(0x12_AC00, 1);
    assert_eq!(answer(&mut e, 0x6_B376, &[1]), 1, "the bank is up");
    assert!(frames.get() >= 3, "a read a frame until the button is let go ({})", frames.get());
    assert_eq!(e.m.r8(0x12_AC00), 0, "let go");
}

/// A spell object cast by the player with the effects `types` (FFh none;
/// its kind C8h, so each is applied rather than stacked; the chances
/// 100).
fn fin2c_spell(e: &mut Engine, types: [u8; 3]) -> u32 {
    let m = &mut e.m;
    let player = m.r32(0x19_5AA0);
    let spell = daggerfall::object::create_child(m, player, 0, 0x59).expect("the spell");
    m.w8(spell, 9);
    let rec = spell + 0x47;
    for i in 0..0x59 {
        m.w8(rec + i, 0);
    }
    for (i, &t) in types.iter().enumerate() {
        m.w8(rec + 2 * i as u32, t);
        // the chance's base (5BA28 writes +56h from it)
        m.w8(rec + 3 * i as u32 + 0x17, 100);
    }
    m.w8(rec + 0x48, 0xC8);
    m.w32(spell + 0x2F, player);
    spell
}

/// fin2-c (casting.md's unapplied 7CBA1 lines): the cast's messages go to
/// the message line through enginecast.rs's two hooks - SpellHooks's (a
/// flag effect's note on the player, 0Dh's text at [184628]) and
/// DamageHooks's (a creature killed by the death effect 5: its "dies"
/// line from 1903A4).
#[test]
fn fin2c_a_casts_messages_reach_the_message_line() {
    let Some(mut e) = new_game() else { return };
    let player = e.m.r32(0x19_5AA0);
    let spell = fin2c_spell(&mut e, [0xD, 0xFF, 0xFF]);
    let want = c_string(&e, e.m.r32(0x18_4628));
    let n = e.h.messages.len();
    answer(&mut e, 0x5_ABE6, &[spell, player, 1]);
    assert_eq!(e.h.messages.get(n).map(|s| s.as_bytes().to_vec()), Some(want), "the flag's note");
    let creature = daggerfall::object::create_child(&mut e.m, player, 0, 0x300).expect("a creature");
    e.m.w8(creature, 1);
    e.m.w8(creature + 0x47 + 0x43, 0x2B);
    let spell = fin2c_spell(&mut e, [5, 0xFF, 0xFF]);
    let n = e.h.messages.len();
    answer(&mut e, 0x5_ABE6, &[spell, creature, 1]);
    assert_eq!(e.m.r8(creature), 0x2C, "the creature is a corpse");
    assert_eq!(e.h.messages.get(n).map(|s| s.as_bytes().to_vec()), Some(c_string(&e, 0x19_03A4)), "its death's line");
    assert_eq!(defaults_of(&e, 0x5_ABE6), 0, "5ABE6 runs for real");
}

/// audit-8: 3FDD2 (guards::wander) takes the distance it is passed. A
/// person near the camera (under C0h) with no creatures about, the game
/// calm and fewer than three already standing, stands still: one more
/// standing ([1996EC]), its look's low 7 bits 5. At C0h it walks instead.
/// The turn blocks never meet the stand-still terms (wholeframe-11).
#[test]
fn audit8_a_near_person_stands_still() {
    let Some(mut e) = new_game() else { return };
    let m = &mut e.m;
    let world = m.r32(0x19_5AC4);
    let p = daggerfall::object::create_child(m, world, 0, 0x40).expect("a person");
    m.w8(p, 8);
    m.w16(p + 0x19, 0);
    m.w16(p + 0x1B, 0x1234);
    m.w32(0x19_5B14, 0);
    m.w8(0x19_40D6, m.r8(0x19_40D6) & !0x40);
    m.w8(0x19_628E, 0);
    m.w32(0x19_96EC, 0);
    assert!(m.r8(m.r32(0x19_5BE0) + 0x43) < 9, "the player's kind allows it");
    assert_eq!(answer(&mut e, 0x3_FDD2, &[p, 0xBF]), 1, "stands still");
    assert_eq!(e.m.r32(0x19_96EC), 1, "one more standing");
    assert_eq!(e.m.r16(p + 0x1B), 0x1205, "its look's low 7 bits 5");
    assert_eq!(defaults_of(&e, 0x3_FDD2), 0, "3FDD2 runs for real");
}
