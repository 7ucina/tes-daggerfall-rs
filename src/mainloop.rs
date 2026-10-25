//! Main's loop (main.c 10010, from 10178 on): the order the game runs its
//! frame and its input in, the restart after a new game or a load, and
//! XnGine's frame counter CE7BB.
//!
//! 10010 boots (the C runtime, XnGine, the screen, the configuration,
//! the files - all hooks, not ported), lets twelve world updates run
//! (`world_updates`: 19676 with 1 and 2, [1962A5] set on the last, all
//! real), then loops for good:
//!
//! - the restart (10178): 3A3CE (the intro screens, a hook) with what the
//!   step before left in EAX, [18DC0C] = ticks + 12h, 4AB2F(1) (a
//!   minute of time), [12AA04] = 17h, 12A254(8), CE8C4, [18DC24] = 1;
//! - each turn of the inner loop (101BE): [18DBFC] = 0, the frame 1025B,
//!   [18DBFC] = 1; with [195D7C] negative (the player is dead or a load
//!   was asked for) 50E3F (the death/load screen, a hook), [195D7C] = 0
//!   and back to the restart; otherwise 5DB95(0) (the compass's
//!   pictures), the frame counter CE7BB, [18DBFC] = 2, 12B47E (XnGine's
//!   mouse into [195F64]/[195F66]), 81425 (the automap's frame), the
//!   input 425F2, 2B5EF (qcom's debug window), [18DBFC] = 3, [12B504] =
//!   [196283], CDD81(1) (XnGine's palette), 13A52 (a screenshot when
//!   asked), the frame number [1959AC] + 1, C7F00 (a DOS time slice).
//!
//! The frame (`frame::frame`), the input (`input::frame_input`, with its
//! hook sets answered by address through `Via`) and CE7BB run for real;
//! every other callee goes to `FrameHooks::call` by address.
use crate::disease::ScheduleHooks;
use crate::frame::{self, FrameHooks};
use crate::input::{self, InputHooks};
use crate::machine::Machine;
use crate::spellbook::BookHooks;
use crate::world::{self, WorldHooks};

/// The debug stage word the loop and the frame set as they go.
pub const STAGE: u32 = 0x18_DBFC;
/// Below zero: leave the loop for 50E3F (death or a load).
pub const LEAVE: u32 = 0x19_5D7C;
/// The frame number.
pub const FRAMES: u32 = 0x19_59AC;
const TICKS: u32 = 0x46C;
/// 1962A5: rumours are being kept (world.rs).
const KEEP_RUMOURS: u32 = 0x19_62A5;
/// CE7BB's count of frames since its last second, the tick it last
/// rolled over at, and the running average.
const FPS_COUNT: u32 = 0xC_DE06;
const FPS_TICK: u32 = 0xC_DE0A;
const FPS_AVERAGE: u32 = 0xC_DE0E;
/// XnGine's frames per second, as CE7BB last rolled it over.
const FPS: u32 = 0x12_AA04;

/// The input's hook sets answered by address on a `FrameHooks`: each hook
/// is the call it stands for, its register arguments in order (then the
/// stack's).
pub struct Via<'a, H: FrameHooks> {
    pub h: &'a mut H,
}

impl<H: FrameHooks> ScheduleHooks for Via<'_, H> {
    fn message(&mut self, m: &mut Machine, text: u32) {
        self.h.call(m, 0x7_CBA1, &[text]);
    }
    fn notice(&mut self, m: &mut Machine, text: u32, _flag: u32) {
        // logged by its text alone, as frame::ByCall logs 3EC2A
        self.h.call(m, 0x3_EC2A, &[text]);
    }
    fn paper_doll(&mut self, m: &mut Machine) {
        self.h.call(m, 0x5_8E15, &[0, 0]);
    }
    fn hands(&mut self, m: &mut Machine) {
        self.h.call(m, 0x7_28D2, &[]);
    }
}

