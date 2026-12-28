//! The game's frame (main.c 1025B..10EA6): the per-frame order of the
//! game's systems, the player's per-frame figures (10585), the camera
//! (10B11) and the screen shake (10EA6).
//!
//! 1025B calls some seventy routines in a fixed order, the debug stage
//! word [18DBFC] marking the steps. The ported ones run for real here:
//! the guards' countdown 40F7F, real time 4AB52 (time passing), the
//! creatures 61E9B, a pending answer 303F1, the guild invitations 70496,
//! the camera's vehicle 8DD46, the player's figures 10585, the weapon's
//! frame 72E85 and breath 72517, and through them the swing 733AD,
//! damage 2E914, the guards 40C87, the lycanthropy test 67270, hearing 6328F, the polar point CE6E2,
//! the animation state 62700, the building record 7DF35 and leaving the
//! region's area 86314. Everything else - the renderer, sound, input,
//! the engine and the unported systems - goes to `FrameHooks::call` by
//! address. The spellmaker's frame 37014, the court's step 2118B and
//! starting a picked quest 4C242 run as their ports, their hooks by
//! address (docs/rounds/routing-3.md). The screens' frames
//! run as their ports (the character sheet, book reader, logbook, bank,
//! spellbook, options, item maker, magic-item list, click.c's screens and
//! popup, the conversation), and so do the small per-frame routines of
//! framemisc.rs, the text panel and the rumour ticker.
//!
//! `ByCall` is the adapter that gives the ported routines their hook
//! sets: each hook is the call it stands for, `FrameHooks::call(addr,
//! args)` with the routine's register arguments in order; a callee that
//! fills a buffer on the stack (CE70D) answers through `call_out`. The
//! swing's cursor pick 13F4B, a hurt person's flash 2F490 and knock-back
//! 2F72F run for real (attack.rs, missile.rs, damage.rs).

use crate::ai::{self, AiHooks, Move};
use crate::archive::ArchiveHooks;
use crate::attack::{self, AttackHooks};
use crate::combat::BlowHooks;
use crate::creature::CreatureHooks;
use crate::damage::{self, DamageHooks, HitHooks};
use crate::enter::{self, EnterHooks};
use crate::clickscreen;
use crate::guards::{self, GuardHooks};
use crate::itemgen::ItemHooks;
use crate::linkframe::{self, LinkHooks};
use crate::machine::Machine;
use crate::map::RegionHooks;
use crate::monster::MonsterHooks;
use crate::qinit;
use crate::rest::{self, RestHooks};
use crate::time::{self, TimeHooks};

/// What the frame reaches outside the ported rules.
pub trait FrameHooks {
    /// The routine at `addr` called with `args` (EAX, EDX, EBX, ECX, then
    /// the stack); its EAX.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// The same for a message (3F09F), a message box (3EC2A) and a file
    /// loaded (6CB53) from the frame's own routines: `call`, but that the
    /// harness logs them by their first argument alone (some callers give
    /// the box's kind, some do not), which its test's hooks do here.
    fn show(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.call(m, addr, args)
    }
    /// The same for a routine that answers in EDX:EAX (7E350): (EAX, EDX).
    fn call2(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> (u32, u32);
    /// The same for a routine that fills the dwords of a buffer on the
    /// caller's stack (CE70D): the buffer's contents in `out`.
    fn call_out(&mut self, m: &mut Machine, addr: u32, args: &[u32], out: &mut [u32]) -> u32;
    /// The dword a routine finds uninitialised in its frame, left by what
    /// ran there before: 63512's ebp-0Ch, 2D62F's ebp-2Ch; for 13F4B, at
    /// each cursor pick, 733AD's buffer address then the two dwords its
    /// stack held there.
    fn stale(&mut self, m: &mut Machine, addr: u32) -> u32;
    /// The screen frames whose hooks are drawing and input (the spellbook
    /// 4193C, options 433DA, the item maker 56004, the magic-item list
    /// 5D876, the potion maker 8F31F): a front end with its own drawing and input runs the frame
    /// at `addr` itself and answers true. The default (false) runs the
    /// port here, its hooks by address (`ByCall`).
    fn screen(&mut self, _m: &mut Machine, _addr: u32) -> bool {
        false
    }
}

const STAGE: u32 = 0x18_DBFC;
const PLAYER: u32 = 0x19_5BE0;
const PLAYER_OBJECT: u32 = 0x19_5AA0;
const CAMERA: u32 = 0x19_5AA4;
/// The vehicle the camera rides with (a kind-12h object), or 0.
const VEHICLE: u32 = 0x19_5A88;
/// The frame's length (ms).
const FRAME: u32 = 0x19_5AB0;
/// The creatures move at all.
const AWAKE: u32 = 0x18_7CA8;
/// The area kind: 1 outdoors, 2 a building, 3 a dungeon.
const AREA: u32 = 0x17_89FA;
const MODE: u32 = 0x19_6274;
const TICKS: u32 = 0x46C;

/// The ported routines' hook sets on a `FrameHooks`. `failed` is set when
/// a ported routine reached through a hook faulted (a hook cannot answer
/// None); the frame then stops there.
pub struct ByCall<'a, H: FrameHooks> {
    pub h: &'a mut H,
    pub failed: bool,
}

impl<'a, H: FrameHooks> ByCall<'a, H> {
    pub fn new(h: &'a mut H) -> Self {
        ByCall { h, failed: false }
    }

    /// A message's (3F09F) or a message box's (3EC2A) kind goes with it: 2
    /// is the box with the line typed (the hours to rest, the tavern's
    /// days), 5 the yes/no; a caller that gives none means 1.
    /// A call of address 0 (a handler never set: the spellmaker's pick
    /// callback, a button's) is where the original runs into low memory
    /// and never returns: the frame stops there, as a bound (gen_frame.py
    /// stops the original on arriving at 0).
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if addr == 0 {
            m.bound_stop();
            self.failed = true;
            return 0;
        }
        match addr {
            0x3_F09F | 0x3_EC2A | 0x6_CB53 => self.h.show(m, addr, args),
            _ => self.h.call(m, addr, args),
        }
    }

    fn real<T: Default>(&mut self, r: Option<T>) -> T {
        r.unwrap_or_else(|| {
            self.failed = true;
            T::default()
        })
    }

    /// 40C87(now): the guards, run for real.
    fn guards(&mut self, m: &mut Machine, now: u32) -> u32 {
        let r = guards::send(m, self, now);
        self.real(r);
        0
    }

    /// The calls the ported routines make by address: the ported ones
    /// among them run for real.
    fn by_address(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        match addr {
            0x4_0C87 => self.guards(m, a(0)),
            0x7_33AD => {
                let r = attack::swing(m, self, a(0));
                self.real(r);
                0
            }
            0x7_3DF9 => {
                let r = attack::creature_arrow(m, self, a(0), a(1));
                self.real(r);
                0
            }
            0x2_E914 => {
                let r = damage::apply_damage(m, self, a(0), a(1) as i32, a(2));
                self.real(r) as u32
            }
            0x6_328F => {
                let r = ai::hears(m, a(0), a(1), a(2), a(3));
                self.real(r)
            }
            0x2_F490 => {
                // the swing's hurt person (2F490(p, 0, -1)): the flash, run for real
                let r = crate::missile::flash(m, self, a(0), a(1), a(2));
                self.real(r);
                0
            }
            _ => self.call(m, addr, args),
        }
    }
}

impl<H: FrameHooks> AiHooks for ByCall<'_, H> {
    fn heading(&mut self, m: &mut Machine, x0: u32, z0: u32, x1: u32, z1: u32) -> u32 {
        self.call(m, 0xC_808D, &[x0, z0, x1, z1])
    }
    fn collide(&mut self, m: &mut Machine, obj: u32, to: &Move, flag: u32) {
        let [x, y, z] = to.to;
        let [a, b, c] = to.turn;
        self.call(m, 0x2_257C, &[obj, 0, x, y, z, a, b, c, to.table, flag]);
    }
    fn sight(&mut self, m: &mut Machine, a: u32, b: u32) -> u32 {
        self.call(m, 0x2_3C72, &[a, b])
    }
    fn sound(&mut self, m: &mut Machine, id: u32, obj: u32, volume: u32) {
        self.call(m, 0x6_9938, &[id, obj, volume]);
    }
    fn block_at(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        self.call(m, 0x9_A915, &[x, z])
    }
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by_address(m, addr, args)
    }
    fn stale(&mut self, m: &mut Machine) -> u32 {
        self.h.stale(m, 0x6_3512)
    }
}

