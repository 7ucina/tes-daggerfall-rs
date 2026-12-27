//! The class questionnaire (question.rs) in the Engine: its screens drawn
//! by the port, the files loaded for real, the palette kept for the
//! front end (`Defaults::dac`), its input from the front end's `Feed`
//! when one is set, else from a script of answers (1 a, 2 b, 3 c: each
//! the answer's key held for a frame - 5183B reads the keys as held, so
//! each frame takes the next answer). The class offered is taken. What's left goes to `Defaults` by address.
use crate::disk;
use crate::engine::Defaults;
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
}

impl<'a> Quiz<'a> {
    pub fn new(h: &'a mut Defaults, answers: &[u8]) -> Self {
        Quiz { h, answers: answers.iter().copied().collect() }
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
    }    fn error(&mut self, m: &mut Machine, msg: u32) {
        crate::text::TextHooks::error(self.h, m, msg)
    }
    fn hint(&mut self, m: &mut Machine, alt: u32) -> Option<u32> {
        crate::text::TextHooks::hint(self.h, m, alt)
    }
    fn spell_name(&mut self, m: &mut Machine) -> Option<u32> {
        crate::text::TextHooks::spell_name(self.h, m)
    }
}

impl QuestionHooks for Quiz<'_> {
    fn load_file(&mut self, m: &mut Machine, name: u32, dest: u32) -> Option<u32> {
        disk::load_file(m, self, name, dest)
    }
    /// The screen is the front end's to show.
    fn flip(&mut self, _m: &mut Machine, _line: u32) {
        crate::engine::noop(0xA_1023);
    }
    /// Fed, the input written as a turn's (`Defaults::present`: the
    /// keyboard handler's last key and shift bits among it).
    fn mouse(&mut self, m: &mut Machine) -> bool {
        if self.h.feed.is_some() {
            self.h.present(m);
            return true;
        }
        for k in ANSWER_KEYS {
            m.w8(KEYS + k, 0);
        }
        m.w8(MOUSE, 0);
        match self.answers.pop_front() {
            Some(a @ 1..=3) => {
                m.w8(KEYS + ANSWER_KEYS[a as usize - 1], 1);
                true
            }
            _ => false,
        }
    }
    fn cursor(&mut self, m: &mut Machine, x: i32, y: i32) {
        self.h.pointer(m, 0x12_B2D3, x, y);
    }
    fn hide_mouse(&mut self, m: &mut Machine) {
        self.h.pointer(m, 0x12_B2EB, 0, 0);
    }
    fn show_mouse(&mut self, m: &mut Machine) {
        self.h.pointer(m, 0x12_B3ED, 0, 0);
    }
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
    /// The films (pflc.rs's 51B3E) played for real when the front end
    /// feeds the frames (the caller's cleared 2Ch block, flags 10h, the
    /// Engine's scratch); without a feed, by address.
    fn film(&mut self, m: &mut Machine, name: u32) {
        if self.h.feed.is_none() {
            self.h.answer(m, 0x5_1B3E, &[name]);
            return;
        }
        let rec = crate::engine::MOVIE_REC;
        for i in 0..0x2C {
            m.w8(rec + i, 0);
        }
        m.w16(rec, 0x10);
        let _ = crate::pflc::film(m, &mut crate::engine::Movie(self.h), name, rec);
    }
    /// Fed, the box asking whether to take the class for real (3B0B4,
    /// over the cleared screen); else the class offered is taken.
    fn confirm(&mut self, m: &mut Machine, id: u32) -> u32 {
        if self.h.feed.is_some() {
            return crate::intro::yes_no(m, &mut Restart(self.h), id, 4, 5, 0, 0x15, 0x31).unwrap_or(0);
        }
        crate::engine::noop(0x3_B0B4);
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

/// generate.c's screens (generate.rs) in the Engine: drawn by the port,
/// the files loaded for real, input from the front end's `Feed` when one
/// is set (`Defaults::present`, the whole input written as a turn's,
/// the keyboard handler's last key among it), else from `script` (mouse
/// states: buttons, x, y). Fed, the name is typed into the text field for
/// real (textfield.rs 8C566, 8C5C9); scripted, the field takes `name`
/// whole at its first frame. The per-frame input, notices, messages and
/// sound go to `Defaults` by address.
pub struct Gen<'a> {
    pub h: &'a mut Defaults,
    pub script: VecDeque<(u8, u16, u16)>,
    pub name: Vec<u8>,
    field: u32,
}

