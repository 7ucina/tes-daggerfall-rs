//! tamriel.c: time passing. 4AC01 advances the clock ([195BF4], minutes)
//! and runs what each day crossed and each minute passed owes the world:
//! weather, disease and spell ticks, fatigue, store and quest schedules,
//! guard spawns in hostile regions, curses coming due.
//!
//! The routines it calls that live elsewhere go through one hook,
//! `TimeHooks::call(addr, args)`, recorded by the tests; the ported ones
//! without hooks of their own (4B0C3 split_clock, 3522C roll_weather, the
//! dice, the climate's terrain kind 1FFF1 and a blessing ending 70A8E)
//! run for real, as do the world's update 19676 (its rumours too), the werebeast's
//! schedule 6770E/67550 and the guards 40C87, their own callees going
//! through the same hook. The curse coming due (676A4, ported in
//! disease.rs) stays a hook here: its curses pass time (4AC01) again.
//!
//! Globals: [18DBFC] a progress stage the original keeps for its crash
//! report (written as it goes, compared); [195D7C] negative = the player
//! died (stops the ticking); [1962A4] nonzero = no player ticks (the
//! player object is not in the world); [1962A5] enables 4BAE2; [196280]
//! daylight (06:01..17:59); [196290] cleared, [196298] set on the way
//! through; [190504] the [195B14] other ticked creatures (96969696h =
//! freed slot); [195AA8] the creature being ticked.

use crate::archive::ArchiveHooks;
use crate::calendar::{CLOCK, roll_weather, split_clock};
use crate::character::add_skill_uses;
use crate::creature::CreatureHooks;
use crate::disease::{ScheduleHooks, cure_quests, moon};
use crate::guards::{GuardHooks, send};
use crate::itemgen::ItemHooks;
use crate::machine::Machine;
use crate::monster::MonsterHooks;
use crate::politics::{reputations_fade, rulers_standing};
use crate::faction::FactionHooks;
use crate::random::range;
use crate::rumour;
use crate::text::TextHooks;
use crate::world::{self, WorldHooks};

const STAGE: u32 = 0x18_DBFC;
pub const DEATH: u32 = 0x19_5D7C;
const PLAYER_OBJ: u32 = 0x19_5AA0;
const TICKED: u32 = 0x19_5AA8;
const NO_PLAYER: u32 = 0x19_62A4;
const CREATURES: u32 = 0x19_0504;
const CREATURE_COUNT: u32 = 0x19_5B14;
/// The region index and the region records (50h bytes: +1 flags, bit 0
/// banished; +2 legal reputation word).
const REGION: u32 = 0x19_6268;
const REGIONS: u32 = 0x18_F08C;
/// Nonzero while the court is in session (the guards don't come).
const MODE: u32 = 0x19_6274;

pub trait TimeHooks {
    /// A routine outside tamriel.c, called with `args` (EAX, EDX, ...).
    /// Returns its EAX where the caller uses it.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// Whether the world update's rumours (1CF3E, 1D113, 1D176, 1D8AD)
    /// are written for real (rumour.rs, RUMOR.DAT): yes, unless the
    /// session has no game files (then they go to `call`, as stubs).
    fn real_rumours(&self) -> bool {
        true
    }
}

/// The world's update (19676): its rumours are written for real (rumour.rs:
/// 1CF3E, 1D113, 1D176, 1D8AD), their text expander's unported callees
/// through the time hooks. A rumour that faults (None) is noted in `.1`
/// (the hooks return nothing) and time passing stops after the update.
struct World<'a, H>(&'a mut H, bool);

impl<H: TimeHooks> TextHooks for World<'_, H> {
    fn hint(&mut self, m: &mut Machine, alt: u32) -> Option<u32> {
        Some(self.0.call(m, 0x1_664A, &[alt]))
    }
    fn spell_name(&mut self, m: &mut Machine) -> Option<u32> {
        Some(self.0.call(m, 0x3_7856, &[]))
    }
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32> {
        Some(self.0.call(m, 0x2_CE9E, &[name, kind, other]))
    }
    fn building_npc(&mut self, m: &mut Machine, building: u32) -> u32 {
        crate::quest::building_keeper(m, building)
    }
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.call(m, 0x5_0069, &[msg]);
    }
}