impl<H: FrameHooks> TimeHooks for ByCall<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by_address(m, addr, args)
    }
    /// The world update's rumours are stubs: the frame's world has no
    /// RUMOR.DAT.
    fn real_rumours(&self) -> bool {
        false
    }
}

impl<H: FrameHooks> ArchiveHooks for ByCall<'_, H> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.call(m, 0x5_0069, &[msg]);
    }
}

impl<H: FrameHooks> ItemHooks for ByCall<'_, H> {
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.call(m, 0x6_0430, &[item, arg]);
    }
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.call(m, 0x6_077F, &[item, arg]);
    }
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        self.call(m, 0x5_F75B, &[item, kind]);
    }
}

impl<H: FrameHooks> MonsterHooks for ByCall<'_, H> {
    fn outfitted(&mut self, m: &mut Machine, creature: u32) {
        self.call(m, 0x4_D195, &[creature]);
    }
}

impl<H: FrameHooks> CreatureHooks for ByCall<'_, H> {
    fn texture(&mut self, m: &mut Machine, id: u32) -> u32 {
        self.call(m, 0x13_5D00, &[id, 5, 0])
    }
    fn texture_wait(&mut self, m: &mut Machine) {
        self.call(m, 0x13_5E39, &[]);
    }
    fn extra_pictures(&mut self, m: &mut Machine, id: u32) {
        self.call(m, 0xC_DC99, &[id]);
    }
    fn animation(&mut self, m: &mut Machine, creature: u32) {
        // 62700(creature, 0, 30h): the state is EBX
        ai::act(m, self, creature, 0x30);
    }
    fn treasure_extra(&mut self, m: &mut Machine, creature: u32) {
        self.call(m, 0x6_14FB, &[creature]);
    }
    fn place(&mut self, m: &mut Machine, creature: u32) -> u32 {
        self.call(m, 0x7_7960, &[creature, 0x60, 0x12C])
    }
}

impl<H: FrameHooks> GuardHooks for ByCall<'_, H> {
    fn heading(&mut self, m: &mut Machine, x0: u32, z0: u32, x1: u32, z1: u32) -> u32 {
        self.call(m, 0xC_808D, &[x0, z0, x1, z1])
    }
    fn place_guard(&mut self, m: &mut Machine, guard: u32) -> u32 {
        self.call(m, 0x7_7960, &[guard, 0x200, 0x800])
    }
    fn dress(&mut self, m: &mut Machine, person: u32) {
        self.call(m, 0x4_10D7, &[person]);
    }
    fn polar(&mut self, m: &mut Machine, angle: u32, radius: u32, x: u32, z: u32) {
        let (px, pz) = ai::polar(m, angle, radius);
        m.w32(x, px);
        m.w32(z, pz);
    }
    fn ground(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        self.call(m, 0x14_B45B, &[x, z])
    }
    fn free_spot(&mut self, m: &mut Machine, person: u32, x: u32, z: u32) -> u32 {
        self.call(m, 0x4_083A, &[person, x, z])
    }
}

impl<H: FrameHooks> crate::spawn::SpawnHooks for ByCall<'_, H> {
    fn place_near(&mut self, m: &mut Machine, creature: u32) -> u32 {
        self.call(m, 0x7_7960, &[creature, 0x180, 0x300])
    }
}

impl<H: FrameHooks> crate::missile::MissileHooks for ByCall<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        ByCall::call(self, m, addr, args)
    }
}

impl<H: FrameHooks> crate::sweep::SweepHooks for ByCall<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        ByCall::call(self, m, addr, args)
    }
    /// 78566 runs, with the class word it finds on its stack (`stale`).
    fn create(&mut self, m: &mut Machine, obj: u32, kind: u32) -> Option<()> {
        let stale = self.h.stale(m, 0x7_8566);
        crate::creature::create(m, self, obj, kind, stale)
    }
    fn collide(&mut self, m: &mut Machine, obj: u32, to: &Move) {
        AiHooks::collide(self, m, obj, to, 0);
    }
}

impl<H: FrameHooks> crate::potionmaker::PotionHooks for ByCall<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        ByCall::call(self, m, addr, args)
    }
}

impl<H: FrameHooks> crate::spellbook::IconHooks for ByCall<'_, H> {
    fn icon(&mut self, m: &mut Machine, x: u32, y: u32, frame: u32) {
        ByCall::call(self, m, 0xC_D20E, &[x, y, frame]);
    }
}

impl<H: FrameHooks> crate::hud::HudHooks for ByCall<'_, H> {
    fn blit(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32, flag: u32) {
        ByCall::call(self, m, 0x14_4ED8, &[x, y, w, h, src, flag]);
    }
    fn bar(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32) {
        ByCall::call(self, m, 0x14_4F68, &[x, y, w, h, src]);
    }
    fn picture(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32) {
        ByCall::call(self, m, 0x14_4FB4, &[x, y, w, h, src]);
    }
    fn heading(&mut self, m: &mut Machine, x0: u32, z0: u32, x1: u32, z1: u32) -> u32 {
        ByCall::call(self, m, 0xC_808D, &[x0, z0, x1, z1])
    }
}

// The four screens' frames (logbook 6A75C, bank 6B6BB, book reader
// 59C84, character sheet 3B59E) run for real; what they open, close,
// load and a button's handler go by address. A handler is called with no
// argument the port passes (the original's EAX is the button's offset).

impl<H: FrameHooks> crate::text::TextHooks for ByCall<'_, H> {
    fn hint(&mut self, m: &mut Machine, alt: u32) -> Option<u32> {
        Some(ByCall::call(self, m, 0x1_664A, &[alt]))
    }
    fn error(&mut self, m: &mut Machine, msg: u32) {
        ByCall::call(self, m, 0x5_0069, &[msg]);
    }
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32> {
        Some(ByCall::call(self, m, 0x2_CE9E, &[name, kind, other]))
    }
    fn building_npc(&mut self, m: &mut Machine, building: u32) -> u32 {
        ByCall::call(self, m, 0x3_42E3, &[building])
    }
    fn spell_name(&mut self, m: &mut Machine) -> Option<u32> {
        Some(ByCall::call(self, m, 0x3_7856, &[]))
    }
}

impl<H: FrameHooks> crate::logbook::LogHooks for ByCall<'_, H> {
    fn open(&mut self, m: &mut Machine, forced: u32) -> u32 {
        ByCall::call(self, m, 0x6_A683, &[forced])
    }
    fn key(&mut self, m: &mut Machine) {
        ByCall::call(self, m, 0x6_A852, &[]);
    }
    fn button(&mut self, m: &mut Machine, handler: u32, _: u32) {
        ByCall::call(self, m, handler, &[]);
    }
    fn picture(&mut self, m: &mut Machine, name: u32) {
        ByCall::call(self, m, 0x5_A1C8, &[name]);
    }
}

impl<H: FrameHooks> crate::bankscreen::BankScreenHooks for ByCall<'_, H> {
    fn open(&mut self, m: &mut Machine, forced: u32) -> u32 {
        ByCall::call(self, m, 0x6_B376, &[forced])
    }
    fn close(&mut self, m: &mut Machine) {
        ByCall::call(self, m, 0x6_B510, &[]);
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        ByCall::call(self, m, 0x6_9938, &[sound, source, volume]);
    }
    fn button(&mut self, m: &mut Machine, handler: u32, _: u32) {
        ByCall::call(self, m, handler, &[]);
    }
    fn view(&mut self, m: &mut Machine, count: u32, records: u32) {
        ByCall::call(self, m, 0x6_C29B, &[count, records]);
    }
}

impl<H: FrameHooks> crate::book::ReaderHooks for ByCall<'_, H> {
    fn picture(&mut self, m: &mut Machine, name: u32) {
        ByCall::call(self, m, 0x5_A1C8, &[name]);
    }
    fn close(&mut self, m: &mut Machine) {
        ByCall::call(self, m, 0x5_9E2B, &[]);
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        ByCall::call(self, m, 0x6_9938, &[sound, source, volume]);
    }
    fn button(&mut self, m: &mut Machine, handler: u32, _: u32) {
        ByCall::call(self, m, handler, &[]);
    }
}

