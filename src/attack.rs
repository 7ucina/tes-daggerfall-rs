//! The player's attack (weapons.c 733AD..73F5D), doors and switches
//! (7425E with 99922 and the key search 13A00), and stealing (1374D).
//!
//! The swing works over the creatures listed at 190504 ([195B14] of them)
//! and the area's people at 199670 ([1996F4], 0 for a gap). An object's
//! heading words are +1/+3/+5 and its position the dwords +7/+0Bh/+0Fh;
//! a creature's side is its block's byte +229h (object +270h): no blow
//! falls between two of one side. Distances are XnGine's estimates
//! (C7FD9 across, C7FF4 with the height); the heading between two points
//! (C808D), the line of sight (23C72) and picking on the screen (13F4B)
//! belong to the 3D engine and are hooks.
//!
//! A door or switch (kind 20h, or 2Bh for a building's front door) keeps
//! its lock level in word +17h (0: none; 20 and up: magically held), the
//! flags word +15h (40h unlocked, 100h open, 140h forced) and +19h the
//! Lockpicking value it was last tried at. 99922 starts it moving: +2Bh
//! takes the BIOS tick count ([46Ch]) with the direction in the top bits,
//! and it joins the list of moving things at 1AA604 (0-ended).

use crate::character::add_skill_uses;
use crate::combat::{BlowHooks, blow, miss_sound};
use crate::damage::wake_all;
use crate::guild::{GuildHooks, count_toward};
use crate::heap::mc_site;
use crate::inventory::is_arrows;
use crate::machine::Machine;
use crate::object::{create_child, delete_one, delete_tree, post_order, search};
use crate::printf::sprintf_args;
use crate::qinit::building_record;
use crate::random::{rand, range};

pub const PLAYER: u32 = 0x19_5BE0;
pub const PLAYER_OBJECT: u32 = 0x19_5AA0;
pub const CAMERA: u32 = 0x19_5AA4;
pub const WORLD: u32 = 0x19_5AC4;
/// The creatures about, and how many.
pub const CREATURES: u32 = 0x19_0504;
pub const CREATURE_COUNT: u32 = 0x19_5B14;
/// The area's people (0 for a gap), and how many slots.
pub const PEOPLE: u32 = 0x19_9670;
pub const PEOPLE_COUNT: u32 = 0x19_96F4;
/// The heading C808D gave last.
pub const HEADING: u32 = 0x19_5ABC;
/// The camera's turn added to the player's heading.
pub const LOOK: u32 = 0x19_59BC;
/// The hand swinging (0 right, 1 left).
pub const HAND: u32 = 0x19_626A;
/// Set by a blow that ends the swing (the target died, the game moved
/// on): the swing stops there.
pub const SWING_STOP: u32 = 0x19_62B2;
/// The area kind (2 a town building, 3 a dungeon).
pub const AREA: u32 = 0x17_89FA;
/// The crime the guards come for.
pub const CRIME: u32 = 0x19_627E;
/// The things moving (doors), 0-ended.
pub const MOVING: u32 = 0x1A_A604;
/// The door a key search looks for (its id's kind, its lock level), and
/// what it found ([195AF4], shared with the other walks).
pub const KEY_KIND: u32 = 0x19_0BE4;
pub const KEY_LEVEL: u32 = 0x19_0BE8;
pub const FOUND: u32 = 0x19_5AF4;
/// The location's map record (+2 word: building number << 7 | kind).
pub const LOCATION: u32 = 0x19_5DC0;
/// The building the player stands in (its record's +14h is the owner).
pub const BUILDING: u32 = 0x19_5A9C;
/// The distance 73F5D found last.
pub const NEAREST: u32 = 0x19_5B84;
/// What a move with collisions met last (219B8, 23EC2).
pub const HIT: u32 = 0x19_5C48;
const MESSAGE: u32 = 0x19_03A4;

/// What the attack reaches outside its rules: the 3D engine, the screen,
/// and routines not ported. The blows themselves run ported (2D62F).
pub trait AttackHooks: BlowHooks {
    /// An unported callee `addr` with its register arguments (7CB4F
    /// message, 3EC2A message box, 64589 sound of a thing, 40C87 guards,
    /// 41347 seen by the guards, 401F1 a person steps aside, 23C72 line
    /// of sight, 6328F a creature hears, 2F490 a person's hurt, 287BD and
    /// 87281 a building's front door, XnGine C2043).
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// C808D (XnGine): the heading (0..7FFh) from (x0, z0) to (x1, z1).
    fn heading(&mut self, m: &mut Machine, x0: u32, z0: u32, x1: u32, z1: u32) -> u32;
    /// 287BD: the broken-into house `rec` (its door `door`) noted on the
    /// town map - by default the real routine (keep::mark_place, its texts
    /// through `call`: 2CE9E's symbols, 50069's box; the keeper 342E3 run
    /// for real; 3D412's stale size from `dir_stale`). None where it
    /// faults or a load ends the game.
    fn mark_place(&mut self, m: &mut Machine, door: u32, rec: u32) -> Option<()>
    where
        Self: Sized,
    {
        crate::keep::mark_place(m, &mut AttackText(self), door, rec)
    }
    /// 87281: in at the broken-into house's front door (`rec`, 0 none) -
    /// by default the real routine (keep::front_door), its unported
    /// callees through `call` (7CBA1, 3F09F and 69938 through the damage
    /// hooks' `message`, `message_id` and `sound`, as the damage routines
    /// reach them). None where the original faults.
    fn front_door(&mut self, m: &mut Machine, rec: u32) -> Option<()>
    where
        Self: Sized,
    {
        crate::keep::front_door(m, &mut AttackEnter(self), rec)
    }
    /// 3D412's stale directory-size word (TextHooks::dir_stale) for the
    /// map note's TEXT.RSC-named names: by default the port's stand-in.
    fn dir_stale(&mut self, m: &mut Machine) -> u16 {
        m.r16(crate::text::DIR_SIZE)
    }
    /// 13F4B(A0h, 100, &out): what the cursor is over - the flags (bit 0:
    /// something) and the object, read back from the buffer as 733AD does
    /// (+0, +4). Run for real (pick::pick) by default: the buffer at
    /// `pick_buffer` (733AD's [ebp-58h]), XnGine's record through
    /// `screen_pick`. Below the view 13F4B leaves the buffer as it was, so
    /// the caller reads what its stack held there (`pick_buffer` answers
    /// the address and those two dwords).
    fn pick(&mut self, m: &mut Machine) -> (u32, u32) {
        cursor_pick(m, self)
    }
    /// 733AD's pick buffer ([ebp-58h]) and the two dwords its stack held
    /// there; by default the port's stand-in [`PICK_AT`] and zeros.
    fn pick_buffer(&mut self, _: &mut Machine) -> (u32, [u32; 2]) {
        (PICK_AT, [0, 0])
    }
    /// 12A608 (XnGine): the record drawn at the screen point (x, y); by
    /// default `call`.
    fn screen_pick(&mut self, m: &mut Machine, x: u32, y: u32) -> u32 {
        self.call(m, 0x12_A608, &[x, y])
    }
    /// CE70D(h1, h3, len, &out): the point `len` ahead along the headings.
    fn ahead(&mut self, m: &mut Machine, h1: u32, h3: u32, len: u32) -> [u32; 3];
    /// C2000(from, &to, out): the direction from the point at `from` to
    /// `to` (given as values: 73980 keeps it on its stack), written at
    /// `out`.
    fn aim(&mut self, m: &mut Machine, from: u32, to: [u32; 3], out: u32);
    /// The stack word 2D62F finds uninitialised (its `stale`, ebp-2Ch)
    /// at a blow from the swing: left by whatever ran there before.
    fn stale(&mut self, m: &mut Machine) -> i32;
}

