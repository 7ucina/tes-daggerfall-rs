//! links.c's per-frame motion: 64708 runs every moving link (the list at
//! links::ACTIVE) once a frame, 6480F moves one link record by its kind,
//! and the small links.c helpers it calls: 6530C (a text record shown a
//! line at a time), 65398 (a riddle's answer checked), 6546F (a spell
//! effect put on the player), 65864 (a spell record by its id).
//!
//! State and 3D: everything here is game state - a moving record's
//! timing (+19h start tick, +11h speed, +05 duration), its direction and
//! done flags (+0Ch), the object's position (+07/+0B/+0F dwords) or angle
//! (+01/+03/+05 words), the movement it reports (+1Dh, three words, read
//! by 657B2), the locks and groups ([1A3A80]/[1A3A81], +0Bh, +04 high
//! nibble), the trap timer [195798] and the player's figures it touches.
//! Collision is not done here at all (the movement words are left for the
//! collision code to read). Presentation and the game systems the kinds
//! trigger go through `LinkHooks::call` (see its doc): sound, messages,
//! the riddle's screen and typed answer, the camera move, a door started,
//! damage, diseases, spells cast or applied, text records loaded.

use crate::attack::{AttackHooks, set_moving};
use crate::combat::BlowHooks;
use crate::cstring::{memcpy_at, stricmp, strlen};
use crate::damage::{DamageHooks, HitHooks, apply_damage};
use crate::disease::{catch_disease, catch_special};
use crate::links::{ACTIVE, ACTIVE_COUNT, SIZE, set_direction};
use crate::machine::Machine;
use crate::object::{create_child, delete_tree};
use crate::random::range;

const LINKS_C: u32 = 0x17_5962;
/// The BIOS tick count.
const TICKS: u32 = 0x46C;
/// The lock bits a moving link sets for the others ([1A3A81] the mask
/// kept, [1A3A80] the bits set).
const LOCK_MASK: u32 = 0x1A_3A81;
const LOCK_SET: u32 = 0x1A_3A80;
/// The traps' shared countdown, and the frame's ticks taken from it.
const TRAP_TIMER: u32 = 0x19_5798;
const FRAME_TICKS: u32 = 0x19_5AB0;
const FRAME_COUNT: u32 = 0x19_59AC;
const PLAYER: u32 = 0x19_5AA0;
const PLAYER_REC: u32 = 0x19_5BE0;
const CAMERA: u32 = 0x19_5AA4;
const TEXT_BUF: u32 = 0x19_5C44;
const ANSWERS: u32 = 0x19_0FE4;
const WORK: u32 = 0x14_7954;
const SCREEN: u32 = 0x14_3550;
const SPELLS: u32 = 0x19_5B04;
const EFFECTS_ROOT: u32 = 0x19_5AC4;
/// The trap's spell: a record built at 1957CD..19622A for 5AAE4.
const TRAP_LEVEL: u32 = 0x19_57CD;
const TRAP_SPELL: u32 = 0x19_621B;