impl<H: FrameHooks> crate::charsheet::SheetHooks for ByCall<'_, H> {
    fn open(&mut self, m: &mut Machine, forced: u32) -> u32 {
        ByCall::call(self, m, 0x3_B1F3, &[forced])
    }
    fn doll(&mut self, m: &mut Machine, x: u32, y: u32) {
        ByCall::call(self, m, 0x5_8E15, &[x, y]);
    }
    fn close(&mut self, m: &mut Machine) {
        ByCall::call(self, m, 0x3_B436, &[]);
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        ByCall::call(self, m, 0x6_9938, &[sound, source, volume]);
    }
    /// The handler with its button's number in EAX (3C8B2, the attribute
    /// arrows, reads it).
    fn button(&mut self, m: &mut Machine, handler: u32, n: u32) {
        ByCall::call(self, m, handler, &[n]);
    }
    fn palette(&mut self, m: &mut Machine, n: u32) {
        ByCall::call(self, m, 0xC_DD81, &[n]);
    }
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32) {
        ByCall::call(self, m, 0x3_EC2A, &[text, flag]);
    }
}

// The screens a front end may run itself (`FrameHooks::screen`): by
// default the ports, every hook the call it stands for. A picture record
// is drawn by 144FB4 from its own x, y, width and height.

impl<H: FrameHooks> crate::disease::ScheduleHooks for ByCall<'_, H> {
    fn message(&mut self, m: &mut Machine, text: u32) {
        ByCall::call(self, m, 0x7_CBA1, &[text]);
    }
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32) {
        ByCall::call(self, m, 0x3_EC2A, &[text, flag]);
    }
    fn paper_doll(&mut self, m: &mut Machine) {
        ByCall::call(self, m, 0x5_8E15, &[0, 0]);
    }
    fn hands(&mut self, m: &mut Machine) {
        ByCall::call(self, m, 0x7_28D2, &[]);
    }
}

impl<H: FrameHooks> crate::spellbook::BookHooks for ByCall<'_, H> {
    fn open(&mut self, m: &mut Machine, forced: u32) -> u32 {
        ByCall::call(self, m, 0x4_17C8, &[forced])
    }
    fn picture(&mut self, m: &mut Machine, pic: u32) {
        let w = |m: &Machine, at: u32| m.r16(pic.wrapping_add(at)) as u32;
        let (x, y, ww, hh) = (w(m, 0), w(m, 2), w(m, 4), w(m, 6));
        ByCall::call(self, m, 0x14_4FB4, &[x, y, ww, hh, pic.wrapping_add(0xC)]);
    }
    fn text(&mut self, m: &mut Machine, text: u32, x: u32, y: u32, a: u32, b: u32) {
        ByCall::call(self, m, 0x7_CA1F, &[text, x, y, a, b]);
    }
    fn font(&mut self, m: &mut Machine, n: u32) {
        ByCall::call(self, m, 0x12_DB50, &[n]);
    }
    fn poll(&mut self, m: &mut Machine, list: u32) -> u32 {
        ByCall::call(self, m, 0x7_D53F, &[list])
    }
    fn show(&mut self, m: &mut Machine, record: u32) {
        ByCall::call(self, m, 0x4_1E7D, &[record]);
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        ByCall::call(self, m, 0x6_9938, &[sound, source, volume]);
    }
    fn say(&mut self, m: &mut Machine, text: u32) {
        ByCall::call(self, m, 0x7_CBA1, &[text]);
    }
    fn broadcast(&mut self, m: &mut Machine, kind: u32, obj: u32) {
        ByCall::call(self, m, 0x4_BC43, &[kind, obj]);
    }
    fn cast(&mut self, m: &mut Machine, spell: u32, target: u32, forced: u32) {
        ByCall::call(self, m, 0x5_ABE6, &[spell, target, forced]);
    }
}

impl<H: FrameHooks> crate::picklist::PickHooks for ByCall<'_, H> {
    fn blit(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, pic: u32) {
        ByCall::call(self, m, 0x14_4E84, &[x, y, w, h, pic, 0]);
    }
}

impl<H: FrameHooks> crate::spellbook::ShelfHooks for ByCall<'_, H> {
    fn button(&mut self, m: &mut Machine, handler: u32) {
        ByCall::call(self, m, handler, &[]);
    }
    fn help(&mut self, m: &mut Machine, id: u32, flag: u32) {
        ByCall::call(self, m, 0x3_F09F, &[id, flag]);
    }
    fn key(&mut self, m: &mut Machine, code: u32) -> u32 {
        ByCall::call(self, m, 0x4_2F0F, &[code])
    }
    fn not_ready(&mut self, m: &mut Machine, text: u32) {
        ByCall::call(self, m, 0x7_CB4F, &[text]);
    }
    fn load(&mut self, m: &mut Machine, name: u32) -> u32 {
        ByCall::call(self, m, 0x6_CB53, &[name, 0])
    }
    /// 41D27's wait on escape, by its address.
    fn release_key(&mut self, m: &mut Machine) {
        ByCall::call(self, m, 0x4_1D27, &[]);
    }
    fn mouse(&mut self, m: &mut Machine) {
        ByCall::call(self, m, 0x12_B136, &[]);
    }
    fn back(&mut self, m: &mut Machine, addr: u32, args: &[u32]) {
        ByCall::call(self, m, addr, args);
    }
}

impl<H: FrameHooks> crate::item::ItemHooks for ByCall<'_, H> {
    /// 3A0C0: the spell's cost, for real.
    fn spell_cost(&mut self, m: &mut Machine, spell: u32, caster: u32) -> u32 {
        crate::spell::spell_cost(m, spell, caster).unwrap_or(0) as u32
    }
}

impl<H: FrameHooks> crate::itemmaker::MakerHooks for ByCall<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        ByCall::call(self, m, addr, args)
    }
}

impl<H: FrameHooks> crate::options::OptionsHooks for ByCall<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        ByCall::call(self, m, addr, args)
    }
}

impl<H: FrameHooks> crate::icons::IconsHooks for ByCall<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        ByCall::call(self, m, addr, args)
    }
}

/// The travel map's frame: its callees by address.
impl<H: FrameHooks> crate::travelmap::MapHooks for ByCall<'_, H> {
    fn open(&mut self, m: &mut Machine, forced: u32) -> u32 {
        self.call(m, 0x9_A993, &[forced])
    }
    fn message(&mut self, m: &mut Machine, id: u32, arg: u32) {
        self.call(m, 0x3_F09F, &[id, arg]);
    }
    fn question(&mut self, m: &mut Machine, id: u32) {
        self.call(m, 0x7_DDC9, &[id]);
    }
    fn plan(&mut self, m: &mut Machine) {
        self.call(m, 0x9_CC3F, &[]);
    }
    fn button(&mut self, m: &mut Machine, handler: u32, n: u32) {
        self.call(m, handler, &[n]);
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        self.call(m, 0x6_9938, &[sound, source, volume]);
    }
    fn flush(&mut self, m: &mut Machine) {
        self.call(m, 0x14_2790, &[]);
    }
    fn field(&mut self, m: &mut Machine, buf: u32, n: u32) {
        self.call(m, 0x8_C566, &[buf, n]);
    }
    fn message_box(&mut self, m: &mut Machine, s: u32, kind: u32) {
        self.call(m, 0x3_EC2A, &[s, kind]);
    }
    fn release_key(&mut self, m: &mut Machine, at: u32) {
        self.call(m, at, &[]);
    }
}

impl<H: FrameHooks> crate::damage::ScreenHooks for ByCall<'_, H> {
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.call(m, addr, args)
    }
}

/// The court's hooks by address (its step 2118B runs for real; leaving
/// the building and the blocks it builds are the ports').
impl<H: FrameHooks> crate::crime::CrimeHooks for ByCall<'_, H> {
    fn load_image(&mut self, m: &mut Machine, name: u32, b: u32) -> u32 {
        self.call(m, 0x6_CB53, &[name, b])
    }
    fn show(&mut self, m: &mut Machine, a: u32) {
        self.call(m, 0xC_DD81, &[a]);
    }
    fn message(&mut self, m: &mut Machine, id: u32, a: u32) {
        self.call(m, 0x3_F09F, &[id, a]);
    }
    fn after_walk(&mut self, m: &mut Machine) {
        self.call(m, 0x7_D723, &[]);
    }
    fn ask(&mut self, m: &mut Machine, args: [u32; 7]) {
        self.call(m, 0x7_D62B, &args);
    }
    fn faction_event(&mut self, m: &mut Machine, faction: u32, delta: u32) {
        self.call(m, 0x1_B470, &[faction, delta]);
    }
    fn release(&mut self, m: &mut Machine, ptr: u32, file: u32, line: u32) {
        self.call(m, 0xA_0024, &[ptr, file, line]);
    }
    fn delete_object(&mut self, m: &mut Machine, obj: u32) {
        self.call(m, 0x8_DA91, &[obj]);
    }
}