impl<H: FrameHooks> BookHooks for Via<'_, H> {
    fn open(&mut self, m: &mut Machine, forced: u32) -> u32 {
        self.h.call(m, 0x4_17C8, &[forced])
    }
    fn picture(&mut self, m: &mut Machine, pic: u32) {
        self.h.call(m, 0x14_4FB4, &[pic]);
    }
    fn text(&mut self, m: &mut Machine, text: u32, x: u32, y: u32, a: u32, b: u32) {
        self.h.call(m, 0x7_CA1F, &[text, x, y, a, b]);
    }
    fn font(&mut self, m: &mut Machine, n: u32) {
        self.h.call(m, 0x12_DB50, &[n]);
    }
    fn poll(&mut self, m: &mut Machine, list: u32) -> u32 {
        self.h.call(m, 0x7_D53F, &[list])
    }
    fn show(&mut self, m: &mut Machine, record: u32) {
        self.h.call(m, 0x4_1E7D, &[record]);
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        self.h.call(m, 0x6_9938, &[sound, source, volume]);
    }
    fn say(&mut self, m: &mut Machine, text: u32) {
        self.h.call(m, 0x7_CBA1, &[text]);
    }
    fn broadcast(&mut self, m: &mut Machine, kind: u32, obj: u32) {
        self.h.call(m, 0x4_BC43, &[kind, obj]);
    }
    fn cast(&mut self, m: &mut Machine, spell: u32, target: u32, forced: u32) {
        self.h.call(m, 0x5_ABE6, &[spell, target, forced]);
    }
}

impl<H: FrameHooks> InputHooks for Via<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.h.call(m, addr, args)
    }
}

/// CE7BB: one more frame counted; once more than 12h ticks have passed
/// since the last roll-over, the count becomes the frames per second
/// [12AA04], is averaged into [CDE0E] and starts again. Its answer (the
/// frames per second's low word, or the count's) is kept by main in a
/// local nothing reads.
pub fn fps(m: &mut Machine) -> u32 {
    m.w32(FPS_COUNT, m.r32(FPS_COUNT).wrapping_add(1));
    let mut v = m.r32(FPS);
    if m.r32(TICKS).wrapping_sub(m.r32(FPS_TICK)) > 0x12 {
        m.w32(FPS_TICK, m.r32(TICKS));
        v = m.r32(FPS_COUNT);
        m.w32(FPS, v);
        m.w32(FPS_AVERAGE, v.wrapping_add(m.r32(FPS_AVERAGE)) >> 1);
        m.w32(FPS_COUNT, 0);
    }
    v & 0xFFFF
}

/// 10133..10178: the twelve world updates main runs before its loop,
/// each 19676(1) (which does nothing) then 19676(2) (the full one), with
/// rumours kept ([1962A5] = 1) only on the last. None where an update
/// stops (a fault, or a faction made its own enemy).
pub fn world_updates(m: &mut Machine, h: &mut impl WorldHooks) -> Option<()> {
    for i in 0..12 {
        m.w8(KEEP_RUMOURS, (i == 11) as u8);
        world::update(m, h, 1)?;
        world::update(m, h, 2)?;
    }
    Some(())
}

/// 10178..101B4: the restart, `eax` what the step before left in EAX (the
/// last world update's answer, or 50E3F's).
pub fn restart(m: &mut Machine, h: &mut impl FrameHooks, eax: u32) {
    h.call(m, 0x3_A3CE, &[eax]);
    m.w32(0x18_DC0C, m.r32(TICKS).wrapping_add(0x12));
    h.call(m, 0x4_AB2F, &[1]);
    m.w32(FPS, 0x17);
    h.call(m, 0x12_A254, &[8]);
    h.call(m, 0xC_E8C4, &[]);
    m.w32(0x18_DC24, 1);
}

/// One turn of the inner loop (101BE back to 101BE), through the restart
/// when [195D7C] is negative after the frame. None where the original
/// faults (the frame or the input stopped at a fault).
pub fn iteration(m: &mut Machine, h: &mut impl FrameHooks) -> Option<()> {
    m.w32(STAGE, 0);
    frame::frame(m, h)?;
    m.w32(STAGE, 1);
    if (m.r32(LEAVE) as i32) < 0 {
        let eax = h.call(m, 0x5_0E3F, &[]);
        m.w32(LEAVE, 0);
        restart(m, h, eax);
        return Some(());
    }
    h.call(m, 0x5_DB95, &[0]);
    fps(m);
    m.w32(STAGE, 2);
    h.call(m, 0x12_B47E, &[0x19_5F64, 0x19_5F66]);
    h.call(m, 0x8_1425, &[]);
    input::frame_input(m, &mut Via { h })?;
    h.call(m, 0x2_B5EF, &[]);
    m.w32(STAGE, 3);
    m.w8(0x12_B504, m.r8(0x19_6283));
    h.call(m, 0xC_DD81, &[1]);
    h.call(m, 0x1_3A52, &[]);
    m.w32(FRAMES, m.r32(FRAMES).wrapping_add(1));
    h.call(m, 0xC_7F00, &[]);
    Some(())
}