impl crate::archive::ArchiveHooks for Gen<'_> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        crate::archive::ArchiveHooks::error(self.h, m, msg);
    }
}

impl crate::text::TextHooks for Gen<'_> {
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32> {
        crate::text::TextHooks::quest_symbol(self.h, m, name, kind, other)
    }
    fn building_npc(&mut self, m: &mut Machine, building: u32) -> u32 {
        crate::text::TextHooks::building_npc(self.h, m, building)
    }    fn error(&mut self, m: &mut Machine, msg: u32) {
        crate::text::TextHooks::error(self.h, m, msg)
    }
    fn hint(&mut self, m: &mut Machine, alt: u32) -> Option<u32> {
        crate::text::TextHooks::hint(self.h, m, alt)
    }
    fn spell_name(&mut self, m: &mut Machine) -> Option<u32> {
        crate::text::TextHooks::spell_name(self.h, m)
    }
}

impl crate::generate::GenerateHooks for Gen<'_> {
    fn load_file(&mut self, m: &mut Machine, name: u32, dest: u32) -> Option<u32> {
        disk::load_file(m, self, name, dest)
    }
    /// The screen is the front end's to show.
    fn flip(&mut self, _m: &mut Machine, _file: u32, _line: u32) {
        crate::engine::noop(0xA_1023);
    }
    fn mouse(&mut self, m: &mut Machine) -> bool {
        if self.h.feed.is_some() {
            self.h.present(m);
            return true;
        }
        match self.script.pop_front() {
            Some((b, x, y)) => {
                m.w8(MOUSE, b);
                m.w16(MOUSE + 4, x);
                m.w16(MOUSE + 6, y);
                // the BIOS ticks go on (91817 steps every six)
                m.w32(0x46C, m.r32(0x46C).wrapping_add(7));
                true
            }
            None => false,
        }
    }
    fn cursor(&mut self, m: &mut Machine, x: i32, y: i32) {
        self.h.pointer(m, 0x12_B2D3, x, y);
    }
    fn hide_mouse(&mut self, m: &mut Machine) {
        self.h.pointer(m, 0x12_B2EB, 0, 0);
    }
    fn show_mouse(&mut self, m: &mut Machine) {
        self.h.pointer(m, 0x12_B3ED, 0, 0);
    }
    fn frame(&mut self, m: &mut Machine) -> Option<()> {
        self.h.answer(m, 0x4_25F2, &[]);
        Some(())
    }
    fn present(&mut self, m: &mut Machine) {
        self.h.answer(m, 0x3_F358, &[]);
    }
    fn message(&mut self, m: &mut Machine, id: u32, kind: u32) {
        self.h.answer(m, 0x3_F09F, &[id, kind]);
    }
    fn notice(&mut self, m: &mut Machine, id: u32, kind: u32) {
        self.h.answer(m, 0x3_F181, &[id, kind]);
    }
    fn field_open(&mut self, m: &mut Machine, buf: u32, n: u32) {
        if self.h.feed.is_some() {
            crate::textfield::open(m, buf, n);
        }
        self.field = buf;
    }
    fn field_frame(&mut self, m: &mut Machine) -> Option<u32> {
        if self.h.feed.is_some() {
            return crate::textfield::frame(m, self.h);
        }
        for (i, &b) in self.name.iter().take(0x1F).chain([0u8].iter()).enumerate() {
            m.w8(self.field + i as u32, b);
        }
        Some(1)
    }
    fn sound(&mut self, m: &mut Machine, n: u32) {
        self.h.answer(m, 0x6_998C, &[n]);
    }
}

