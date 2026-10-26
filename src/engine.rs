//! The game as one object a front end drives: boot, a new game, and turns
//! of main's loop, over the ported core.
//!
//! Every routine the ported core still reaches by address (screens,
//! drawing, sound, XnGine's renderer, collision and the like) is answered
//! here by `Defaults::answer`, with a documented default, and counted:
//! `Engine::defaulted` lists them, which is the front end's remaining work.
//! What is real: Z.CFG (config.rs), the disk tables and MAPS.BSA, the
//! region, the new world and character (newgame.rs), the start position
//! with the real dungeon load (arrive.rs, dungeonblock.rs) and automap,
//! and each turn the frame (frame.rs) then the input (input.rs) as main's
//! loop runs them (mainloop.rs).
//!
//! Not ported here (main's boot before its loop): the C runtime's other
//! initialisers, XnGine's start-up, the intro screens and character
//! creation (the character is a fixed default, `Character`), the twelve
//! world updates (they need FACTION.TXT and the region tables loaded).

use std::collections::BTreeMap;

use crate::archive::ArchiveHooks;
use crate::boot;
use crate::config::{self, ConfigHooks};
use crate::disk;
use crate::enter::{EnterHooks, PLAYER, PLAYER_ENTITY};
use crate::exe::Image;
use crate::factiontxt::FactionLoadHooks;
use crate::frame::FrameHooks;
use crate::input;
use crate::machine::Machine;
use crate::mainloop;
use crate::map::{self, MapHooks, RegionHooks};
use crate::newgame;

/// Scratch the engine owns (above the game's own memory, below the arena):
/// the strings it passes by address, the disk tables' areas, 135D00's
/// picture records.
const NAME: u32 = 0x3F_0000;
const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;
const WORK: u32 = 0x60_0000;
const NAMEBUF: u32 = 0x61_0000;
const PICREC: u32 = 0x79_F100;
const PICD: u32 = 0x7A_0000;
const PICSUB: u32 = 0x7A_1000;
/// The BIOS tick counter (18.2 Hz) the clock and the frame read.
const TICKS: u32 = 0x46C;
/// The frame's length (ms).
const FRAME_MS: u32 = 0x19_5AB0;
/// The clock (minutes since the epoch, calendar.rs) and its seconds.
const CLOCK: u32 = crate::calendar::CLOCK;

/// The data files the engine registers in the disk tables (the game's
/// own start-up scans ARENA2; that scan is not ported).
const FILES: &[&str] = &[
    "MAPS.BSA", "BLOCKS.BSA", "HAZE.000", "MONSTER.BSA", "POLITIC.PAK", "CLIMATE.PAK", "REGFLAT.BIN", "TEXT.RSC",
    "FACTION.TXT", "MAPSAVE.SAV",
];

/// The new character: what the intro's screens would have chosen.
#[derive(Clone, Debug)]
pub struct Character {
    /// The eight attributes (strength, intelligence, willpower, agility,
    /// endurance, personality, speed, luck), at the player record's +20h.
    pub attributes: [u16; 8],
    /// The class's hit die (class record +34h).
    pub hit_die: u8,
    pub level: u8,
}

impl Default for Character {
    fn default() -> Self {
        Character { attributes: [50; 8], hit_die: 0x10, level: 1 }
    }
}

/// Where and how to start. Unset fields come from Z.CFG (region,
/// startMap, mapfile).
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub character: Character,
    pub region: Option<u8>,
    pub location: Option<u32>,
    pub dungeon: Option<bool>,
}

/// One turn's input: the scan codes held down, the mouse buttons and its
/// motion. The bindings are the game's (BETAPLYR.DAT is not read yet:
/// `Engine::bind` sets them).
#[derive(Clone, Debug, Default)]
pub struct Input {
    pub keys: Vec<u8>,
    pub left: bool,
    pub right: bool,
    pub dx: i32,
    pub dy: i32,
}

/// What a front end shows: where the player is, health, the time, and the
/// messages the turn produced.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub health: u16,
    pub health_max: u16,
    pub clock: u32,
    pub frame: u32,
    pub region: u8,
    /// [1789FA]: 1 outdoors, 2 a building, 3 a dungeon.
    pub area: u8,
}

/// The answers for everything still reached by address.
#[derive(Default)]
pub struct Defaults {
    /// Address -> times answered by default.
    pub answered: BTreeMap<u32, u64>,
    /// Text the game asked to show (message line, boxes), in order.
    pub messages: Vec<String>,
    /// Error boxes (archive, faction file, configuration).
    pub errors: Vec<String>,
}