/// The callees reached by address, with their arguments in register
/// order (EAX, EDX, EBX, ECX, then the stack); the answer is EAX:
/// 69938(sound, obj, 6Eh) a sound at an object; 3F09F(id, 1) a message;
/// 5AAE4(caster, target, id) a spell cast; 65864's record is found here;
/// 4A82A(id, buffer) a text record loaded; 7CBA1(text) a line shown (its
/// answer a pointer: the riddle's input line); 142790(), 8C566(line, 10h),
/// 8C5C9() (nonzero: typed), 7CC66(), CDD81(1) the riddle's typing loop;
/// 4A6B5(id, 0, 0) the riddle's answers expanded into 190FE4; 8DEB4(cam,
/// x, y, z, a1, a2, a3) the camera moved; 99922(door, closing) a door
/// started (nonzero: it moves); 2E914(target, amount, 0) damage;
/// 65A8C(target, kind, 0) and 65937(target, 0, which, 0) diseases;
/// 89035(obj, 0, player) a spell effect applied.
///
/// Five of these are ported and run for real by default (the methods
/// below; an implementer may answer them by address instead, as the
/// frame's adapter does): 99922 (attack::set_moving), 2E914
/// (damage::apply_damage), 65A8C and 65937 (disease::catch_special,
/// catch_disease), 89035 (effect.rs's damage applier). What they call
/// that isn't ported comes back to `call` by address (`Via`). 5AAE4 (a
/// spell cast: the whole effect runtime, effect::add_effect) runs for
/// real too (`cast`), its callees the same way; 5ABE6 (the cast proper,
/// effect::cast) for real inside it.
pub trait LinkHooks {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// 99922(door, closing): a door started; nonzero: it moves.
    fn door(&mut self, m: &mut Machine, d: u32, closing: u32) -> Option<u32>
    where
        Self: Sized,
    {
        Some(set_moving(m, &mut Via(self), d, closing))
    }
    /// 2E914(target, amount, 0): damage.
    fn damage(&mut self, m: &mut Machine, target: u32, amount: u32) -> Option<()>
    where
        Self: Sized,
    {
        apply_damage(m, &mut Via(self), target, amount as i32, 0).map(|_| ())
    }
    /// 5AAE4(caster, target, id): the trap's spell cast - by default the
    /// real runtime (effect::add_effect), its unported callees by address
    /// through `call`, the landing's stale word (5B408) from `cast_stale`.
    /// None where it faults or ends the game.
    fn cast(&mut self, m: &mut Machine, caster: u32, target: u32, id: u32) -> Option<()>
    where
        Self: Sized,
    {
        cast_real(m, self, caster, target, id)
    }
    /// The word a spell's landing (5B408) reads from its caller's stack;
    /// by default 0 (the port's stand-in).
    fn cast_stale(&mut self, _: &mut Machine) -> u32 {
        crate::engine::noop(0x5_B408);
        0
    }
    /// 65A8C(target, kind, 0): a special disease (lycanthropy, vampirism).
    fn special(&mut self, m: &mut Machine, target: u32, kind: u32) -> Option<()> {
        catch_special(m, target, kind, 0)
    }
    /// 65937(target, 0, which, 0): a disease.
    fn disease(&mut self, m: &mut Machine, target: u32, which: u32) -> Option<()> {
        catch_disease(m, target, 0, which, 0)
    }
    /// 89035(obj, 0, target): the effect's damage applied.
    fn apply(&mut self, m: &mut Machine, obj: u32, target: u32) -> Option<()>
    where
        Self: Sized,
    {
        crate::effect::damage(m, &mut Via(self), obj, 0, target)
    }
}

/// The ported callees' hook sets on a `LinkHooks`: what they call that
/// isn't ported goes to `call` by address with the arguments the original
/// passes; once the original has stopped (a fault) nothing is called.
/// 40AFD, 40FC1 and 2F3FA run for real (DamageHooks' defaults), as does
/// 2F72F (BlowHooks'). set_moving uses none of AttackHooks' own methods
/// but `call`.
struct Via<'a, H: LinkHooks>(&'a mut H);

impl<H: LinkHooks> Via<'_, H> {
    fn by(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if m.stopped() {
            return 0;
        }
        self.0.call(m, addr, args)
    }
}

impl<H: LinkHooks> HitHooks for Via<'_, H> {
    fn disease(&mut self, m: &mut Machine, target: u32, table: u32) {
        self.by(m, 0x6_5937, &[target, table]);
    }
    fn has_effect(&mut self, m: &mut Machine, target: u32, effect: u32) -> u32 {
        self.by(m, 0x5_B772, &[target, effect])
    }
    fn add_effect(&mut self, m: &mut Machine, attacker: u32, target: u32, effect: u32) {
        self.by(m, 0x5_AAE4, &[attacker, target, effect]);
    }
    fn black_out(&mut self, m: &mut Machine, target: u32) {
        self.by(m, 0x2_F369, &[target]);
    }
}

