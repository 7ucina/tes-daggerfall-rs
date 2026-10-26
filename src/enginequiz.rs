//! The class questionnaire (question.rs) in the Engine: its screens drawn
//! by the port, the files loaded for real, the palette kept for the
//! front end (`Defaults::dac`), its input from the front end's `Feed`
//! when one is set, else from a script of answers (1 a, 2 b, 3 c: each
//! pressed as the answer's key, then let go). The class offered is
//! taken. What's left goes to `Defaults` by address.
use crate::disk;
use crate::engine::{Defaults, Input};
use crate::machine::Machine;
use crate::question::{self, QuestionHooks};
use std::collections::VecDeque;

/// The answer keys' scan codes (a, b, c), as 5183B reads them.
const ANSWER_KEYS: [u32; 3] = [0x1E, 0x30, 0x2E];
const KEYS: u32 = 0x14_2308;
const MOUSE: u32 = 0x12_AC00;

pub struct Quiz<'a> {
    pub h: &'a mut Defaults,
    pub answers: VecDeque<u8>,
    held: bool,
}

impl<'a> Quiz<'a> {
    pub fn new(h: &'a mut Defaults, answers: &[u8]) -> Self {
        Quiz { h, answers: answers.iter().copied().collect(), held: false }
    }
}

fn apply(m: &mut Machine, inp: &Input) {
    for c in 0..0xC8u32 {
        m.w8(KEYS + c, inp.keys.contains(&(c as u8)) as u8);
    }
    m.w8(MOUSE, inp.left as u8 | (inp.right as u8) << 1);
    if let Some((x, y)) = inp.at {
        m.w16(MOUSE + 4, x as u16);
        m.w16(MOUSE + 6, y as u16);
    }
}

impl crate::archive::ArchiveHooks for Quiz<'_> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        crate::archive::ArchiveHooks::error(self.h, m, msg);
    }
}

impl crate::text::TextHooks for Quiz<'_> {
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32> {
        crate::text::TextHooks::quest_symbol(self.h, m, name, kind, other)
    }
    fn building_npc(&mut self, m: &mut Machine, building: u32) -> u32 {
        crate::text::TextHooks::building_npc(self.h, m, building)
    }
}

impl QuestionHooks for Quiz<'_> {
    fn load_file(&mut self, m: &mut Machine, name: u32, dest: u32) -> Option<u32> {
        disk::load_file(m, self, name, dest)
    }
    /// The screen is the front end's to show.
    fn flip(&mut self, _m: &mut Machine, _line: u32) {}
    fn mouse(&mut self, m: &mut Machine) -> bool {
        if let Some(feed) = self.h.feed.as_mut() {
            let inp = feed(m);
            apply(m, &inp);
            return true;
        }
        for k in ANSWER_KEYS {
            m.w8(KEYS + k, 0);
        }
        m.w8(MOUSE, 0);
        if self.held {
            self.held = false;
            return true;
        }
        match self.answers.pop_front() {
            Some(a @ 1..=3) => {
                m.w8(KEYS + ANSWER_KEYS[a as usize - 1], 1);
                self.held = true;
                true
            }
            _ => false,
        }
    }
    fn cursor(&mut self, _m: &mut Machine, _x: i32, _y: i32) {}
    fn hide_mouse(&mut self, _m: &mut Machine) {}
    fn show_mouse(&mut self, _m: &mut Machine) {}
    fn keys(&mut self, m: &mut Machine) {
        self.h.answer(m, 0x4_FF57, &[0]);
    }
    fn palette(&mut self, m: &mut Machine, pal: u32) {
        let _ = crate::enginedraw::answer(m, &mut self.h.dac, 0xC_D367, &[pal]);
    }
    fn colours(&mut self, _m: &mut Machine, rgb: [u8; 3], first: u32, n: u32) {
        let dac = &mut self.h.dac;
        if dac.len() < 768 {
            dac.resize(768, 0);
        }
        if n & 0xFFFF != 0 {
            let i = (first & 0xFF) as usize;
            for k in 0..3 {
                dac[i * 3 + k] = rgb[k] >> 2;
            }
        }
    }
    fn restore_palette(&mut self, m: &mut Machine) {
        let _ = crate::enginedraw::answer(m, &mut self.h.dac, 0x4_FF2E, &[]);
    }
    fn clear(&mut self, m: &mut Machine) {
        let _ = crate::screen::clear(m, 0);
    }
    fn sound(&mut self, m: &mut Machine, n: u32) {
        self.h.answer(m, 0x6_998C, &[n]);
    }
    /// The films (pflc.c) are not ported: by address.
    fn film(&mut self, m: &mut Machine, name: u32) {
        self.h.answer(m, 0x5_1B3E, &[name]);
    }
    /// The class offered is taken.
    fn confirm(&mut self, _m: &mut Machine, _id: u32) -> u32 {
        0
    }
}

/// The questionnaire run with `answers`: the class it picked (its
/// CLASSnn.CFG loaded into [195BEC]), or None where it stopped (the
/// answers ran out, a fatal box, a fault).
pub fn run(m: &mut Machine, h: &mut Defaults, answers: &[u8]) -> Option<u32> {
    let mut q = Quiz::new(h, answers);
    question::run(m, &mut q)
}