fn cstr(m: &Machine, at: u32) -> String {
    let mut s = String::new();
    let mut a = at;
    while (a as usize) < m.mem.len() && s.len() < 400 {
        let b = m.r8(a);
        if b == 0 {
            break;
        }
        s.push(b as char);
        a += 1;
    }
    s
}

/// The id (record +0, low 20 bits) of the loaded region's location whose
/// rectangle holds (x, z), or 0.
fn location_at(m: &Machine, x: u32, z: u32) -> u32 {
    let table = m.r32(map::LOCATIONS);
    for i in 0..m.r32(map::LOCATION_COUNT).min(0x1000) {
        let rec = table.wrapping_add(i * 0x11);
        let x0 = m.r32(rec + 4) & 0x1FF_FFFF;
        let w = m.r32(rec + 8);
        let z0 = w & 0xFF_FFFF;
        let (wx, wz) = (((w << 4) >> 28) << 12, (w >> 28) << 12);
        if x0 <= x && x < x0.wrapping_add(wx.max(0x1000)) && z0 <= z && z < z0.wrapping_add(wz.max(0x1000)) {
            return m.r32(rec) & 0xF_FFFF;
        }
    }
    0
}

fn put_str(m: &mut Machine, at: u32, s: &str) {
    for (i, b) in s.bytes().chain([0]).enumerate() {
        m.w8(at + i as u32, b);
    }
}

impl Defaults {
    /// The default for the routine at `addr`. Most are presentation or
    /// XnGine and answer 0 (nothing drawn, no sound, no collision); the
    /// exceptions are listed here.
    pub fn answer(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        // routines the core reaches by address that are ported: run, not
        // counted as defaulted (tests/motion.rs checks them)
        match addr {
            0x7_E097 => {
                crate::motion::frame_time(m);
                return 0;
            }
            0x7_7A23 => {
                crate::motion::step_bob(m);
                return 0;
            }
            0x9_A6D0 => return crate::objcode::place_player(m, args[0], args[1]),
            // 9A663: how many markers of a kind - new game's dungeon start
            // asks it for kind 6 (a default 0 left the player at the kind-8
            // marker, not the original's kind-6 start)
            0x9_A663 => return crate::objcode::count(m, args[0], args[1]),
            // 81425: the player walks (walk.rs; main's loop calls it)
            0x8_1425 => {
                let _ = crate::walk::frame(m, self);
                return 0;
            }
            _ => {}
        }
        *self.answered.entry(addr).or_insert(0) += 1;
        match addr {
            // 50069, the fatal box (the caller has set the exit): its text
            0x5_0069 => {
                if let Some(&p) = args.first() {
                    self.errors.push(format!("fatal: {}", cstr(m, p)));
                }
                0
            }
            // messages: the message line (7CBA1), a message (3F09F), a box
            // (3EC2A), text drawn (7CA1F): kept as text
            0x7_CBA1 | 0x3_F09F | 0x3_EC2A | 0x7_CA1F => {
                match args.first() {
                    Some(&p) if p != 0 => self.messages.push(cstr(m, p)),
                    _ => {}
                }
                0
            }
            // XnGine's picture records (135DE4, 135D00): zeroed records
            // the builders read (gen_arrive's REAL_BLOCKS answers)
            0x13_5DE4 => PICREC,
            0x13_5D00 => PICD,
            // XnGine C2D81, the location id at x, z: not XnGine's map
            // lookup but the region's location whose rectangle (as
            // map::in_location measures it) holds the point; 0 if none
            0xC_2D81 => {
                let id = location_at(m, args[0], args[1]);
                if std::env::var_os("ENGINE_TRACE").is_some() {
                    eprintln!("C2D81({:x}, {:x}) = {id:x}", args[0], args[1]);
                }
                id
            }
            // 234EB (collision.c, moving with collisions - not ported): a
            // flat floor at the object's height. The move goes through in x
            // and z, the height stays, and the player stands on the ground
            // ([196277] 1, as a move onto a floor leaves it); nothing is met
            0x2_34EB => {
                if let (Some(&o), Some(&mv)) = (args.first(), args.get(2)) {
                    m.w32(o + 7, m.r32(mv));
                    m.w32(o + 0xF, m.r32(mv + 8));
                    m.w8(0x19_6277, 1);
                }
                0
            }
            // a model's size (CE808): nonzero, so models are kept
            0xC_E808 => 0x100,
            // 25BDD: the light level a light table is built for
            0x2_5BDD => 0x40,
            // everything else: 0
            _ => 0,
        }
    }
}