impl<H: LinkHooks> DamageHooks for Via<'_, H> {
    fn open_case(&mut self, m: &mut Machine, crime: u32) -> Option<()> {
        self.by(m, 0x2_0C87, &[crime]);
        Some(())
    }
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by(m, addr, args)
    }
    fn faction_event(&mut self, m: &mut Machine, faction: u32, delta: u32) {
        self.by(m, 0x1_B470, &[faction, delta]);
    }
    fn message_id(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.by(m, 0x3_F09F, &[id, flag]);
    }
    fn hurt_effect(&mut self, m: &mut Machine, obj: u32) {
        self.by(m, 0x2_F490, &[obj, 0, 2]);
    }
    fn transform(&mut self, m: &mut Machine, item: u32, obj: u32) {
        self.by(m, 0x7_97E2, &[item, obj]);
    }
    fn quest_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by(m, addr, args)
    }
    fn sound(&mut self, m: &mut Machine, id: u32, obj: u32, vol: u32) {
        self.by(m, 0x6_9938, &[id, obj, vol]);
    }
    fn message(&mut self, m: &mut Machine, text: u32) {
        self.by(m, 0x7_CBA1, &[text]);
    }
    fn loot(&mut self, m: &mut Machine, obj: u32, place: u32) {
        let mut a = vec![obj, 0];
        a.extend((0..7).map(|i| m.r32(place.wrapping_add(4 * i))));
        a.push(0);
        self.by(m, 0x2_257C, &a);
    }
    fn break_item(&mut self, m: &mut Machine, item: u32) -> Option<()> {
        self.by(m, 0x9_6F95, &[item]);
        Some(())
    }
    fn infected(&mut self, m: &mut Machine) -> u32 {
        self.by(m, 0x6_7270, &[])
    }
    fn strike_cast(&mut self, m: &mut Machine, spell: u32, target: u32) {
        self.by(m, 0x5_A9F8, &[spell, target]);
    }
    fn strike_effect(&mut self, m: &mut Machine, attacker: u32, target: u32, spell: u32) {
        self.by(m, 0x5_AAE4, &[attacker, target, spell]);
    }
}

// The spell runtime's callees (5AAE4 run for real from a trap), by
// address; 5ABE6, the cast proper, runs for real (effect::cast).
impl<H: LinkHooks> crate::spell::SpellHooks for Via<'_, H> {
    fn message(&mut self, m: &mut Machine, text: u32) {
        self.by(m, 0x7_CBA1, &[text]);
    }
}

impl<H: LinkHooks> crate::itemgen::ItemHooks for Via<'_, H> {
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

impl<H: LinkHooks> crate::missile::MissileHooks for Via<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if addr == 0x5_ABE6 {
            let stale = self.0.cast_stale(m);
            if crate::effect::cast(m, self, args[0], args[1], args[2], stale).is_none() && !m.stopped() {
                // the original faulted inside: so does its caller
                let _ = m.r8(crate::machine::MEM_TOP);
            }
            return 0;
        }
        self.by(m, addr, args)
    }
}

impl<H: LinkHooks> crate::effect::EffectHooks for Via<'_, H> {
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

impl<H: LinkHooks> BlowHooks for Via<'_, H> {
    fn wear(&mut self, m: &mut Machine, item: u32, dealt: i32) {
        self.by(m, 0x6_01ED, &[item, dealt as u32]);
    }
}

impl<H: LinkHooks> AttackHooks for Via<'_, H> {
    /// 287BD by its address (this caller's generator stubs it)
    fn mark_place(&mut self, m: &mut Machine, door: u32, rec: u32) -> Option<()> {
        self.call(m, 0x2_87BD, &[door, rec]);
        Some(())
    }
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by(m, addr, args)
    }
    fn heading(&mut self, _: &mut Machine, _: u32, _: u32, _: u32, _: u32) -> u32 {
        unreachable!("set_moving takes no heading")
    }
    fn pick(&mut self, _: &mut Machine) -> (u32, u32) {
        unreachable!("set_moving picks nothing")
    }
    fn ahead(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) -> [u32; 3] {
        unreachable!("set_moving steps nowhere")
    }
    fn aim(&mut self, _: &mut Machine, _: u32, _: [u32; 3], _: u32) {
        unreachable!("set_moving aims nothing")
    }
    fn stale(&mut self, _: &mut Machine) -> i32 {
        unreachable!("set_moving reads no stale word")
    }
}

/// A hook call unless the original has already faulted (it stops there).
/// LinkHooks::cast's default: 5AAE4 run for real (effect::add_effect),
/// its unported callees by address through `call`, 5ABE6 for real, the
/// landing's stale word from `cast_stale`.
pub fn cast_real<H: LinkHooks>(m: &mut Machine, h: &mut H, caster: u32, target: u32, id: u32) -> Option<()> {
    let stale = h.cast_stale(m);
    crate::effect::add_effect(m, &mut Via(h), caster, target, id, stale).map(|_| ())
}

fn call(m: &mut Machine, h: &mut impl LinkHooks, addr: u32, args: &[u32]) -> Option<u32> {
    if m.faulted() {
        return None;
    }
    Some(h.call(m, addr, args))
}

/// A ported callee run unless the original has already faulted; None
/// where it faults (or ends the game).
fn ported<T>(m: &mut Machine, f: impl FnOnce(&mut Machine) -> Option<T>) -> Option<T> {
    if m.faulted() {
        return None;
    }
    let r = f(m)?;
    if m.faulted() {
        return None;
    }
    Some(r)
}