/// C7FD9 (XnGine): the distance across, |dx| + |dz| less half the smaller.
pub fn across(x0: u32, z0: u32, x1: u32, z1: u32) -> u32 {
    let dx = (x0.wrapping_sub(x1) as i32).wrapping_abs();
    let dz = (z0.wrapping_sub(z1) as i32).wrapping_abs();
    let small = if dx < dz { dx } else { dz } as u32;
    (dx as u32).wrapping_add(dz as u32).wrapping_sub(small >> 1)
}

/// C7FF4 (XnGine): with the height `dy`, the larger plus a quarter of
/// the smaller (unsigned).
pub fn with_height(dy: u32, d: u32) -> u32 {
    let a = (dy as i32).wrapping_abs() as u32;
    let b = (d as i32).wrapping_abs() as u32;
    let (lo, hi) = if a > b { (b, a) } else { (a, b) };
    (lo >> 2).wrapping_add(hi)
}

/// The distance from `a` to `b` (objects) as the attack measures it.
fn distance(m: &Machine, a: u32, b: u32) -> u32 {
    let d = across(m.r32(a + 7), m.r32(a + 0xF), m.r32(b + 7), m.r32(b + 0xF));
    with_height(m.r32(a + 0xB).wrapping_sub(m.r32(b + 0xB)), d)
}

/// 62EF7: how far heading `to` turns from `from` (both & 7FFh), the
/// shorter way; `side` gets 1 (turning up) or -1 when they differ.
pub fn turn(from: u32, to: u32, side: &mut u32) -> u32 {
    let a = from & 0x7FF;
    let b = to & 0x7FF;
    let d = b as i32 - a as i32;
    if b == a {
        0
    } else if d > 0x400 {
        *side = 0xFFFF_FFFF;
        a.wrapping_add(0x800 - b)
    } else if d >= 1 {
        *side = 1;
        b.wrapping_sub(a)
    } else if d < -0x400 {
        *side = 1;
        b.wrapping_add(0x800 - a)
    } else {
        *side = 0xFFFF_FFFF;
        a.wrapping_sub(b)
    }
}

/// 63DDC: the creatures that notice: `o` itself, and each one 6328F
/// says hears the camera at its distance (by its kind +43h, its flags
/// +40h bits 100h and 8), turn hostile and alert (+40h |= 108h, +1FDh =
/// 200).
pub fn alert(m: &mut Machine, h: &mut impl AttackHooks, o: u32) {
    let mut i: i32 = 0;
    while i < m.r32(CREATURE_COUNT) as i32 {
        let c = m.r32(CREATURES.wrapping_add(4 * i as u32));
        let cam = m.r32(CAMERA);
        let d = distance(m, c, cam);
        let b = c.wrapping_add(0x47);
        let hears = o == c || {
            let f = m.r16(b + 0x40) as u32;
            h.call(m, 0x6_328F, &[m.r8(b + 0x43) as u32, f & 0x100, d, f & 8]) != 0
        };
        if hears {
            m.w16(b + 0x40, m.r16(b + 0x40) | 0x108);
            m.w32(b + 0x1FD, 200);
        }
        i += 1;
    }
}

/// 99922: start door `d` moving (`closing` set: it closes). A door
/// already moving (+2Eh bit 6) is left (0). Opening a shut one (+2Eh
/// bit 7 clear) stamps +2Bh with the tick count | C0000000h, closing an
/// open one with | 40000000h; it joins the moving list, sounds (opening
/// only: 16Ah in a building, else 1Bh), creatures notice (63DDC), and
/// with [196297] set the thing's sound 64589(d, 10) plays.
pub fn set_moving(m: &mut Machine, h: &mut impl AttackHooks, d: u32, closing: u32) -> u32 {
    let flags = m.r8(d + 0x2E);
    if flags & 0x40 != 0 {
        return 0;
    }
    if flags & 0x80 != 0 && closing != 0 {
        let t = m.r32(0x46C) | 0x4000_0000;
        m.w32(d + 0x2B, t);
    } else if flags & 0x80 == 0 && closing == 0 {
        let t = m.r32(0x46C) | 0xC000_0000;
        m.w32(d + 0x2B, t);
    }
    let mut i: u32 = 0;
    while m.r32(MOVING.wrapping_add(4 * i)) != 0 {
        if m.faulted() {
            return 0;
        }
        i = i.wrapping_add(1);
    }
    m.w32(MOVING.wrapping_add(4 * i), d);
    if closing == 0 {
        let id = if m.r8(AREA) == 2 { 0x16A } else { 0x1B };
        h.sound(m, id, d, 100);
    }
    alert(m, h, 0);
    if m.r8(0x19_6297) != 0 {
        h.call(m, 0x6_4589, &[d, 10]);
    }
    1
}

/// 13981: the visit of 13A00: a key (item group 1Bh kind 3) whose dword
/// +6Bh is the door's kind and whose word +86h matches it too - the lock
/// level 13A00 stores at [190BE8] is never looked at (kept).
fn key_visit(m: &mut Machine, o: u32) {
    let b = o.wrapping_add(0x47);
    if m.r8(o) == 2
        && m.r16(b + 0x20) == 0x1B
        && m.r16(b + 0x22) == 3
        && m.r32(b + 0x24) == m.r32(KEY_KIND)
        && m.r16(b + 0x3F) == m.r16(KEY_KIND)
    {
        m.w32(FOUND, o);
    }
}

/// 13A00: the key below `owner` (post-order over its children, 8E3F7) to
/// a door of kind `kind` and lock `level`; the last one found, or 0.
pub fn find_key(m: &mut Machine, owner: u32, kind: u32, level: u32) -> u32 {
    m.w32(FOUND, 0);
    m.w32(KEY_KIND, kind);
    m.w32(KEY_LEVEL, level);
    let first = m.r32(owner + 0x3F);
    post_order(m, first, &mut |m, o| {
        key_visit(m, o);
        0
    });
    m.r32(FOUND)
}

/// 138E4: what the player makes of a lock of `level` (7CB4F): from 20 a
/// magically held one, else by Lockpicking less 5 a level: under 30, 35,
/// 45 the three hopeless lines, then one of the table at 183264 every 5 -
/// ten lines, and from 95 the magically held one again, which follows them
/// (kept; the fix LockHint keeps the chance to 5..95 and the lines to ten).
pub fn judge_lock(m: &mut Machine, h: &mut impl AttackHooks, level: u32) {
    judge_chance(m, h, level, 0)
}

/// `judge_lock` with `more` added to the chance.
fn judge_chance(m: &mut Machine, h: &mut impl AttackHooks, level: u32, more: i32) {
    let text = if level as i32 >= 0x14 {
        m.r32(0x18_328C)
    } else {
        let v = (m.r16(m.r32(PLAYER) + 0xEB) as i16 as i32).wrapping_sub((level as i32).wrapping_mul(5));
        let v = if m.fix(&crate::fixes::LOCK_HINT) { v.wrapping_add(more).clamp(5, 0x5E) } else { v };
        if v < 0x1E {
            m.r32(0x18_3258)
        } else if v < 0x23 {
            m.r32(0x18_325C)
        } else if v < 0x2D {
            m.r32(0x18_3260)
        } else {
            m.r32(0x18_3264u32.wrapping_add(((v - 0x2D) / 5).wrapping_mul(4) as u32))
        }
    };
    h.call(m, 0x7_CB4F, &[text]);
}