impl crate::walk::WalkHooks for Defaults {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.answer(m, addr, args)
    }
    /// 81343 (the screen's steering regions, not ported): the cursor is
    /// in the middle region (4: no steering), so only the keys walk.
    fn region(&mut self, _m: &mut Machine, _x: u32, _y: u32) -> (u32, u32, u32) {
        *self.answered.entry(0x8_1343).or_insert(0) += 1;
        (4, 0, 0)
    }
}

impl FrameHooks for Defaults {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.answer(m, addr, args)
    }
    fn call2(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> (u32, u32) {
        (self.answer(m, addr, args), 0)
    }
    fn call_out(&mut self, m: &mut Machine, addr: u32, args: &[u32], out: &mut [u32]) -> u32 {
        out.fill(0);
        self.answer(m, addr, args)
    }
    /// No stale stack: a front end has none to model (0).
    fn stale(&mut self, _m: &mut Machine, _addr: u32) -> u32 {
        0
    }
}

impl ArchiveHooks for Defaults {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.errors.push(format!("archive: {}", cstr(m, msg)));
    }
}

impl RegionHooks for Defaults {
    fn leave_area(&mut self, m: &mut Machine) {
        *self.answered.entry(0x8_6D37).or_insert(0) += 1;
        let _ = m;
    }
    /// The region's tables, really read (1DD39).
    fn load_region(&mut self, m: &mut Machine, region: u32) {
        let _ = map::load_region(m, self, region);
    }
}

impl MapHooks for Defaults {
    fn save_bits(&mut self, _m: &mut Machine, _region: u32) {}
    fn location_id(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        self.answer(m, 0xC_2D81, &[x, z])
    }
}

impl EnterHooks for Defaults {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.answer(m, addr, args)
    }
}

impl FactionLoadHooks for Defaults {
    fn error(&mut self, m: &mut Machine, text: u32) {
        self.errors.push(format!("faction: {}", cstr(m, text)));
    }
}

impl ConfigHooks for Defaults {
    fn print(&mut self, m: &mut Machine, msg: u32) {
        self.messages.push(cstr(m, msg));
    }
    fn exit(&mut self, m: &mut Machine, code: u32) {
        self.errors.push(format!("config: exit {code}"));
        m.exit_code = Some(code);
    }
}

pub struct Engine {
    pub m: Machine,
    pub h: Defaults,
}

impl Engine {
    /// Boot FALL.EXE's start-up, read Z.CFG, set up the disk and the
    /// start region, make a new world and character and put it at the
    /// start. Err with the step that failed.
    pub fn new_game(img: &Image, opts: &Options) -> Result<Engine, String> {
        let b = boot::boot(img, &["Z.CFG"], &["PATH=C:\\"]).ok_or("boot")?;
        let mut e = Engine { m: b.m, h: Defaults::default() };
        e.setup(opts)?;
        Ok(e)
    }

    fn setup(&mut self, opts: &Options) -> Result<(), String> {
        let (m, h) = (&mut self.m, &mut self.h);
        put_str(m, NAME, "Z.CFG");
        m.guard(|m| config::load(m, h, NAME)).flatten().ok_or("Z.CFG")?;
        if m.exit_code.is_some() {
            return Err(format!("Z.CFG: {:?}", h.errors));
        }
        // the disk tables and the files (the start-up's scan, not ported)
        m.w32(0x1A_49FC, DIRS_AREA);
        m.w32(0x1A_49F8, DIRS_AREA);
        m.w32(0x1A_49F4, FILES_AREA);
        m.w32(0x1A_4A00, FILES_AREA);
        m.w32(0x1A_4A08, 0);
        for f in FILES {
            put_str(m, NAME, f);
            disk::add_file(m, NAME);
        }
        put_str(m, NAME, "dummy");
        disk::add_dir(m, NAME);
        put_str(m, 0x1A_5B88, "MAPSAVE.SAV");
        m.w32(0x19_5C44, WORK);
        m.w32(0x14_7954, NAMEBUF);
        put_str(m, NAME, "MAPS.BSA");
        let bsa = m.guard(|m| crate::archive::open(m, NAME, 0, false)).flatten().ok_or("MAPS.BSA")?;
        m.w32(0x19_6AAC, bsa);
        // MONSTER.BSA, open for good as the start-up leaves it ([195AC8]:
        // creature making reads its ANIM and ENEMY records)
        put_str(m, NAME, "MONSTER.BSA");
        let mon = m.guard(|m| crate::archive::open(m, NAME, 0, false)).flatten().ok_or("MONSTER.BSA")?;
        m.w32(crate::creature::MONSTER_BSA, mon);
        // POLITIC, CLIMATE and REGFLAT (1FE74): without them every place
        // reads as region 9
        m.guard(|m| map::load_tables(m, h)).flatten().ok_or("region tables")?;
        // 135D00's record points at its part (+0Ch)
        m.w32(PICD + 0xC, PICSUB);
        if let Some(r) = opts.region {
            m.w8(0x1A_5C2B, r);
        }
        if let Some(l) = opts.location {
            m.w32(0x1A_5BDC, l);
        }
        if let Some(d) = opts.dungeon {
            m.w8(0x19_5C50, if d { b'd' } else { b't' });
        }
        // the world, the player's objects, the character
        m.guard(newgame::new_world).flatten().ok_or("new world")?;
        let p = m.r32(PLAYER);
        for (i, a) in opts.character.attributes.iter().enumerate() {
            m.w16(p + 0x20 + 2 * i as u32, *a);
        }
        m.w8(p + 0x81, opts.character.level);
        let class = m.r32(newgame::CLASS);
        m.w8(class + 0x34, opts.character.hit_die);
        m.guard(|m| newgame::finish_character(m, h)).flatten().ok_or("character")?;
        m.guard(|m| newgame::start_position(m, h)).flatten().ok_or_else(|| format!("start position {:?}", h.errors))?;
        if m.exit_code.is_some() {
            return Err(format!("start: game ended {:?}", h.errors));
        }
        // the clock a new game starts at (50E3F's 7EC2Ah minutes, kept at
        // [195998] too; the intro's screens set it in the original)
        m.w32(CLOCK, 0x7_EC2A);
        m.w32(0x19_5998, 0x7_EC2A);
        // the restart main runs before its loop
        mainloop::restart(m, h, 0);
        // the first frame's step until 7E097 counts the timer
        m.w32(FRAME_MS, 55);
        Ok(())
    }