/// 99922 through `LinkHooks::door`.
fn door(m: &mut Machine, h: &mut impl LinkHooks, d: u32, closing: u32) -> Option<u32> {
    ported(m, |m| h.door(m, d, closing))
}

fn sx16(v: u16) -> u32 {
    v as i16 as i32 as u32
}

/// 64708: each moving link (the records from each pointer in the moving
/// list, +0Ah + 1 of them) moved one frame by 6480F; a record that asks
/// to stop the link (+0Ch bit 10h: a wrong riddle answer) clears that bit
/// and stops the rest. A link none of whose records moved (all done)
/// leaves the list: the later pointers copied down over it (A1023) and
/// the count less one. None where the original faults or the game ends.
pub fn frame(m: &mut Machine, h: &mut impl LinkHooks) -> Option<()> {
    m.guard(|m| frame_body(m, h)).flatten()
}

fn frame_body(m: &mut Machine, h: &mut impl LinkHooks) -> Option<()> {
    let mut i: i32 = 0;
    while i < m.r32(ACTIVE_COUNT) as i32 {
        let mut rec = m.r32(ACTIVE.wrapping_add((i as u32).wrapping_shl(2)));
        let n = m.r8(rec.wrapping_add(0xA)) as u32 + 1;
        let mut moved = 0u32;
        for _ in 0..n {
            moved = moved.wrapping_add(step_body(m, h, rec)?);
            if m.r8(rec.wrapping_add(0xC)) & 0x10 != 0 {
                moved = 0;
                m.w8(rec.wrapping_add(0xC), m.r8(rec.wrapping_add(0xC)) & 0xEF);
                break;
            }
            rec = rec.wrapping_add(SIZE);
        }
        if m.faulted() {
            return None;
        }
        if moved == 0 {
            let count = m.r32(ACTIVE_COUNT) as i32;
            if count.wrapping_sub(1) > i {
                let at = ACTIVE.wrapping_add((i as u32).wrapping_shl(2));
                let len = (count.wrapping_sub(i) as u32).wrapping_shl(2).wrapping_sub(4);
                memcpy_at(m, at, at.wrapping_add(4), len, LINKS_C, 0xBB, 4);
            }
            m.w32(ACTIVE_COUNT, m.r32(ACTIVE_COUNT).wrapping_sub(1));
            i = i.wrapping_sub(1);
        }
        i = i.wrapping_add(1);
    }
    Some(())
}

/// 6480F: link record `rec` moved one frame; 1 if it did anything, 0 when
/// it is done (+0Ch bit 0) or is a door kind (12h/14h) with +04 bit 8
/// that is going back (+0Ch bit 2). Its movement words (+1Dh..) start at
/// 0; once its time (+05, signed) has passed since its start (+19h) it is
/// marked done, its start moved on by the time, its direction (+0Ch bit
/// 2) turned round and given to the records of its object (65748). Its
/// sound (+03, at its object) plays once (+0Ch bit 4); its object (unless
/// a kind-20h one) is stamped with the frame number (+2Bh). Then by kind:
/// - 1 (81h when the lock nibbles of +0Bh, after the moving locks, agree):
///   slide - the object's x, y or z (by the axis +04: 1/2, 3/4, 5/6, the
///   even ones backwards) is the start (+0Dh) +/- the time gone times the
///   speed (+11h, 16.16), the change noted in +1Dh/+1Fh/+21h; the
///   object's mount (via +33h, its parent's +3Fh, that one's +33h) takes
///   the new position (A1023, 0Ch bytes);
/// - 8 (82h likewise): turn - the angle word (+01/+03/+05) is the start
///   +/- the time times the speed, kept to 11 bits;
/// - 9: a trap's spell (every 1000 ticks of [195798]): the player's level
///   and 35 fifties into the trap's record at 1957CD.., the object's
///   place (y less 28h) into 196222.., then the spell +03 (65864) cast by
///   the player on itself, or by the trap's record when its +7 is set;
/// - 0Bh: message 2198h + sound; 0Ch: a riddle - the screen kept (A1023
///   from A0000h), [1940DA] bit 0 while the question (6530C(1518h+snd))
///   is shown and an answer typed (8C566 .. 8C5C9), then a wrong answer
///   (65398(1618h+snd)) sets +0Ch bit 10h;
/// - 0Eh: the camera moved to the next record's object (keeping its
///   angles); 0Fh: the object's +17h word set to +04;
/// - 10h..14h: a door: 10h starts it opening if +15h bit 40h (then +16h
///   bit 0 set), 11h sets +15h bit 40h, 12h starts it (then +15h |=
///   140h), 13h/14h start it closing if +15h bit 100h (then +16h bit 0
///   cleared), 14h also clears +15h bit 40h;
/// - 15h: damage every 1000 ticks, (+03..+04) times the level (or the
///   level for 0); 16h..19h: an effect (6546F of 3, 0, 1, 2 with +04);
/// - 1Ah: a werebeast or vampire curse (65A8C, 80h..8Bh), 1Bh: a disease
///   (65937, 0..10h), both every 1000 ticks;
/// - 1Ch: the player's +8Dh word less +04 (or 1); 1Eh: the sound again;
///   1Fh: [1952EC + +04] = 1; 63h: in a dungeon ([196276] 1) text 1E14h
///   + sound shown, elsewhere [19628C] = +04;
/// - 0Ah, 0Dh, 1Dh and the rest: nothing more.
///
/// Lastly a group in +04's high nibble locks the others: [1A3A81] its
/// complement, [1A3A80] the group (0 going back). None where the
/// original faults or the game ends.
pub fn step(m: &mut Machine, h: &mut impl LinkHooks, rec: u32) -> Option<u32> {
    m.guard(|m| step_body(m, h, rec)).flatten()
}