/// The hooks 1345E (click.rs) takes, for a door the attack works.
struct Lock<'a, H: AttackHooks>(&'a mut H);

impl<H: AttackHooks> crate::building::BuildingHooks for Lock<'_, H> {
    fn call(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
        unreachable!("1345E reaches no building flow")
    }
}

impl<H: AttackHooks> crate::click::ClickHooks for Lock<'_, H> {
    fn message(&mut self, m: &mut Machine, text: u32) {
        self.0.message(m, text);
    }
    fn lock_sound(&mut self, m: &mut Machine, obj: u32, kind: u32) {
        self.0.call(m, 0x6_4589, &[obj, kind]);
    }
    fn sound(&mut self, m: &mut Machine, id: u32, obj: u32, volume: u32) {
        self.0.sound(m, id, obj, volume);
    }
    fn far(&mut self, _: &mut Machine, _: u32) {
        unreachable!("1345E shows no far message")
    }
    fn notice(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("1345E shows no box")
    }
    fn quest_call(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
        unreachable!()
    }
    fn npc_id(&mut self, _: &mut Machine, _: u32) -> u32 {
        unreachable!()
    }
    fn person_name(&mut self, _: &mut Machine, _: u32) -> u32 {
        unreachable!()
    }
    fn cast(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) {
        unreachable!()
    }
    fn attack_call(&mut self, _: &mut Machine, _: u32, _: &[u32]) -> u32 {
        unreachable!("1345E reaches none of the attack's callees")
    }
    fn building(&mut self, _: &mut Machine, _: u32) -> u32 {
        unreachable!()
    }
    fn quest_building(&mut self, _: &mut Machine, _: u32) -> u32 {
        unreachable!()
    }
    fn guards(&mut self, _: &mut Machine, _: u32) {
        unreachable!()
    }
    fn door(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!()
    }
}

/// An open-lock spell waiting (player +89h bit 5) takes on door `d`
/// when 1..100 is at most its strength (+21Eh): unlocked, its lock level
/// now the player's level.
fn spell_unlocks(m: &mut Machine, d: u32) -> Option<bool> {
    let p = m.r32(PLAYER);
    if m.r8(p + 0x89) & 0x20 == 0 {
        return Some(false);
    }
    let strength = m.r8(p + 0x21E) as i32;
    if range(m, 1, 100)? > strength {
        return Some(false);
    }
    m.w8(d + 0x15, m.r8(d + 0x15) & 0xBF);
    let level = m.r8(m.r32(PLAYER) + 0x81) as u16;
    m.w16(d + 0x17, level);
    Some(true)
}

/// 7425E: work door or switch `d` (`stealing`: the player tries to
/// break in). An open one closes (99922(d, 1)); a waiting lock spell then
/// may lock it again. A shut one that is unlocked (no level, or +15h bit
/// 6) is locked by a waiting spell, or else opens (+16h bit 0 set). A
/// locked one opens to the owner of the building it is in, or in a
/// building that is open now (4B28C); else to a key the player carries
/// (13A00, which is used up, 8DA4D), the door then forced (+15h |= 140h).
/// Without a key: not stealing, a waiting open spell (player +89h bit 6,
/// cleared) opens it on 1..100 up to its strength, else "Spell effect
/// failed"; or the lock is judged (138E4). Stealing, the lock is picked
/// (1345E), and the guards are sent (crime 1) when 41347 says someone
/// saw, or on 1..300 under 100 less the player's Streetwise.
pub fn use_door(m: &mut Machine, h: &mut impl AttackHooks, d: u32, stealing: u32) -> Option<()> {
    m.guard(|m| use_door_(m, h, d, stealing))?
}

fn use_door_(m: &mut Machine, h: &mut impl AttackHooks, d: u32, stealing: u32) -> Option<()> {
    let flags = m.r16(d + 0x15);
    if flags & 0x100 != 0 {
        if set_moving(m, h, d, 1) != 0 {
            m.w8(d + 0x16, m.r8(d + 0x16) & 0xFE);
            spell_unlocks(m, d)?;
        }
        return Some(());
    }
    if m.r16(d + 0x17) == 0 || flags & 0x40 != 0 {
        if !spell_unlocks(m, d)? && set_moving(m, h, d, 0) != 0 {
            m.w8(d + 0x16, m.r8(d + 0x16) | 1);
        }
        return Some(());
    }
    let building = m.r32(BUILDING);
    let owner = m.r32(building + 0x14) == m.r32(m.r32(PLAYER) + 0x74);
    let may = owner || (m.r8(AREA) == 2 && crate::calendar::building_open(m, building)? != 0);
    if may && set_moving(m, h, d, 0) != 0 {
        m.w8(d + 0x16, m.r8(d + 0x16) | 1);
        return Some(());
    }
    let player = m.r32(PLAYER_OBJECT);
    let key = find_key(m, player, m.r32(d + 0x1F) >> 16, m.r16(d + 0x17) as u32);
    if key != 0 {
        if set_moving(m, h, d, 0) != 0 {
            delete_one(m, key)?;
            m.w16(d + 0x15, m.r16(d + 0x15) | 0x140);
        }
        return Some(());
    }
    if stealing == 0 {
        let p = m.r32(PLAYER);
        if m.r8(p + 0x89) & 0x40 == 0 {
            // (picked, this door takes 5 a level of the player's as well:
            // the original's hint leaves it out, LockHint counts it)
            let more = m.r8(p + 0x81) as i32 * 5;
            judge_chance(m, h, m.r16(d + 0x17) as u32, more);
            return Some(());
        }
        let strength = m.r8(p + 0x21E) as i32;
        m.w8(p + 0x89, m.r8(p + 0x89) & 0xBF);
        // fixes::OPEN_SPELL_LOCK_LEVEL: the spell opens a lock only up to
        // the caster's level (TEXT.RSC's Open); the original never looks
        let beyond = m.fix(&crate::fixes::OPEN_SPELL_LOCK_LEVEL) && m.r16(d + 0x17) > m.r8(p + 0x81) as u16;
        if !beyond && range(m, 1, 100)? <= strength && set_moving(m, h, d, 0) != 0 {
            m.w16(d + 0x15, m.r16(d + 0x15) | 0x140);
        } else {
            let text = m.r32(0x18_5097);
            h.message(m, text);
        }
        return Some(());
    }
    if crate::click::pick_lock(m, &mut Lock(h), d) != 0 && set_moving(m, h, d, 0) != 0 {
        m.w16(d + 0x15, m.r16(d + 0x15) | 0x140);
    }
    let seen = crate::guards::seen(m, &mut |m, a, b| h.call(m, 0x2_3C72, &[a, b]))? != 0;
    if seen || {
        let streetwise = m.r16(m.r32(PLAYER) + 0xFD) as i16 as i32;
        range(m, 1, 300)? < 100 - streetwise
    } {
        m.w8(CRIME, 1);
        h.call(m, 0x4_0C87, &[1]);
    }
    Some(())
}

/// The GuildHooks 70370 needs, from the attack's own.
struct Invite<'a, H: AttackHooks>(&'a mut H);

impl<H: AttackHooks> GuildHooks for Invite<'_, H> {
    fn infected(&mut self, m: &mut Machine) -> u32 {
        crate::damage::DamageHooks::infected(self.0, m)
    }
}