/// The conversation's hooks by address (its screen 14EA8 runs for real;
/// the talk logic is converse.rs's). 174C3's stale colour is the stack
/// word it would read.
impl<H: FrameHooks> crate::talk::TalkHooks for ByCall<'_, H> {
    fn message(&mut self, m: &mut Machine, id: u32) {
        self.call(m, 0x3_F09F, &[id]);
    }
    fn question(&mut self, m: &mut Machine, id: u32) {
        self.call(m, 0x3_F09F, &[id, 5]);
    }
    fn notice(&mut self, m: &mut Machine, text: u32) {
        self.call(m, 0x7_CBA1, &[text]);
    }
    fn person_block(&mut self, m: &mut Machine, obj: u32) -> u32 {
        self.call(m, 0x5_9973, &[obj])
    }
    fn distance(&mut self, m: &mut Machine, x1: u32, z1: u32, x2: u32, z2: u32) -> u32 {
        self.call(m, 0xC_7FD9, &[x1, z1, x2, z2])
    }
    fn line_of_sight(&mut self, m: &mut Machine, a: u32, b: u32) -> u32 {
        self.call(m, 0x2_3C72, &[a, b])
    }
    fn send_guards(&mut self, m: &mut Machine, reason: u32) {
        self.guards(m, reason);
    }
    fn mode(&mut self, m: &mut Machine, n: u32) {
        self.call(m, 0x12_DB50, &[n]);
    }
    fn load_image(&mut self, m: &mut Machine, name: u32) -> u32 {
        self.call(m, 0x6_CB53, &[name])
    }
    fn draw_text(&mut self, m: &mut Machine, text: u32, x: u32, y: u32, colour: Option<u32>, width: u32) {
        let c = colour.unwrap_or_else(|| self.h.stale(m, 0x1_74C3));
        self.call(m, 0x7_CA1F, &[text, x, y, c, width]);
    }
    fn drain(&mut self, m: &mut Machine) {
        self.call(m, 0x12_B136, &[]);
    }
    fn pressed(&mut self, m: &mut Machine, code: u32) -> u32 {
        self.call(m, 0x7_D068, &[code])
    }
}

impl<H: FrameHooks> crate::talkscreen::TalkScreenHooks for ByCall<'_, H> {
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.call(m, addr, args)
    }
}

/// The library pick's own calls (39C09) by address.
impl<H: FrameHooks> crate::spellmaker::PickHooks for ByCall<'_, H> {
    fn popup(&mut self, m: &mut Machine, list: u32) {
        self.call(m, 0x7_D3CA, &[list]);
    }
    fn input(&mut self, m: &mut Machine) {
        self.call(m, 0x4_25F2, &[]);
    }
    fn mouse(&mut self, m: &mut Machine) {
        self.call(m, 0x12_B136, &[]);
    }
    fn answer(&mut self, m: &mut Machine) -> u32 {
        self.call(m, 0x7_D5D9, &[])
    }
    fn pointer(&mut self, m: &mut Machine, x: u32, y: u32) {
        self.call(m, 0x12_B2D3, &[x, y]);
    }
    fn present(&mut self, m: &mut Machine, args: [u32; 4]) {
        self.call(m, 0xA_1023, &[args[0], args[1], args[2], args[3], 0x618, 4]);
    }
}

/// The spellmaker's hooks by address (its frame 37014 runs for real), the
/// registers in order as gen_spellmaker.py logs them: 7CA1F's colour and
/// CE31C's stack argument, 7D62B's three, are not passed.
impl<H: FrameHooks> crate::spellmaker::SpellmakerHooks for ByCall<'_, H> {
    fn release_key(&mut self, m: &mut Machine) {
        self.call(m, 0x3_7740, &[]);
    }
    fn message(&mut self, m: &mut Machine, id: u32, arg: u32) {
        self.call(m, 0x3_F09F, &[id, arg]);
    }
    fn notice(&mut self, m: &mut Machine, text: u32, arg: u32) {
        self.call(m, 0x3_EC2A, &[text, arg]);
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        self.call(m, 0x6_9938, &[sound, source, volume]);
    }
    fn list(&mut self, m: &mut Machine, items: u32) {
        self.call(m, 0x7_D24F, &[items]);
    }
    fn pick(&mut self, m: &mut Machine) -> u32 {
        self.call(m, 0x3_9C09, &[])
    }
    fn help_text(&mut self, m: &mut Machine, id: u32) {
        self.call(m, 0x3_F181, &[id]);
    }
    fn blit(&mut self, m: &mut Machine, pic: u32) {
        self.call(m, 0xC_B552, &[pic]);
    }
    fn redraw(&mut self, m: &mut Machine) {
        self.call(m, 0x3_F358, &[]);
    }
    fn cursor(&mut self, m: &mut Machine, x: u32, y: u32) {
        self.call(m, 0x12_B49E, &[x, y]);
    }
    fn text(&mut self, m: &mut Machine, text: u32, x: u32, y: u32, a: u32, b: u32) {
        self.call(m, 0x7_CA1F, &[text, x, y, a, b]);
    }
    fn number(&mut self, m: &mut Machine, rect: [u32; 4], value: u32) {
        self.call(m, 0x7_CAEB, &[rect[0], rect[1], rect[2], rect[3], value]);
    }
    fn font(&mut self, m: &mut Machine, n: u32) {
        self.call(m, 0x12_DB50, &[n]);
    }
    fn image(&mut self, m: &mut Machine, src: u32, dst: u32, w: u32, h: u32) {
        self.call(m, 0xC_E31C, &[src, dst, w, h]);
    }
    fn icon(&mut self, m: &mut Machine, x: u32, y: u32, icon: u32) {
        self.call(m, 0xC_D20E, &[x, y, icon]);
    }
    fn label(&mut self, m: &mut Machine, text: u32, w: u32, y: u32) {
        self.call(m, 0x5_A5D2, &[text, w, y]);
    }
    fn tips(&mut self, m: &mut Machine) {
        self.call(m, 0x7_EC8F, &[5, 0x16, 0x12, 0x17_B23F]);
    }
    fn poll_list(&mut self, m: &mut Machine) -> u32 {
        self.call(m, 0x3_92AD, &[])
    }
    fn menu(&mut self, m: &mut Machine, id: u32) {
        self.call(m, 0x7_D62B, &[id]);
    }
    fn button(&mut self, m: &mut Machine, handler: u32, arg: u32) {
        self.call(m, handler, &[arg]);
    }
}

impl<H: FrameHooks> crate::qcom::QcomHooks for ByCall<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by_address(m, addr, args)
    }
}

impl<H: FrameHooks> crate::qinit::QinitHooks for ByCall<'_, H> {
    /// 78566's class word from 3323C's stack.
    fn foe_stale(&mut self, m: &mut Machine) -> u32 {
        self.h.stale(m, 0x7_8566)
    }
}

impl<H: FrameHooks> crate::building::BuildingHooks for ByCall<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        ByCall::call(self, m, addr, args)
    }
}

impl<H: FrameHooks> RestHooks for ByCall<'_, H> {
    fn message(&mut self, m: &mut Machine, id: u32) {
        self.call(m, 0x3_F09F, &[id]);
    }
    fn notice(&mut self, m: &mut Machine, text: u32, kind: u32) {
        self.call(m, 0x3_EC2A, &[text, kind]);
    }
    fn sound(&mut self, m: &mut Machine, id: u32, obj: u32, vol: u32) {
        self.call(m, 0x6_9938, &[id, obj, vol]);
    }
    fn draw_breath(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32) {
        self.call(m, 0x14_4D00, &[x, y, w, h]);
    }
    fn building(&mut self, m: &mut Machine, object: u32) -> u32 {
        qinit::building_record(m, object)
    }
    fn warn(&mut self, m: &mut Machine, n: u32) {
        self.guards(m, n);
    }
    fn load_image(&mut self, m: &mut Machine, name: u32) -> u32 {
        self.call(m, 0x6_CB53, &[name])
    }
}