/// custom.c's screens (customclass.rs, 52DC3) in the Engine: drawn by the
/// port, the files loaded for real, input from the front end's `Feed` when
/// one is set (`Defaults::present`, as `Gen`'s), else from `mouse` (mouse
/// states). Fed, the class's name is typed into the text field for real
/// (textfield.rs 8C566, 8C5C9); scripted, it is taken whole at the
/// field's first frame. The per-frame input, the pop-up
/// menus (the ported ones, by address), messages, sound and the class's
/// save go to `Defaults` by address.
pub struct Custom<'a> {
    pub h: &'a mut Defaults,
    pub mouse: VecDeque<(u8, u16, u16)>,
    pub name: Vec<u8>,
    field: u32,
}

impl crate::archive::ArchiveHooks for Custom<'_> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        crate::archive::ArchiveHooks::error(self.h, m, msg);
    }
}

impl crate::custom::CustomHooks for Custom<'_> {
    fn message(&mut self, m: &mut Machine, id: u32, kind: u32) {
        self.h.answer(m, 0x3_F09F, &[id, kind]);
    }
    fn open_menu(&mut self, m: &mut Machine, list: u32) {
        self.h.answer(m, 0x7_D3CA, &[list]);
    }
    fn poll_menu(&mut self, m: &mut Machine) -> u32 {
        self.h.answer(m, 0x7_D5D9, &[])
    }
    fn frame(&mut self, m: &mut Machine) -> Option<()> {
        if self.h.feed.is_some() {
            self.h.frame_input(m);
        } else {
            self.h.answer(m, 0x4_25F2, &[]);
        }
        Some(())
    }
    fn input(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.h.answer(m, addr, args)
    }
    fn mouse(&mut self, m: &mut Machine) {
        if self.h.feed.is_some() {
            self.h.present(m);
            return;
        }
        match self.mouse.pop_front() {
            Some((b, x, y)) => {
                m.w8(MOUSE, b);
                m.w16(MOUSE + 4, x);
                m.w16(MOUSE + 6, y);
                // the BIOS ticks go on (the held arrows step every six)
                m.w32(0x46C, m.r32(0x46C).wrapping_add(7));
            }
            None => {
                // no more input: the screens stop (they wait for ever)
                m.bound_stop();
                m.w8(MOUSE, 0);
            }
        }
    }
    fn cursor(&mut self, m: &mut Machine, x: i32, y: i32) {
        self.h.pointer(m, 0x12_B2D3, x, y);
    }
    fn hide_mouse(&mut self, m: &mut Machine) {
        self.h.pointer(m, 0x12_B2EB, 0, 0);
    }
    fn show_mouse(&mut self, m: &mut Machine) {
        self.h.pointer(m, 0x12_B3ED, 0, 0);
    }
    fn font(&mut self, m: &mut Machine, n: u32) {
        crate::screen::font_select(m, n);
    }
    fn blit(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32) {
        let _ = crate::screen::blit(m, x as i32, y as i32, w as i32, h as i32, src);
    }
    fn blit_keyed(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, src: u32) {
        let _ = crate::screen::picture(m, x as i32, y as i32, w as i32, h as i32, src);
    }
    fn text(&mut self, m: &mut Machine, s: u32, x: i32, y: i32) {
        let _ = crate::screen::text_in(m, s, x, y, 0x91, 0x8D);
    }
    fn present(&mut self, m: &mut Machine) {
        if self.h.feed.is_some() {
            self.h.box_frame(m);
        } else {
            self.h.answer(m, 0x3_F358, &[]);
        }
    }
    fn load_file(&mut self, m: &mut Machine, name: u32, dest: u32) -> u32 {
        disk::load_file(m, self, name, dest).unwrap_or(0)
    }
    fn save_class(&mut self, m: &mut Machine) {
        self.h.answer(m, 0x5_559C, &[]);
    }
    fn sound(&mut self, m: &mut Machine, n: u32) {
        self.h.answer(m, 0x6_998C, &[n]);
    }
    /// The screen is the front end's to show.
    fn flip(&mut self, _m: &mut Machine, _src: u32, _line: u32) {
        crate::engine::noop(0xA_1023);
    }
}