/// 1374D: pickpocket `o`. The chance is the player's Pickpocket (+F7h)
/// plus, against a creature (kind 12h), 5 a level the player is above
/// it; kept within 5..95 against rand() % 101. Caught: a creature wakes
/// everyone (2FBCC), "You are not successful", the guards come for crime
/// 0Ch, and a person (kind 35h) remembers (+1Ah bit 7). Else a second
/// roll under 33 finds nothing (message 2327h); otherwise rand() % 5 + 1
/// gold (player +85h) is taken, told in a box, and counts towards the
/// thieves' invitation (70370(5, 1)).
pub fn steal(m: &mut Machine, h: &mut impl AttackHooks, o: u32) -> Option<()> {
    m.guard(|m| steal_(m, h, o))
}

fn steal_(m: &mut Machine, h: &mut impl AttackHooks, o: u32) {
    let p = m.r32(PLAYER);
    let mut chance = m.r16(p + 0xF7) as i16 as i32;
    add_skill_uses(m, 0xF, 1);
    if m.r8(o) == 0x12 {
        let p = m.r32(PLAYER);
        chance = chance.wrapping_add((m.r8(p + 0x81) as i32 - m.r8(o + 0x47 + 0x81) as i32) * 5);
    }
    chance = chance.clamp(5, 0x5F);
    if rand(m) as i32 % 0x65 > chance {
        if m.r8(o) == 0x12 {
            wake_all(m);
        }
        let text = m.r32(0x18_333C);
        h.message(m, text);
        m.w8(CRIME, 0xC);
        h.call(m, 0x4_0C87, &[1]);
        if m.r8(o) == 0x35 {
            m.w8(o + 0x1A, m.r8(o + 0x1A) | 0x80);
        }
        return;
    }
    if (rand(m) as i32 % 0x65) < 0x21 {
        h.message_id(m, 0x2327, 1);
        return;
    }
    m.w16(0x17_8A08, 0xFA);
    m.w8(0x12_B508, 0x91);
    let gold = rand(m) as i32 % 5 + 1;
    let p = m.r32(PLAYER);
    m.w32(p + 0x85, m.r32(p + 0x85).wrapping_add(gold as u32));
    mc_site(m, 0x17_018C, 0x9B);
    let fmt = m.r32(0x18_3340);
    if sprintf_args(m, MESSAGE, fmt, &[gold as u32]).is_none() {
        return;
    }
    h.call(m, 0x3_EC2A, &[MESSAGE, 1]);
    count_toward(m, &mut Invite(h), 5, 1);
}

/// 97488: does the player carry arrows (972C7's kept stack, found by
/// 91D20 pre-order below the player)? `take` set: one is used - the
/// last deleted with its stack (8DA91), else the count +78h drops.
pub fn use_arrow(m: &mut Machine, take: u32) -> Option<u32> {
    m.w32(FOUND, 0);
    let first = m.r32(m.r32(PLAYER_OBJECT) + 0x3F);
    search(m, first, &mut |m, o| is_arrows(m, o));
    let a = m.r32(FOUND);
    if a == 0 {
        return Some(0);
    }
    if take != 0 {
        if m.r8(a + 0x78) == 1 {
            delete_tree(m, a)?;
        } else {
            m.w8(a + 0x78, m.r8(a + 0x78).wrapping_sub(1));
        }
    }
    Some(1)
}

/// 40BCD: how the area's creatures stand: 0 none listed; outside a town
/// (area kind not 1) 2; in town 1 when none is up and about (+241h is
/// 92h for each), 2 when all are, 3 when some.
pub fn creatures_about(m: &Machine) -> u32 {
    let n = m.r32(CREATURE_COUNT) as i32;
    if n == 0 {
        return 0;
    }
    if m.r8(AREA) != 1 {
        return 2;
    }
    let up = (0..n)
        .filter(|&i| m.r8(m.r32(CREATURES.wrapping_add(4 * i as u32)) + 0x241) != 0x92)
        .count() as i32;
    if up == 0 {
        1
    } else if up == n {
        2
    } else {
        3
    }
}

/// 41409: a person struck: seen by the guards (41347), they come for
/// crime 5; the person steps aside (401F1), and it counts towards the
/// Dark Brotherhood's invitation (70370(6, 5)).
fn strike_person(m: &mut Machine, h: &mut impl AttackHooks, p: u32) {
    // a fault in 41347 ends the original here (the latch stays set)
    let Some(seen) = crate::guards::seen(m, &mut |m, a, b| h.call(m, 0x2_3C72, &[a, b])) else {
        return;
    };
    if seen != 0 {
        m.w8(CRIME, 5);
        h.call(m, 0x4_0C87, &[1]);
    }
    h.call(m, 0x4_01F1, &[p]);
    count_toward(m, &mut Invite(h), 6, 5);
}

/// 733AD: `attacker` swings. The player is first added to the creature
/// list ([195B14] grows each swing - kept). Each listed creature of
/// another side within 5Ah is struck (2D62F; the player's blow with the
/// swinging hand's weapon, 13h + 2 x [19626A], after the struck one and
/// those hearing turn on it, 63DDC) when it stands within 0Ah, or when it
/// is less than 200 off the attacker's heading (62EF7; the player's turned
/// by [1959BC]) and in sight (23C72); a blow setting [1962B2] ends the
/// swing. The player striking nothing sounds the miss (2F9EE). Outside a
/// dungeon the player then strikes the people within 5Ah and less than
/// 200 off (2F490, 41409). Still nothing struck, the player hits what is
/// under the cursor (13F4B, sound 64589(5)): a door or switch (kind 20h)
/// within 64h, or a front door (2Bh) of a house (map kind number ending
/// 74). A locked one (level not 0, not forced) is bashed: Blunt Weapon
/// practice, the creatures notice, and under level 20 it bursts open on
/// 1..100 up to 20 less its level (99922, forced); doors of kinds C36Bh,
/// C36Dh and C371h wake the dungeon (2FBCC). Bashing a front door, on
/// 1..100 under 10 the house is broken into (its record +0Fh |= 10h,
/// 287BD, 87281), else when 1..100 is over Streetwise and 40BCD finds the
/// town's people up (bit 0 clear) the guards come (crime 0); either way
/// sound 9. Any other door is worked (7425E).
/// The front door's (87281's) hooks over AttackHooks: the messages and
/// the sound through the damage hooks, the rest by address.
struct AttackEnter<'a, H>(&'a mut H);

impl<H: AttackHooks> crate::archive::ArchiveHooks for AttackEnter<'_, H> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.call(m, 0x5_0069, &[msg]);
    }
}

impl<H: AttackHooks> crate::map::RegionHooks for AttackEnter<'_, H> {
    fn leave_area(&mut self, _: &mut Machine) {
        unreachable!("the front door leaves no area")
    }
    fn load_region(&mut self, _: &mut Machine, _: u32) {
        unreachable!("the front door loads no region")
    }
}

impl<H: AttackHooks> crate::enter::EnterHooks for AttackEnter<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x7_CBA1 => self.0.message(m, args[0]),
            0x3_F09F => self.0.message_id(m, args[0], args[1]),
            0x6_9938 => self.0.sound(m, args[0], args[1], args[2]),
            // 70370 (the lock picked: the thieves' invitation) is ported
            0x7_0370 => count_toward(m, &mut Invite(self.0), args[0], args[1]),
            // 138E4 (the lock judged) is ported
            0x1_38E4 => judge_lock(m, self.0, args[0]),
            _ => return self.0.call(m, addr, args),
        }
        0
    }
}