impl<H: FrameHooks> HitHooks for ByCall<'_, H> {
    fn disease(&mut self, m: &mut Machine, target: u32, table: u32) {
        self.call(m, 0x6_5937, &[target, table]);
    }
    fn has_effect(&mut self, m: &mut Machine, target: u32, effect: u32) -> u32 {
        self.call(m, 0x5_B772, &[target, effect])
    }
    fn add_effect(&mut self, m: &mut Machine, attacker: u32, target: u32, effect: u32) {
        self.call(m, 0x5_AAE4, &[attacker, target, effect]);
    }
    fn black_out(&mut self, m: &mut Machine, target: u32) {
        self.call(m, 0x2_F369, &[target]);
    }
}

impl<H: FrameHooks> DamageHooks for ByCall<'_, H> {
    fn guards_near(&mut self, m: &mut Machine) -> u32 {
        self.call(m, 0x4_0AFD, &[])
    }
    fn surrender(&mut self, m: &mut Machine, flag: u32) -> Option<()> {
        self.call(m, 0x4_0FC1, &[flag]);
        Some(())
    }
    fn open_case(&mut self, m: &mut Machine, crime: u32) -> Option<()> {
        self.call(m, 0x2_0C87, &[crime]);
        Some(())
    }
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.call(m, addr, args)
    }
    fn faction_event(&mut self, m: &mut Machine, faction: u32, delta: u32) {
        self.call(m, 0x1_B470, &[faction, delta]);
    }
    fn message_id(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.call(m, 0x3_F09F, &[id, flag]);
    }
    /// 2F490(obj, 0, 2): the flash, run for real.
    fn hurt_effect(&mut self, m: &mut Machine, obj: u32) {
        let r = crate::missile::flash(m, self, obj, 0, 2);
        self.real(r);
    }
    fn player_hurt(&mut self, m: &mut Machine, amount: i32) {
        self.call(m, 0x2_F3FA, &[amount as u32]);
    }
    fn transform(&mut self, m: &mut Machine, item: u32, obj: u32) {
        self.call(m, 0x7_97E2, &[item, obj]);
    }
    fn quest_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by_address(m, addr, args)
    }
    fn sound(&mut self, m: &mut Machine, id: u32, obj: u32, vol: u32) {
        self.call(m, 0x6_9938, &[id, obj, vol]);
    }
    fn message(&mut self, m: &mut Machine, text: u32) {
        self.call(m, 0x7_CBA1, &[text]);
    }
    fn loot(&mut self, m: &mut Machine, obj: u32, place: u32) {
        let mut a = vec![obj, 0];
        a.extend((0..7).map(|i| m.r32(place + 4 * i)));
        a.push(0);
        self.call(m, 0x2_257C, &a);
    }
    fn break_item(&mut self, m: &mut Machine, item: u32) -> Option<()> {
        self.call(m, 0x9_6F95, &[item]);
        Some(())
    }
    fn infected(&mut self, m: &mut Machine) -> u32 {
        crate::disease::is_werebeast(m) as u32
    }
    fn strike_cast(&mut self, m: &mut Machine, spell: u32, target: u32) {
        self.call(m, 0x5_A9F8, &[spell, target]);
    }
    fn strike_effect(&mut self, m: &mut Machine, attacker: u32, target: u32, spell: u32) {
        self.call(m, 0x5_AAE4, &[attacker, target, spell]);
    }
}

// knock-back (2F72F) is BlowHooks' default: damage::knock_back for real
impl<H: FrameHooks> BlowHooks for ByCall<'_, H> {
    fn wear(&mut self, m: &mut Machine, item: u32, dealt: i32) {
        self.call(m, 0x6_01ED, &[item, dealt as u32]);
    }
}

impl<H: FrameHooks> AttackHooks for ByCall<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by_address(m, addr, args)
    }
    /// 287BD by its address (this caller's generator stubs it)
    fn mark_place(&mut self, m: &mut Machine, door: u32, rec: u32) -> Option<()> {
        self.call(m, 0x2_87BD, &[door, rec]);
        Some(())
    }
    fn heading(&mut self, m: &mut Machine, x0: u32, z0: u32, x1: u32, z1: u32) -> u32 {
        self.call(m, 0xC_808D, &[x0, z0, x1, z1])
    }
    // the cursor pick (13F4B) is AttackHooks' default, run for real:
    // 733AD's buffer and the two dwords its stack held there are the
    // original's, as `stale` gives them (13F4B's three words a call)
    fn pick_buffer(&mut self, m: &mut Machine) -> (u32, [u32; 2]) {
        let out = self.h.stale(m, 0x1_3F4B);
        let s0 = self.h.stale(m, 0x1_3F4B);
        let s1 = self.h.stale(m, 0x1_3F4B);
        (out, [s0, s1])
    }
    fn screen_pick(&mut self, m: &mut Machine, x: u32, y: u32) -> u32 {
        self.call(m, 0x12_A608, &[x, y])
    }
    fn ahead(&mut self, m: &mut Machine, h1: u32, h3: u32, len: u32) -> [u32; 3] {
        let mut out = [0; 3];
        self.h.call_out(m, 0xC_E70D, &[h1, h3, len], &mut out);
        out
    }
    fn aim(&mut self, m: &mut Machine, from: u32, to: [u32; 3], out: u32) {
        self.call(m, 0xC_2000, &[from, to[0], to[1], to[2], out]);
    }
    fn stale(&mut self, m: &mut Machine) -> i32 {
        self.h.stale(m, 0x2_D62F) as i32
    }
}

impl<H: FrameHooks> RegionHooks for ByCall<'_, H> {
    fn leave_area(&mut self, m: &mut Machine) {
        let r = enter::leave_region(m, self);
        self.real(r);
    }
    fn load_region(&mut self, m: &mut Machine, region: u32) {
        self.call(m, 0x1_DF7F, &[region]);
    }
}

impl<H: FrameHooks> EnterHooks for ByCall<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.by_address(m, addr, args)
    }
}

/// The result of a ported routine run under the adapter: None where it,
/// or a ported routine its hooks ran, faulted.
fn done<T>(failed: bool, r: Option<T>) -> Option<T> {
    if failed { None } else { r }
}

/// A screen's frame: the front end's own (`FrameHooks::screen`), or the
/// port with its hooks by address.
fn screen(m: &mut Machine, h: &mut impl FrameHooks, addr: u32) -> Option<()> {
    if h.screen(m, addr) {
        return Some(());
    }
    let mut b = ByCall::new(h);
    let r = match addr {
        0x4_193C => crate::spellbook::frame(m, &mut b),
        0x4_33DA => crate::options::frame(m, &mut b),
        0x5_6004 => crate::itemmaker::frame(m, &mut b),
        0x9_AC43 => crate::travelmap::frame(m, &mut b),
        0x5_D876 => crate::icons::frame(m, &mut b),
        0x7_5968 => clickscreen::frame(m, &mut b, clickscreen::Screen::Repair),
        0x7_5BF2 => clickscreen::frame(m, &mut b, clickscreen::Screen::Daedra),
        0x7_6826 => clickscreen::frame(m, &mut b, clickscreen::Screen::Menu),
        0x1_4EA8 => crate::talkscreen::frame(m, &mut b),
        0x8_F31F => crate::potionmaker::frame(m, &mut b),
        _ => clickscreen::popup_frame(m, &mut b),
    };
    done(b.failed, r)
}

