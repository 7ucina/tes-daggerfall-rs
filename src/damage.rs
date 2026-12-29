//! damage.c: what a landed blow does besides hit points.
//!
//! Entity records (the "+47h" block the C code indexes from):
//!   8A   byte  career (monster kind, DFU's MonsterCareers numbering)
//!   E2   word  fatigue (64 per point)
//! The infection state lives in the record [195BE0] points at (the player):
//!   40   byte  flags; 10h = infection pending
//!   43   byte  must be < 8 to be infected
//!   6C   word  0 vampirism, 1 werewolf, 2 wereboar
//!   81   byte  1 = already infected
//!   1F3  dword game time the infection takes hold (now + 10E0h)

use crate::machine::Machine;
use crate::politics::region_faction;
use crate::random::{rand, range};

pub const PLAYER: u32 = 0x19_5BE0;
pub const GAME_TIME: u32 = 0x19_5BF4;

/// Disease tables the bites pass to 65937.
pub const DISEASE_RAT: u32 = 0x17_A158;
pub const DISEASE_BAT: u32 = 0x17_A148;
pub const DISEASE_ZOMBIE: u32 = 0x17_A14C;
/// Paralysis, the spell effect spiders and scorpions add.
pub const PARALYSIS: u32 = 0x42;

/// Routines outside damage.c that a hit reaches.
pub trait HitHooks {
    /// 65937 (disease.c): catch the disease from `table`.
    fn disease(&mut self, m: &mut Machine, target: u32, table: u32);
    /// 5B772 (runspell.c): is the effect already on the target?
    fn has_effect(&mut self, m: &mut Machine, target: u32, effect: u32) -> u32;
    /// 5AAE4 (runspell.c): attacker puts the effect on the target.
    fn add_effect(&mut self, m: &mut Machine, attacker: u32, target: u32, effect: u32);
    /// 2F369: fatigue ran out: `black_out` below by default (the screen
    /// cleared, two weeks of time passing, the clock waited on), its
    /// callees through `hit_time` and `hit_screen`; an implementor without
    /// those keeps its own stand-in. (2F369 takes the target but doesn't
    /// read it.) A fault inside stays latched for the caller's guard.
    fn black_out(&mut self, m: &mut Machine, target: u32)
    where
        Self: Sized,
    {
        let _ = target;
        let _ = black_out(m, &mut HitCalls(self));
    }
    /// The real black-out's time passing callees (TimeHooks::call).
    fn hit_time(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let _ = (m, args);
        panic!("HitHooks::hit_time({addr:x}): answer it to run the black-out for real")
    }
    /// Time passing's rumours run for real (TimeHooks::real_rumours).
    fn hit_real_rumours(&self) -> bool {
        true
    }
    /// The real black-out's screen and clock (ScreenHooks::screen).
    fn hit_screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let _ = (m, args);
        panic!("HitHooks::hit_screen({addr:x}): answer it to run the black-out for real")
    }
}

/// HitHooks' callees for the real black-out.
struct HitCalls<'a, H: HitHooks>(&'a mut H);

impl<H: HitHooks> crate::time::TimeHooks for HitCalls<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.hit_time(m, addr, args)
    }
    fn real_rumours(&self) -> bool {
        self.0.hit_real_rumours()
    }
}

impl<H: HitHooks> ScreenHooks for HitCalls<'_, H> {
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.hit_screen(m, addr, args)
    }
}

/// `LYCAN_VAMPIRE` (fixes.rs): a werebeast takes no second curse, which
/// 66D3C and 66352 would refuse when it came due. The original infects it
/// all the same (kept without the fix).
fn spared(m: &Machine) -> bool {
    m.fix(&crate::fixes::LYCAN_VAMPIRE) && crate::disease::is_werebeast(m)
}

/// 2F288: lycanthropy (kind 0 werewolf, 1 wereboar). Infects the player
/// record whoever was hit, as the original does.
pub fn infect_lycanthropy(m: &mut Machine, kind: u32) {
    let p = m.r32(PLAYER);
    if m.r8(p + 0x81) == 1 || m.r8(p + 0x43) > 7 || spared(m) {
        return;
    }
    let at = m.r32(GAME_TIME).wrapping_add(0x10E0);
    m.w32(p + 0x1F3, at);
    m.w16(p + 0x6C, kind.wrapping_add(1) as u16);
    m.w8(p + 0x40, m.r8(p + 0x40) | 0x10);
}

/// 2F2FA: vampirism; same guards and target as lycanthropy.
pub fn infect_vampirism(m: &mut Machine) {
    let p = m.r32(PLAYER);
    if m.r8(p + 0x81) == 1 || m.r8(p + 0x43) > 7 || spared(m) {
        return;
    }
    let at = m.r32(GAME_TIME).wrapping_add(0x10E0);
    m.w32(p + 0x1F3, at);
    m.w16(p + 0x6C, 0);
    m.w8(p + 0x40, m.r8(p + 0x40) | 0x10);
}

/// 2F02C: the attacker's special on a hit, by career.
pub fn monster_hit(m: &mut Machine, h: &mut impl HitHooks, attacker: u32, target: u32) {
    let roll = |m: &mut Machine, lo| range(m, lo, 100).unwrap();
    match m.r8(attacker + 0x8A) {
        0 => {
            if roll(m, 0) <= 5 {
                h.disease(m, target, DISEASE_RAT);
            }
        }
        3 => {
            if roll(m, 0) <= 2 {
                h.disease(m, target, DISEASE_BAT);
            }
        }
        6 | 20 => {
            if h.has_effect(m, target, PARALYSIS) == 0 {
                h.add_effect(m, attacker, target, PARALYSIS);
            }
        }
        9 => {
            if rand(m) < 400 {
                infect_lycanthropy(m, 0);
            }
        }
        10 => {
            let mut f = m.r16(target + 0xE2) as i32 - (range(m, 10, 30).unwrap() << 6);
            if f < 0 {
                f = 0;
            }
            m.w16(target + 0xE2, f as u16);
            if f == 0 {
                h.black_out(m, target);
            }
        }
        14 => {
            if rand(m) < 400 {
                infect_lycanthropy(m, 1);
            }
        }
        19 => {
            if roll(m, 1) <= 5 {
                h.disease(m, target, DISEASE_ZOMBIE);
            }
        }
        28 | 30 => {
            if rand(m) < 400 {
                infect_vampirism(m);
            } else if roll(m, 1) <= 2 {
                h.disease(m, target, DISEASE_RAT);
            }
        }
        _ => {}
    }
}