fn step_body(m: &mut Machine, h: &mut impl LinkHooks, rec: u32) -> Option<u32> {
    let flags = |m: &Machine| m.r8(rec.wrapping_add(0xC));
    if flags(m) & 1 != 0 {
        return Some(0);
    }
    let kind = m.r8(rec.wrapping_add(9));
    if (kind == 0x12 || kind == 0x14) && m.r8(rec.wrapping_add(4)) & 8 != 0 && flags(m) & 2 != 0 {
        return Some(0);
    }
    m.w16(rec.wrapping_add(0x21), 0);
    m.w16(rec.wrapping_add(0x1F), 0);
    m.w16(rec.wrapping_add(0x1D), 0);
    let time = sx16(m.r16(rec.wrapping_add(5)));
    if m.r32(TICKS).wrapping_sub(m.r32(rec.wrapping_add(0x19))) > time {
        m.w8(rec.wrapping_add(0xC), flags(m) | 1);
        m.w32(rec.wrapping_add(0x19), m.r32(TICKS).wrapping_sub(time));
        m.w8(rec.wrapping_add(0xC), flags(m) ^ 2);
        set_direction(m, sx16(m.r16(rec)), flags(m) as u32)?;
    }
    let obj = m.r32(rec.wrapping_add(0x23));
    if flags(m) & 4 == 0 {
        let snd = m.r8(rec.wrapping_add(3)) as u32;
        if snd != 0 && obj != 0 {
            call(m, h, 0x6_9938, &[snd, obj, 0x6E])?;
        }
        m.w8(rec.wrapping_add(0xC), flags(m) | 4);
    }
    let obj = m.r32(rec.wrapping_add(0x23));
    if obj != 0 && m.r8(obj) != 0x20 {
        m.w32(obj.wrapping_add(0x2B), m.r32(FRAME_COUNT));
    }
    let snd = |m: &Machine| m.r8(rec.wrapping_add(3)) as u32;
    let arg = |m: &Machine| m.r8(rec.wrapping_add(4)) as u32;
    let obj = |m: &Machine| m.r32(rec.wrapping_add(0x23));
    match m.r8(rec.wrapping_add(9)) {
        0x81 if locked(m, rec) => {}
        0x81 | 1 => slide(m, rec),
        0x82 if locked(m, rec) => {}
        0x82 | 8 => turn(m, rec),
        9 => {
            if trap_ready(m) {
                let lvl = m.r8(m.r32(PLAYER_REC).wrapping_add(0x81));
                m.w8(TRAP_LEVEL, lvl);
                for k in 0..0x23u32 {
                    m.w16(0x19_57E9 + 6 * k, 0x32);
                }
                let o = obj(m);
                m.w32(0x19_6222, m.r32(o.wrapping_add(7)));
                m.w32(0x19_6226, m.r32(o.wrapping_add(0xB)).wrapping_sub(0x28));
                m.w32(0x19_622A, m.r32(o.wrapping_add(0xF)));
                let id = snd(m);
                let s = spell_of(m, id)?;
                let player = m.r32(PLAYER);
                let caster = if m.r8(s.wrapping_add(7)) == 0 { player } else { TRAP_SPELL };
                if m.faulted() {
                    return None;
                }
                h.cast(m, caster, player, id)?;
            }
        }
        0xB => {
            call(m, h, 0x3_F09F, &[snd(m) + 0x2198, 1])?;
        }
        0xC => riddle(m, h, rec)?,
        0xE => {
            let next = m.r32(rec.wrapping_add(SIZE + 0x23));
            let cam = m.r32(CAMERA);
            let args = [
                cam,
                m.r32(next.wrapping_add(7)),
                m.r32(next.wrapping_add(0xB)),
                m.r32(next.wrapping_add(0xF)),
                sx16(m.r16(cam.wrapping_add(1))),
                sx16(m.r16(cam.wrapping_add(3))),
                sx16(m.r16(cam.wrapping_add(5))),
            ];
            call(m, h, 0x8_DEB4, &args)?;
        }
        0xF => {
            let a = arg(m) as u16;
            m.w16(obj(m).wrapping_add(0x17), a);
        }
        0x10 => {
            let o = obj(m);
            if m.r16(o.wrapping_add(0x15)) & 0x40 != 0 && door(m, h, o, 0)? != 0 {
                let o = obj(m);
                m.w8(o.wrapping_add(0x16), m.r8(o.wrapping_add(0x16)) | 1);
            }
        }
        0x11 => {
            let o = obj(m);
            m.w8(o.wrapping_add(0x15), m.r8(o.wrapping_add(0x15)) | 0x40);
        }
        0x12 => {
            let o = obj(m);
            if door(m, h, o, 0)? != 0 {
                let o = obj(m);
                m.w16(o.wrapping_add(0x15), m.r16(o.wrapping_add(0x15)) | 0x140);
            }
        }
        k @ (0x13 | 0x14) => {
            let o = obj(m);
            if m.r16(o.wrapping_add(0x15)) & 0x100 != 0 && door(m, h, o, 1)? != 0 {
                let o = obj(m);
                m.w8(o.wrapping_add(0x16), m.r8(o.wrapping_add(0x16)) & 0xFE);
            }
            if k == 0x14 {
                let o = obj(m);
                m.w8(o.wrapping_add(0x15), m.r8(o.wrapping_add(0x15)) & 0xBF);
            }
        }
        0x15 => {
            if trap_ready(m) {
                let lvl = m.r8(m.r32(PLAYER_REC).wrapping_add(0x81)) as u32;
                let mut d = (range(m, snd(m) as i32, arg(m) as i32)? as u32).wrapping_mul(lvl);
                if d == 0 {
                    d = m.r8(m.r32(PLAYER_REC).wrapping_add(0x81)) as u32;
                }
                let player = m.r32(PLAYER);
                ported(m, |m| h.damage(m, player, d))?;
            }
        }
        0x16 => effect(m, h, 3, arg(m))?,
        0x17 => effect(m, h, 0, arg(m))?,
        0x18 => effect(m, h, 1, arg(m))?,
        0x19 => effect(m, h, 2, arg(m))?,
        0x1A => {
            if trap_ready(m) {
                let k = range(m, 0, 0xB)? as u32;
                let player = m.r32(PLAYER);
                ported(m, |m| h.special(m, player, k.wrapping_add(0x80)))?;
            }
        }
        0x1B => {
            if trap_ready(m) {
                let k = range(m, 0, 0x10)? as u32;
                let player = m.r32(PLAYER);
                ported(m, |m| h.disease(m, player, k))?;
            }
        }
        0x1C => {
            let at = m.r32(PLAYER_REC).wrapping_add(0x8D);
            let by = if arg(m) != 0 { arg(m) as u16 } else { 1 };
            m.w16(at, m.r16(at).wrapping_sub(by));
        }
        0x1E => {
            let s = snd(m);
            if s != 0 {
                let o = obj(m);
                call(m, h, 0x6_9938, &[s, o, 0x6E])?;
            }
        }
        0x1F => {
            let a = arg(m);
            m.w8(0x19_52EC + a, 1);
        }
        0x63 => {
            if m.r8(0x19_6276) == 1 {
                let s = snd(m);
                if s != 0 {
                    show(m, h, s + 0x1E14)?;
                }
            } else {
                let a = arg(m) as u8;
                m.w8(0x19_628C, a);
            }
        }
        _ => {}
    }
    if m.faulted() {
        return None;
    }
    let group = arg(m) >> 4;
    if group != 0 {
        m.w8(LOCK_MASK, !(group as u8));
        let set = if flags(m) & 2 != 0 { 0 } else { group as u8 };
        m.w8(LOCK_SET, set);
    }
    Some(1)
}