impl crate::customclass::ClassHooks for Custom<'_> {
    fn play(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        self.h.answer(m, 0x6_9938, &[sound, source, volume]);
    }
    fn field_open(&mut self, m: &mut Machine, buf: u32, n: u32) {
        if self.h.feed.is_some() {
            crate::textfield::open(m, buf, n);
        }
        self.field = buf;
    }
    /// Fed, each of the field's frames is a frame shown (53A89's loop
    /// reads no mouse: the keys come from the keyboard's interrupt).
    fn field_frame(&mut self, m: &mut Machine) -> Option<u32> {
        if self.h.feed.is_some() {
            self.h.present(m);
            return crate::textfield::frame(m, self.h);
        }
        for (i, &b) in self.name.iter().take(0xE).chain([0u8].iter()).enumerate() {
            m.w8(self.field + i as u32, b);
        }
        Some(1)
    }
    fn handler(&mut self, m: &mut Machine, addr: u32) {
        self.h.answer(m, addr, &[]);
    }
}

/// custom.c's screens run on `mouse` (or the front end's feed) with the
/// class named `name`; None where they stopped (the mouse ran out, a
/// fault).
pub fn custom_class(m: &mut Machine, h: &mut Defaults, mouse: &[(u8, u16, u16)], name: &str) -> Option<()> {
    let mut c = Custom { h, mouse: mouse.iter().copied().collect(), name: name.bytes().collect(), field: 0 };
    m.guard(|m| crate::customclass::run(m, &mut c)).flatten()
}

/// generate.c's screens (9063D) run on `script` (or the front end's feed)
/// with the name `name`: its result (1 when the summary's roll ended it),
/// or None where it stopped (the script ran out, a fault).
pub fn generate(m: &mut Machine, h: &mut Defaults, script: &[(u8, u16, u16)], name: &str) -> Option<u32> {
    let mut g = Gen { h, script: script.iter().copied().collect(), name: name.bytes().collect(), field: 0 };
    m.guard(|m| crate::generate::generate(m, &mut g)).flatten()
}

/// intro.c's new game (intro.rs, 3A3CE) in the Engine: the main menu,
/// the province, the sex, the class (the questionnaire on `quiz`, or the
/// list and the custom class by address), the background (245EF, its
/// questions answered by `answers` when shown) and generate.c's screens
/// (9063D on `screens` with `name`). Input from the front end's feed when
/// one is set, else `mouse` (buttons, x, y), `keys` (the menus' keys, one
/// a frame) and `boxes` (each yes/no box's answer: 1 the first button, 2
/// the second). The start's own steps (50220, 4F4B7, 4BCFA) are left to
/// the Engine's set-up; the films and the load screen go to `Defaults`.
pub struct Intro<'a> {
    pub h: &'a mut Defaults,
    pub mouse: VecDeque<(u8, u16, u16)>,
    pub keys: VecDeque<u8>,
    pub boxes: VecDeque<u8>,
    pub quiz: Vec<u8>,
    pub answers: Vec<u16>,
    pub screens: Vec<(u8, u16, u16)>,
    pub name: String,
}

impl crate::archive::ArchiveHooks for Intro<'_> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        crate::archive::ArchiveHooks::error(self.h, m, msg);
    }
}