impl<H: TimeHooks> FactionHooks for World<'_, H> {
    fn rumour(&mut self, m: &mut Machine, a: u32, b: u32, amount: u32, kind: u32, text: u32) -> Option<()> {
        if !self.0.real_rumours() {
            self.0.call(m, 0x1_CF3E, &[a, b, amount, kind, text]);
            return Some(());
        }
        let r = m.guard(|m| rumour::write(m, self, a, b, amount, kind, text)).flatten();
        if r.is_none() {
            self.1 = true;
        }
        r
    }
}

impl<H: TimeHooks> WorldHooks for World<'_, H> {
    fn rumours_compact(&mut self, m: &mut Machine) {
        if !self.0.real_rumours() {
            self.0.call(m, 0x1_D8AD, &[]);
        } else if !self.1 && rumour::compact(m, self).is_none() {
            self.1 = true;
        }
    }
    fn rumours_open(&mut self, m: &mut Machine) {
        if !self.0.real_rumours() {
            self.0.call(m, 0x1_D113, &[]);
        } else if !self.1 && rumour::open(m).is_none() {
            self.1 = true;
        }
    }
    fn rumours_close(&mut self, m: &mut Machine) {
        if !self.0.real_rumours() {
            self.0.call(m, 0x1_D176, &[]);
        } else if !self.1 {
            rumour::close(m);
        }
    }
}

/// 19676 with `kind`, the rumours written for real; None where one faults.
fn update_world(m: &mut Machine, h: &mut impl TimeHooks, kind: u32) -> Option<()> {
    let mut w = World(h, false);
    world::update(m, &mut w, kind)?;
    (!w.1).then_some(())
}

/// The werebeast's schedule (disease.c) and the guards (40C87) reach
/// their callees through the time hooks.
struct Callees<'a, H>(&'a mut H);

impl<H: TimeHooks> ScheduleHooks for Callees<'_, H> {
    fn message(&mut self, m: &mut Machine, text: u32) {
        self.0.call(m, 0x7_CBA1, &[text]);
    }
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32) {
        self.0.call(m, 0x3_EC2A, &[text, flag]);
    }
    fn paper_doll(&mut self, m: &mut Machine) {
        self.0.call(m, 0x5_8E15, &[0, 0]);
    }
    fn hands(&mut self, m: &mut Machine) {
        self.0.call(m, 0x7_28D2, &[]);
    }
    fn pick_quest(&mut self, m: &mut Machine, letters: [u8; 4], level: u8) -> Option<u32> {
        let [a, b, c, d] = letters.map(u32::from);
        Some(self.0.call(m, 0x4_C274, &[a, b, c, d, level as u32]))
    }
}

impl<H: TimeHooks> ItemHooks for Callees<'_, H> {
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.0.call(m, 0x6_0430, &[item, arg]);
    }
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.0.call(m, 0x6_077F, &[item, arg]);
    }
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        self.0.call(m, 0x5_F75B, &[item, kind]);
    }
}

impl<H: TimeHooks> MonsterHooks for Callees<'_, H> {
    fn outfitted(&mut self, m: &mut Machine, creature: u32) {
        self.0.call(m, 0x4_D195, &[creature]);
    }
}

impl<H: TimeHooks> ArchiveHooks for Callees<'_, H> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.call(m, 0x5_0069, &[msg]);
    }
}

impl<H: TimeHooks> CreatureHooks for Callees<'_, H> {
    fn texture(&mut self, m: &mut Machine, id: u32) -> u32 {
        self.0.call(m, 0x13_5D00, &[id, 5, 0])
    }
    fn texture_wait(&mut self, m: &mut Machine) {
        self.0.call(m, 0x13_5E39, &[]);
    }
    fn extra_pictures(&mut self, m: &mut Machine, id: u32) {
        self.0.call(m, 0xC_DC99, &[id]);
    }
    fn animation(&mut self, m: &mut Machine, creature: u32) {
        self.0.call(m, 0x6_2700, &[creature, 0, 0x30]);
    }
    fn treasure_extra(&mut self, m: &mut Machine, creature: u32) {
        self.0.call(m, 0x6_14FB, &[creature]);
    }
    fn place(&mut self, m: &mut Machine, creature: u32) -> u32 {
        self.0.call(m, 0x7_7960, &[creature, 0x60, 0x12C])
    }
}