/// Presentation and engine routines reached by address (the screen, the
/// palette, the clock, text boxes): `addr` with the arguments as pushed
/// (registers first).
pub trait ScreenHooks {
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// The VGA page: its clears are calls (it lies inside the code object in
/// the flat layout).
pub const VGA: u32 = 0xA_0000;
const DAMAGE_C: u32 = 0x17_09E4;
/// The view's mode word (bit 0: full screen) and the view record (+2 its
/// height).
const VIEW_MODE: u32 = 0x19_5BF8;
const VIEW: u32 = 0x19_5B68;

/// 2F369: fatigue ran out: the view (or the whole screen) cleared, two
/// weeks pass (4AB2F(4EC0h)), then the clock (C9F08) is waited on until
/// 16h ticks have gone by since the start. (CollapseCrowd: without the
/// encounter rolls.)
pub fn black_out(m: &mut Machine, h: &mut (impl crate::time::TimeHooks + ScreenHooks)) -> Option<()> {
    let start = h.screen(m, 0xC_9F08, &[]);
    let size = if m.r16(m.r32(VIEW_MODE)) & 1 != 0 {
        0xFA00
    } else {
        (m.r16(m.r32(VIEW) + 2) as u32).wrapping_mul(0x140)
    };
    h.screen(m, 0xA_0040, &[VGA, 0, size, DAMAGE_C, 0x2BD, 4]);
    // the fix: no encounters rolled meanwhile, as in the vampire's burial
    let rolls = m.r8(crate::spawn::NO_ROLLS);
    let quiet = m.fix(&crate::fixes::COLLAPSE_CROWD);
    if quiet {
        m.w8(crate::spawn::NO_ROLLS, 1);
    }
    let passed = crate::time::pass_minutes(m, h, 0x4EC0);
    if quiet {
        m.w8(crate::spawn::NO_ROLLS, rolls);
    }
    passed?;
    while (h.screen(m, 0xC_9F08, &[]).wrapping_sub(start) as i32) < 0x16 {}
    Some(())
}

/// 2FA97: the dying's end (the player dead, [195D7C] run out): the
/// palette faded to the black at 196DC4 over 32h retraces (12D8BD), the
/// VGA page cleared (a call) and the screen [143550] (a call where it's
/// the VGA page), the game's palette (4FF2E), the death movie
/// ANIM0012.VID's path made (6D13E) and played (C1500) once the mouse is
/// let go (12B136 read while [12AC00]), the clears and the palette again,
/// [195D48] = 10000 (main's loop leaves for the death/load screen) and
/// [19629B] = 0, and the mouse let go again.
pub fn death_ending(m: &mut Machine, h: &mut impl ScreenHooks) {
    h.screen(m, 0x12_D8BD, &[0x19_6DC4, 0x32]);
    clears(m, h, 0x36B);
    h.screen(m, 0x4_FF2E, &[]);
    let movie = h.screen(m, 0x6_D13E, &[0x17_09FB]);
    while m.r8(0x12_AC00) != 0 {
        h.screen(m, 0x12_B136, &[]);
    }
    h.screen(m, 0xC_1500, &[movie, 0, 0, 1]);
    clears(m, h, 0x373);
    h.screen(m, 0x4_FF2E, &[]);
    m.w32(0x19_5D48, 10000);
    m.w8(0x19_629B, 0);
    while m.r8(0x12_AC00) != 0 {
        h.screen(m, 0x12_B136, &[]);
    }
}

/// damage.c's pair of clears at `line`: the VGA page (a call), then the
/// screen [143550] at `line` + 1 (checked memset; a call where it's the
/// VGA page).
fn clears(m: &mut Machine, h: &mut impl ScreenHooks, line: u32) {
    h.screen(m, 0xA_0040, &[VGA, 0, 0xFA00, DAMAGE_C, line, 4]);
    let screen = m.r32(0x14_3550);
    if screen == VGA {
        h.screen(m, 0xA_0040, &[screen, 0, 0xFA00, DAMAGE_C, line + 1, 4]);
    } else {
        crate::cstring::memset_at(m, screen, 0, 0xFA00, DAMAGE_C, line + 1, 4);
    }
}

/// 10F9A: start the screen shake: [18DC00] half of `amount` (rounded
/// toward zero) made even upward, a random phase, the step 0 of 3Ch.
pub fn shake(m: &mut Machine, amount: i32) {
    let mut v = amount / 2;
    if v & 1 != 0 {
        v = v.wrapping_add(1);
    }
    m.w32(0x18_DC00, v as u32);
    let r = rand(m);
    m.w32(0x18_DC28, r);
    m.w32(0x18_DC14, 0);
    m.w32(0x18_DC18, 0x3C);
}

/// 2F3FA: the player's hurt flash: the view's bottom row ([14294C], the
/// view's height - 2, or 199 full screen) set for XnGine's CD53C and put
/// back, then the shake by the amount clamped to 4..20h, times 8.
pub fn hurt_flash(m: &mut Machine, h: &mut impl ScreenHooks, amount: i32) {
    let saved = m.r16(0x14_294C);
    let row = if m.r16(m.r32(VIEW_MODE)) & 1 != 0 {
        0xC7
    } else {
        (m.r16(m.r32(VIEW) + 2) as u32).wrapping_sub(2)
    };
    m.w16(0x14_294C, row as u16);
    h.screen(m, 0xC_D53C, &[]);
    m.w16(0x14_294C, saved);
    shake(m, amount.clamp(4, 0x20).wrapping_shl(3));
}

/// CD53C (XnGine's): the hurt flash's red sieve, colour F6h on every other
/// pixel of the clip's rows from [142944]: n = [14294C] - [142944] rows
/// make n / 2 pairs, a row of the even columns of 140h then one of the
/// odd; an odd n starts with an odd row. Kept: the pairs counted down to
/// 0 after the first decrement, so no pairs (n 0 or 1) runs on until a
/// row lies past memory (the original's fault).
pub fn hurt_overlay(m: &mut Machine) -> Option<()> {
    m.guard(|m| {
        let y0 = m.r32(0x14_2944);
        let mut at = m.r32(crate::screen::ROWS.wrapping_add(y0.wrapping_mul(4))).wrapping_add(m.r32(crate::screen::SCREEN));
        let n = m.r32(0x14_294C).wrapping_sub(y0);
        let mut pairs = n >> 1;
        let mut odd = n & 1 != 0;
        loop {
            if !odd {
                for x in (0..0x140).step_by(2) {
                    m.w8(at.wrapping_add(x), 0xF6);
                }
                at = at.wrapping_add(0x140);
            }
            odd = false;
            for x in (1..0x140).step_by(2) {
                m.w8(at.wrapping_add(x), 0xF6);
            }
            at = at.wrapping_add(0x140);
            if m.faulted() {
                return;
            }
            pairs = pairs.wrapping_sub(1);
            if pairs == 0 {
                return;
            }
        }
    })
}

/// The court's people (the list at 190504, [195B14] of them).
const PEOPLE: u32 = 0x19_0504;
const PEOPLE_N: u32 = 0x19_5B14;

/// 40AFD: 1 if one of the people about is a guard (picture word +1Bh
/// in C780h..C7FFh, i.e. 18Fh by its high bits) and awake (+270h = 1).
pub fn guards_near(m: &mut Machine) -> u32 {
    let mut i = 0i32;
    while i < m.r32(PEOPLE_N) as i32 {
        let o = m.r32(PEOPLE.wrapping_add((i as u32).wrapping_mul(4)));
        if (m.r16(o.wrapping_add(0x1B)) as u32) >> 7 == 0x18F && m.r8(o.wrapping_add(0x270)) == 1 {
            return 1;
        }
        i += 1;
    }
    0
}

/// What the player's yielding to the guards (40FC1) leads to.
pub trait YieldHooks {
    /// 2ECBE: `obj` dies.
    fn die(&mut self, m: &mut Machine, obj: u32) -> Option<()>;
    /// 20C87: open a case for crime `crime`.
    fn open_case(&mut self, m: &mut Machine, crime: u32) -> Option<()>;
}

/// 40FC1: the player at 1 health before the guards: `flag` 1 yields, 0
/// fights on. With a legal reputation below -20 a fighter dies and one
/// who yields goes to court; above 0 the court always; in between a coin
/// flip sends a fighter to death (odd) or court.
pub fn surrender(m: &mut Machine, h: &mut impl YieldHooks, flag: u32) -> Option<()> {
    let region = m.r8(0x19_6268) as u32;
    let rep = m.r16(0x18_F08E + region * 0x50) as i16 as i32;
    let p = m.r32(PLAYER);
    m.w16(p + 0x7C, 1);
    let crime = m.r8(0x19_627E) as u32;
    // the coin is flipped only between -20 and 0
    let court = if rep < -0x14 {
        flag != 0
    } else if rep > 0 {
        true
    } else {
        rand(m) & 1 == 0 || flag != 0
    };
    if court { h.open_case(m, crime) } else { h.die(m, m.r32(PLAYER_OBJ)) }
}

// ---- 2E914 damage, 2ECBE death, 2E2CF/2FC03 strike effects ----------
//
// More entity fields (block = object + 47h):
//   7C   word  health; 8D/8F spell points, maximum; 20 STR
//   8B   byte  bit 40h: damage goes first to the absorbing pool at 219h
//   1FA  byte  career (kinds from 2Bh are classes), 1FD the last-hit
//               countdown (3Ch) / for the player the time of the last kill
//   16F  27 equipment slots (item objects)
// Objects: +0 kind (2 item, 13h soul-trap effect, 14h trapped soul, 2Ch
// corpse), +7 position (12 bytes), +1B picture word, +24 word (99 = asleep).

/// The player's object, the cheat flags (40h: invulnerable).
pub const PLAYER_OBJ: u32 = 0x19_5AA0;
const CHEATS: u32 = 0x19_5AE8;
/// The world's root object.
const WORLD: u32 = 0x19_5AC4;
/// The player's weapon item object.
const PLAYER_WEAPON: u32 = 0x19_5AA8;
/// Where 2ECBE's locals that 2257C reads would be (stand-in for its stack).
pub const DEATH_SCRATCH: u32 = 0x3E_9000;
const KIND_GROUP: u32 = 0x18_4FD7;

/// Routines outside damage.c the damage and death code calls.
/// The quest events' callees through DamageHooks.
struct Quests<'a, H>(&'a mut H);