/// The map note's text hooks over AttackHooks.
struct AttackText<'a, H>(&'a mut H);

impl<H: AttackHooks> crate::text::TextHooks for AttackText<'_, H> {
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
    fn dir_stale(&mut self, m: &mut Machine) -> u16 {
        self.0.dir_stale(m)
    }
}

/// Where the port puts 733AD's pick buffer when the hooks don't say
/// (its own stand-in for the caller's stack).
pub const PICK_AT: u32 = crate::disk::SCRATCH + 0x6C00;

/// AttackHooks::pick's default: 733AD's 13F4B(A0h, 100, &buf) run for
/// real, the buffer (and what its stack held there) from `pick_buffer`,
/// XnGine's record from `screen_pick`; the flags and the object read
/// back from the buffer.
pub fn cursor_pick<H: AttackHooks + ?Sized>(m: &mut Machine, h: &mut H) -> (u32, u32) {
    let (out, stale) = h.pick_buffer(m);
    m.w32(out, stale[0]);
    m.w32(out.wrapping_add(4), stale[1]);
    let _ = crate::pick::pick(m, &mut PickVia(h), 0xA0, 100, out);
    (m.r32(out), m.r32(out.wrapping_add(4)))
}

/// The pick's view of AttackHooks.
struct PickVia<'a, H: ?Sized>(&'a mut H);

impl<H: AttackHooks + ?Sized> crate::pick::PickHooks for PickVia<'_, H> {
    fn screen_pick(&mut self, m: &mut Machine, x: u32, y: u32) -> u32 {
        self.0.screen_pick(m, x, y)
    }
}

pub fn swing(m: &mut Machine, h: &mut impl AttackHooks, attacker: u32) -> Option<()> {
    m.guard(|m| swing_(m, h, attacker))?
}

fn swing_(m: &mut Machine, h: &mut impl AttackHooks, attacker: u32) -> Option<()> {
    let player = m.r32(PLAYER_OBJECT);
    let side = m.r8(attacker + 0x270);
    let n = m.r32(CREATURE_COUNT);
    m.w32(CREATURE_COUNT, n.wrapping_add(1));
    m.w32(CREATURES.wrapping_add(n.wrapping_mul(4)), player);
    let mut struck = 0;
    let mut i: i32 = 0;
    while i < m.r32(CREATURE_COUNT) as i32 {
        if m.faulted() {
            return Some(());
        }
        let c = m.r32(CREATURES.wrapping_add(4 * i as u32));
        i += 1;
        if m.r8(c + 0x270) == side || c == attacker {
            continue;
        }
        let d = distance(m, attacker, c);
        if d as i32 > 0x5A {
            continue;
        }
        let off = if d as i32 <= 0xA {
            1
        } else {
            let hd = h.heading(m, m.r32(attacker + 7), m.r32(attacker + 0xF), m.r32(c + 7), m.r32(c + 0xF));
            m.w32(HEADING, hd);
            let mut out = hd;
            let facing = m.r16(attacker + 3) as i16 as i32 as u32;
            let facing = if attacker == player { facing.wrapping_add(m.r32(LOOK)) & 0x7FF } else { facing };
            turn(facing, hd, &mut out)
        };
        if (off as i32) < 200 && h.call(m, 0x2_3C72, &[attacker, c]) != 0 {
            if attacker == player {
                alert(m, h, c);
                let slot = m.r8(HAND) as u32 * 2 + 0x13;
                let stale = h.stale(m);
                blow(m, h, attacker, c, slot, stale)?;
                struck += 1;
            } else {
                let stale = h.stale(m);
                blow(m, h, attacker, c, 0x13, stale)?;
            }
        }
        if m.r8(SWING_STOP) != 0 {
            m.w8(SWING_STOP, 0);
            return Some(());
        }
    }
    if struck == 0 && attacker == player {
        let w = m.r32(m.r32(PLAYER) + m.r8(HAND) as u32 * 4 + 0x1BB);
        let block = if w == 0 { 0 } else { w.wrapping_add(0x47) };
        let id = miss_sound(m, block, 0xFFFF_FFFF);
        let cam = m.r32(CAMERA);
        h.sound(m, id, cam, 0x6E);
    }
    if attacker != player {
        return Some(());
    }
    let mut i: i32 = 0;
    while m.r8(AREA) != 3 && i < m.r32(PEOPLE_COUNT) as i32 {
        let at = PEOPLE.wrapping_add(4 * i as u32);
        i += 1;
        let p = m.r32(at);
        if p == 0 {
            continue;
        }
        if distance(m, attacker, p) as i32 > 0x5A {
            continue;
        }
        let hd = h.heading(m, m.r32(attacker + 7), m.r32(attacker + 0xF), m.r32(p + 7), m.r32(p + 0xF));
        m.w32(HEADING, hd);
        let mut out = hd;
        let facing = (m.r16(attacker + 3) as i16 as i32 as u32).wrapping_add(m.r32(LOOK)) & 0x7FF;
        if (turn(facing, hd, &mut out) as i32) < 200 {
            let p = m.r32(at);
            h.call(m, 0x2_F490, &[p, 0, 0xFFFF_FFFF]);
            let p = m.r32(at);
            strike_person(m, h, p);
            struck += 1;
        }
    }
    if struck != 0 {
        return Some(());
    }
    let (flags, d) = h.pick(m);
    if m.faulted() {
        return None; // the original stopped inside 13F4B
    }
    if flags & 1 == 0 {
        return Some(());
    }
    h.call(m, 0x6_4589, &[d, 5]);
    let kind = m.r8(d);
    if kind != 0x20 && kind != 0x2B {
        return Some(());
    }
    if kind == 0x2B && (m.r16(m.r32(LOCATION) + 2) as i32 >> 7) % 100 != 0x4A {
        return Some(());
    }
    if kind != 0x2B {
        let cam = m.r32(CAMERA);
        if across(m.r32(d + 7), m.r32(d + 0xF), m.r32(cam + 7), m.r32(cam + 0xF)) as i32 > 0x64 {
            return Some(());
        }
    }
    if kind != 0x2B && (m.r16(d + 0x17) == 0 || m.r16(d + 0x15) & 0x140 != 0) {
        return use_door_(m, h, d, 0);
    }
    if kind != 0x2B {
        add_skill_uses(m, 0x10, 1);
        alert(m, h, 0);
        let level = m.r16(d + 0x17) as i32;
        if level <= 0x13 && range(m, 1, 100)? <= 0x14 - level && set_moving(m, h, d, 0) != 0 {
            m.w16(d + 0x15, m.r16(d + 0x15) | 0x140);
        }
        let id = m.r32(d + 0x1F) >> 16;
        if id == 0xC36B || id == 0xC36D || id == 0xC371 {
            wake_all(m);
        }
    } else if range(m, 1, 100)? < 10 {
        let rec = building_record(m, d);
        if rec != 0 {
            m.w8(rec + 0xF, m.r8(rec + 0xF) | 0x10);
        }
        h.mark_place(m, d, rec)?;
        h.front_door(m, rec)?;
    } else {
        let streetwise = m.r16(m.r32(PLAYER) + 0xFD) as i16 as i32;
        if range(m, 1, 100)? > streetwise && creatures_about(m) & 1 == 0 {
            m.w8(CRIME, 0);
            h.call(m, 0x4_0C87, &[1]);
        }
    }
    h.sound(m, 9, d, 100);
    Some(())
}