impl Intro<'_> {
    /// The next box answer into [196271]: a yes/no box (kind 5) opened
    /// takes one, a frame's input one while the box still waits (0).
    fn answer_box(&mut self, m: &mut Machine, opened: bool) {
        if self.h.feed.is_none() && (opened || m.r8(crate::intro::ANSWER) == 0) {
            if let Some(a) = self.boxes.pop_front() {
                m.w8(crate::intro::ANSWER, a);
            }
        }
    }
}

impl crate::intro::IntroHooks for Intro<'_> {
    fn load_file(&mut self, m: &mut Machine, name: u32, dest: u32) -> Option<u32> {
        disk::load_file(m, self, name, dest)
    }
    /// The screen is the front end's to show.
    fn flip(&mut self, _m: &mut Machine, _file: u32, _line: u32) {
        crate::engine::noop(0xA_1023);
    }
    /// The VGA page cleared (A0040): the front end's screen.
    fn vga_clear(&mut self, _m: &mut Machine, _line: u32) {
        crate::engine::noop(0xA_0040);
    }
    /// Fed, as `Quiz`'s: the menus' keys reach `key` (1427A8).
    fn mouse(&mut self, m: &mut Machine) -> bool {
        if self.h.feed.is_some() {
            self.h.present(m);
            return true;
        }
        match self.mouse.pop_front() {
            Some((b, x, y)) => {
                m.w8(MOUSE, b);
                m.w16(MOUSE + 4, x);
                m.w16(MOUSE + 6, y);
                true
            }
            None => false,
        }
    }
    fn cursor(&mut self, m: &mut Machine, x: i32, y: i32) {
        self.h.pointer(m, 0x12_B2D3, x, y);
    }
    fn key(&mut self, m: &mut Machine) -> u8 {
        if self.h.feed.is_some() {
            return crate::textfield::last_key(m);
        }
        self.keys.pop_front().unwrap_or(0)
    }
    fn palette(&mut self, m: &mut Machine, pal: u32) {
        let _ = crate::enginedraw::answer(m, &mut self.h.dac, 0xC_D367, &[pal]);
    }
    fn colours(&mut self, m: &mut Machine, rgb: u32, first: u32, n: u32) {
        let _ = crate::enginedraw::answer(m, &mut self.h.dac, 0xC_D33A, &[rgb, first, n]);
    }
    fn clear(&mut self, m: &mut Machine) {
        let _ = crate::screen::clear(m, 0);
    }
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> Option<u32> {
        // fed, the screens take the front end's input as main's restart
        // has them (`Restart`: generate.c's name typed, the frame's input
        // and the boxes' frames for real); the start's own steps stay the
        // Engine's set-up's
        if self.h.feed.is_some() && addr != 0x5_1026 {
            if matches!(addr, 0x5_0220 | 0x4_F4B7 | 0x4_BCFA) {
                return Some(0);
            }
            return crate::intro::IntroHooks::call(&mut Restart(&mut *self.h), m, addr, args);
        }
        match addr {
            0x5_1026 => {
                let mut q = Quiz::new(self.h, &self.quiz);
                let v = question::run(m, &mut q)?;
                self.quiz = q.answers.into_iter().collect();
                Some(v)
            }
            0x5_2DC3 => {
                let mouse = std::mem::take(&mut self.mouse);
                let mut c = Custom { h: self.h, mouse, name: self.name.bytes().collect(), field: 0 };
                crate::customclass::run(m, &mut c)?;
                self.mouse = c.mouse;
                Some(0)
            }
            0x9_063D => {
                let script = std::mem::take(&mut self.screens);
                let mut g = Gen { h: self.h, script: script.into(), name: self.name.bytes().collect(), field: 0 };
                let v = crate::generate::generate(m, &mut g)?;
                self.screens = g.script.into_iter().collect();
                Some(v)
            }
            0x2_45EF => {
                let answers = std::mem::take(&mut self.answers);
                let mut k = crate::engine::Creating { h: self.h, answers: answers.into() };
                crate::character::questionnaire(m, &mut k, args[0] as i32, args[1] as u8 != 0)?;
                self.answers = k.answers.into_iter().collect();
                Some(0)
            }
            // a box's answer: the next scripted one (the box itself drawn
            // by `Defaults`)
            0x3_F09F | 0x4_25F2 => {
                let v = self.h.answer(m, addr, args);
                self.answer_box(m, addr == 0x3_F09F && args.get(1) == Some(&5));
                Some(v)
            }
            // the start's own steps: the Engine's set-up runs them (the
            // start quests 4BCFA once the world is up)
            0x5_0220 | 0x4_F4B7 | 0x4_BCFA => Some(0),
            _ => Some(self.h.answer(m, addr, args)),
        }
    }
}