impl<H: DamageHooks> crate::qcom::QcomHooks for Quests<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if addr == 0x3_F09F {
            self.0.message_id(m, args[0], args[1]);
            return 0;
        }
        self.0.quest_call(m, addr, args)
    }
}

/// 4BBD8(kind, obj, 0): a quest event about `obj` (15h hurt, 2 killed).
fn event(m: &mut Machine, h: &mut impl DamageHooks, kind: u32, obj: u32) -> Option<()> {
    crate::quests::trigger(m, &mut Quests(h), kind, obj, 0).map(|_| ())
}

pub trait DamageHooks {
    /// 40AFD: guards are about (nonzero). The port by default.
    fn guards_near(&mut self, m: &mut Machine) -> u32 {
        guards_near(m)
    }
    /// 40FC1: the player yields to the guards (`flag` 1) or goes down
    /// before them (0). The port by default: death 2ECBE for real, the
    /// court through `open_case`.
    fn surrender(&mut self, m: &mut Machine, flag: u32) -> Option<()>
    where
        Self: Sized,
    {
        surrender(m, &mut Yield(self), flag)
    }
    /// 20C87: surrender's court opens a case for crime `crime`.
    fn open_case(&mut self, m: &mut Machine, crime: u32) -> Option<()>;
    /// Presentation reached by address (XnGine's CD53C for the hurt
    /// flash), as ScreenHooks.
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// The faction event 21597 raises (1B470).
    fn faction_event(&mut self, m: &mut Machine, faction: u32, delta: u32);
    /// 3F09F: a message by number.
    fn message_id(&mut self, m: &mut Machine, id: u32, flag: u32);
    /// 2F490(obj, 0, 2): a creature's hurt effect.
    fn hurt_effect(&mut self, m: &mut Machine, obj: u32);
    /// 2F3FA: the player's hurt flash. The port by default, XnGine's
    /// CD53C through `screen`.
    fn player_hurt(&mut self, m: &mut Machine, amount: i32)
    where
        Self: Sized,
    {
        hurt_flash(m, &mut Screen(self), amount)
    }
    /// 797E2(item, obj): a 1Ah/6 weapon changes what it strikes.
    fn transform(&mut self, m: &mut Machine, item: u32, obj: u32);
    /// The quest events' (quests::trigger's) unported callees other than
    /// 3F09F (which goes to `message_id`): 3EDF4 and 7DE23, their other
    /// quest messages.
    fn quest_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// 69938: a sound at an object.
    fn sound(&mut self, m: &mut Machine, id: u32, obj: u32, vol: u32);
    /// 7CBA1: a message line (text pointer).
    fn message(&mut self, m: &mut Machine, text: u32);
    /// 2257C(obj, 0, place, 0): the corpse's loot pile; `place` holds the
    /// position (12 bytes), 12 zero bytes and the dword 187B44h.
    fn loot(&mut self, m: &mut Machine, obj: u32, place: u32);
    /// 96F95: an item breaks (inventory::wear); RealBreak runs the port.
    /// None where the break faults.
    fn break_item(&mut self, m: &mut Machine, item: u32) -> Option<()>;
    /// 67270: the player is infected (guild::count_toward).
    fn infected(&mut self, m: &mut Machine) -> u32;
    /// 5A9F8(spell, target): the player's weapon casts at the target.
    /// The port by default (effect::strike_cast through `strike_cast_real`:
    /// the spell runtime's unported callees by address through
    /// `effect_call`, its stale word from `strike_stale`).
    fn strike_cast(&mut self, m: &mut Machine, spell: u32, target: u32)
    where
        Self: Sized,
    {
        let _ = strike_cast_real(m, self, spell, target);
    }
    /// The spell runtime's unported callees when 5A9F8 runs for real
    /// (`strike_cast_real`), by address; `quest_call` by default.
    fn effect_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.quest_call(m, addr, args)
    }
    /// The stale word 5A9F8's start (5AFD5) reads (effect::start's
    /// `stale`, used when the cast lands on its own record).
    fn strike_stale(&mut self, _: &mut Machine) -> u32 {
        crate::engine::noop(0x5_AFD5);
        0
    }
    /// 5AAE4(attacker, target, spell): a creature's weapon casts.
    fn strike_effect(&mut self, m: &mut Machine, attacker: u32, target: u32, spell: u32);
}