/// 73F5D: the listed creature nearest (x, y, z) (the first of equals);
/// its distance goes to [195B84] (100000 for none).
pub fn nearest(m: &mut Machine, x: u32, y: u32, z: u32) -> u32 {
    let mut best = 100_000i32;
    let mut at = 0;
    let mut i: i32 = 0;
    while i < m.r32(CREATURE_COUNT) as i32 {
        let c = m.r32(CREATURES.wrapping_add(4 * i as u32));
        let d = with_height(m.r32(c + 0xB).wrapping_sub(y), across(m.r32(c + 7), m.r32(c + 0xF), x, z)) as i32;
        if d < best {
            at = i;
            best = d;
        }
        i += 1;
    }
    m.w32(NEAREST, best as u32);
    if best == 100_000 { 0 } else { m.r32(CREATURES.wrapping_add(4 * at as u32)) }
}

/// An arrow's object: 6Bh-byte kind 2 under `parent`, words +1Dh 3E6h and
/// +1Bh 0, the item of group 3 kind 12h, one in the stack (+78h).
fn new_arrow(m: &mut Machine, parent: u32) -> Option<u32> {
    let a = create_child(m, parent, 0, 0x6B)?;
    m.w8(a, 2);
    m.w16(a + 0x1D, 0x3E6);
    m.w16(a + 0x1B, 0);
    crate::itemgen::item_of_kind(m, &mut crate::itemgen::NoItemHooks, 3, 0x12, a + 0x47)?;
    m.w8(a + 0x78, 1);
    Some(a)
}

/// 73980: the player looses an arrow (one used, 97488; "You have no
/// arrows" when there is none): a new arrow under the camera's parent,
/// aimed 400h ahead along the camera's headings (CE70D, C2000), set off
/// from the camera 46h lower (10 more on foot: [195BF8] bit 0 clear),
/// flying (+19h 1; C2043(dir, A0h, pos)).
pub fn loose_arrow(m: &mut Machine, h: &mut impl AttackHooks) -> Option<()> {
    m.guard(|m| loose_arrow_(m, h))?
}

fn loose_arrow_(m: &mut Machine, h: &mut impl AttackHooks) -> Option<()> {
    if use_arrow(m, 1)? == 0 {
        h.message(m, 0x17_6184);
        return Some(());
    }
    let cam = m.r32(CAMERA);
    let a = new_arrow(m, m.r32(cam + 0x43))?;
    // A0040: the original clears its stack copy of the point
    crate::cstring::memset_at(m, crate::printf::SCRATCH_VA, 0, 0xC, 0x17_615C, 0x194, 4);
    let cam = m.r32(CAMERA);
    let p = h.ahead(m, m.r16(cam + 1) as i16 as i32 as u32, m.r16(cam + 3) as i16 as i32 as u32, 0x400);
    let to = [
        p[0].wrapping_add(m.r32(cam + 7)),
        p[1].wrapping_add(m.r32(cam + 0xB)),
        p[2].wrapping_add(m.r32(cam + 0xF)),
    ];
    h.aim(m, cam + 7, to, a + 0x8E);
    let cam = m.r32(CAMERA);
    m.w32(a + 7, m.r32(cam + 7));
    let mut y = m.r32(cam + 0xB).wrapping_sub(0x46);
    if m.r8(m.r32(0x19_5BF8)) & 1 == 0 {
        y = y.wrapping_sub(10);
    }
    m.w32(a + 0xB, y);
    m.w32(a + 0xF, m.r32(cam + 0xF));
    m.w16(a + 0x19, 1);
    h.call(m, 0xC_2043, &[a + 0x8E, 0xA0, a + 7]);
    Some(())
}

/// 73DF9: creature `from` looses an arrow at `to`: a new arrow under the
/// world, aimed at `to`'s point (C2000), level (+17h, +5 0), set off 3Ch
/// above `from`'s position, +19h 0 (a creature's), +2Bh 1, flying
/// (C2043).
pub fn creature_arrow(m: &mut Machine, h: &mut impl AttackHooks, from: u32, to: u32) -> Option<()> {
    m.guard(|m| {
        let a = new_arrow(m, m.r32(WORLD))?;
        let at = [m.r32(to + 7), m.r32(to + 0xB), m.r32(to + 0xF)];
        h.aim(m, from + 7, at, a + 0x8E);
        m.w16(a + 0x17, 0);
        m.w16(a + 5, 0);
        m.w32(a + 7, m.r32(from + 7));
        m.w32(a + 0xB, m.r32(from + 0xB).wrapping_sub(0x3C));
        m.w32(a + 0xF, m.r32(from + 0xF));
        m.w16(a + 0x19, 0);
        m.w32(a + 0x2B, 1);
        h.call(m, 0xC_2043, &[a + 0x8E, 0xA0, a + 7]);
        Some(())
    })?
}

/// Where 73B3E's stand-in for its stack copy of the arrow's next point
/// (ebp-34h) is kept: C2043 adds the step there.
pub const FLIGHT_AT: u32 = crate::printf::SCRATCH_VA + 0x40;

/// 73B3E: an arrow (kind 2, model 3E6h) a frame in flight; 1 while it
/// flies on, 0 when it is gone (7D6EA). Past 800h from the camera (C7FD9
/// with C7FF4) it is dropped; else its next point is its position 28h on
/// along its direction (+8Eh, C2043), and it moves there with collisions
/// (219B8 with its headings +1/+3 and 0; [196D64] bit 2 set). A
/// creature's arrow (+19h 0) within 7Dh of the camera after the move
/// strikes the player (the sound 69938(7, camera, 100), the blow 2D62F
/// with the player as both sides and slot 13h, the arrow given to the
/// player 972C7) and is gone; one that met something (219B8's flags 2 or
/// 8) is gone too. The player's arrow: a hit on a thing (2) sounds it
/// (64589(it, 5)); a hit on a creature (8, [195C48] of kind 12h) strikes
/// it as the player's blow and gives it the arrow; else the creature
/// nearest the arrow (73F5D) is struck the same way within 8Ch ([195B84])
/// - none at all drops the arrow, one further keeps it flying.
pub fn arrow_flight(m: &mut Machine, h: &mut impl AttackHooks, o: u32) -> Option<u32> {
    m.guard(|m| arrow_flight_(m, h, o))?
}

fn camera_distance(m: &Machine, o: u32) -> u32 {
    let cam = m.r32(CAMERA);
    let d = across(m.r32(cam + 7), m.r32(cam + 0xF), m.r32(o + 7), m.r32(o + 0xF));
    with_height(m.r32(cam + 0xB).wrapping_sub(m.r32(o + 0xB)), d)
}

/// The arrow strikes `target`: its sound, the player's blow (2D62F, slot
/// 13h, the player's object as attacker), the arrow given to `target`
/// (972C7, not deleted by it), and the arrow gone (7D6EA).
fn arrow_strikes(m: &mut Machine, h: &mut impl AttackHooks, o: u32, sound_at: u32, attacker: u32, target: u32) -> Option<u32> {
    h.sound(m, 7, sound_at, 100);
    let stale = h.stale(m);
    blow(m, h, attacker, target, 0x13, stale)?;
    crate::inventory::give_arrows(m, &mut crate::itemgen::NoItemHooks, target, o, 0)?;
    crate::money::queue_delete(m, o);
    Some(0)
}