/// 10EA6: the screen shake's offset this frame (x, z). While the shake
/// [18DC00] lasts its timer [18DC18] runs down by the frame; at 0 it
/// restarts at 3Ch, the shake drops by 2, its angle [18DC14] turns by 80h
/// and the offset is CE6D4(shake, angle) on both axes, negated by
/// [18DC28] bits 0 and 1; between steps the last offset ([18DC2C],
/// [18DBF8]) holds.
pub fn shake(m: &mut Machine, h: &mut impl FrameHooks) -> (u32, u32) {
    if m.r32(0x18_DC00) == 0 {
        return (0, 0);
    }
    let t = m.r32(0x18_DC18).wrapping_sub(m.r32(FRAME));
    m.w32(0x18_DC18, t);
    if t as i32 > 0 {
        return (m.r32(0x18_DC2C), m.r32(0x18_DBF8));
    }
    m.w32(0x18_DC18, 0x3C);
    m.w32(0x18_DC00, m.r32(0x18_DC00).wrapping_sub(2));
    m.w32(0x18_DC14, m.r32(0x18_DC14).wrapping_add(0x80) & 0x7FF);
    let v = h.call(m, 0xC_E6D4, &[m.r32(0x18_DC00), m.r32(0x18_DC14)]);
    let (mut x, mut z) = (v, v);
    if m.r8(0x18_DC28) & 1 != 0 {
        x = x.wrapping_neg();
    }
    if m.r8(0x18_DC28) & 2 != 0 {
        z = z.wrapping_neg();
    }
    m.w32(0x18_DC2C, x);
    m.w32(0x18_DBF8, z);
    (x, z)
}

/// XnGine's camera (C23B8 heading, C23BC pitch, C23C0 roll, C23C4/C23C8/
/// C23CC x/y/z).
const VIEW: u32 = 0xC_23B8;
const EYE_Y: u32 = 0xC_23C8;
/// The water's level (10000: none).
const WATER: u32 = 0x12_DE00;
/// Set while the view must be drawn again (the area moved under it).
const REDRAW: u32 = 0x1A_949D;

/// 10B11: the view, while the creatures move ([187CA8]). The eye goes to
/// the camera's x and z, its y the camera's less 48h (23h with [1940DB]
/// bit 2) and [195D70], 32h more for a rider (player +40h bits 600h); a
/// dying player's ([195D7C] > 0) sinks towards the camera's y - 14h by
/// [195D7C]/1000, and on a horse ([1962A0]) not dying it is 32h higher.
/// The headings are the vehicle's ([195A98] +1/+3/+5) plus the turns
/// [1959B8]/[1959BC] (to 11 bits). Swimming ([19627D]) or riding, the bob
/// [195CEC] moves on by frame x 800h / 1000 (13 bits): swimming above the
/// floor (+5) the eye bobs by twice 1788E8's step less 3, and the roll by
/// 178968's. Near the water's surface (9DEAC of the gap under 5) the eye
/// drops 10. The shake (10EA6) turns the view; then it is drawn (hooks)
/// and drawn again while [1A949D] is set. Outdoors the location under
/// the player is found again (C2E05, 866B4, again from the top when that
/// moved the area) and the sky drawn (13E600 with [1A94CC]/[1A94D0]). A
/// frame the renderer (12A870(2 outdoors, else 0)) or [132F58] refuses is
/// done again, from the top, with the textures loaded (135E39) - twice
/// in a row is the fatal "Insufficient texture memory" box; else away
/// from the water's level 12F79C draws its surface.
pub fn camera(m: &mut Machine, h: &mut impl FrameHooks) -> Option<()> {
    let mut refused = 0;
    if m.r8(AWAKE) == 0 {
        return Some(());
    }
    m.w8(REDRAW, 0);
    h.call(m, 0x9_9A37, &[]);
    loop {
        let cam = m.r32(CAMERA);
        m.w32(VIEW + 0xC, m.r32(cam + 7));
        m.w32(VIEW + 0x14, m.r32(cam + 0xF));
        let eye = if m.r8(0x19_40DB) & 4 != 0 { 0x23 } else { 0x48 };
        let mut y = m.r32(cam + 0xB).wrapping_sub(eye).wrapping_sub(m.r32(0x19_5D70));
        m.w32(EYE_Y, y);
        if m.r16(m.r32(PLAYER) + 0x40) & 0x600 != 0 {
            y = y.wrapping_sub(0x32);
            m.w32(EYE_Y, y);
        }
        let dying = m.r32(0x19_5D7C) as i32;
        if dying > 0 {
            let base = m.r32(cam + 0xB).wrapping_sub(0x14);
            let d = (y.wrapping_sub(base) as i32).wrapping_mul(dying);
            y = (d / 1000) as u32;
            y = y.wrapping_add(m.r32(cam + 0xB)).wrapping_sub(0x14);
            m.w32(EYE_Y, y);
        }
        if m.r8(0x19_62A0) != 0 && dying <= 0 {
            m.w32(EYE_Y, m.r32(EYE_Y).wrapping_add(0x32));
        }
        let v = m.r32(0x19_5A98);
        m.w32(VIEW, (m.r16(v + 1) as i16 as u32).wrapping_add(m.r32(0x19_59B8)) & 0x7FF);
        m.w32(VIEW + 4, (m.r16(v + 3) as i16 as u32).wrapping_add(m.r32(0x19_59BC)) & 0x7FF);
        m.w32(VIEW + 8, m.r16(v + 5) as i16 as u32);
        if m.r8(0x19_627D) != 0 || m.r8(0x19_62A0) != 0 {
            let step = ((m.r32(FRAME) << 11) as i32 / 1000) as u32;
            let bob = m.r32(0x19_5CEC).wrapping_add(step) & 0x1FFF;
            m.w32(0x19_5CEC, bob);
            let at = (bob as i32 >> 8) as u32 * 4;
            if m.r8(0x19_627D) != 0 && (m.r32(0x19_5C74).wrapping_add(5) as i32) < m.r32(EYE_Y) as i32 {
                let d = m.r32(0x17_88E8 + at).wrapping_mul(2).wrapping_sub(3);
                m.w32(EYE_Y, m.r32(EYE_Y).wrapping_add(d));
            }
            m.w32(VIEW + 8, m.r32(VIEW + 8).wrapping_add(m.r32(0x17_8968 + at)));
        }
        // 9DEAC: abs
        if m.r32(WATER) != 10000 && (m.r32(EYE_Y).wrapping_sub(m.r32(WATER)) as i32).wrapping_abs() < 5 {
            m.w32(EYE_Y, m.r32(EYE_Y).wrapping_sub(10));
        }
        let (dx, dz) = shake(m, h);
        m.w32(VIEW, m.r32(VIEW).wrapping_add(dx) & 0x7FF);
        m.w32(VIEW + 4, m.r32(VIEW + 4).wrapping_add(dz) & 0x7FF);
        m.w32(STAGE, 200);
        h.call(m, 0x13_5E90, &[]);
        h.call(m, 0x12_A4F0, &[]);
        h.call(m, 0x13_6AB4, &[]);
        h.call(m, 0x13_7000, &[m.r32(VIEW), m.r32(VIEW + 4), m.r32(VIEW + 8), 0x13_6E00]);
        h.call(m, 0x13_7725, &[0x13_6E00, 0x13_6E24]);
        m.w32(STAGE, 0xC9);
        h.call(m, 0x8_2DF6, &[]);
        m.w32(STAGE, 0xCA);
        if m.r8(REDRAW) != 0 {
            continue;
        }
        if m.r8(AREA) == 1 {
            h.call(m, 0xC_2E05, &[]);
            let mut b = ByCall::new(h);
            let r = enter::reposition(m, &mut b);
            done(b.failed, r)?;
            if m.r8(REDRAW) != 0 {
                continue;
            }
            m.w16(0xC_287F, m.r16(0x1A_94CC));
            m.w16(0xC_287D, m.r16(0x1A_94D0));
            m.w32(STAGE, 0xCB);
            h.call(m, 0x13_E600, &[]);
            m.w32(STAGE, 0xCC);
        }
        m.w32(0x18_DC10, m.r32(0x13_F76C));
        m.w32(STAGE, 0xCD);
        let drawn = h.call(m, 0x12_A870, &[if m.r8(AREA) == 1 { 2 } else { 0 }]);
        m.w32(STAGE, 0xCE);
        m.w32(0x18_DC08, m.r32(0x13_F76C));
        if drawn == 0 && m.r8(0x13_2F58) == 0 {
            if m.r32(WATER) != 10000 && m.r32(EYE_Y) != m.r32(WATER) {
                h.call(m, 0x12_F79C, &[]);
            }
            return Some(());
        }
        refused += 1;
        if refused != 1 && m.fatal_box(|m| {
            h.call(m, 0x5_0069, &[0x17_00A0]);
        }) {
            return None;
        }
        m.w8(0x13_2F58, 0);
        h.call(m, 0x13_5E39, &[]);
    }
}