/// surrender's death and court through DamageHooks.
struct Yield<'a, H: DamageHooks>(&'a mut H);

impl<H: DamageHooks> YieldHooks for Yield<'_, H> {
    fn die(&mut self, m: &mut Machine, obj: u32) -> Option<()> {
        die(m, self.0, obj)
    }
    fn open_case(&mut self, m: &mut Machine, crime: u32) -> Option<()> {
        self.0.open_case(m, crime)
    }
}

/// The hurt flash's XnGine call through DamageHooks.
struct Screen<'a, H: DamageHooks>(&'a mut H);

impl<H: DamageHooks> ScreenHooks for Screen<'_, H> {
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.screen(m, addr, args)
    }
}

/// Lets the ported inventory and guild rules call back into DamageHooks
/// (they use only the methods forwarded here).
struct Via<'a, H: DamageHooks>(&'a mut H);

impl<H: DamageHooks> crate::inventory::InvHooks for Via<'_, H> {
    fn break_item(&mut self, m: &mut Machine, item: u32) -> Option<()> {
        self.0.break_item(m, item)
    }
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.0.message_id(m, id, flag)
    }
    fn quest_call(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
        unreachable!("wear does not equip")
    }
    fn remove_effect(&mut self, _: &mut Machine, _: u32) {
        unreachable!("wear ends no effect")
    }
    fn start_spell(&mut self, _: &mut Machine, _: u32) {
        unreachable!("wear starts no spell")
    }
}

impl<H: DamageHooks> crate::guild::GuildHooks for Via<'_, H> {
    fn infected(&mut self, m: &mut Machine) -> u32 {
        self.0.infected(m)
    }
}

/// 60270 (inventory::wear).
fn wear(m: &mut Machine, h: &mut impl DamageHooks, item: u32, amount: i32) -> Option<()> {
    crate::inventory::wear(m, &mut Via(h), item, amount as u32)
}

/// 21597 (crime.c's offence), its faction event through DamageHooks.
fn offence(m: &mut Machine, h: &mut impl DamageHooks) -> Option<()> {
    let entry = 0x17_9EA8 + 4 * m.r8(0x19_627E) as u32;
    let region = m.r8(0x19_6268) as u32;
    let at = 0x18_F08C + 2 + 0x50 * region;
    m.w16(at, m.r16(at).wrapping_sub(m.r16(entry)));
    let f = region_faction(m, region, 0xF)?;
    let delta = ((m.r32(entry) as i32) >> 1).wrapping_neg();
    h.faction_event(m, f, delta as u32);
    Some(())
}

/// 7DDC9: a yes/no question: the answer [196271] cleared and the box's
/// state set up. The caller then shows it, 3F09F(the returned id, 5),
/// through its own message hook: the box answers into [196271]. The id
/// is a short (sign-extended).
pub fn question(m: &mut Machine, id: u32) -> u32 {
    m.w8(0x19_6271, 0);
    m.w8(0x19_608F, 4);
    m.w8(0x19_6090, 5);
    m.w8(0x19_6091, 0);
    m.w8(0x19_6033, 0x15);
    m.w8(0x19_6034, 0x31);
    m.w8(0x12_B508, 0x92);
    id as u16 as i16 as i32 as u32
}

/// 7DDC9 for the guards' challenge (message `id`).
fn challenge(m: &mut Machine, h: &mut impl DamageHooks, id: u32) {
    let id = question(m, id);
    h.message_id(m, id, 5);
}

/// 2FBCC: once, wake every sleeping creature (kind 12h, +24h = 99).
pub fn wake_all(m: &mut Machine) {
    if m.r8(0x19_70C4) != 0 {
        return;
    }
    m.w8(0x19_70C4, 1);
    let world = m.r32(WORLD);
    crate::object::post_order(m, world, &mut |m, o| {
        if m.r8(o) == 0x12 && m.r16(o + 0x24) as i16 == 99 {
            m.w16(o + 0x24, 0);
        }
        0
    });
}