fn arrow_flight_(m: &mut Machine, h: &mut impl AttackHooks, o: u32) -> Option<u32> {
    if camera_distance(m, o) as i32 > 0x800 {
        crate::money::queue_delete(m, o);
        return Some(0);
    }
    for k in [0, 4, 8] {
        m.w32(FLIGHT_AT + k, m.r32(o + 7 + k));
    }
    h.call(m, 0xC_2043, &[o + 0x8E, 0x28, FLIGHT_AT]);
    let a1 = m.r16(o + 1) as i16 as i32 as u32;
    let a3 = m.r16(o + 3) as i16 as i32 as u32;
    m.w8(0x19_6D64, m.r8(0x19_6D64) | 4);
    let p = [m.r32(FLIGHT_AT), m.r32(FLIGHT_AT + 4), m.r32(FLIGHT_AT + 8)];
    let met = h.call(m, 0x2_19B8, &[o, p[0], p[1], p[2], a1, a3, 0]);
    let player = m.r32(PLAYER_OBJECT);
    if m.r16(o + 0x19) == 0 {
        if (camera_distance(m, o) as i32) < 0x7D {
            let cam = m.r32(CAMERA);
            return arrow_strikes(m, h, o, cam, player, player);
        }
        if met & 0xA != 0 {
            crate::money::queue_delete(m, o);
            return Some(0);
        }
        return Some(1);
    }
    let hit = m.r32(HIT);
    if met & 2 != 0 {
        h.call(m, 0x6_4589, &[hit, 5]);
        crate::money::queue_delete(m, o);
        return Some(0);
    }
    if met & 8 != 0 && m.r8(hit) == 0x12 {
        return arrow_strikes(m, h, o, hit, player, hit);
    }
    let n = nearest(m, m.r32(o + 7), m.r32(o + 0xB), m.r32(o + 0xF));
    if n == 0 {
        crate::money::queue_delete(m, o);
        return Some(0);
    }
    if m.r32(NEAREST) as i32 > 0x8C {
        return Some(1);
    }
    arrow_strikes(m, h, o, n, player, n)
}

/// 72851: is the camera in a building (7DF35) of kind 0Fh that is shut
/// (+0Fh bit 1) with its time (+2) already passed by [195BF4]?
pub fn in_shut_building(m: &mut Machine) -> Option<u32> {
    m.guard(|m| {
        let cam = m.r32(CAMERA);
        let rec = building_record(m, cam);
        if rec == 0 || m.r8(rec + 0x18) != 0xF {
            return 0;
        }
        (m.r8(rec + 0xF) & 2 != 0 && m.r32(0x19_5BF4) > m.r32(rec + 2)) as u32
    })
}

/// The weapon's state by hand (dwords at +4 x hand): the weapon object,
/// the swing's direction, when it began, the frame timer, the picture,
/// the frame (or the bow's wait), the frame script (FFh-ended; 0 none),
/// and the frames left.
pub const WEAPON_OBJECT: u32 = 0x1A_4A30;
pub const SWING_DIR: u32 = 0x1A_4A38;
pub const SWING_TIME: u32 = 0x1A_4A48;
pub const FRAME_TIMER: u32 = 0x1A_4A50;
pub const PICTURE: u32 = 0x1A_4A58;
pub const FRAME: u32 = 0x1A_4A60;
pub const SCRIPT: u32 = 0x1A_4A68;
pub const FRAMES_LEFT: u32 = 0x1A_4A70;
/// The bow's frame script, and the one a downward hand-to-hand swing gets.
pub const BOW_SCRIPT: u32 = 0x18_75B7;
pub const KICK_SCRIPT: u32 = 0x18_75AE;
/// The game clock in ticks, and the ticks this frame took.
const TICKS: u32 = 0x13_43C0;
const FRAME_TICKS: u32 = 0x19_5AB0;
/// The light table the weapon is drawn with, and its base.
const SHADE: u32 = 0x19_5B80;
const SHADE_BASE: u32 = 0x1A_A600;
/// Input flags: [1940D6] bit 6 the attack held; [1940DA] bit 6 and
/// [1940DB] bit 5 keep the weapon down.
const INPUT: u32 = 0x19_40D6;

fn hand_at(m: &Machine, table: u32) -> u32 {
    table.wrapping_add(m.r8(HAND) as u32 * 4)
}

/// How far the weapon sits down the screen: 0 on foot ([195BF8] word
/// bit 0), else less the word +6 of [195B68].
fn bob(m: &Machine) -> u32 {
    if m.r16(m.r32(0x19_5BF8)) & 1 != 0 { 0 } else { (m.r16(m.r32(0x19_5B68) + 6) as u32).wrapping_neg() }
}

/// 72AC7: start a swing of hand `hand` from the mouse's move ([195F64],
/// [195F66]) while the attack is held (42F0F(21h)), when it went 2Dh
/// and more: its time, its direction (C808D's heading / 80h) picks the
/// swing (18755E), the to-hit and damage words (18756E, 18758E); a
/// downward swing (2) of an empty hand kicks (script 1875AE; the hand
/// read at +1BBh + 8 x [19626A] - kept). Five frames to go; 1 when
/// started.
pub fn start_swing(m: &mut Machine, h: &mut impl AttackHooks, hand: u32) -> u32 {
    if h.call(m, 0x4_2F0F, &[0x21]) == 0 {
        return 0;
    }
    let dx = m.r16(0x19_5F64) as i16 as i32 as u32;
    let dy = m.r16(0x19_5F66) as i16 as i32 as u32;
    if (across(0, 0, dx, dy) as i32) < 0x2D {
        return 0;
    }
    m.w32(SWING_TIME.wrapping_add(hand.wrapping_mul(4)), m.r32(TICKS));
    let dir = (h.heading(m, 0, 0, dx, dy) as i32 >> 7) as u32;
    let kind = m.r8(0x18_755E_u32.wrapping_add(dir));
    m.w32(SWING_DIR.wrapping_add(hand.wrapping_mul(4)), kind as u32);
    m.w16(0x1A_4B7A, m.r16(0x18_756E_u32.wrapping_add(dir.wrapping_mul(2))));
    m.w16(0x1A_4B7C, m.r16(0x18_758E_u32.wrapping_add(dir.wrapping_mul(2))));
    let held = m.r8(HAND) as u32;
    if kind == 2 && m.r32(m.r32(PLAYER) + held * 8 + 0x1BB) == 0 {
        m.w32(hand_at(m, SCRIPT), KICK_SCRIPT);
        m.w32(hand_at(m, FRAME), 0);
    } else {
        m.w32(hand_at(m, SCRIPT), 0);
    }
    m.w32(FRAMES_LEFT.wrapping_add(hand.wrapping_mul(4)), 5);
    1
}

