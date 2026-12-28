//! The Engine's movement, line of sight and collisions: the routines the
//! game reaches by address that are ported - colstuff.c's (collide.rs),
//! a missile's frame of flight (missile.rs) and XnGine's direction and
//! step (xnvec.rs) - run for real instead of answering by default.
//!
//! The callers hand buffers by value (the hooks' convention: a point as
//! its three dwords); they are put back into memory here, at `BUF`, the
//! port's stand-in for the caller's stack. What these reach beyond their
//! rules goes back to `Defaults::answer`.

use crate::engine::Defaults;
use crate::machine::Machine;

/// The callers' buffers: a point or a move (7 dwords), and headings.
const BUF: u32 = 0x3E_DE00;
const ANGLES: u32 = BUF + 0x40;
/// 23EC2's reach in the missile code (5BCDE, 5C1CA: EBX 41h).
const SPOT_REACH: i32 = 0x41;

/// The routine at `addr` for real, or None when it isn't one of these.
pub fn answer(d: &mut Defaults, m: &mut Machine, addr: u32, args: &[u32]) -> Option<u32> {
    let a = |i: usize| args.get(i).copied().unwrap_or(0);
    let put = |m: &mut Machine, at: u32, from: usize, n: usize| {
        for i in 0..n {
            m.w32(at + 4 * i as u32, a(from + i));
        }
    };
    let r = match addr {
        // 82609(w): a wall's texture climbable (walk.rs); C7FD9: XnGine's
        // distance across (attack::across)
        0x8_2609 => Some(crate::walk::climbable(a(0)) as u32),
        0xC_7FD9 => Some(crate::attack::across(a(0), a(1), a(2), a(3))),
        // CE6D4(a, angle): a times the sine (xnvec.rs; the screen shake's
        // offset, frame::shake)
        0xC_E6D4 => Some(crate::xnvec::sine_times(m, a(0), a(1))),
        // 23C72(a, b): the line of sight
        0x2_3C72 => crate::collide::sight(m, d, a(0), a(1)),
        // 2455D(o): the floor under o over the whole world
        0x2_455D => crate::collide::floor_under(m, d, a(0)),
        // 234AE(o): what stands under o
        0x2_34AE => crate::collide::under(m, d, a(0)),
        // 9A915(x, z): the dungeon block under the point (a creature
        // moves under it as it walks; by default 0 left it parentless)
        0x9_A915 => Some(crate::objcode::grid_at(m, a(0), a(1))),
        // 23D16: the creature nearest the camera
        0x2_3D16 => {
            crate::collide::nearest(m);
            Some(0)
        }
        // 23EC2(o, x, y, z): a creature at the point
        0x2_3EC2 => {
            put(m, BUF, 1, 3);
            Some(crate::collide::creature_at(m, a(0), BUF, SPOT_REACH) as u32)
        }
        // 2257C(o, 0, to x y z, turn a b c, table, ECX): a creature's move
        // with collisions, its seven dwords put back (+1Ch, a word of the
        // caller's stack the record's flags are read from, 0: a front end
        // has no stack); (o, 0, &move, 0) given the record in memory
        0x2_257C => {
            let mv = if args.len() >= 9 {
                put(m, BUF, 2, 7);
                m.w32(BUF + 0x1C, 0);
                BUF
            } else {
                a(2)
            };
            crate::collide::creature_move(m, d, a(0), mv)
        }
        // 219B8(o, x, y, z, h1, h3, h5): a missile's move
        0x2_19B8 => {
            put(m, BUF, 1, 3);
            put(m, ANGLES, 4, 3);
            crate::collide::missile(m, d, a(0), BUF, ANGLES)
        }
        // 5C448(spell, 0): a frame of a missile's flight (nonzero: over)
        0x5_C448 => crate::missile::fly(m, &mut Flying(d), a(0)),
        // 5BCDE(spell): the player's held missile let go
        0x5_BCDE => crate::missile::let_go(m, &mut Flying(d), a(0)).map(|_| 0),
        // 74024(&pick, obj): activate what was picked (a held spell let
        // go, a touch spell laid on a creature, a door, ...); the pick's
        // buffer is walk.rs's
        // 73B3E(obj): an arrow a frame in flight (attack.rs; 830C7's
        // record 3E6h): 0 when it is gone
        0x7_3B3E => {
            let mut b = crate::frame::ByCall::new(d);
            crate::attack::arrow_flight(m, &mut b, a(0))
        }
        // 99922(door, closing): a door started moving (a creature walking
        // into a shut one, collide.rs): nonzero when it moves
        0x9_9922 => {
            let mut b = crate::frame::ByCall::new(d);
            Some(crate::attack::set_moving(m, &mut b, a(0), a(1)))
        }
        // 74024(obj, pick): the pick's buffer 80A72's caller left it in
        // (walk.rs), else the walk's frame's
        0x7_4024 => {
            let mut b = crate::frame::ByCall::new(d);
            let pick = if args.len() > 1 { a(1) } else { crate::walk::CLICK_BUF };
            crate::building::activate(m, &mut b, pick, a(0)).map(|_| 0)
        }
        // 75F48(&pick, obj): a creature clicked (a held touch spell laid on
        // it within reach, then described or stolen from by the mode)
        0x7_5F48 => crate::click::click_creature(m, &mut Clicking(d), a(1)).map(|_| 0),
        // the other clicks 74024 hands on by the picked object's kind
        // (&pick, obj): an item, a person (NPC), a switch, a chest, a
        // building's door (the last acting click's record a stack word
        // the front end has none of: 0), a corpse, a person-like flat
        0x7_5E08 => crate::click::click_item(m, &mut Clicking(d), a(1)).map(|_| 0),
        0x7_5EA2 => crate::click::click_npc(m, &mut Clicking(d), a(1)).map(|_| 0),
        0x7_5FFF => crate::click::click_switch(m, &mut Clicking(d), a(1)).map(|_| 0),
        0x7_6460 => crate::click::click_chest(m, &mut Clicking(d), a(1)).map(|_| 0),
        0x7_6088 => crate::click::click_door(m, &mut Clicking(d), a(0), a(1), 0).map(|_| 0),
        0x7_62B6 => crate::click::click_corpse(m, &mut Clicking(d), a(1)).map(|_| 0),
        0x7_63C6 => crate::click::click_person(m, &mut Clicking(d), a(1)).map(|_| 0),
        // 62700(creature, 0, state): a creature's animation state (ai.rs;
        // the click, time, arrival and quest hook sets reach it by address)
        0x6_2700 => {
            let mut b = crate::frame::ByCall::new(d);
            Some(crate::ai::act(m, &mut b, a(0), a(2)))
        }
        // 13F4B(x, y, &out): what is under the screen point (pick.rs),
        // through XnGine's pick of the last frame's S-buffer (12A608);
        // the click's (walk.rs: x, y only) into its buffer
        0x1_3F4B => {
            let out = if args.len() > 2 { a(2) } else { crate::walk::CLICK_BUF };
            crate::pick::pick(m, &mut Picking(d), a(0), a(1), out)
        }
        // 12A608(x, y): the record the last frame drew at the point
        0x12_A608 => crate::xnpick::pick(m, &mut Picking(d), a(0), a(1)),
        // C2000(from, x, y, z, out): the direction
        0xC_2000 => {
            put(m, BUF, 1, 3);
            crate::xnvec::direction(m, a(0), BUF, a(4))
        }
        // C2043(dir, len, p): the step added to p
        0xC_2043 => crate::xnvec::step(m, a(0), a(1), a(2)),
        _ => return None,
    };
    Some(r.unwrap_or(0))
}