/// 2E914: `obj` takes `amount` damage from `source` (an item object or
/// 0); returns the damage dealt. The player: nothing with the cheat; the
/// first blow while guards are about is an offence and their challenge;
/// the absorbing pool takes it first. A 1Ah/1 source kills outright on a
/// failed saving throw (wearing by health/8 + 1); a 1Ah/6 source
/// transforms. None where the death it leads to faults.
pub fn apply_damage(m: &mut Machine, h: &mut impl DamageHooks, obj: u32, amount: i32, source: u32) -> Option<i32> {
    if obj == 0 {
        return Some(0);
    }
    let player = m.r32(PLAYER_OBJ);
    if obj == player && m.r8(CHEATS) & 0x40 != 0 {
        return Some(0);
    }
    if m.r8(0x19_628D) == 0 && obj == player && h.guards_near(m) != 0 {
        if m.r8(0x19_6274) == 0x15 {
            return Some(0);
        }
        offence(m, h)?;
        challenge(m, h, 0xF);
        m.w8(0x19_628D, 1);
        if m.r8(0x19_6271) == 1 {
            h.surrender(m, 1)?;
            return Some(0);
        }
    }
    if m.r8(0x19_62B2) != 0 {
        return Some(0);
    }
    if m.r16(obj + 0x24) as i16 == 99 {
        wake_all(m);
    }
    let mut amount = amount;
    if amount < 1 {
        return Some(0);
    }
    let block = obj + 0x47;
    if obj != player {
        m.w32(block + 0x1FD, 0x3C);
    } else {
        if m.r8(block + 0x8B) & 0x40 != 0 {
            let pool = m.r32(block + 0x219).wrapping_sub(amount as u32);
            m.w32(block + 0x219, pool);
            if pool > 0x2D_C6C0 {
                amount = (pool as i32).wrapping_neg();
                m.w32(block + 0x219, 0);
            } else {
                amount = 0;
            }
        }
        if amount == 0 {
            return Some(0);
        }
    }
    if obj != player {
        m.w8(obj + 0x88, m.r8(obj + 0x88) & 0x7F);
        h.hurt_effect(m, obj);
    } else {
        h.player_hurt(m, amount);
    }
    if source != 0 {
        let sb = source + 0x47;
        let (ty, arg) = (m.r16(sb + 0x43) as i16, m.r16(sb + 0x45) as i16);
        if ty == 0x1A && arg == 6 {
            h.transform(m, source, obj);
        } else if ty == 0x1A
            && arg == 1
            && crate::spell::saving_throw(m, 4, 2, block, block + 0x230, 0) != 100
        {
            die(m, h, obj)?;
            let health = m.r16(block + 0x7C) as i16 as i32;
            wear(m, h, source, health / 8 + 1)?;
            event(m, h, 0x15, obj)?;
            return Some(m.r16(block + 0x7C) as i16 as i32);
        }
    }
    let health = m.r16(block + 0x7C).wrapping_sub(amount as u16);
    m.w16(block + 0x7C, health);
    if (health as i16) < 1 {
        if h.guards_near(m) != 0 && obj == player {
            h.surrender(m, 0)?;
        } else {
            die(m, h, obj)?;
        }
    } else if amount != 0 {
        event(m, h, 0x15, obj)?;
    }
    m.w8(0x19_40D7, m.r8(0x19_40D7) | 8);
    Some(amount)
}

/// 2ECBE: `obj` dies. The player: the death sound and the end countdown
/// (195D7C = 1000) - the sound is always 102h, its test (race*3 + 2 +
/// sex) never being 0. A creature: its children are moved to where it
/// lies; if it carries a soul trap (or the player wears a 1Ah/9 item),
/// its soul goes to the player's last empty soul gem (a trap's chance
/// rolled) - with a trap and no gem it does not die ("the soul has
/// nowhere to go"); then the sound, the kill time, the message, the
/// corpse (kind 2Ch, picture by career) and its loot.
pub fn die(m: &mut Machine, h: &mut impl DamageHooks, obj: u32) -> Option<()> {
    let block = obj + 0x47;
    let saved_mode = m.r8(0x19_6277);
    let saved_area = m.r32(0x19_5C74);
    let player = m.r32(PLAYER_OBJ);
    if obj == player {
        let p = m.r32(PLAYER);
        let key = (m.r8(p + 0x43) as u32 * 3 + 2).wrapping_add(m.r16(p + 0x40) as u32 & 1);
        let id = if key != 0 { 0x102 } else { 0xF3 };
        let who = m.r32(0x19_5AA4);
        h.sound(m, id, who, 100);
        m.w32(0x19_5D7C, 1000);
        return Some(());
    }
    if m.r8(block + 0x1FA) == 0x92 {
        crate::guild::count_toward(m, &mut Via(h), 6, 1);
    }
    m.w32(0x19_5AF4, obj);
    let first = m.r32(obj + 0x3F);
    crate::object::post_order(m, first, &mut |m, o| {
        let from = m.r32(0x19_5AF4);
        for k in [7, 0xB, 0xF] {
            let v = m.r32(from + k);
            m.w32(o + k, v);
        }
        0
    });
    let mut cur = m.r32(obj + 0x3F);
    let wears = crate::disease::wears_enchantment(m, 9);
    if m.r8(block + 0x43) < 0x2B {
        let trapped = loop {
            if wears != 0 {
                break true;
            }
            if cur == 0 {
                break false;
            }
            if m.r8(cur) == 0x13 {
                break true;
            }
            cur = m.r32(cur + 0x37);
        };
        if trapped {
            m.w32(0x19_5B50, 0);
            let items = m.r32(player + 0x3F);
            crate::object::post_order(m, items, &mut |m, o| {
                if m.r8(o) == 2 {
                    let b = o + 0x47;
                    let gem = m.r16(b + 0x43) as i16 == 0x1A && m.r16(b + 0x45) as i16 == 9;
                    let empty = m.r16(b + 0x20) == 0x1B && m.r16(b + 0x22) == 1;
                    if (gem || empty) && m.r32(o + 0x3F) == 0 {
                        m.w32(0x19_5B50, o);
                    }
                }
                0
            });
            let gem = m.r32(0x19_5B50);
            if gem == 0 && m.r8(cur) == 0x13 {
                m.w8(0x12_B508, 0x92);
                h.message(m, 0x17_09A1);
                h.message(m, 0x17_09C6);
                return Some(());
            }
            if gem != 0 && (wears != 0 || range(m, 0, 100)? <= m.r16(cur + 0x1B) as i32) {
                let soul = crate::object::create_child(m, gem, 0, 0)?;
                m.w16(soul + 0x15, 3);
                m.w8(soul, 0x14);
                let kind = m.r8(block + 0x43) as u16;
                m.w16(soul + 0x1B, kind);
            }
        }
    }
    if obj != player {
        h.sound(m, 0x11, obj, 0x69);
    }
    let p = m.r32(PLAYER);
    let now = m.r32(GAME_TIME);
    m.w32(p + 0x1FD, now);
    event(m, h, 2, obj)?;
    crate::heap::mc_site(m, 0x17_09E4, 0x24B);
    crate::printf::sprintf_args(m, 0x19_03A4, 0x17_09ED, &[block])?;
    h.message(m, 0x19_03A4);
    m.w8(obj, 0x2C);
    let career = m.r8(block + 0x1FA) as u32;
    let area_pic = (m.r16(0x19_5DA0) << 7).wrapping_add(1);
    let pic = if career < 0x2B && m.r16(m.r32(0x19_5BF8)) & 4 == 0 {
        (m.r16(0x17_A16E + 4 * career) << 7).wrapping_add(m.r16(0x17_A170 + 4 * career))
    } else {
        area_pic
    };
    m.w16(obj + 0x1B, pic);
    m.w16(0x19_6D64, 0);
    m.w8(0x19_40D7, m.r8(0x19_40D7) | 0x20);
    let place = DEATH_SCRATCH;
    crate::cstring::memcpy_at(m, place, obj + 7, 0xC, 0x17_09E4, 0x25D, 4);
    crate::cstring::memset_at(m, place + 0xC, 0, 0xC, 0x17_09E4, 0x25E, 4);
    m.w32(place + 0x18, 0x18_7B44);
    h.loot(m, obj, place);
    m.w8(0x19_6277, saved_mode);
    m.w32(0x19_5C74, saved_area);
    Some(())
}