/// The lock test of kinds 81h/82h: +0Bh keeps the moving locks' mask
/// ([1A3A81], high nibble always) and takes their bits ([1A3A80]); the
/// link waits (true) unless its two nibbles then agree.
fn locked(m: &mut Machine, rec: u32) -> bool {
    let at = rec.wrapping_add(0xB);
    m.w8(at, m.r8(at) & (m.r8(LOCK_MASK) | 0xF0));
    m.w8(at, m.r8(at) | m.r8(LOCK_SET));
    let b = m.r8(at);
    b & 0xF != b >> 4
}

/// The time gone since the start times the speed, 16.16.
fn travelled(m: &Machine, rec: u32) -> u32 {
    let gone = m.r32(TICKS).wrapping_sub(m.r32(rec.wrapping_add(0x19)));
    (gone.wrapping_mul(m.r32(rec.wrapping_add(0x11))) as i32 >> 16) as u32
}

fn slide(m: &mut Machine, rec: u32) {
    let v = travelled(m, rec);
    let axis = m.r8(rec.wrapping_add(4)).wrapping_sub(1);
    if axis <= 5 {
        let start = m.r32(rec.wrapping_add(0xD));
        let pos = if axis & 1 == 0 { v.wrapping_add(start) } else { start.wrapping_sub(v) };
        let (off, moved) = match axis >> 1 {
            0 => (7, 0x1D),
            1 => (0xB, 0x1F),
            _ => (0xF, 0x21),
        };
        let o = m.r32(rec.wrapping_add(0x23));
        let was = m.r16(o.wrapping_add(off)) as u32;
        m.w16(rec.wrapping_add(moved), pos.wrapping_sub(was) as u16);
        let o = m.r32(rec.wrapping_add(0x23));
        m.w32(o.wrapping_add(off), pos);
    }
    let o = m.r32(rec.wrapping_add(0x23));
    if o != 0 && m.r32(o.wrapping_add(0x33)) != 0 {
        let p = m.r32(m.r32(o.wrapping_add(0x33)).wrapping_add(0x3F));
        if p != 0 && m.r32(p.wrapping_add(0x33)) != 0 {
            let dst = m.r32(p.wrapping_add(0x33)).wrapping_add(7);
            let src = m.r32(rec.wrapping_add(0x23)).wrapping_add(7);
            memcpy_at(m, dst, src, 0xC, LINKS_C, 0x108, 4);
        }
    }
}