/// 10585: the player's figures for the frame. The guards' look-out
/// [195C78]: none in a town ([1789FA] 1), outdoors the clock's gap
/// (7E350(0, 7E441(2)): EDX - EAX, not below 0), in a dungeon whether
/// [19628C] is over 5; when it is up they are sent (40C87(0)) with
/// [19627E] 2 (new) or 3. The speed: the body's ([195A88]'s block when
/// riding a kind-12h vehicle, else the player's) +2Ch speed less 32h plus
/// [187CA9] (with [1940DB] bit 2: speed + 32h); riding (+40h bit 200h)
/// E1h more and the hoof sound [1940DC], a cart (bit 400h) 64h more and
/// [1940E0]; else running ([1940D9] bit 10h, not swimming) times
/// (Running x 256 / 200 + 140h) / 256, or swimming or on a horse without
/// +8Bh bit 10h a quarter plus speed x (Swimming x 256 / 200) / 256. The
/// sound plays (CB39A) unless a mode is up, at a step from the ticks with
/// [19628E]. [195F4E] = speed x frame / 1000. Then the strides and the
/// sight range from +2Ch (46h..800), the timers [195D60], [19597C]/
/// [195980] (each hand's "equipped" message when it runs out), [195D7C]
/// (the dying: at 0 it goes to -1 and 2FA97 ends it, the loader running
/// while [12AC00]) and [195D8C]; the encumbrance (+8Fh: the body's +22h
/// by 1788D3's factor for the vehicle's kind, plus [1A3AA8]; +8Dh not
/// above it); a light spell past its time ([195BF4] beyond +64h) ends
/// (5BC5B(player, 23h)).
pub fn player_frame(m: &mut Machine, h: &mut impl FrameHooks) -> Option<()> {
    let was = m.r32(0x19_5C78);
    match m.r8(AREA) {
        1 => m.w32(0x19_5C78, 0),
        2 => {
            let t = h.call(m, 0x7_E441, &[2]);
            let (eax, edx) = h.call2(m, 0x7_E350, &[0, t]);
            let d = edx.wrapping_sub(eax);
            m.w32(0x19_5C78, if (d as i32) < 0 { 0 } else { d });
        }
        3 => m.w32(0x19_5C78, (m.r8(0x19_628C) > 5) as u32),
        _ => {}
    }
    if m.r32(0x19_5C78) != 0 {
        m.w8(0x19_627E, if was == 0 { 2 } else { 3 });
        let mut b = ByCall::new(h);
        let r = guards::send(m, &mut b, 0);
        done(b.failed, r)?;
    }
    let v = m.r32(VEHICLE);
    let body = if v != 0 && m.r8(v) == 0x12 { v + 0x47 } else { m.r32(PLAYER) };
    let mut speed = if m.r8(0x19_40DB) & 4 != 0 {
        (m.r16(body + 0x2C) as i16 as i32).wrapping_add(0x32)
    } else {
        (m.r32(0x18_7CA9) as i32).wrapping_add((m.r16(body + 0x2C) as i16 as i32).wrapping_sub(0x32))
    };
    let p = m.r32(PLAYER);
    let mut sound = 0;
    let skill = |m: &Machine, at: u32| ((m.r16(p + at) as i16 as i32) << 8) / 200;
    if m.r16(p + 0x40) & 0x200 != 0 {
        speed = speed.wrapping_add(0xE1);
        sound = m.r32(0x19_40DC);
    } else if m.r16(p + 0x40) & 0x400 != 0 {
        speed = speed.wrapping_add(100);
        sound = m.r32(0x19_40E0);
    } else if m.r8(0x19_40D9) & 0x10 != 0 && m.r8(0x19_627D) == 0 {
        speed = speed.wrapping_mul(skill(m, 0x11B).wrapping_add(0x140)) / 256;
    } else if (m.r8(0x19_62A0) != 0 || m.r8(0x19_627D) != 0) && m.r8(p + 0x8B) & 0x10 == 0 {
        let t = speed.wrapping_mul(skill(m, 0x103)) / 256;
        speed = (speed >> 2).wrapping_add(t);
    }
    if sound != 0 && m.r8(MODE) == 0 {
        let step = if m.r8(0x19_628E) == 0 { 0 } else { (m.r32(TICKS) >> 1) & 3 };
        let pitch = if m.r16(m.r32(0x19_5BF8)) & 1 != 0 { m.r16(m.r32(0x19_5B68) + 6) as u32 } else { 0 };
        h.call(m, 0xC_B39A, &[sound, step, pitch, 0]);
    }
    m.w16(0x19_5F4E, (speed.wrapping_mul(m.r32(FRAME) as i32) / 1000) as u16);
    if m.r16(p + 0x40) & 1 != 0 {
        m.w32(0x19_5B10, 0xC);
        m.w32(0x19_5B18, 0);
    } else {
        m.w32(0x19_5B10, 6);
        m.w32(0x19_5B18, 0x200);
    }
    let sight = (100 - m.r16(p + 0x2C) as i16 as i32).wrapping_mul(2).wrapping_add(0x46) as u32;
    m.w32(0x19_5C4C, sight.clamp(0x46, 800));
    let frame = m.r32(FRAME);
    if m.r32(0x19_5D60) != 0 {
        let t = m.r32(0x19_5D60).wrapping_sub(frame);
        m.w32(0x19_5D60, if (t as i32) < 0 { 0 } else { t });
    }
    for (timer, text) in [(0x19_597C, 0x17_0077), (0x19_5980, 0x17_008C)] {
        if m.r32(timer) as i32 > 0 {
            let t = m.r32(timer).wrapping_sub(frame);
            m.w32(timer, t);
            if t as i32 <= 0 {
                m.w32(timer, 0);
                h.call(m, 0x7_CBA1, &[text]);
            }
        }
    }
    if m.r8(MODE) != 8 && m.r8(MODE) != 2 && m.r8(0x19_6270) != 0 {
        h.call(m, 0x3_F557, &[]);
    }
    if m.r32(0x19_5B14) == 0 {
        m.w8(0x19_628D, 0);
    }
    let kind = (m.r16(m.r32(0x19_5BEC) + 4) as i32 >> 10) & 7;
    let factor = m.r16(0x17_88D3 + 2 * kind as u32) as i16 as i32;
    let load = (m.r16(body + 0x22) as i16 as i32).wrapping_mul(factor) / 256;
    m.w16(p + 0x8F, load as u16);
    m.w16(p + 0x8F, m.r16(p + 0x8F).wrapping_add(m.r16(0x1A_3AA8)));
    if (m.r16(p + 0x8F) as i16) < m.r16(p + 0x8D) as i16 {
        m.w16(p + 0x8D, m.r16(p + 0x8F));
    }
    if m.r32(0x19_5D7C) as i32 > 0 {
        let t = m.r32(0x19_5D7C).wrapping_sub(frame);
        m.w32(0x19_5D7C, t);
        if t == 0 {
            m.w32(0x19_5D7C, u32::MAX);
        }
    }
    if (m.r32(0x19_5D7C) as i32) < 0 {
        h.call(m, 0x2_FA97, &[]);
        while m.r8(0x12_AC00) != 0 {
            h.call(m, 0x12_B136, &[]);
        }
    }
    if m.r32(0x19_5D8C) != 0 {
        let t = m.r32(0x19_5D8C).wrapping_sub(frame);
        m.w32(0x19_5D8C, if (t as i32) < 0 { 0 } else { t });
    }
    h.call(m, 0xC_DC99, &[0x111]);
    h.call(m, 0xC_DC99, &[0x116]);
    if m.r8(p + 0x8B) & 0x40 != 0 && m.r32(p + 0x64) < m.r32(0x19_5BF4) {
        crate::effect::remove_type(m, m.r32(PLAYER_OBJECT), 0x23)?;
        m.w8(p + 0x8B, m.r8(p + 0x8B) & 0xBF);
        m.w32(p + 0x219, 0);
    }
    if m.r8(0x19_59AC) & 0xF == 0 {
        h.call(m, 0x6_987B, &[]);
    }
    h.call(m, 0x6_9B7F, &[]);
    Some(())
}

/// The links' per-frame motion (src/linkframe.rs) calls its callees
/// through the frame's hooks. Its five ported callees - the door 99922,
/// damage 2E914, the diseases 65A8C/65937 and the effect's applier 89035 -
/// run for real (LinkHooks' defaults); what they call that isn't ported
/// comes back here by address (linkframe's `Via`).
struct Links<'a, H: FrameHooks>(&'a mut H);