/// A missile's flight over the Engine's defaults (back through
/// `Defaults::answer`, so its collisions and sight run for real too).
struct Flying<'a>(&'a mut Defaults);

impl crate::missile::MissileHooks for Flying<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.answer(m, addr, args)
    }
}

/// Picking over the Engine's defaults: XnGine's pick and the pictures'
/// headers (135DE4, view.rs's route) by address.
struct Picking<'a>(&'a mut Defaults);

impl crate::pick::PickHooks for Picking<'_> {
    fn screen_pick(&mut self, m: &mut Machine, x: u32, y: u32) -> u32 {
        self.0.answer(m, 0x12_A608, &[x, y])
    }
}

impl crate::xnpick::XnPickHooks for Picking<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.answer(m, addr, args)
    }
}

/// A click handler's hooks over the Engine's defaults: the cast of a held
/// spell runs for real (5ABE6, enginecast.rs), the building record is the
/// port's; the rest goes back to `Defaults::answer` by address.
pub(crate) struct Clicking<'a>(pub(crate) &'a mut Defaults);

impl Clicking<'_> {
    fn by(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.answer(m, addr, args)
    }
}

impl crate::building::BuildingHooks for Clicking<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by(m, addr, args)
    }
}

impl crate::click::ClickHooks for Clicking<'_> {
    fn message(&mut self, m: &mut Machine, text: u32) {
        self.by(m, 0x7_CBA1, &[text]);
    }
    fn far(&mut self, m: &mut Machine, text: u32) {
        self.by(m, 0x7_CB4F, &[text]);
    }
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32) {
        self.by(m, 0x3_EC2A, &[text, flag]);
    }
    fn lock_sound(&mut self, m: &mut Machine, obj: u32, kind: u32) {
        self.by(m, 0x6_4589, &[obj, kind]);
    }
    fn sound(&mut self, m: &mut Machine, id: u32, obj: u32, volume: u32) {
        self.by(m, 0x6_9938, &[id, obj, volume]);
    }
    fn quest_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by(m, addr, args)
    }
    fn npc_id(&mut self, m: &mut Machine, npc: u32) -> u32 {
        self.by(m, 0x5_9973, &[npc])
    }
    fn person_name(&mut self, m: &mut Machine, npc: u32) -> u32 {
        self.by(m, 0x8_B48B, &[npc])
    }
    fn cast(&mut self, m: &mut Machine, spell: u32, target: u32, forced: u32) {
        self.by(m, 0x5_ABE6, &[spell, target, forced]);
    }
    fn attack_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by(m, addr, args)
    }
    fn building(&mut self, m: &mut Machine, obj: u32) -> u32 {
        crate::qinit::building_record(m, obj)
    }
    fn quest_building(&mut self, m: &mut Machine, code: u32) -> u32 {
        self.by(m, 0x1_490D, &[code])
    }
    fn guards(&mut self, m: &mut Machine, n: u32) {
        self.by(m, 0x4_0C87, &[n]);
    }
    fn door(&mut self, m: &mut Machine, a: u32, obj: u32) {
        self.by(m, 0x7_653C, &[a, obj]);
    }
}