/// 72C23: the bow's frame while the attack is held and the hand is
/// free ([19597C] by hand 0). Past 200 the frame is the wait after a
/// shot, run down by the frame's ticks (back to 0 under 200). Else
/// (200 starts over) on frame byte 3 the string is drawn once the attack
/// key comes up ([196279] bit 1 clear, [12AC00] bit 1 set: sound 6, next
/// frame); otherwise on to the next frame, which looses the arrow on 5
/// (73980, 7242F(-11)), and on 7 starts the wait (100 less the player's
/// +2Ch, x 10, + 1000) without drawing. The frame is drawn (CB39A).
pub fn bow_frame(m: &mut Machine, h: &mut impl AttackHooks) -> Option<()> {
    if m.r8(INPUT) & 0x40 == 0 || m.r32(hand_at(m, 0x19_597C)) != 0 {
        return Some(());
    }
    let frame = hand_at(m, FRAME);
    if m.r32(frame) as i32 > 200 {
        m.w32(frame, m.r32(frame).wrapping_sub(m.r32(FRAME_TICKS)));
        if (m.r32(frame) as i32) < 200 {
            m.w32(frame, 0);
        }
        return Some(());
    }
    if m.r32(frame) == 200 {
        m.w32(frame, 0);
    }
    let byte = |m: &Machine| m.r8(m.r32(hand_at(m, SCRIPT)).wrapping_add(m.r32(hand_at(m, FRAME))));
    if byte(m) == 3 {
        if m.r8(0x19_6279) & 2 == 0 && m.r8(0x12_AC00) & 2 != 0 {
            let cam = m.r32(CAMERA);
            h.sound(m, 6, cam, 100);
            let f = hand_at(m, FRAME);
            m.w32(f, m.r32(f).wrapping_add(1));
        }
    } else {
        let f = hand_at(m, FRAME);
        m.w32(f, m.r32(f).wrapping_add(1));
        if byte(m) == 5 {
            loose_arrow_(m, h)?;
            h.call(m, 0x7_242F, &[0xFFFF_FFF5]);
        }
        if byte(m) == 7 {
            let wait = (100 - m.r16(m.r32(PLAYER) + 0x2C) as i16 as i32).wrapping_mul(10) + 1000;
            m.w32(hand_at(m, FRAME), wait as u32);
            return Some(());
        }
    }
    let hand = m.r8(HAND) as u32;
    let off = bob(m);
    let (pic, b) = (m.r32(hand_at(m, PICTURE)), byte(m) as u32);
    h.call(m, 0xC_B39A, &[pic, b, off, hand]);
    Some(())
}

/// 72E85: the weapon's frame, when the hand is free, not paralysed
/// (player +89h bit 0), nothing up ([1789F8] negative, no spell held
/// [195B40], [196272] clear, [1940DA] bit 6 clear), the weapon drawn
/// ([1A4A58]) and up ([1940DB] bit 5 clear) and the attack held. A bow
/// draws from the arrows (97488(0); none: "You have no arrows", the
/// attack let go) through 72C23. Otherwise the weapon's light table
/// follows its object's +7Fh; at rest it is drawn (CB473) and a swing
/// may start (72AC7, the frame timer 1). Swinging, both hands' timers
/// run down and the frame is drawn (CB381, CB39A: the script's byte or
/// 5 less the frames left); when the hand's timer runs out it restarts
/// (115 less the player's +2Ch, x 3), a frame passes (the script's FFh
/// ends it, else two frames are left) and on the script's 4 (or, with no
/// script, three frames left) the blow falls: the player takes the
/// camera's place and swings (733AD, 7242F(-11)). The light table is
/// put back.
pub fn weapon_frame(m: &mut Machine, h: &mut impl AttackHooks) -> Option<()> {
    m.guard(|m| weapon_frame_(m, h))?
}

fn weapon_frame_(m: &mut Machine, h: &mut impl AttackHooks) -> Option<()> {
    let p = m.r32(PLAYER);
    if m.r32(hand_at(m, 0x19_597C)) != 0
        || m.r8(p + 0x89) & 1 != 0
        || m.r16(0x17_89F8) as i16 >= 0
        || m.r32(0x19_5B40) != 0
        || m.r8(0x19_6272) != 0
        || m.r8(0x19_40DA) & 0x40 != 0
        || m.r32(hand_at(m, PICTURE)) == 0
        || m.r8(0x19_40DB) & 0x20 != 0
        || m.r8(INPUT) & 0x40 == 0
    {
        return Some(());
    }
    if m.r32(hand_at(m, SCRIPT)) == BOW_SCRIPT {
        if use_arrow(m, 0)? == 0 {
            h.call(m, 0x7_CB4F, &[0x17_6184]);
            m.w8(INPUT, m.r8(INPUT) & 0xBF);
        } else {
            bow_frame(m, h)?;
        }
        return Some(());
    }
    let weapon = m.r32(hand_at(m, WEAPON_OBJECT));
    if weapon != 0 {
        let shade = m.r32(SHADE_BASE).wrapping_add((m.r8(weapon + 0x7F) as u32) << 8);
        m.w32(SHADE, shade);
    }
    if m.r8(INPUT) & 0x40 != 0 && m.r32(hand_at(m, FRAMES_LEFT)) == 0 {
        let pic = m.r32(hand_at(m, PICTURE));
        let off = bob(m);
        h.call(m, 0xC_B473, &[pic, off]);
    }
    if m.r32(hand_at(m, FRAMES_LEFT)) == 0 {
        m.w32(hand_at(m, FRAME_TIMER), 1);
        let hand = m.r8(HAND) as u32;
        start_swing(m, h, hand);
        m.w32(SHADE, m.r32(SHADE_BASE));
        return Some(());
    }
    for t in [FRAME_TIMER, FRAME_TIMER + 4] {
        if m.r32(t) as i32 > 0 {
            m.w32(t, m.r32(t).wrapping_sub(m.r32(FRAME_TICKS)));
        }
    }
    let hand = m.r8(HAND) as u32;
    let off = bob(m);
    let script = m.r32(hand_at(m, SCRIPT));
    let shown = if script != 0 {
        m.r8(script.wrapping_add(m.r32(hand_at(m, FRAME)))) as u32
    } else {
        5u32.wrapping_sub(m.r32(hand_at(m, FRAMES_LEFT)))
    };
    let (pic, dir) = (m.r32(hand_at(m, PICTURE)), m.r32(hand_at(m, SWING_DIR)));
    let at = h.call(m, 0xC_B381, &[pic, dir, off]);
    h.call(m, 0xC_B39A, &[at, shown, off, hand]);
    if m.r32(hand_at(m, FRAME_TIMER)) as i32 <= 0 {
        let wait = (0x73 - m.r16(m.r32(PLAYER) + 0x2C) as i16 as i32).wrapping_mul(3);
        m.w32(hand_at(m, FRAME_TIMER), wait as u32);
        m.w32(hand_at(m, SWING_TIME), m.r32(TICKS));
        let left = hand_at(m, FRAMES_LEFT);
        m.w32(left, m.r32(left).wrapping_sub(1));
        let f = hand_at(m, FRAME);
        m.w32(f, m.r32(f).wrapping_add(1));
        let byte = |m: &Machine| m.r8(m.r32(hand_at(m, SCRIPT)).wrapping_add(m.r32(hand_at(m, FRAME))));
        if m.r32(hand_at(m, SCRIPT)) != 0 {
            let left = if byte(m) == 0xFF { 0 } else { 2 };
            m.w32(hand_at(m, FRAMES_LEFT), left);
        }
        let falls = if m.r32(hand_at(m, SCRIPT)) != 0 { byte(m) == 4 } else { m.r32(hand_at(m, FRAMES_LEFT)) == 3 };
        if falls {
            let (cam, player) = (m.r32(CAMERA), m.r32(PLAYER_OBJECT));
            for k in [7, 0xB, 0xF] {
                m.w32(player + k, m.r32(cam + k));
            }
            for k in [1, 3, 5] {
                m.w16(player + k, m.r16(cam + k));
            }
            swing_(m, h, player)?;
            h.call(m, 0x7_242F, &[0xFFFF_FFF5]);
        }
    }
    m.w32(SHADE, m.r32(SHADE_BASE));
    Some(())
}