    /// Bind game action `action` to scan or mouse code `code`.
    pub fn bind(&mut self, action: u32, code: u8) {
        self.m.w8(input::BINDINGS + action, code);
    }

    /// One turn of main's loop with `inp` held: about one BIOS tick passes.
    /// None where the game stopped (a fault in the ported core, or the
    /// game ended: `Engine::m.exit_code`).
    pub fn turn(&mut self, inp: &Input) -> Option<()> {
        let m = &mut self.m;
        for c in 0..0xC8u32 {
            m.w8(input::KEYS + c, inp.keys.contains(&(c as u8)) as u8);
        }
        m.w8(input::BUTTONS, inp.left as u8);
        m.w8(input::BUTTONS + 1, inp.right as u8);
        m.w32(input::MOTION, inp.dx as u32);
        m.w32(input::MOTION + 4, inp.dy as u32);
        m.w32(TICKS, m.r32(TICKS).wrapping_add(1));
        // XnGine's timer counts at about 140 Hz (7E097 takes a count as
        // 724h/256 ms); a BIOS tick (54.9 ms) is about 7.7 of them
        m.w32(crate::motion::TICKS, m.r32(crate::motion::TICKS).wrapping_add(8));
        let h = &mut self.h;
        let r = m.guard(|m| mainloop::iteration(m, h)).flatten();
        if let Some(msg) = m.unhooked_fatal.take() {
            self.h.errors.push(format!("fatal: {}", cstr(m, msg)));
        }
        if m.latched() || m.exit_code.is_some() { None } else { r }
    }

    pub fn state(&self) -> State {
        let m = &self.m;
        let pe = m.r32(PLAYER_ENTITY);
        let p = m.r32(PLAYER);
        State {
            x: m.r32(pe + 7) as i32,
            y: m.r32(pe + 0xB) as i32,
            z: m.r32(pe + 0xF) as i32,
            health: m.r16(p + 0x7C),
            health_max: m.r16(p + 0x7E),
            clock: m.r32(CLOCK),
            frame: m.r32(mainloop::FRAMES),
            region: m.r8(0x19_6268),
            area: m.r8(0x17_89FA),
        }
    }

    /// FNV-1a over the game's data (DGROUP) and the object arena: equal
    /// for equal runs.
    pub fn digest(&self) -> u32 {
        let mut h: u32 = 0x811C_9DC5;
        let top = self.m.dpmi_top as usize;
        for &b in self.m.mem[0x17_0000..0x1B_6000].iter().chain(&self.m.mem[0x100_0000..top]) {
            h = (h ^ b as u32).wrapping_mul(0x0100_0193);
        }
        h
    }

    /// The routines answered by default so far, with their counts.
    pub fn defaulted(&self) -> &BTreeMap<u32, u64> {
        &self.h.answered
    }
}