/// main's restart (10178) reaching intro.c's new game (3A3CE) inside a
/// turn, its frames the front end's: each mouse read a frame fed
/// (`Defaults::present`, the whole input written as a turn's), the
/// cursor moved for real (12B2D3), the menus' key 1427A8 read for real,
/// the flips and clears of the VGA page nothing (the game's code in this
/// memory layout); the rest, the load screen 7B222 among it, by address
/// through `Defaults`.
pub struct Restart<'a>(pub &'a mut Defaults);

impl crate::archive::ArchiveHooks for Restart<'_> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        crate::archive::ArchiveHooks::error(self.0, m, msg);
    }
}

impl crate::intro::IntroHooks for Restart<'_> {
    fn load_file(&mut self, m: &mut Machine, name: u32, dest: u32) -> Option<u32> {
        disk::load_file(m, self, name, dest)
    }
    fn flip(&mut self, _m: &mut Machine, _file: u32, _line: u32) {
        crate::engine::noop(0xA_1023);
    }
    /// The VGA page cleared (A0040): the front end's screen.
    fn vga_clear(&mut self, _m: &mut Machine, _line: u32) {
        crate::engine::noop(0xA_0040);
    }
    fn mouse(&mut self, m: &mut Machine) -> bool {
        self.0.present(m);
        true
    }
    fn cursor(&mut self, m: &mut Machine, x: i32, y: i32) {
        self.0.pointer(m, 0x12_B2D3, x, y);
    }
    fn key(&mut self, m: &mut Machine) -> u8 {
        crate::textfield::last_key(m)
    }
    fn palette(&mut self, m: &mut Machine, pal: u32) {
        let _ = crate::enginedraw::answer(m, &mut self.0.dac, 0xC_D367, &[pal]);
    }
    fn colours(&mut self, m: &mut Machine, rgb: u32, first: u32, n: u32) {
        let _ = crate::enginedraw::answer(m, &mut self.0.dac, 0xC_D33A, &[rgb, first, n]);
    }
    fn clear(&mut self, m: &mut Machine) {
        let _ = crate::screen::clear(m, 0);
    }
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> Option<u32> {
        match addr {
            // generate.c's screens on the feed (`RestartGen`)
            0x9_063D => crate::generate::generate(m, &mut RestartGen(self.0)),
            // the class questionnaire and the custom class, on the feed
            0x5_1026 => question::run(m, &mut Quiz::new(self.0, &[])),
            0x5_2DC3 => {
                let mut c = Custom { h: self.0, mouse: VecDeque::new(), name: Vec::new(), field: 0 };
                crate::customclass::run(m, &mut c).map(|_| 0)
            }
            // the background (245EF), its questions' answers 0 (the
            // questions shown take the feed's clicks by address)
            0x2_45EF => {
                let mut k = crate::engine::Creating { h: self.0, answers: VecDeque::new() };
                crate::character::questionnaire(m, &mut k, args[0] as i32, args[1] as u8 != 0)?;
                Some(0)
            }
            // the start's steps (newgame.rs, qcom.rs), for real
            0x5_0220 => crate::newgame::finish_character(m, self.0).map(|_| 0),
            0x4_F4B7 => crate::newgame::start_position(m, self.0).map(|_| 0),
            0x4_BCFA => crate::qcom::load_starts(m, self.0).map(|_| 0),
            // a frame's input and the box's frame (the yes/no boxes'
            // answers), for real
            0x4_25F2 => {
                self.0.frame_input(m);
                Some(0)
            }
            0x3_F358 => {
                self.0.box_frame(m);
                Some(0)
            }
            _ => Some(self.0.answer(m, addr, args)),
        }
    }
}