/// 2E2CF: a weapon's cast-when-strikes enchantments (`item` is its block)
/// after `attacker` hit `target` for `dealt`: type 2 casts its spell (the
/// player's through 5A9F8, a creature's through 5AAE4), 6/1 heals the
/// attacker by half the damage, 1Ah/2 drains 1d6 spell points (or
/// strength when 10 or fewer are left) for the player. Every one wears
/// the player's weapon [195AA8], whoever struck.
///
/// Kept bug: the drain's roll lands in the loop counter, and when it
/// drains spell points so does the sum (drained so far + the player's
/// spell points) its cap check makes - so the list goes on from there,
/// usually ending it. Draining strength (the roll alone) can come back to
/// the drain for ever: a bound stop at the 100001st round, before its
/// work (a terminating run of the original takes far fewer).
/// `STRIKE_DRAIN_LOOP` (fixes.rs) keeps the counter: the roll and the sum
/// in their own places, the list going on to its next entry.
pub fn strike_effects(m: &mut Machine, h: &mut impl DamageHooks, item: u32, attacker: u32, target: u32, dealt: i32) -> Option<()> {
    if m.r16(item + 0x43) as i16 == -1 {
        return Some(());
    }
    let (ab, tb) = (attacker.wrapping_add(0x47), target.wrapping_add(0x47));
    let mut i: i32 = 0;
    let mut rounds = 0u32;
    while i < 10 {
        rounds += 1;
        if rounds > 100_000 {
            // where gen_death stops the original too (2E322)
            m.bound_stop();
            return None;
        }
        let at = item.wrapping_add((i as u32).wrapping_mul(4));
        let ty = m.r16(at + 0x43) as i16;
        if ty == -1 {
            break;
        }
        let arg = m.r16(at + 0x45) as i16;
        if ty == 2 {
            m.w8(0x19_6292, 1);
            m.w8(0x19_6291, 1);
            if ab == m.r32(PLAYER) {
                h.strike_cast(m, arg as i32 as u32, target);
            } else {
                h.strike_effect(m, attacker, target, arg as i32 as u32);
            }
            let w = m.r32(PLAYER_WEAPON);
            wear(m, h, w, 10)?;
            m.w8(0x19_6291, 0);
            m.w8(0x19_6292, 0);
        } else if ty == 6 && arg == 1 {
            let healed = crate::combat::heal(m, ab, dealt / 2);
            let w = m.r32(PLAYER_WEAPON);
            wear(m, h, w, healed / 4 + 1)?;
        } else if ty == 0x1A && arg == 2 {
            let entry = i;
            let w = m.r32(PLAYER_WEAPON);
            wear(m, h, w, 2)?;
            let roll = range(m, 1, 6)?;
            i = roll;
            if m.r16(tb + 0x8D) as i16 > 10 {
                let sp = m.r16(tb + 0x8D).wrapping_sub(roll as u16);
                m.w16(tb + 0x8D, if (sp as i16) < 0 { 0 } else { sp });
                let drained = m.r32(0x19_59FC).wrapping_add(roll as u32);
                m.w32(0x19_59FC, drained);
                let p = m.r32(PLAYER);
                let (cur, max) = (m.r16(p + 0x8D) as i16 as i32, m.r16(p + 0x8F) as i16 as i32);
                // the cap's sum goes through the loop counter's slot too
                i = (drained as i32).wrapping_add(cur);
                if max < i {
                    m.w32(0x19_59FC, max.wrapping_sub(cur) as u32);
                }
                if m.r32(0x19_5A0C) == 0 {
                    let t = m.r32(GAME_TIME).wrapping_add(0xC);
                    m.w32(0x19_5A0C, t);
                }
            } else if m.r16(tb + 0x20) as i16 > 10 {
                let s = m.r16(tb + 0x20).wrapping_sub(roll as u16);
                m.w16(tb + 0x20, if (s as i16) < 0 { 0 } else { s });
                let drained = m.r32(0x19_5A08).wrapping_add(roll as u32);
                m.w32(0x19_5A08, drained);
                let t = m.r32(GAME_TIME).wrapping_add(0xC);
                m.w32(0x19_5A78, t);
            }
            if m.fix(&crate::fixes::STRIKE_DRAIN_LOOP) {
                i = entry;
            }
        }
        i += 1;
    }
    Some(())
}