fn turn(m: &mut Machine, rec: u32) {
    let v = travelled(m, rec);
    let axis = (m.r8(rec.wrapping_add(4)) as u32).wrapping_sub(1);
    if axis > 5 {
        return;
    }
    let start = m.r16(rec.wrapping_add(0xD));
    let a = if axis & 1 == 0 { (v as u16).wrapping_add(start) } else { start.wrapping_sub(v as u16) } & 0x7FF;
    let o = m.r32(rec.wrapping_add(0x23));
    m.w16(o.wrapping_add(1 + 2 * (axis >> 1)), a);
}

/// The traps' countdown: the frame's ticks taken off; when it runs out it
/// starts again at 1000 and the trap acts (true).
fn trap_ready(m: &mut Machine) -> bool {
    m.w32(TRAP_TIMER, m.r32(TRAP_TIMER).wrapping_sub(m.r32(FRAME_TICKS)));
    if m.r32(TRAP_TIMER) as i32 > 0 {
        return false;
    }
    m.w32(TRAP_TIMER, 1000);
    true
}

fn riddle(m: &mut Machine, h: &mut impl LinkHooks, rec: u32) -> Option<()> {
    let work = m.r32(WORK);
    memcpy_at(m, work, 0xA_0000, 0xFA00, LINKS_C, 0x13B, 4);
    m.w8(0x19_40DA, m.r8(0x19_40DA) | 1);
    let s = m.r8(rec.wrapping_add(3)) as u32;
    show(m, h, s + 0x1518)?;
    let line = call(m, h, 0x7_CBA1, &[0x17_596A])?;
    m.w8(line.wrapping_add(3), 0);
    call(m, h, 0x14_2790, &[])?;
    call(m, h, 0x8_C566, &[line.wrapping_add(2), 0x10])?;
    while call(m, h, 0x8_C5C9, &[])? == 0 {
        let (screen, work) = (m.r32(SCREEN), m.r32(WORK));
        memcpy_at(m, screen, work, 0xFA00, LINKS_C, 0x144, 4);
        call(m, h, 0x7_CC66, &[])?;
        call(m, h, 0xC_DD81, &[1])?;
    }
    m.w8(0x19_40DA, m.r8(0x19_40DA) & 0xFE);
    let s = m.r8(rec.wrapping_add(3)) as u32;
    if answer(m, h, s + 0x1618, line.wrapping_add(2))? == 0 {
        m.w8(rec.wrapping_add(0xC), m.r8(rec.wrapping_add(0xC)) | 0x10);
    }
    Some(())
}