/// generate.c's screens (9063D) reached from `Restart`: each mouse read a
/// frame fed, the pointer hidden, shown and moved for real (xninit.rs),
/// the name typed into the text field for real (textfield.rs 8C566,
/// 8C5C9), the frame's input 425F2 and the box's frame 3F358 for real;
/// the rest by address through `Defaults`.
pub struct RestartGen<'a>(pub &'a mut Defaults);

impl crate::archive::ArchiveHooks for RestartGen<'_> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        crate::archive::ArchiveHooks::error(self.0, m, msg);
    }
}

impl crate::text::TextHooks for RestartGen<'_> {
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32> {
        crate::text::TextHooks::quest_symbol(self.0, m, name, kind, other)
    }
    fn building_npc(&mut self, m: &mut Machine, building: u32) -> u32 {
        crate::text::TextHooks::building_npc(self.0, m, building)
    }    fn error(&mut self, m: &mut Machine, msg: u32) {
        crate::text::TextHooks::error(self.0, m, msg)
    }
    fn hint(&mut self, m: &mut Machine, alt: u32) -> Option<u32> {
        crate::text::TextHooks::hint(self.0, m, alt)
    }
    fn spell_name(&mut self, m: &mut Machine) -> Option<u32> {
        crate::text::TextHooks::spell_name(self.0, m)
    }
}

impl crate::generate::GenerateHooks for RestartGen<'_> {
    fn load_file(&mut self, m: &mut Machine, name: u32, dest: u32) -> Option<u32> {
        disk::load_file(m, self, name, dest)
    }
    fn flip(&mut self, _m: &mut Machine, _file: u32, _line: u32) {
        crate::engine::noop(0xA_1023);
    }
    fn mouse(&mut self, m: &mut Machine) -> bool {
        self.0.present(m);
        true
    }
    fn cursor(&mut self, m: &mut Machine, x: i32, y: i32) {
        self.0.pointer(m, 0x12_B2D3, x, y);
    }
    fn hide_mouse(&mut self, m: &mut Machine) {
        self.0.pointer(m, 0x12_B2EB, 0, 0);
    }
    fn show_mouse(&mut self, m: &mut Machine) {
        self.0.pointer(m, 0x12_B3ED, 0, 0);
    }
    fn frame(&mut self, m: &mut Machine) -> Option<()> {
        self.0.frame_input(m);
        Some(())
    }
    fn present(&mut self, m: &mut Machine) {
        self.0.box_frame(m);
    }
    fn message(&mut self, m: &mut Machine, id: u32, kind: u32) {
        self.0.answer(m, 0x3_F09F, &[id, kind]);
    }
    fn notice(&mut self, m: &mut Machine, id: u32, kind: u32) {
        self.0.answer(m, 0x3_F181, &[id, kind]);
    }
    fn field_open(&mut self, m: &mut Machine, buf: u32, n: u32) {
        crate::textfield::open(m, buf, n);
    }
    fn field_frame(&mut self, m: &mut Machine) -> Option<u32> {
        crate::textfield::frame(m, self.0)
    }
    fn sound(&mut self, m: &mut Machine, n: u32) {
        self.0.answer(m, 0x6_998C, &[n]);
    }
}