/// 2FC03: armour that strikes back: the first item the target wears with
/// enchantment 1Ah/7 hurts `attacker` by `dealt`, wearing by double that
/// against group 0, half against 1, as much against 2 (and classes, kinds
/// from 2Bh), nothing at all against group 3 or kind 2. Returns what
/// 2E914 dealt; otherwise what EAX held: 2 (kind 2), 0Ch (group 3) or
/// 1Ah (no such item).
///
/// Kept bug: for groups from 4 the scan goes on - in the attacker's
/// slots now, the block pointer having been switched.
pub fn special(m: &mut Machine, h: &mut impl DamageHooks, attacker: u32, target: u32, dealt: i32) -> Option<i32> {
    let mut slots = target.wrapping_add(0x47);
    let mut i = 0u32;
    while i < 0x1B {
        let item = m.r32(slots + 0x16F + 4 * i);
        if item != 0 {
            let b = item + 0x47;
            if m.r16(b + 0x43) as i16 == 0x1A && m.r16(b + 0x45) as i16 == 7 {
                slots = attacker.wrapping_add(0x47);
                let kind = m.r8(slots + 0x43);
                if kind == 2 {
                    return Some(2);
                }
                let wear_by = if kind >= 0x2B {
                    Some(dealt)
                } else {
                    match m.r8(KIND_GROUP + kind as u32) {
                        0 => Some(dealt.wrapping_mul(2)),
                        1 => Some(dealt >> 1),
                        2 => Some(dealt),
                        3 => return Some(12),
                        _ => None,
                    }
                };
                if let Some(a) = wear_by {
                    wear(m, h, item, a)?;
                    return apply_damage(m, h, attacker, dealt, 0);
                }
            }
        }
        i += 1;
    }
    // EAX left at the last slot index
    Some(0x1A)
}

/// Monsters' "can be knocked back" words (one per monster below 2Bh; the
/// people from 2Bh always can).
const KNOCKABLE: u32 = 0x18_42D9;

/// 2F72F: `o` knocked back by a blow of `force` from heading `angle`:
/// nothing when it weighs nothing (4A3EC), its monster can't be moved, or
/// it is already being knocked back (+1F8h = 10h). Otherwise the speed
/// (+6Eh, at least 0Fh) is `size` less `size` times (force - weight) /
/// (force + weight) / 256, times force / weight; the heading (+6Ch),
/// flag +40h bit 20h and +1F8h = 10h. A zero force + weight divides by
/// zero (the game's handler gives 0).
pub fn knock_back(m: &mut Machine, o: u32, force: i32, angle: u32, size: i32) {
    let w = crate::money::carried_weight(m, o) as i32;
    if w == 0 {
        return;
    }
    let b = o.wrapping_add(0x47);
    let mon = m.r8(b + 0x43) as u32;
    if mon < 0x2B && m.r16(KNOCKABLE + mon * 2) == 0 {
        return;
    }
    if m.r8(b + 0x1F8) == 0x10 {
        return;
    }
    let q = crate::random::div0(force.wrapping_sub(w).wrapping_shl(8), force.wrapping_add(w));
    let p = size.wrapping_mul(q);
    // sar 8 rounding toward zero (the sbb adds FFh to a negative product)
    let s = if p < 0 { p.wrapping_add(0xFF) } else { p } >> 8;
    let v = size.wrapping_sub(s).wrapping_mul(crate::random::div0(force, w)) as u16;
    m.w16(b + 0x6E, v);
    if (v as i16) < 0xF {
        m.w16(b + 0x6E, 0xF);
    }
    m.w16(b + 0x6C, angle as u16);
    let f = m.r8(b + 0x40);
    m.w8(b + 0x40, f | 0x20);
    m.w8(b + 0x1F8, 0x10);
}

/// The calls an item breaking (96F95, inventory::break_item) makes that
/// DamageHooks does not already answer.
pub trait BreakSide {
    /// 63495: the creature bound by a released soul.
    fn soul_creature(&mut self, m: &mut Machine, id: u32) -> u32;
    /// 728D2: the weapon pictures redone.
    fn weapons_redrawn(&mut self, m: &mut Machine);
    /// 4F3F6: the screen refreshed.
    fn screen_refreshed(&mut self, m: &mut Machine);
    /// 8A4E4: a held spell ended as its item leaves the slot.
    fn remove_effect(&mut self, m: &mut Machine, effect: u32);
}

/// DamageHooks with the item breaking run for real (inventory::break_item);
/// everything else goes to `H`, which also answers the break's own calls
/// (its message line through DamageHooks::message, its numbered messages
/// through message_id).
pub struct RealBreak<'a, H>(pub &'a mut H);

/// The break's view of RealBreak's hooks: its text has no %-codes beyond
/// the item's name (names of items are plain).
struct BreakVia<'a, H>(&'a mut H);

impl<H: DamageHooks + BreakSide> crate::text::TextHooks for BreakVia<'_, H> {
    // an item's name has no %-codes: these are never reached, but run as
    // the original's would if one were (2CE9E by address, 342E3 for real)
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32> {
        Some(self.0.quest_call(m, 0x2_CE9E, &[name, kind, other]))
    }
    fn building_npc(&mut self, m: &mut Machine, building: u32) -> u32 {
        crate::quest::building_keeper(m, building)
    }
}

impl<H: DamageHooks + BreakSide> crate::inventory::InvHooks for BreakVia<'_, H> {
    fn break_item(&mut self, _: &mut Machine, _: u32) -> Option<()> {
        unreachable!("a break breaks nothing else")
    }
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.0.message_id(m, id, flag)
    }
    fn quest_call(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
        unreachable!("a break equips nothing")
    }
    fn remove_effect(&mut self, m: &mut Machine, effect: u32) {
        self.0.remove_effect(m, effect)
    }
    fn start_spell(&mut self, _: &mut Machine, _: u32) {
        unreachable!("a break starts no spell")
    }
}

impl<H: DamageHooks + BreakSide> crate::inventory::BreakHooks for BreakVia<'_, H> {
    fn show(&mut self, m: &mut Machine, text: u32) {
        self.0.message(m, text)
    }
    fn soul_creature(&mut self, m: &mut Machine, id: u32) -> u32 {
        self.0.soul_creature(m, id)
    }
    fn weapons_redrawn(&mut self, m: &mut Machine) {
        self.0.weapons_redrawn(m)
    }
    fn screen_refreshed(&mut self, m: &mut Machine) {
        self.0.screen_refreshed(m)
    }
}