impl<H: TimeHooks> GuardHooks for Callees<'_, H> {
    fn heading(&mut self, m: &mut Machine, x0: u32, z0: u32, x1: u32, z1: u32) -> u32 {
        self.0.call(m, 0xC_808D, &[x0, z0, x1, z1])
    }
    fn place_guard(&mut self, m: &mut Machine, guard: u32) -> u32 {
        self.0.call(m, 0x7_7960, &[guard, 0x200, 0x800])
    }
    fn dress(&mut self, m: &mut Machine, person: u32) {
        self.0.call(m, 0x4_10D7, &[person]);
    }
    fn polar(&mut self, m: &mut Machine, angle: u32, radius: u32, x: u32, z: u32) {
        self.0.call(m, 0xC_E6E2, &[angle, radius, x, z]);
    }
    fn ground(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        self.0.call(m, 0x14_B45B, &[x, z])
    }
    fn free_spot(&mut self, m: &mut Machine, person: u32, x: u32, z: u32) -> u32 {
        self.0.call(m, 0x4_083A, &[person, x, z])
    }
}

fn died(m: &Machine) -> bool {
    (m.r32(DEATH) as i32) < 0
}

/// 8A9A3 on the player's first child with `callback` (a walk over the
/// disease objects).
fn walk(m: &mut Machine, h: &mut impl TimeHooks, first: u32, callback: u32) {
    h.call(m, 0x8_A9A3, &[first, callback]);
}

/// 4AC01: `minutes` pass (more than 200000 at once counts as one).
pub fn pass_time(m: &mut Machine, h: &mut impl TimeHooks, minutes: u32) -> Option<()> {
    let n = if minutes > 200_000 { 1 } else { minutes };
    let old = m.r32(CLOCK);
    m.w8(0x19_6290, 0);
    let old_day = old / 1440;
    let clock = old.wrapping_add(n);
    m.w32(CLOCK, clock);
    if m.fix(&crate::fixes::LOAN_COLLECTORS) {
        crate::passing::loans_due(m, old, clock);
    }
    let md = (clock % 1440) as i32;
    m.w8(0x19_6280, (md > 0x168 && md < 0x438) as u8);
    let days = (clock / 1440).wrapping_sub(old_day) as i32;
    m.w32(STAGE, 0x7D0);
    for _ in 0..days.max(0) {
        if m.r8(NO_PLAYER) == 0 {
            let first = m.r32(m.r32(PLAYER_OBJ) + 0x3F);
            walk(m, h, first, 0x8_AA11);
        }
        m.w32(STAGE, 0x7D1);
        if died(m) {
            return Some(());
        }
        m.w32(STAGE, 0x7D2);
        let region = crate::map::climate_kind(m);
        roll_weather(m, region);
        m.w32(STAGE, 0x7D3);
        h.call(m, 0x2_78E4, &[]);
    }
    m.w32(STAGE, 0x7D4);
    if days != 0 {
        h.call(m, 0x2_8940, &[]);
    }
    split_clock(m);
    if died(m) {
        return Some(());
    }
    m.w32(STAGE, 0x7D5);
    let mut count = 0u32;
    for i in 0..n {
        count = count.wrapping_add(1);
        if m.r32(0x1A_A698) != 0 && count & 0x3FF == 0 {
            h.call(m, 0x9_D986, &[n - i]);
        }
        m.w32(STAGE, 0x7D6);
        let t = old.wrapping_add(i) as i32;
        let mut r = t % 0x2760;
        if r == 0 {
            update_world(m, h, 1)?;
            r = t % 0xD5C0;
            if r == 0 {
                m.w32(STAGE, 0x7D8);
                update_world(m, h, 2)?;
                m.w32(STAGE, 0x7D9);
                cure_quests(m, &mut Callees(h), 0)?;
                m.w32(STAGE, 0x7DA);
            }
        }
        if t % 1440 == 0 {
            // 4B7E3 (passed 2 on a 38-day boundary, else 0: never read)
            let _ = r;
            rulers_standing(m)?;
        }
        if t % 0x2_7600 == 0 {
            // 4B66E (EAX still holds the division's quotient: never read)
            reputations_fade(m);
        }
        if t % 0x1_D880 == 0 {
            cure_quests(m, &mut Callees(h), 1)?;
        }
        m.w32(STAGE, 0x7DD);
        if m.r8(NO_PLAYER) == 0 {
            m.w32(STAGE, 0x7E1);
            let player = m.r32(PLAYER_OBJ);
            h.call(m, 0x5_A72F, &[player]);
            walk(m, h, player, 0x8_AC9B);
            let player = m.r32(PLAYER_OBJ);
            m.w32(TICKED, player);
            let first = m.r32(player + 0x3F);
            walk(m, h, first, 0x6_5C38);
            h.call(m, 0x7_2360, &[]);
            m.w32(STAGE, 0x7E2);
        }
        m.w32(STAGE, 0x7E3);
        h.call(m, 0x3_4F3F, &[]);
        m.w32(STAGE, 0x7E4);
        h.call(m, 0x4_B9A1, &[]);
        if m.r8(0x19_62A5) != 0 {
            h.call(m, 0x4_BAE2, &[]);
        }
        m.w32(STAGE, 0x7E6);
        h.call(m, 0x4_BA0F, &[]);
        if died(m) {
            return Some(());
        }
        let mut j: i32 = 0;
        while j < m.r32(CREATURE_COUNT) as i32 {
            let c = m.r32(CREATURES.wrapping_add(4 * j as u32));
            if c != 0x9696_9696 {
                h.call(m, 0x5_A72F, &[c]);
                m.w32(TICKED, c);
                let first = m.r32(c.wrapping_add(0x3F));
                walk(m, h, first, 0x6_5C38);
            }
            j += 1;
        }
        if died(m) {
            return Some(());
        }
    }
    m.w32(STAGE, 0x7EA);
    m.guard(crate::guildsvc::blessing_ends)??;
    m.w32(STAGE, 0x7EB);
    for i in 0..n {
        let t = m.r32(CLOCK).wrapping_sub(n).wrapping_add(i).wrapping_add(1);
        h.call(m, 0x2_6565, &[t, 0]);
    }
    // the guards come for the wanted in this region
    let region = m.r8(REGION) as u32 * 0x50;
    if (m.r16(REGIONS + 2 + region) as i16) < -10 && range(m, 1, 100)? < 5 && m.r8(MODE) == 0 {
        m.w8(0x19_627E, 7);
        send(m, &mut Callees(h), 0)?;
    }
    if m.r8(REGIONS + 1 + region) & 1 != 0 && range(m, 1, 100)? < 10 && m.r8(MODE) == 0 {
        m.w8(0x19_627E, 7);
        send(m, &mut Callees(h), 0)?;
    }
    m.w32(STAGE, 0x7EC);
    moon(m, &mut Callees(h))?;
    m.w32(STAGE, 0x7ED);
    if m.r8(NO_PLAYER) == 0 {
        h.call(m, 0x6_76A4, &[]);
    }
    h.call(m, 0x8_B3EA, &[]);
    m.w8(0x19_6298, 1);
    m.w32(STAGE, 0x7EE);
    Some(())
}