/// 6530C: text record `id` loaded into [195C44] (4A82A) and shown a line
/// at a time (7CBA1): each line ends at a zero, FCh or FDh, which is made
/// zero. Kept: after the last line the next is looked for past its zero,
/// so whatever follows in the buffer is shown too, up to an empty line.
pub fn show(m: &mut Machine, h: &mut impl LinkHooks, id: u32) -> Option<()> {
    let buf = m.r32(TEXT_BUF);
    call(m, h, 0x4_A82A, &[id, buf])?;
    let mut p = m.r32(TEXT_BUF);
    while m.r8(p) != 0 && !m.faulted() {
        let mut q = p;
        while !matches!(m.r8(q), 0 | 0xFC | 0xFD) {
            q = q.wrapping_add(1);
        }
        m.w8(q, 0);
        call(m, h, 0x7_CBA1, &[p])?;
        p = q.wrapping_add(1);
    }
    if m.faulted() { None } else { Some(()) }
}

/// 65398: is `s` one of riddle `id`'s answers? The record expanded into
/// 190FE4 (4A6B5), its commas and quotes from the second byte on made
/// zeros (and a zero put after the end), then each piece from the second
/// byte compared without case (A0E3B): 1 on a match, else 0.
pub fn answer(m: &mut Machine, h: &mut impl LinkHooks, id: u32, s: u32) -> Option<u32> {
    call(m, h, 0x4_A6B5, &[id, 0, 0])?;
    let len = strlen(m, ANSWERS) as i32;
    let mut k: i32 = 1;
    while k < len {
        let at = ANSWERS.wrapping_add(k as u32);
        if matches!(m.r8(at), b',' | b'"') {
            m.w8(at, 0);
        }
        k += 1;
    }
    m.w8(ANSWERS.wrapping_add(1).wrapping_add(k as u32), 0);
    let mut k: u32 = 1;
    while m.r8(ANSWERS.wrapping_add(k)) != 0 && !m.faulted() {
        let at = ANSWERS.wrapping_add(k);
        if stricmp(m, at, s) == 0 {
            return Some(1);
        }
        k = k.wrapping_add(strlen(m, at).wrapping_add(1));
    }
    if m.faulted() { None } else { Some(0) }
}

/// 65864: the first spell record (59h bytes from [195B04]) in use (+2Fh)
/// whose +49h is `id`. With none it runs on through memory to a fault.
pub fn spell_of(m: &mut Machine, id: u32) -> Option<u32> {
    let mut k: u32 = 0;
    loop {
        let rec = k.wrapping_mul(0x59).wrapping_add(m.r32(SPELLS));
        if m.r8(rec.wrapping_add(0x2F)) != 0 && m.r8(rec.wrapping_add(0x49)) as u32 == id {
            return Some(rec);
        }
        if m.faulted() {
            return None;
        }
        k = k.wrapping_add(1);
    }
}

/// 6546F: an effect of kind `kind` and strength `strength` times the
/// player's level put on the player: a new 59h-byte object under
/// [195AC4] (8DCE3), its +47h block's +50h word the strength, +1 zero,
/// +6 the kind, applied (89035) and deleted again (8DA91).
pub fn effect(m: &mut Machine, h: &mut impl LinkHooks, kind: u32, strength: u32) -> Option<()> {
    let o = create_child(m, m.r32(EFFECTS_ROOT), 0, 0x59)?;
    let e = o.wrapping_add(0x47);
    let lvl = m.r8(m.r32(PLAYER_REC).wrapping_add(0x81)) as u32;
    m.w16(e.wrapping_add(0x50), strength.wrapping_mul(lvl) as u16);
    m.w8(e.wrapping_add(1), 0);
    m.w8(e.wrapping_add(6), kind as u8);
    let player = m.r32(PLAYER);
    ported(m, |m| h.apply(m, o, player))?;
    delete_tree(m, o)?;
    Some(())
}