impl<H: DamageHooks + BreakSide> DamageHooks for RealBreak<'_, H> {
    fn open_case(&mut self, m: &mut Machine, crime: u32) -> Option<()> {
        self.0.open_case(m, crime)
    }
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.screen(m, addr, args)
    }
    fn faction_event(&mut self, m: &mut Machine, faction: u32, delta: u32) {
        self.0.faction_event(m, faction, delta)
    }
    fn message_id(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.0.message_id(m, id, flag)
    }
    fn hurt_effect(&mut self, m: &mut Machine, obj: u32) {
        self.0.hurt_effect(m, obj)
    }
    fn transform(&mut self, m: &mut Machine, item: u32, obj: u32) {
        self.0.transform(m, item, obj)
    }
    fn quest_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.quest_call(m, addr, args)
    }
    fn sound(&mut self, m: &mut Machine, id: u32, obj: u32, vol: u32) {
        self.0.sound(m, id, obj, vol)
    }
    fn message(&mut self, m: &mut Machine, text: u32) {
        self.0.message(m, text)
    }
    fn loot(&mut self, m: &mut Machine, obj: u32, place: u32) {
        self.0.loot(m, obj, place)
    }
    fn break_item(&mut self, m: &mut Machine, item: u32) -> Option<()> {
        crate::inventory::break_item(m, &mut BreakVia(&mut *self.0), item)
    }
    fn infected(&mut self, m: &mut Machine) -> u32 {
        self.0.infected(m)
    }
    fn strike_cast(&mut self, m: &mut Machine, spell: u32, target: u32) {
        self.0.strike_cast(m, spell, target)
    }
    fn strike_effect(&mut self, m: &mut Machine, attacker: u32, target: u32, spell: u32) {
        self.0.strike_effect(m, attacker, target, spell)
    }
    fn effect_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.effect_call(m, addr, args)
    }
    fn strike_stale(&mut self, m: &mut Machine) -> u32 {
        self.0.strike_stale(m)
    }
}

/// 5A9F8 for real from a damage caller (2E2CF's weapon enchantment of
/// type 2): effect::strike_cast with the spell runtime's hooks answered
/// over `h` - DamageHooks forwarded, the rest by address through
/// `effect_call` (nothing once the original has stopped). The price, or
/// None where the original faults.
pub fn strike_cast_real<H: DamageHooks>(m: &mut Machine, h: &mut H, spell: u32, target: u32) -> Option<i32> {
    let stale = h.strike_stale(m);
    crate::effect::strike_cast(m, &mut Eff(h), spell, target, stale)
}

/// The spell runtime's hooks over a DamageHooks (strike_cast_real).
struct Eff<'a, H: DamageHooks>(&'a mut H);

impl<H: DamageHooks> Eff<'_, H> {
    fn by(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if m.stopped() {
            return 0;
        }
        self.0.effect_call(m, addr, args)
    }
}

impl<H: DamageHooks> DamageHooks for Eff<'_, H> {
    fn guards_near(&mut self, m: &mut Machine) -> u32 {
        self.0.guards_near(m)
    }
    fn surrender(&mut self, m: &mut Machine, flag: u32) -> Option<()> {
        self.0.surrender(m, flag)
    }
    fn open_case(&mut self, m: &mut Machine, crime: u32) -> Option<()> {
        self.0.open_case(m, crime)
    }
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.screen(m, addr, args)
    }
    fn faction_event(&mut self, m: &mut Machine, faction: u32, delta: u32) {
        self.0.faction_event(m, faction, delta)
    }
    fn message_id(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.0.message_id(m, id, flag)
    }
    fn hurt_effect(&mut self, m: &mut Machine, obj: u32) {
        self.0.hurt_effect(m, obj)
    }
    fn player_hurt(&mut self, m: &mut Machine, amount: i32) {
        self.0.player_hurt(m, amount)
    }
    fn transform(&mut self, m: &mut Machine, item: u32, obj: u32) {
        self.0.transform(m, item, obj)
    }
    fn quest_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.quest_call(m, addr, args)
    }
    fn sound(&mut self, m: &mut Machine, id: u32, obj: u32, vol: u32) {
        self.0.sound(m, id, obj, vol)
    }
    fn message(&mut self, m: &mut Machine, text: u32) {
        DamageHooks::message(self.0, m, text)
    }
    fn loot(&mut self, m: &mut Machine, obj: u32, place: u32) {
        self.0.loot(m, obj, place)
    }
    fn break_item(&mut self, m: &mut Machine, item: u32) -> Option<()> {
        self.0.break_item(m, item)
    }
    fn infected(&mut self, m: &mut Machine) -> u32 {
        self.0.infected(m)
    }
    fn strike_cast(&mut self, m: &mut Machine, spell: u32, target: u32) {
        self.0.strike_cast(m, spell, target)
    }
    fn strike_effect(&mut self, m: &mut Machine, attacker: u32, target: u32, spell: u32) {
        self.0.strike_effect(m, attacker, target, spell)
    }
    fn effect_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.effect_call(m, addr, args)
    }
    fn strike_stale(&mut self, m: &mut Machine) -> u32 {
        self.0.strike_stale(m)
    }
}

impl<H: DamageHooks> crate::spell::SpellHooks for Eff<'_, H> {
    fn message(&mut self, m: &mut Machine, text: u32) {
        self.by(m, 0x7_CBA1, &[text]);
    }
}

impl<H: DamageHooks> crate::itemgen::ItemHooks for Eff<'_, H> {
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.by(m, 0x6_0430, &[item, arg]);
    }
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.by(m, 0x6_077F, &[item, arg]);
    }
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        self.by(m, 0x5_F75B, &[item, kind]);
    }
}

impl<H: DamageHooks> crate::missile::MissileHooks for Eff<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by(m, addr, args)
    }
}

impl<H: DamageHooks> crate::effect::EffectHooks for Eff<'_, H> {
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32) {
        self.by(m, 0x3_EC2A, &[text, flag]);
    }
    fn paper_doll(&mut self, m: &mut Machine) {
        self.by(m, 0x5_8E15, &[]);
    }
    fn hands(&mut self, m: &mut Machine) {
        self.by(m, 0x7_28D2, &[]);
    }
    fn pick_list(&mut self, m: &mut Machine, list: u32) {
        self.by(m, 0x7_D3CA, &[list]);
    }
    fn release_channel(&mut self, m: &mut Machine) {
        self.by(m, 0x8_2487, &[]);
    }
    fn ask(&mut self, m: &mut Machine, args: [u32; 7]) {
        self.by(m, 0x7_D62B, &args);
    }
    fn stray_text(&mut self, m: &mut Machine) {
        self.by(m, 0x1_D739, &[]);
    }
    fn equip_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by(m, addr, args)
    }
}