/// 4AB2F: `minutes` pass (4AC01).
pub fn pass_minutes(m: &mut Machine, h: &mut impl TimeHooks, minutes: u32) -> Option<()> {
    pass_time(m, h, minutes)
}

/// BIOS timer ticks (18.2 a second) at 46Ch.
const BIOS_TICKS: u32 = 0x46C;
/// The tick count game time was last brought up to.
const LAST_TICK: u32 = 0x19_5C40;

/// 4AB52: real time drives the clock: a game minute per 90 timer ticks
/// (about five seconds) while the game runs; paused (or with 187CA8 off)
/// it only resyncs. A running player (1940D9 bit 10h, not riding or
/// levitating: player +40h bits 600h) also gets a use of skill 15h
/// (running) - every call, minutes or not.
pub fn real_time(m: &mut Machine, h: &mut impl TimeHooks) -> Option<()> {
    if m.r8(0x19_40D8) & 0x40 != 0 || m.r8(0x18_7CA8) == 0 {
        let now = m.r32(BIOS_TICKS);
        m.w32(LAST_TICK, now);
        return Some(());
    }
    let q = m.r32(BIOS_TICKS).wrapping_sub(m.r32(LAST_TICK)) / 90;
    m.w32(LAST_TICK, m.r32(LAST_TICK).wrapping_add(q.wrapping_mul(90)));
    if m.r8(0x19_40D9) & 0x10 != 0 {
        let player = m.r32(0x19_5BE0);
        if m.r16(player + 0x40) & 0x600 == 0 {
            add_skill_uses(m, 0x15, 1);
        }
    }
    if q != 0 {
        pass_time(m, h, q)?;
    }
    Some(())
}