impl<H: FrameHooks> LinkHooks for Links<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
}

/// 1025B: one frame of the game. The sound and input first (6A54B(62h),
/// 77B9E, every 16th frame 698EC, 7E097, C9C70, 50C23, 77A23); the player
/// object takes the camera's place and the camera moves under its vehicle
/// (8DD46) when riding one that is on a surface ([196277]) and it is not
/// already there. Then the moving links (64708 for real, src/linkframe.rs), 3478D, the view (10B11), the light and the
/// people (the sweep 7DC28 for real, src/sweep.rs; 3FC4B) while the creatures move, the interface
/// (12DB50(4); the hand cursors [195B20]/[195B34] reset to 1960D9 unless a
/// mode is up - 4, or 8 over the map [19626F] 4), the systems in order
/// (the guards' countdown 40F7F and real time 4AB52 among them), the
/// creatures (61E9B, 3FCBD) while they move, the screens and their frames
/// (37014, 4193C, 2118B ...), a pending answer (303F1), the invitations
/// (70496), "Climbing mode" ([195BFC], [195B98] 2) with [1940DB] bit 10h,
/// the player's figures (10585), resting 7193D, the weapon (72E85),
/// breath (72517) and the last of the drawing. [18DBFC] marks the steps.
pub fn frame(m: &mut Machine, h: &mut impl FrameHooks) -> Option<()> {
    h.call(m, 0x6_A54B, &[0x62]);
    h.call(m, 0x7_7B9E, &[]);
    if m.r8(0x19_59AC) & 0xF == 0 {
        h.call(m, 0x6_98EC, &[]);
    }
    m.w32(STAGE, 0x63);
    h.call(m, 0x7_E097, &[]);
    h.call(m, 0xC_9C70, &[]);
    m.w32(STAGE, 0x64);
    h.call(m, 0x5_0C23, &[]);
    h.call(m, 0x7_7A23, &[]);
    let (cam, po) = (m.r32(CAMERA), m.r32(PLAYER_OBJECT));
    for k in [7, 0xB, 0xF] {
        m.w32(po + k, m.r32(cam + k));
    }
    let v = m.r32(VEHICLE);
    if v != 0 && m.r8(0x19_6277) != 0 && m.r32(m.r32(CAMERA) + 0x43) != v {
        crate::object::move_to(m, v, m.r32(CAMERA));
    }
    m.w32(STAGE, 0x65);
    linkframe::frame(m, &mut Links(h))?;
    m.w32(STAGE, 0x66);
    h.call(m, 0x3_478D, &[]);
    m.w32(STAGE, 0x67);
    camera(m, h)?;
    m.w32(STAGE, 0x68);
    if m.r8(AWAKE) != 0 {
        let mut b = ByCall::new(h);
        let r = crate::sweep::sweep(m, &mut b);
        done(b.failed, r)?;
        h.call(m, 0x3_FC4B, &[]);
    }
    m.w32(STAGE, 0x6B);
    m.w8(0x12_B508, 0x92);
    h.call(m, 0x12_DB50, &[4]);
    let map_up = m.r8(0x19_626F) == 4 && m.r8(MODE) == 8;
    if !map_up && m.r8(MODE) != 4 {
        m.w32(0x19_5B20, 0x19_60D9);
        m.w32(0x19_5B34, 0x19_60D9);
    }
    for a in [0x2_6476, 0x3_533F] {
        h.call(m, a, &[]);
    }
    crate::missile::picture_frame(m, &mut ByCall::new(h));
    h.call(m, 0x7_8235, &[]);
    let mut b = ByCall::new(h);
    let r = guards::countdown(m, &mut b);
    done(b.failed, r)?;
    h.call(m, 0x7_6B50, &[]);
    let mut b = ByCall::new(h);
    let r = time::real_time(m, &mut b);
    done(b.failed, r)?;
    m.w32(STAGE, 0x6D);
    let mut b = ByCall::new(h);
    let r = crate::spellbook::effect_icons(m, &mut b);
    done(b.failed, r)?;
    let mut b = ByCall::new(h);
    let r = crate::hud::draw(m, &mut b);
    done(b.failed, r)?;
    m.w32(STAGE, 0x6E);
    if m.r8(AWAKE) != 0 {
        let mut b = ByCall::new(h);
        let r = ai::frame(m, &mut b);
        done(b.failed, r)?;
        m.w32(STAGE, 0x6F);
        h.call(m, 0x3_FCBD, &[]);
        m.w32(STAGE, 0x70);
    }
    h.call(m, 0x4_BAE2, &[]);
    m.w32(STAGE, 0x71);
    h.call(m, 0x4_4E89, &[]);
    screen(m, h, 0x8_F31F)?;
    let mut b = ByCall::new(h);
    let r = m.guard(|m| crate::spellmaker::frame(m, &mut b)).flatten();
    done(b.failed, r)?;
    let mut b = ByCall::new(h);
    let r = crate::charsheet::frame(m, &mut b);
    done(b.failed, r)?;
    h.call(m, 0x9_2903, &[]);
    h.call(m, 0x4_259C, &[0]);
    screen(m, h, 0x4_193C)?;
    screen(m, h, 0x5_6004)?;
    let mut b = ByCall::new(h);
    let r = crate::book::frame(m, &mut b);
    done(b.failed, r)?;
    m.w32(STAGE, 0x72);
    let mut b = ByCall::new(h);
    let r = crate::logbook::frame(m, &mut b);
    done(b.failed, r)?;
    let mut b = ByCall::new(h);
    let r = crate::bankscreen::frame(m, &mut b);
    done(b.failed, r)?;
    h.call(m, 0x6_85EC, &[]);
    let mut b = ByCall::new(h);
    let r = m.guard(|m| crate::crime::court_step(m, &mut b)).flatten();
    done(b.failed, r)?;
    let mut b = ByCall::new(h);
    let r = crate::framemisc::level_up(m, &mut b);
    done(b.failed, r)?;
    screen(m, h, 0x9_AC43)?;
    let mut b = ByCall::new(h);
    let r = crate::framemisc::pending(m, &mut b);
    done(b.failed, r)?;
    {
        let mut b = ByCall::new(h);
        let r = crate::tavern::frame(m, &mut b);
        done(b.failed, r)?;
    }
    for a in [0x7_5968, 0x7_5BF2, 0x7_6826, 0x7_5101] {
        screen(m, h, a)?;
    }
    screen(m, h, 0x5_D876)?;
    screen(m, h, 0x4_33DA)?;
    m.w32(STAGE, 0x73);
    crate::framemisc::timers(m);
    screen(m, h, 0x1_4EA8)?;
    let mut b = ByCall::new(h);
    let r = crate::framemisc::training(m, &mut b);
    done(b.failed, r)?;
    crate::panel::frame(m)?;
    crate::ticker::frame(m)?;
    m.w32(STAGE, 0x74);
    crate::framemisc::ambience(m, &mut ByCall::new(h));
    let mut b = ByCall::new(h);
    let r = crate::framemisc::pictures(m, &mut b);
    done(b.failed, r)?;
    let mut b = ByCall::new(h);
    let r = m.guard(|m| qinit::start_picked(m, &mut b)).flatten();
    done(b.failed, r)?;
    crate::qcom::answer(m);
    h.call(m, 0x6_8C06, &[]);
    crate::guild::invitations_due(m);
    m.w32(STAGE, 0x75);
    if m.r8(0x19_40DB) & 0x10 != 0 {
        m.w32(0x19_5BFC, m.r32(0x18_45C8));
        m.w32(0x19_5B98, 2);
    }
    h.call(m, 0x2_3D16, &[]);
    h.call(m, 0x6_7D4F, &[]);
    player_frame(m, h)?;
    let mut b = ByCall::new(h);
    let r = rest::rest_frame(m, &mut b);
    done(b.failed, r)?;
    let mut b = ByCall::new(h);
    let r = attack::weapon_frame(m, &mut b);
    done(b.failed, r)?;
    let mut b = ByCall::new(h);
    rest::breath(m, &mut b);
    done(b.failed, Some(()))?;
    h.call(m, 0x7_CC66, &[]);
    h.call(m, 0x8_0051, &[]);
    m.w32(STAGE, 0x76);
    Some(())
}
