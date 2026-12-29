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
//! The screens the frame reaches by address run as their ports here too
//! (the paper doll, the spellbook, the options, the item maker, the
//! bank's and a book's opening and closing), and with a `Feed` the modal
//! message box shows its frames to the front end and takes its input.
//!
//! Not ported here (main's boot before its loop): the C runtime's other
//! initialisers and the intro screens; character creation runs its
//! ported pieces (`Creation`) or takes a fixed `Character`, finished as
//! generate.c finishes one.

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
/// the strings it passes by address, the disk tables' areas.
const NAME: u32 = 0x3F_0000;
const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;
const WORK: u32 = 0x60_0000;
const NAMEBUF: u32 = 0x61_0000;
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

/// A character made through creation's ported pieces instead of the fixed
/// `Character`: a standard class (CLASSnn.CFG, 0..17) and the background
/// questionnaire (245EF) answered by the script or, with no answers, at
/// random as the original answers it when not shown.
#[derive(Clone, Debug, Default)]
pub struct Creation {
    pub class: u8,
    /// The answers' indices, one per question; None: answered at random.
    pub answers: Option<Vec<u16>>,
    /// The class questionnaire (question.rs) answered first, one answer
    /// a question (1 a, 2 b, 3 c): its class replaces `class`. None: the
    /// class is chosen directly.
    pub quiz: Option<Vec<u8>>,
    /// generate.c's screens (9063D: name, face, roll, skills, reflexes,
    /// summary) run on these mouse states (buttons, x, y) or the front
    /// end's feed, after the background questionnaire; the name typed is
    /// `Options::name`. None: the class's attributes as they are.
    pub screens: Option<Vec<(u8, u16, u16)>>,
    /// The whole of intro.c's new game (3A3CE, enginequiz.rs `Intro`)
    /// instead of the pieces in order: the main menu, the province, the
    /// sex and the class on these inputs, then the background (on
    /// `answers`), the questionnaire (on `quiz`) and generate.c's screens
    /// (on `screens`, which then must be set) as the screens reach them.
    pub intro: Option<IntroScript>,
}

/// The intro's own inputs: mouse states (buttons, x, y) one a frame, the
/// menus' keys one a frame, each yes/no box's answer (1 the first button,
/// 2 the second).
#[derive(Clone, Debug, Default)]
pub struct IntroScript {
    pub mouse: Vec<(u8, u16, u16)>,
    pub keys: Vec<u8>,
    pub boxes: Vec<u8>,
}

/// Where and how to start. Unset fields come from Z.CFG (region,
/// startMap, mapfile).
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub character: Character,
    /// Make the character through creation (`Creation`); None: the fixed
    /// `character`.
    pub creation: Option<Creation>,
    pub region: Option<u8>,
    pub location: Option<u32>,
    pub dungeon: Option<bool>,
    /// The character's name (player record +0, 20h bytes; the name
    /// screen's, not ported).
    pub name: String,
    /// Sound on: the OPL3 driver and banks read from the game's directory,
    /// 68A1D's start-up run (engineaudio.rs). Off by default: the
    /// original's whole-turn vectors run without sound.
    pub sound: bool,
    /// The optional fixes on (fixes.rs, `Machine::fixes`); 0, the default,
    /// plays the original's bugs as they are.
    pub fixes: u64,
    /// The terrain mode (relief.rs, `Machine::terrain`): regions' ground
    /// reshaped to their lore, walked on. Off, the default, is the original's.
    pub terrain: bool,
    /// The clock to start at (minutes since the start of 3E 400: 5A0h a
    /// day, 7E900h a year), before the world loads (its season's pictures);
    /// None: the original's 7EC2Ah.
    pub clock: Option<u32>,
    /// Only main's own steps up to its restart: no character, no place, for
    /// a front end that goes on to the title menu (`Engine::restart`) or a
    /// saved game (`Engine::load_started`), as the original does. Off, a game with
    /// `character` or `creation` is started at once; one started behind the
    /// title menu leaves its area's tables (XnGine's tree densities C2BB8,
    /// the terrain's quarters C2893) for the first load to find, and the
    /// first load's trees then differ from the original's.
    pub title: bool,
    /// A folder whose own controls file (the name Z.CFG gives) is read in
    /// place of the install's ARENA2's, where it has one: a front end that
    /// keeps the player's files apart from the install.
    pub kept: Option<std::path::PathBuf>,
}

/// The file `name` of the folder `dir`, in whatever case the disk has it.
fn kept_file(dir: &std::path::Path, name: &str) -> Option<Vec<u8>> {
    let e = std::fs::read_dir(dir).ok()?.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name))?;
    std::fs::read(e.path()).ok()
}

/// What generate.c's 9063D does last, once the screens have set the
/// attributes: the maxima (player +30h) become the attributes as made
/// (+20h; A1023, line A1h), and +58h the skill sum levels count from
/// (3D113). Without it the sheet compares each attribute with a maximum
/// of 0 and the first level-up counts every skill point.
fn finish_generation(m: &mut Machine) {
    let p = m.r32(PLAYER);
    crate::cstring::memcpy_at(m, p + 0x30, p + 0x20, 0x10, 0x17_6F41, 0xA1, 0x10);
    m.w32(p + 0x58, crate::character::level_skill_sum(m) as u32);
}

/// One turn's input: the scan codes held down, the mouse buttons and its
/// motion. The bindings are the game's own, read at the start from the
/// controls file Z.CFG names (BETAPLYR.DAT; controls.rs):
/// `Engine::input_for` presses game actions by them, `Engine::bind`
/// changes one.
#[derive(Clone, Debug, Default)]
pub struct Input {
    pub keys: Vec<u8>,
    pub left: bool,
    pub right: bool,
    pub dx: i32,
    pub dy: i32,
    /// The cursor on the 320x200 screen, where the front end has one
    /// (the screens' buttons are hit by it); None leaves it where it was.
    pub at: Option<(i32, i32)>,
}

/// XnGine's mouse as 12B136 leaves it: the buttons (bit 0 left, bit 1
/// right), then x and y words at +4, +6.
const MOUSE: u32 = 0x12_AC00;

/// One frame's input into the game's memory, and about one BIOS tick of
/// time: the scan table, the mouse, its motion and the timers.
fn apply_input(m: &mut Machine, inp: &Input, counts: u32, counted: &mut Counted) {
    apply_keys(m, inp, counts, counted);
    write_mouse(m, inp);
}

/// What goes on from frame to frame of the input.
#[derive(Default)]
struct Counted {
    /// XnGine's counts short of a BIOS tick.
    counts: u32,
    keyboard: Option<Box<Keyboard>>,
}

/// A keyboard as the PC's: it tells of a key once as it goes down and once
/// as it comes up, and of the last one pressed again while it is held, after
/// half a second (the BIOS's own delay and rate). So what the game clears of
/// its scan table (142790, as a name's box opens) stays cleared under the
/// finger still on Enter, and a held Backspace goes on deleting.
struct Keyboard {
    down: [bool; 0x80],
    /// The last key pressed and the counts until it is told of again.
    last: Option<(u8, i32)>,
}

impl Default for Keyboard {
    fn default() -> Keyboard {
        Keyboard { down: [false; 0x80], last: None }
    }
}

impl Keyboard {
    /// 500 ms, then 10.9 a second, in XnGine's counts (145.6 a second).
    const DELAY: i32 = 73;
    const RATE: i32 = 13;

    /// A frame of `counts` with `keys` held: the scan table changed as the
    /// keyboard's interrupts would.
    fn frame(&mut self, m: &mut Machine, keys: &[u8], counts: u32) {
        if let Some((k, left)) = self.last.as_mut() {
            *left -= counts as i32;
            if *left <= 0 && self.down[*k as usize] {
                *left += Keyboard::RATE;
                m.w8(input::KEYS + *k as u32, 1);
                m.w8(0x14_2307, *k);
            }
        }
        for c in 0..0x80u8 {
            let now = keys.contains(&c);
            if now == self.down[c as usize] {
                continue;
            }
            self.down[c as usize] = now;
            m.w8(input::KEYS + c as u32, now as u8);
            if now {
                self.last = Some((c, Keyboard::DELAY));
            } else if self.last.is_some_and(|l| l.0 == c) {
                self.last = None;
            }
        }
    }
}

/// The turn's or frame's input but the mouse driver's own state.
fn apply_keys(m: &mut Machine, inp: &Input, counts: u32, counted: &mut Counted) {
    // a BIOS tick each 8 of XnGine's counts (the default turn's 8: one)
    let counts = if counts == 0 { 8 } else { counts };
    // XnGine's keyboard handler (142840) as each key's change reaches it:
    // the keys let go, then those pressed, each noting its scan code (0
    // let go) in [142307] and its shift, control or alt bit in [142388].
    // Its scan table is 80h bytes (a code's bit 7 is the release): the
    // shift bits, the key tables' pointer [142393] and the tables follow
    let before: [bool; 0x80] = match &counted.keyboard {
        Some(k) => k.down,
        None => std::array::from_fn(|c| m.r8(input::KEYS + c as u32) != 0),
    };
    for down in [false, true] {
        for c in 0..0x80u32 {
            let now = inp.keys.contains(&(c as u8));
            if now == down && before[c as usize] != down {
                let bit = match c {
                    0x1D => 8,
                    0x2A => 1,
                    0x36 => 2,
                    0x38 => 4,
                    _ => 0,
                };
                let sh = m.r32(0x14_2388);
                m.w32(0x14_2388, if down { sh | bit } else { sh & !bit });
                m.w8(0x14_2307, if down { c as u8 } else { 0 });
            }
        }
    }
    if let Some(k) = counted.keyboard.as_mut() {
        k.frame(m, &inp.keys, counts);
    } else {
        for c in 0..0x80u32 {
            m.w8(input::KEYS + c, inp.keys.contains(&(c as u8)) as u8);
        }
    }
    m.w8(input::BUTTONS, inp.left as u8);
    m.w8(input::BUTTONS + 1, inp.right as u8);
    m.w32(input::MOTION, inp.dx as u32);
    m.w32(input::MOTION + 4, inp.dy as u32);
    counted.counts += counts;
    while counted.counts >= 8 {
        counted.counts -= 8;
        m.w32(TICKS, m.r32(TICKS).wrapping_add(1));
    }
    // XnGine's timer counts at about 140 Hz (7E097 takes a count as
    // 724h/256 ms); a BIOS tick (54.9 ms) is about 7.7 of them - unless
    // sound's 140 Hz slot runs (CDDA8 counts them as the front end raises
    // the timer's interrupts: engineaudio.rs)
    if !crate::engineaudio::timer_live(m) {
        m.w32(crate::motion::TICKS, m.r32(crate::motion::TICKS).wrapping_add(counts));
    }
}

/// The farthest the mouse goes across and down: the range CE69A gives the
/// driver (int 33h 7 and 8), seen in the original's RAM. A click in the
/// view picks 6 pixels right of and below the cursor (80A72), and 12A608
/// runs off with a point past the screen: at 310 it never is.
pub const MOUSE_MAX: (i32, i32) = (0x136, 0xC2);

/// What the mouse driver's read (12B136) leaves: the buttons at [12AC00],
/// the cursor at +4, +6.
///
/// The rest of 12B196 with it: the buttons before ([12AC01]), and the
/// double click [12AC02] - bit 0 the left button, bit 1 the right - set
/// for the read that sees a button go down within 8 BIOS ticks and 4
/// pixels each way of where it last went down ([12AF24..2A], [12AF2C..32]).
/// The lists, the talk topics and the save screen's slots act on it.
fn write_mouse(m: &mut Machine, inp: &Input) {
    let before = m.r8(MOUSE);
    let now = inp.left as u8 | (inp.right as u8) << 1;
    m.w8(MOUSE + 1, before);
    m.w8(MOUSE, now);
    if let Some((x, y)) = inp.at {
        m.w16(MOUSE + 4, x.clamp(0, MOUSE_MAX.0) as u16);
        m.w16(MOUSE + 6, y.clamp(0, MOUSE_MAX.1) as u16);
    }
    let (ticks, x, y) = (m.r32(TICKS), m.r16(MOUSE + 4), m.r16(MOUSE + 6));
    let mut twice = 0;
    for (bit, last) in [(1u8, 0x12_AF24), (2, 0x12_AF2C)] {
        if now & bit != 0 && before & bit == 0 {
            let near = |a: u16, b: u16| (a.wrapping_sub(b) as i16).wrapping_abs() < 4;
            if (m.r32(last).wrapping_sub(ticks) as i32).wrapping_abs() < 8 && near(m.r16(last + 4), x) && near(m.r16(last + 6), y) {
                twice |= bit as u16;
            }
            m.w32(last, ticks);
            m.w16(last + 4, x);
            m.w16(last + 6, y);
        }
    }
    m.w16(MOUSE + 2, twice);
}

/// A front end's input for the frames the game shows inside a turn: the
/// modal message box's loop (3F25E) presents each frame (CDD81) and waits
/// for the next input, as the original's own loop does; the waits for a
/// key or a button let go take input until it is. Called with the frame
/// shown; it answers the next frame's input.
pub type Feed = Box<dyn FnMut(&Machine) -> Input>;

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
    /// The VGA DAC as the game last set it (768 6-bit values; empty until
    /// a palette is sent: enginedraw.rs), for the front end's colours.
    pub dac: Vec<u8>,
    /// The front end's input inside a turn (`Feed`). None: message boxes
    /// are not shown (their text goes to `messages`) and the waits for a
    /// key or button let go take it as let go at once.
    pub feed: Option<Feed>,
    /// The front end's copy of `dac`, refreshed before each fed frame (a
    /// screen inside a turn or creation's sends its own palette).
    pub dac_tap: Option<std::sync::Arc<std::sync::Mutex<Vec<u8>>>>,
    /// The turn's mouse held back until the turn's first mouse read
    /// (12B136), as the int 33h driver gives it: the frame's input 812A0
    /// keeps the last frame's buttons ([196279]) before that read, so a
    /// click's press and release are seen (the icons' 5D2DE). A front
    /// end's; off, the turn's input writes it first, as the harness's
    /// whole turns (gen_turns.py `apply`) do.
    pub mouse_at_read: bool,
    /// XnGine's timer counts a turn or frame moves on (0: 8, about a BIOS
    /// tick, as the harness's turns). A front end drawing faster gives
    /// fewer - the game's time step (7E097) scales its motion by them, as
    /// the original's does on a fast machine - and the BIOS tick still
    /// comes each 8 counts (`counted` keeps the rest).
    pub frame_counts: u32,
    counted: Counted,
    /// The turn's mouse waiting for its first read (`mouse_at_read`).
    pending_mouse: Option<Input>,
    /// A modal loop's frame's mouse waiting for the loop's own poll
    /// (`present_unread`).
    next_mouse: Option<Input>,
    /// The mouse's motion of the last frames, the newest last: each one's
    /// timer counts and its motion in screen pixels (`motion_read`).
    motion: std::collections::VecDeque<(u32, i32, i32)>,
    /// The newest frame's motion read already.
    motion_taken: bool,
    /// With a feed, each turn's first mouse read (12B136) still finds the
    /// turn's own buttons - a click in the view, not a frame's
    /// (tests/turns.rs's `feed view`).
    pub feed_view: bool,
    /// The long view (farview.rs): the terrain out to kilometres behind the
    /// original's view. None, the default, draws the original's alone.
    pub far: Option<Box<crate::farview::FarView>>,
    /// Inside the long view's speculative pass (its calls come back here).
    far_pass: bool,
    /// Capture each frame's world for a modern renderer (scene.rs) where
    /// the original's renderer is called; the last frame's in `scene`.
    pub scene_capture: bool,
    pub scene: Option<crate::scene::Scene>,
    /// The models' meshes made so far (scene.rs).
    meshes: crate::scene::Meshes,
    /// With a capture: the world units the captured objects reach outdoors
    /// (0: the original's own cut-off) - the object pass run again
    /// speculatively at that cut-off, all it did undone.
    pub scene_reach: u32,
    /// With a capture: the coarse land's reach in kilometres (0 none), and
    /// its source, kept while the grid stays put.
    pub scene_land: f32,
    land_source: Option<Box<crate::farview::FarView>>,
    /// The last day sky panorama (its pictures reused while the same).
    last_sky: Option<std::sync::Arc<crate::scene::SkyPanorama>>,
    /// With a capture: how many times the original's view the captured
    /// models reach across (a wide screen's; 1 the original's).
    pub scene_wide: f32,
    /// Inside a noted weather call.
    weather_pass: bool,
    /// Other towns read for the scene, by location id: their buildings
    /// baked, or none where reading failed; and the reader working on a
    /// copy of the machine (`TownReader`).
    towns: std::collections::HashMap<u32, Option<std::sync::Arc<crate::scene::TownMesh>>>,
    town_reader: Option<TownReader>,
    /// The distant ground's 2 x 2 blocks (by their first cell's column and
    /// row), grown or being grown (none), and the grower working on its own
    /// copy of the machine (`FarGrower`).
    far_blocks: std::collections::HashMap<(u32, u32), Option<std::sync::Arc<crate::scene::Ground>>>,
    far_grower: Option<FarGrower>,
    /// The last frame's ground, shared on while its maps stay the same.
    last_ground: Option<std::sync::Arc<crate::scene::Ground>>,
    /// Sound on (Options::sound): the OPL3 driver, the OPL writes and the
    /// voices for the front end (engineaudio.rs). None: sound off, as the
    /// harness's sessions have it.
    pub audio: Option<Box<crate::engineaudio::Audio>>,
    /// The front end's ear, given each frame's sound (`engineaudio::frame`).
    pub listener: Option<Box<dyn crate::engineaudio::Listener>>,
    /// Which of 13F4B's three stale words `stale` gives next (the swing's
    /// pick buffer, then the two dwords held there).
    pick_stale: u8,
    /// 12B136's reads this turn (`mouse_read`).
    mouse_reads: u32,
    /// A routine whose call stops the turn there (`Machine::bound_stop`;
    /// Engine::turn gives None, the machine `bounded`): tests/turns.rs's
    /// `stop` line, where the original's next step isn't ported.
    pub stop_at: Option<u32>,
    /// Routines answered 0 even where the Engine would run them (a feed
    /// plays the video player C1500 for real): tests/turns.rs's, as
    /// harness/gen_turns.py stubs them on the original's side.
    pub stubbed: Vec<u32>,
    /// The set-up's own restart: its 3A3CE answered 0 (the set-up made
    /// the character itself), not the intro run on the feed.
    in_setup: bool,
    /// `Options::kept`.
    kept: Option<std::path::PathBuf>,
    /// The mouse driver's speeds (int 33h 1Ah's BX, CX) as CE88D last set
    /// them, for 1Bh's read (CE8A0); None before any set.
    mouse_speed: Option<(u32, u32)>,
}

/// 733AD's pick buffer (the original's a local on its stack): the
/// click's buffer, walk.rs's.
const PICK_LOCAL: u32 = crate::walk::CLICK_BUF;

pub(crate) fn cstr(m: &Machine, at: u32) -> String {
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

fn put_str(m: &mut Machine, at: u32, s: &str) {
    for (i, b) in s.bytes().chain([0]).enumerate() {
        m.w8(at + i as u32, b);
    }
}

/// The 320 x 200 screen put back as `scene::screen` read it.
fn put_screen(m: &mut Machine, screen: &[u8]) {
    let at = m.r32(crate::render::SCREEN) as usize;
    if let Some(d) = m.mem.get_mut(at..at + screen.len()) {
        d.copy_from_slice(screen);
    }
}

impl Defaults {
    /// The long view's far objects: the frame's drawing (frame.rs's
    /// `camera` from 135E90, without the location's update) again with the
    /// cut-off [CEA24] at `reach` units and the fog moved out with it
    /// (14D23C from 200h short, as 50C23 places it). What the original
    /// draws itself is left out: the near plane [CEA20] goes out to four
    /// fifths of its cut-off (nearer is clipped away) and the ground pass
    /// 13E600 is not run - the original's frame, drawn after, covers it.
    /// Run speculatively (`Machine::speculate`): only its pixels stay.
    fn far_objects(&mut self, m: &mut Machine, reach: u32) {
        let own = m.r32(crate::fog::FAR) >> 8;
        m.w32(0xC_EA20, (own * 4 / 5) << 8);
        m.w32(crate::fog::FAR, reach << 8);
        crate::fog::fog(m, reach - 0x200);
        let view = [m.r32(0xC_23B8), m.r32(0xC_23BC), m.r32(0xC_23C0), 0x13_6E00];
        for (addr, args) in [
            (0x13_5E90, &[][..]),
            (0x12_A4F0, &[]),
            (0x13_6AB4, &[]),
            (0x13_7000, &view[..]),
            (0x13_7725, &[0x13_6E00, 0x13_6E24]),
            (0x8_2DF6, &[]),
            (0x12_A870, &[2]),
        ] {
            self.answer(m, addr, args);
            if m.stopped() {
                return;
            }
        }
    }

    /// The objects and flats past the original's cut-off: its object pass
    /// (frame.rs's `camera` from 135E90 to 82DF6) run again speculatively
    /// with the cut-off at `scene_reach` (nothing kept), its queues read
    /// into `sc` (what the original queued itself left out).
    fn far_capture(&mut self, m: &mut Machine, sc: &mut crate::scene::Scene) {
        let own = m.r32(crate::fog::FAR) >> 8;
        let reach = if sc.area == 1 { self.scene_reach.max(own) } else { own };
        let skip = crate::scene::queued_models(m);
        let wide = self.scene_wide.max(1.0);
        let view = [m.r32(0xC_23B8), m.r32(0xC_23BC), m.r32(0xC_23C0), 0x13_6E00];
        self.far_pass = true;
        m.speculate((0, 0), |m| {
            let _ = m.guard(|m| {
                m.w32(crate::fog::FAR, reach << 8);
                // a wider frustum: the view's x scale (137725's [CEA78]) less
                let sx = m.r32(0xC_EA78) as i32 as f32;
                m.w32(0xC_EA78, (sx / wide) as i32 as u32);
                for (addr, args) in [
                    (0x13_5E90, &[][..]),
                    (0x12_A4F0, &[]),
                    (0x13_6AB4, &[]),
                    (0x13_7000, &view[..]),
                    (0x13_7725, &[0x13_6E00, 0x13_6E24]),
                    (0x8_2DF6, &[]),
                ] {
                    self.answer(m, addr, args);
                    if m.stopped() {
                        return;
                    }
                }
                crate::scene::models_into(m, sc, &skip, &mut self.meshes);
                crate::scene::billboards_into(m, sc);
            });
        });
        self.far_pass = false;
    }

    /// The region's other locations within the land's reach, nearest first:
    /// their buildings into `sc.towns`, a location not yet read read now
    /// (one a frame: `far_town`).
    fn far_towns(&mut self, m: &mut Machine, sc: &mut crate::scene::Scene) {
        let (table, n) = (m.r32(crate::map::LOCATIONS), m.r32(crate::map::LOCATION_COUNT).min(5000));
        let here = m.r32(crate::map::CURRENT_LOCATION);
        let reach = self.scene_land as f64 * 40_000.0;
        let (cx, cz) = (sc.camera.pos[0], sc.camera.pos[2]);
        let mut near = Vec::new();
        for i in 0..n {
            let rec = table.wrapping_add(i * 0x11);
            if rec == here || rec as usize + 0x11 > m.mem.len() || m.r8(rec + 7) & 0x80 != 0 {
                continue;
            }
            let (x, w) = ((m.r32(rec + 4) & 0x1FF_FFFF) as f64, m.r32(rec + 8));
            let z = (w & 0xFF_FFFF) as f64;
            // the location's centre (its width and height in 1000h units)
            let (x, z) = (x + (((w << 4) >> 28) as f64) * 2048.0, z + ((w >> 28) as f64) * 2048.0);
            let d = ((x - cx).powi(2) + (z - cz).powi(2)).sqrt();
            if d < reach {
                near.push((d, m.r32(rec) >> 20));
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let near: Vec<u32> = near.into_iter().take(24).map(|(_, id)| id).collect();
        // what the reader has finished
        if let Some(r) = self.town_reader.as_mut() {
            while let Ok((id, t)) = r.done.try_recv() {
                self.towns.insert(id, t);
                r.busy = r.busy.saturating_sub(1);
            }
        }
        // the ones not read yet go to the reader with a copy of the machine
        // as it is now, one batch at a time (its own thread: no frame waits)
        let missing: Vec<u32> = near.iter().copied().filter(|id| !self.towns.contains_key(id)).collect();
        let reader = self.town_reader.get_or_insert_with(TownReader::spawn);
        // (one batch at a time; the copy holds only the pages in use, some
        // 4 MB: machine.rs `sparse_copy`)
        if !missing.is_empty() && reader.busy == 0 && reader.spare.try_recv().is_ok() {
            let copy = m.sparse_copy();
            reader.busy = missing.len();
            for &id in &missing {
                self.towns.insert(id, None);
            }
            let _ = reader.work.send((copy, missing));
        }
        for id in near {
            if let Some(Some(t)) = self.towns.get(&id) {
                sc.towns.push(t.clone());
            }
        }
    }

    /// The distant ground about the camera: the 2 x 2 blocks of cells within
    /// `FAR_CELLS` of its cell, grown on the grower's copy of the machine
    /// (its own thread; the copy made once, again when the ground's
    /// texture file or the terrain mode changes); those grown into the scene.
    fn far_ground(&mut self, m: &mut Machine, sc: &mut crate::scene::Scene) {
        const FAR_CELLS: i64 = 4;
        let width = m.r32(0xC_27ED) as i64;
        let (x, zz) = (sc.camera.pos[0], m.r32(0xC_23D4) as i32 as f64 - sc.camera.pos[2]);
        let (col, row) = ((x / 32768.0).floor() as i64, (zz / 32768.0).floor() as i64);
        let file = m.r16(0xC_287F) as u32 | (m.terrain as u32) << 16;
        let grower = self.far_grower.get_or_insert_with(FarGrower::spawn);
        if grower.file != Some(file) {
            // a new copy (the old blocks were grown for another ground)
            grower.file = Some(file);
            grower.copies += 1;
            let _ = grower.work.send(FarWork::Copy(Box::new(m.sparse_copy())));
            self.far_blocks.clear();
        }
        while let Ok((n, k, g)) = grower.done.try_recv() {
            if n == grower.copies {
                if let Some(b) = self.far_blocks.get_mut(&k) {
                    *b = g;
                }
            }
        }
        // the blocks in reach, nearest first; those too far let go
        let mut want = Vec::new();
        let (c0, r0) = ((col - FAR_CELLS) & !1, (row - FAR_CELLS) & !1);
        for r in (r0..=row + FAR_CELLS).step_by(2) {
            for c in (c0..=col + FAR_CELLS).step_by(2) {
                if c >= 0 && r >= 0 && c + 1 < width && r + 1 < 500 {
                    want.push(((c - col).pow(2) + (r - row).pow(2), (c as u32, r as u32)));
                }
            }
        }
        want.sort();
        self.far_blocks.retain(|k, _| (k.0 as i64 - col).abs() <= FAR_CELLS + 3 && (k.1 as i64 - row).abs() <= FAR_CELLS + 3);
        for &(_, k) in &want {
            if let std::collections::hash_map::Entry::Vacant(e) = self.far_blocks.entry(k) {
                e.insert(None);
                let _ = grower.work.send(FarWork::Grow(k));
            }
            if let Some(Some(g)) = self.far_blocks.get(&k) {
                sc.far.push(g.clone());
            }
        }
    }

    /// 12A870 answered as without a scene capture (the long view's layers,
    /// then the renderer).
    fn answer_draw(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let capture = std::mem::replace(&mut self.scene_capture, false);
        let r = self.answer(m, addr, args);
        self.scene_capture = capture;
        r
    }

    /// The default for the routine at `addr`. Most are presentation or
    /// XnGine and answer 0 (nothing drawn, no sound, no collision); the
    /// exceptions are listed here.
    pub fn answer(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if self.stop_at == Some(addr) {
            m.bound_stop();
            return 0;
        }
        // past a fault (or a stop) the original made no more calls: none
        // answered (a port's later calls would run on rolled-back state)
        if m.stopped() || self.stubbed.contains(&addr) {
            return 0;
        }
        // the long view, when on, outdoors in clear weather: the far terrain
        // and trees, then the original's own drawing to a far cut-off run
        // speculatively (all it did undone but its pixels), behind what the
        // renderer then draws as the original
        // a modern renderer's world (scene.rs): read before the original
        // draws its view, and the screen kept before and after it (what
        // changes after is the interface drawn over the view)
        // the weather over the view, noted for the scene (the pixels it drew)
        if (addr == 0xC_9A89 || addr == 0xC_9CB9) && self.scene_capture && !self.far_pass && !self.weather_pass {
            let before = crate::scene::screen(m);
            self.weather_pass = true;
            let r = self.answer(m, addr, args);
            self.weather_pass = false;
            let after = crate::scene::screen(m);
            if let Some(sc) = self.scene.as_mut() {
                sc.weather = if addr == 0xC_9A89 { 5 } else { 4 };
                sc.weather_drawn = before.iter().zip(&after).map(|(a, b)| a != b).collect();
                sc.weather_after = after;
            }
            return r;
        }
        if addr == 0x12_A870 && !self.far_pass && self.scene_capture {
            let t0 = std::time::Instant::now();
            let mut sc = crate::scene::capture(m, &self.dac, self.last_ground.as_ref(), &mut self.meshes);
            self.last_ground = sc.ground.clone();
            let t1 = t0.elapsed();
            if (self.scene_reach > 0 && sc.area == 1) || self.scene_wide > 1.0 {
                self.far_capture(m, &mut sc);
            }
            let t2 = t0.elapsed();
            if self.scene_land > 0.0 && sc.area == 1 {
                self.far_towns(m, &mut sc);
            }
            if self.scene_land > 0.0 && sc.area == 1 {
                self.far_ground(m, &mut sc);
            }
            let t3 = t0.elapsed();
            if self.scene_land > 0.0 && sc.area == 1 {
                let km = self.scene_land;
                let src = self.land_source.get_or_insert_with(|| Box::new(crate::farview::FarView::new(km)));
                sc.land = src.land(m, &self.dac);
            }
            let t4 = t0.elapsed();
            if std::env::var_os("SCENE_TIMES").is_some() && t4.as_secs_f64() > 0.004 {
                eprintln!("capture {:?} far objects {:?} towns {:?} land {:?}", t1, t2 - t1, t3 - t2, t4 - t3);
            }
            sc.before = crate::scene::screen(m);
            sc.sky = crate::scene::panorama(m, &sc.before, self.last_sky.as_ref());
            self.last_sky = sc.sky.clone();
            self.scene = Some(sc);
            let drawn = self.answer_draw(m, addr, args);
            if let Some(sc) = self.scene.as_mut() {
                sc.after = crate::scene::screen(m);
            }
            return drawn;
        }
        if addr == 0x12_A870 && !self.far_pass {
            if let Some(reach) = self.far.as_deref().and_then(|f| f.clear(m)) {
                self.far.as_deref_mut().unwrap().draw(m, &self.dac);
                let screen = m.r32(crate::render::SCREEN);
                self.far_pass = true;
                m.speculate((screen, screen + 320 * 200), |m| {
                    let _ = m.guard(|m| self.far_objects(m, reach));
                });
                // the original's own view fades into the sky over the last
                // 200h units short of its cut-off, where here the land goes
                // on: drawn once without that (speculatively, over the far
                // layer), then for real as it is, and the first shown
                let behind = crate::scene::screen(m);
                m.speculate((screen, screen + 320 * 200), |m| {
                    crate::fog::fog(m, 0xFFFF_FFFF);
                    let _ = m.guard(|m| self.answer(m, addr, args));
                });
                let clear = crate::scene::screen(m);
                put_screen(m, &behind);
                let drawn = self.answer(m, addr, args);
                self.far_pass = false;
                put_screen(m, &clear);
                return drawn;
            }
        }
        // routines the core reaches by address that are ported: run, not
        // counted as defaulted (tests/motion.rs checks them); the view's
        // and the pictures' in view.rs
        if let Some(r) = crate::view::route(m, self, addr, args) {
            return r;
        }
        // movement, line of sight, collisions, a missile's flight
        // (enginemove.rs)
        if let Some(r) = crate::enginemove::answer(self, m, addr, args) {
            return r;
        }
        // the rarely reached ones: armour, a door, quest events, a break
        // (enginerare.rs)
        if let Some(r) = crate::enginerare::answer(self, m, addr, args) {
            return r;
        }
        // sound.c, the sample cache, SOS's songs and the digital calls
        // (engineaudio.rs)
        if let Some(r) = crate::engineaudio::route(m, self, addr, args) {
            return r;
        }
        // time passing's and the save's ported callees (enginetime.rs)
        if let Some(r) = crate::enginetime::route(m, self, addr, args) {
            return r;
        }
        // the frame's and the walk's per-turn routines (engineturn.rs)
        if let Some(r) = crate::engineturn::route(m, self, addr, args) {
            return r;
        }
        // the potion maker and the small interface routines (engineui.rs)
        if let Some(r) = crate::engineui::route(m, self, addr, args) {
            return r;
        }
        // the quest and text routines quests-2 ported (enginequest.rs)
        if let Some(r) = crate::enginequest::route(m, self, addr, args) {
            return r;
        }
        // the last small ones: a guild hall's quest pass, a tree deleted,
        // the item pictures, an encounter's creature (25BDD: the dungeon's
        // random-monster markers' tables), a binding held... (enginelast.rs)
        if let Some(r) = crate::enginelast::route(m, self, addr, args) {
            return r;
        }
        // equip.c's and inven.c's last: shops' stock, paintings, the
        // inventory's pictures, the transport menu; 777B8 (engineequip.rs)
        if let Some(r) = crate::engineequip::route(m, self, addr, args) {
            return r;
        }
        // the shut-down, the clean exit, main's tables and palette step
        // (enginestart.rs)
        if let Some(r) = crate::enginestart::route(m, self, addr, args) {
            return r;
        }
        // the services' leftovers: the tavern's room key, haggling's
        // offers, the bank's loops and the guild hall's menu (fed)
        // (engineservices.rs)
        if let Some(r) = crate::engineservices::route(m, self, addr, args) {
            return r;
        }
        // world leftovers: the night's spawns, pools and the sky's buffers
        // freed, haggling's offer settled (engineworld.rs)
        if let Some(r) = crate::engineworld::route(m, self, addr, args) {
            return r;
        }
        // kludge.c: the new game's kit and the debug pick list
        // (enginekludge.rs)
        if let Some(r) = crate::enginekludge::route(m, self, addr, args) {
            return r;
        }
        // the screens' leftovers: sheet.c's buttons, the biography, the
        // icons' and click.c's small routines (enginesheet.rs)
        if let Some(r) = crate::enginesheet::route(m, self, addr, args) {
            return r;
        }
        // what the ported routines ask of each other by address (enginelinks.rs)
        if let Some(r) = crate::enginelinks::route(m, self, addr, args) {
            return r;
        }
        // CE88D, XnGine's mouse speeds set (int 33h 1Ah), stays a stand-in
        // but the driver keeps them; CE8A0 reads them back (xninit.rs,
        // int 33h 1Bh answered by `Defaults`' XnHooks)
        if addr == 0xC_E88D {
            self.mouse_speed = Some((args.first().copied().unwrap_or(0), args.get(1).copied().unwrap_or(0)));
        }
        if addr == 0xC_E8A0 {
            let r = crate::xninit::Regs::default();
            crate::xninit::mouse_get(self, m, r, args.first().copied().unwrap_or(0), args.get(1).copied().unwrap_or(0));
            return 0;
        }
        // the HUD's and the screens' pictures, the font, the message lines
        // (enginedraw.rs); a message line's text kept for the front end too
        if addr == 0x7_CBA1 {
            match args.first() {
                Some(&p) if p != 0 => self.messages.push(cstr(m, p)),
                _ => {}
            }
        }
        if let Some(r) = crate::enginedraw::answer(m, &mut self.dac, addr, args) {
            return r;
        }
        // the sky 3478D and the rain and snow 3533F (sky.rs)
        if let Some(r) = crate::sky::route(m, self, addr) {
            return r;
        }
        // 5DB95: the compass (compass.rs); C808D: XnGine's heading from a
        // point to another (text::heading)
        if addr == 0x5_DB95 {
            let _ = crate::compass::compass(m, args.first().copied().unwrap_or(0));
            return 0;
        }
        if addr == 0xC_808D {
            let a = |i: usize| args.get(i).copied().unwrap_or(0);
            return crate::text::heading(m, a(0), a(1), a(2), a(3)).unwrap_or(0);
        }
        // ported routines the game reaches by address, run for real
        // (wholeframe-5's inventory): XnGine's view, focal lengths and
        // drawer set (xninit.rs), the logbook tidied (qinit.rs), a
        // person's name (names.rs), a CIF picture and its mirror
        // (image.rs), the moving links (links.rs), a book's number and
        // value (magicitem.rs); damage, a hit's flash and the sound
        // channels below
        {
            let a = |i: usize| args.get(i).copied().unwrap_or(0);
            match addr {
                0x12_A2D0 => {
                    crate::xninit::set_view(m, a(0), a(1), a(2), a(3));
                    return 0;
                }
                0x12_A274 => {
                    crate::xninit::set_focal(m, a(0), a(1));
                    return 0;
                }
                0x12_A254 => {
                    crate::xninit::set_drawers(m, a(0));
                    return 0;
                }
                0x6_B2E2 => {
                    crate::qinit::logbook_tidy(m);
                    return 0;
                }
                0x8_B48B => return crate::names::person_name(m, a(0)).unwrap_or(0),
                0xC_DB7A => {
                    let _ = crate::image::cif_mirror(m, a(0), a(1), a(2));
                    return 0;
                }
                0x6_57B2 => return crate::links::movement(m, a(0)).unwrap_or(0),
                0x6_4589 => {
                    let _ = crate::links::start(m, a(0), a(1));
                    return 0;
                }
                0x5_F75B => {
                    let _ = crate::magicitem::book(m, a(0), a(1));
                    return 0;
                }
                // defaults-2: an object shown (7E31C), one item repaired
                // (96ECC), guards about (40AFD); 8E3F7's walk below
                0x7_E31C => {
                    crate::objwalk::show(m, a(0));
                    return 0;
                }
                0x9_6ECC => {
                    crate::objwalk::repair_one(m, a(0));
                    return 0;
                }
                0x4_0AFD => return crate::damage::guards_near(m),
                // 8523E: a model by its parts (its id through the cache,
                // 85163 below); 6B7EE: a building on sale listed by the bank
                0x8_523E => {
                    let id = crate::objwalk::model_id(m, a(0), a(1), a(2));
                    return self.answer(m, 0x8_5163, &[id]);
                }
                0x6_B7EE => {
                    let _ = crate::objwalk::bank_target(m, a(0), &mut |m: &mut Machine, k, n, v| {
                        Some(self.answer(m, 0x8_523E, &[k, n, v]))
                    });
                    return 0;
                }
                // XnGine's CD53C: the hurt flash's red sieve
                0xC_D53C => {
                    let _ = crate::damage::hurt_overlay(m);
                    return 0;
                }
                // 8E3F7: the routine on every object of the tree, by
                // address (the repair 96ECC is the port above)
                0x8_E3F7 => {
                    let routine = a(1);
                    let _ = crate::objwalk::walk(m, a(0), &mut |m: &mut Machine, o| {
                        self.answer(m, routine, &[o]);
                        Some(())
                    });
                    return 0;
                }
                // defaults-4: XnGine's joystick axes, once a frame
                0x15_2D00 => {
                    crate::joystick::axes(m);
                    return 0;
                }
                // libs: the file routines hooks reach by address (the
                // controls file, the enchanting dump, the stock files):
                // opens 6CD6E (data, where 6D13E says), 6CDAB (hard disk)
                // and 6CE0D (created there), read A00CB, write A0B42, lseek
                // A006E and close 9DEA7 / A3917 - on the DOS model
                0x6_CD6E => return disk::open(m, a(0)).unwrap_or(u32::MAX),
                0x6_CDAB => return disk::open_hd(m, a(0)).unwrap_or(u32::MAX),
                0x6_CE0D => return crate::rumour::create_hd(m, a(0)).unwrap_or(u32::MAX),
                0xA_00CB => return crate::clib::read(m, a(0), a(1), a(2)),
                0xA_0B42 => return crate::clib::write(m, a(0), a(1), a(2)),
                0xA_006E => return crate::clib::lseek(m, a(0), a(1), a(2)),
                0x9_DEA7 | 0xA_3917 => return crate::clib::close(m, a(0)),
                // 9D986: the journey's "Days left" over the map (travel.rs;
                // its text 7CA1F and the frame CDD81 through here)
                0x9_D986 => {
                    let _ = crate::travel::days_left(m, a(0), &mut |m: &mut Machine, x, args: &[u32]| {
                        self.answer(m, x, args);
                    });
                    return 0;
                }
                // 78C79 / 78B8A: the creatures' pictures reloaded after a
                // load (moninit.rs), read from the archive for real
                0x7_8C79 => {
                    struct Pics<'a>(&'a mut Defaults);
                    impl crate::moninit::PicturesHooks for Pics<'_> {
                        fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
                            self.0.pictures_call(m, addr, args)
                        }
                    }
                    crate::moninit::reload(m, &mut Pics(self));
                    return 0;
                }
                0x7_8B8A => {
                    struct Pics<'a>(&'a mut Defaults);
                    impl crate::moninit::PicturesHooks for Pics<'_> {
                        fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
                            self.0.pictures_call(m, addr, args)
                        }
                    }
                    let _ = crate::moninit::reload_one(m, &mut Pics(self), a(0));
                    return 0;
                }
                // 12B3ED: the mouse pointer shown (xninit.rs; the text
                // field shows it)
                0x12_B3ED => {
                    let _ = crate::xninit::show_pointer(m);
                    return 0;
                }
                // 12B2EB / 12B2D3: the pointer hidden, moved (xninit.rs;
                // the automap's frames)
                0x12_B2EB => {
                    let _ = crate::xninit::hide_pointer(m);
                    return 0;
                }
                0x12_B2D3 => {
                    let _ = crate::xninit::move_pointer(m, a(0), a(1));
                    return 0;
                }
                // 24AB1: the click on a background answer (biography.rs),
                // on the front end's input; without a feed it would never
                // end, so the default stands
                0x2_4AB1 if self.feed.is_some() => {
                    let _ = crate::biography::click_answer(m, &mut Clicking(self));
                    return 0;
                }
                // 7EE38: the save's thumbnail of the screen (options.rs)
                0x7_EE38 => {
                    let _ = crate::options::thumbnail(m);
                    return 0;
                }
                // 7CA1F with all five of its arguments: the text drawn
                // with its shadow (screen::text_in), and kept as text; the
                // callers that leave its colours to their stale registers
                // stay text only (below)
                0x7_CA1F if args.len() >= 5 => {
                    let _ = crate::screen::text_in(m, a(0), a(1) as i32, a(2) as i32, a(3) as u8, a(4) as u8);
                    if a(0) != 0 {
                        self.messages.push(cstr(m, a(0)));
                    }
                    return 0;
                }
                // 4F3F6: the character on the sheet's background (its
                // picture loaded, shaded on and freed for real)
                0x4_F3F6 => {
                    crate::charsheet::info_screen(m, &mut |m: &mut Machine, a, args: &[u32]| match a {
                        0x6_CB53 => disk::load_file(m, self, args[0], args[1]).unwrap_or(0),
                        0xC_B552 => {
                            let _ = crate::charsheet::shade_copy(m, args[0]);
                            0
                        }
                        0xA_0024 => {
                            crate::heap::release(m, args[0], args[1], args[2]);
                            0
                        }
                        _ => self.answer(m, a, args),
                    });
                    return 0;
                }
                _ => {}
            }
            // through the frame's hook sets (frame::ByCall): damage dealt
            // (damage.rs), a hit's flash (missile.rs), the sound channels
            // and the music (sound.rs), a moment's fatigue 72360
            // (rest::tick_fatigue)
            let mut by = crate::frame::ByCall::new(self);
            match addr {
                // 26565: a minute's encounter roll and its spawns (spawn.rs)
                0x2_6565 => {
                    let _ = crate::spawn::roll(m, &mut by, a(0), a(1));
                    return 0;
                }
                0x2_E914 => return crate::damage::apply_damage(m, &mut by, a(0), a(1) as i32, a(2)).unwrap_or(0) as u32,
                0x2_F490 => {
                    let _ = crate::missile::flash(m, &mut by, a(0), a(1), a(2));
                    return 0;
                }
                // 2FA97: the dying's end (the fade, the death movie, main's
                // loop sent to the death/load screen)
                0x2_FA97 => {
                    crate::damage::death_ending(m, &mut by);
                    return 0;
                }
                // 2F3FA: the player's hurt flash (XnGine's CD53C by address)
                0x2_F3FA => {
                    crate::damage::hurt_flash(m, &mut by, a(0) as i32);
                    return 0;
                }
                0x6_8C06 => {
                    let _ = crate::sound::update(m, &mut by);
                    return 0;
                }
                0x6_974E => {
                    crate::sound::play_music(m, &mut by, a(0));
                    return 0;
                }
                0x6_96A3 => {
                    crate::sound::stop(m, &mut by, a(0));
                    return 0;
                }
                0x6_987B => {
                    crate::sound::music_volume_again(m, &mut by);
                    return 0;
                }
                0x6_98AF => {
                    crate::sound::set_music_volume(m, &mut by, a(0));
                    return 0;
                }
                0x6_98EC => {
                    crate::sound::replay_music(m, &mut by);
                    return 0;
                }
                0x7_2360 => {
                    let _ = crate::rest::tick_fatigue(m, &mut by);
                    return 0;
                }
                // 717EC, the rest key: the rest screen set up (its frame,
                // 7193D, is frame.rs's)
                0x7_17EC => {
                    crate::rest::start_rest(m, &mut by);
                    return 0;
                }
                _ => {}
            }
        }
        // 6CB53: a file loaded onto the heap, for real (the rest screen's
        // pictures among others)
        if addr == 0x6_CB53 {
            let a = |i: usize| args.get(i).copied().unwrap_or(0);
            return disk::load_file(m, self, a(0), a(1)).unwrap_or(0);
        }
        // 12B136, the mouse driver's read: a held button let go without a
        // front end (the waits for a click's release end), the next
        // frame's input with one (`mouse_read`)
        if addr == 0x12_B136 {
            self.mouse_read(m);
            return 0;
        }
        // 12B47E, the driver's motion since its last read (a front end's;
        // the harness's turns have none)
        if addr == 0x12_B47E && self.mouse_at_read {
            let (x, y) = self.motion_read(m);
            for (k, v) in [x, y].into_iter().enumerate() {
                if let Some(&at) = args.get(k).filter(|&&at| at != 0) {
                    m.w16(at, v as u16);
                }
            }
            return 0;
        }
        // 7CA85: text centred on x with a shadow (screen.rs; the rest
        // screen's hours)
        if addr == 0x7_CA85 {
            let a = |i: usize| args.get(i).copied().unwrap_or(0);
            let _ = crate::screen::text_centred_in(m, a(0), a(1) as i32, a(2) as i32, a(3) as u8, a(4) as u8);
            return 0;
        }
        // 143914: the clip rectangle's rows filled with a colour
        // (screen::clear; the rest screen clears the view with it)
        if addr == 0x14_3914 {
            let _ = crate::screen::clear(m, args.first().copied().unwrap_or(0));
            return 0;
        }
        // 4A6B5: TEXT.RSC's record into 190FE4, for real (text.rs; the
        // start's "You pass a stack of firewood" among others)
        if addr == 0x4_A6B5 {
            let a = |i: usize| args.get(i).copied().unwrap_or(0);
            let _ = crate::text::text_record(m, self, a(0), a(1), a(2));
            return crate::text::WORK;
        }
        // the text field's set-up 8C566 and XnGine's key flush 142790
        // and the field's frame 8C5C9 (textfield.rs)
        match addr {
            0x8_C566 => {
                let a = |i: usize| args.get(i).copied().unwrap_or(0);
                crate::textfield::open(m, a(0), a(1));
                return 0;
            }
            0x14_2790 => {
                crate::textfield::flush(m);
                return 0;
            }
            // the field's frame: its text and cursor drawn, a key applied
            0x8_C5C9 => return crate::textfield::frame(m, self).unwrap_or(0),
            _ => {}
        }
        match addr {
            // XnGine's fog set-up 14D23C (fog.rs; 50C23, 3478D and C9C70
            // are sky.rs's routes above)
            0x14_D23C => {
                crate::fog::fog(m, args.first().copied().unwrap_or(0));
                return 0;
            }
            // 77B9E: the song for where the player is (music.rs; its
            // rand() and srand() keep the game's random stream as the
            // original's); the song itself, 6974E, by address
            0x7_7B9E => {
                crate::music::choose(m, self);
                return 0;
            }
            // the ambient loops, all sounds off, the camera's trail
            // (ambient.rs); the sound driver's calls stay by address
            0x6_9B7F => {
                crate::ambient::frame(m, self);
                return 0;
            }
            0x6_9A62 => {
                let a = |i: usize| args.get(i).copied().unwrap_or(0);
                return crate::ambient::play_loop(m, self, a(0), a(1));
            }
            0x6_9D36 => {
                crate::ambient::all_off(m, self);
                return 0;
            }
            0x6_9DAA => {
                crate::ambient::release(m, self);
                return 0;
            }
            0x7_6CF7 => {
                crate::ambient::trail(m);
                return 0;
            }
            // 8059B: the arrow drawn over its save (walk.rs)
            0x8_059B => {
                crate::walk::arrow(m, self);
                return 0;
            }
            // the footsteps 76B50 and a step of the trail 76DB9
            // (ambient.rs; the area byte is always 1..3 here)
            0x7_6B50 => {
                crate::ambient::footstep(m, self, 0);
                return 0;
            }
            0x7_6DB9 => {
                crate::ambient::trail_step(m);
                return 0;
            }
            // the area's chance sounds 78235 (ambient.rs)
            0x7_8235 => {
                crate::ambient::chances(m, self);
                return 0;
            }
            // the player's ongoing effects 67D4F and the room notice 80051
            // (ongoing.rs)
            0x6_7D4F => {
                let _ = crate::ongoing::minute(m, self);
                return 0;
            }
            0x8_0051 => {
                let _ = crate::ongoing::room_notice(m, self);
                return 0;
            }
            // the hands' pictures (weapon.rs), loaded and freed for real
            0x7_28D2 => {
                let _ = crate::weapon::pictures(m, self);
                return 0;
            }
            0x7_3EDB => {
                crate::weapon::free(m, self);
                return 0;
            }
            0x7_2916 => {
                let a = |i: usize| args.get(i).copied().unwrap_or(0);
                let _ = crate::weapon::hand(m, self, a(0), a(1));
                return 0;
            }
            0x7_E097 => {
                crate::motion::frame_time(m);
                return 0;
            }
            0x7_7A23 => {
                crate::motion::step_bob(m);
                return 0;
            }
            0x9_A6D0 => return crate::objcode::place_player(m, args[0], args[1]),
            // 50E3F: the world made new after the player's death (main's
            // loop, [195D7C] negative); EAX its last clear's pointer
            0x5_0E3F => return crate::newgame::reset_world(m, self).map_or(0, |_| 0x19_0504),
            // 9A663: how many markers of a kind - new game's dungeon start
            // asks it for kind 6 (a default 0 left the player at the kind-8
            // marker, not the original's kind-6 start)
            0x9_A663 => return crate::objcode::count(m, args[0], args[1]),
            // 81425: the player walks (walk.rs; main's loop calls it)
            0x8_1425 => {
                let _ = crate::walk::frame(m, self);
                return 0;
            }
            // the screens' opening and closing (the frame draws them for
            // real): the character sheet and the logbook
            // 26904: the automap (automap.rs), its frames fed as the
            // modal screens' are (without a feed nothing could close it:
            // a default)
            0x2_6904 if self.feed.is_some() => {
                let _ = crate::automap::screen(m, &mut Screens(self));
                return 0;
            }
            // 28940: the old map files pruned (townmap.rs)
            0x2_8940 => {
                let _ = crate::townmap::prune(m);
                return 0;
            }
            0x3_B1F3 => return crate::charsheet::open(m, self, args.first().copied().unwrap_or(0)).unwrap_or(0),
            0x3_B436 => return crate::charsheet::close(m, self).unwrap_or(0),
            0x6_A683 => return crate::logbook::open(m, self, args.first().copied().unwrap_or(0)).unwrap_or(0),
            0x6_A852 => {
                let _ = crate::logbook::key(m, self);
                return 0;
            }
            // 58E15: the paper doll, for real (its file loads and frees
            // real, the texture cache and 4D195 by default)
            0x5_8E15 => {
                let (x, y) = (args.first().copied().unwrap_or(0), args.get(1).copied().unwrap_or(0));
                let _ = crate::doll::paper_doll(m, &mut Dolling(self), x, y, DOLL_FRAME);
                return 0;
            }
            // the spellbook: its frame 4193C and its opening 417C8
            0x4_193C => {
                let _ = crate::spellbook::frame(m, &mut Screens(self));
                return 0;
            }
            0x4_17C8 => {
                let forced = args.first().copied().unwrap_or(0);
                return crate::spellbook::open(m, &mut Screens(self), forced).unwrap_or(0);
            }
            // options: the frame 433DA, the opening 4330A, the closing
            // 434F2 (also a button's handler)
            0x4_33DA => {
                let _ = crate::options::frame(m, &mut Screens(self));
                return 0;
            }
            0x4_330A => {
                let forced = args.first().copied().unwrap_or(0);
                return crate::options::open(m, &mut Screens(self), forced).unwrap_or(0);
            }
            0x4_34F2 => return crate::options::close(m, &mut Screens(self)).unwrap_or(0),
            // the options screen's buttons (optscreens.rs); its sub-screens
            // (controls, details, joystick) loop until a click answers, so
            // only under a feed
            0x4_374C | 0x4_3783 | 0x4_37B7 | 0x4_37F1 | 0x4_3818 | 0x4_384D | 0x4_38DF | 0x4_3958 | 0x4_3978 => {
                let (a0, a1) = (args.first().copied().unwrap_or(0), args.get(1).copied().unwrap_or(0));
                return crate::optscreens::call(m, &mut Screens(self), addr, a0, a1).unwrap_or(0);
            }
            0x4_3CD6 | 0x4_3F9C | 0x4_45B5 if self.feed.is_some() => {
                return crate::optscreens::call(m, &mut Screens(self), addr, 0, 0).unwrap_or(0);
            }
            // click.c's screens (repair, daedra, the generic menu; opened
            // by the buildings' services) and their pick popup
            0x7_5968 | 0x7_5BF2 | 0x7_6826 => {
                let s = match addr {
                    0x7_5968 => crate::clickscreen::Screen::Repair,
                    0x7_5BF2 => crate::clickscreen::Screen::Daedra,
                    _ => crate::clickscreen::Screen::Menu,
                };
                let _ = crate::clickscreen::frame(m, &mut Screens(self), s);
                return 0;
            }
            0x7_5101 => {
                let _ = crate::clickscreen::popup_frame(m, &mut Screens(self));
                return 0;
            }
            // the screens' closes (their buttons' handlers, screenbits.rs,
            // reach them by address)
            0x7_5A75 | 0x7_5CFF | 0x7_6952 => {
                let s = match addr {
                    0x7_5A75 => crate::clickscreen::Screen::Repair,
                    0x7_5CFF => crate::clickscreen::Screen::Daedra,
                    _ => crate::clickscreen::Screen::Menu,
                };
                let _ = crate::clickscreen::close(m, &mut Screens(self), s);
                return 0;
            }
            // the generic menu's second button (the shop's sale)
            0x7_69ED => {
                let _ = crate::clickscreen::menu_action(m, &mut Screens(self));
                return 0;
            }
            // its first, Talk (lastports.rs): the menu closed, then 756C6
            0x7_69C6 => {
                let _ = m.guard(|m| crate::lastports::talk_button(m, &mut Screens(self)));
                return 0;
            }
            // 15674(obj): start talking (talk.rs: refusals, disposition,
            // the language fee or the conversation 14AE8, which puts the
            // game in mode 0Ch for the screen below); 756C6(npc): plain
            // talk with a person (building.rs: quest events first)
            0x1_5674 => {
                let obj = args.first().copied().unwrap_or(0);
                let _ = m.guard(|m| crate::talk::start(m, &mut Screens(self), obj));
                return 0;
            }
            0x7_56C6 => {
                let npc = args.first().copied().unwrap_or(0);
                let _ = crate::building::person(m, &mut crate::frame::ByCall::new(self), npc);
                return 0;
            }
            // 59973(obj): a person's block, what talking to a person
            // (kind 8 or 35h) reads (person.rs)
            0x5_9973 => {
                let obj = args.first().copied().unwrap_or(0);
                return m.guard(|m| crate::person::block(m, obj)).flatten().unwrap_or(0);
            }
            // 14EA8: the conversation screen (talkscreen.rs)
            0x1_4EA8 => {
                let _ = crate::talkscreen::frame(m, &mut Screens(self));
                return 0;
            }
            // the conversation's buttons reached by address (converse.rs):
            // the end 15F4E, a click on the list 17348 (its number), ask
            // 1625D
            0x1_5F4E => {
                let _ = crate::converse::end(m, &mut Screens(self));
                return 0;
            }
            0x1_7348 => {
                let k = args.first().copied().unwrap_or(0);
                let _ = crate::converse::click_list(m, &mut Screens(self), k);
                return 0;
            }
            0x1_625D => {
                let _ = crate::converse::ask(m, &mut Screens(self));
                return 0;
            }
            // 37740: the spellmaker's spin on its closing key (37732),
            // reached from its frame (frame.rs runs 37014 for real)
            // and 92C39: the inventory window's on escape (92BE2)
            // and 1F107: the tavern's on escape
            0x3_7740 | crate::invwin::KEY_WAIT | crate::tavern::KEY_LEAVE => {
                self.let_go(m, 1);
                return 0;
            }
            // the spins on Enter (scan code 1Ch) after a line typed: the
            // tavern's days (1F15D), a donation (70D48), the hours to rest
            // and to loiter (71B62, 71D59), a place on the travel map
            // (9AC43's two)
            crate::tavern::KEY_ROOM
            | crate::guildsvc::KEY_DONATE
            | crate::rest::KEY_PROMPT
            | crate::rest::KEY_LOITER
            | crate::travelmap::KEY_TYPED
            | crate::travelmap::KEY_FOUND => {
                self.let_go(m, 0x1C);
                return 0;
            }
            // 94FA8: the item chosen (the magic-item list's) used, for
            // real (invuse.rs; casting through 5ABE6 above)
            0x9_4FA8 => {
                let _ = crate::invuse::use_item(m, &mut crate::building::ByCall(&mut Screens(self)));
                return 0;
            }
            // defaults-7: ported routines reached by address - an event to
            // every running quest (4BC43, quests.rs), a listed spell cast
            // (5A91A, spellbook.rs), the item lists' left list and an
            // item's cell (95D2C, 934F6, invwin.rs)
            0x4_BC43 => {
                let a = |i: usize| args.get(i).copied().unwrap_or(0);
                let _ = crate::quests::broadcast(m, self, a(0), a(1));
                return 0;
            }
            0x5_A91A => {
                let id = args.first().copied().unwrap_or(0);
                return crate::spellbook::cast_listed(m, &mut Screens(self), id).unwrap_or(0);
            }
            0x9_5D2C => {
                let table = args.first().copied().unwrap_or(0);
                let _ = crate::invwin::left_list(m, &mut crate::building::ByCall(&mut Screens(self)), table);
                return 0;
            }
            0x9_34F6 => {
                let a = |i: usize| args.get(i).copied().unwrap_or(0);
                return crate::invwin::cell(m, &mut crate::building::ByCall(&mut Screens(self)), a(0), a(1), a(2)).unwrap_or(0);
            }
            // the logbook's entries gathered (6ABA8, logbook.rs) and what
            // a journey would leave behind (3C6F1, leftbehind.rs)
            0x6_ABA8 => {
                let _ = crate::logbook::gather(m, self);
                return 0;
            }
            0x3_C6F1 => return crate::leftbehind::left_behind(m, self).unwrap_or(0),
            // 4AB2F: minutes pass, for real (time.rs; main's loop's one a
            // turn, training's three hours, the court's days)
            0x4_AB2F => {
                let minutes = args.first().copied().unwrap_or(0);
                let _ = crate::time::pass_minutes(m, &mut crate::frame::ByCall::new(self), minutes);
                return 0;
            }
            // the item maker: the frame 56004, the opening 55E35 (kind),
            // the closing 561D8
            0x5_6004 => {
                let _ = crate::itemmaker::frame(m, &mut Screens(self));
                return 0;
            }
            0x5_5E35 => return crate::itemmaker::open(m, &mut Screens(self), args.first().copied().unwrap_or(0)),
            0x5_61D8 => return crate::itemmaker::close(m, &mut Screens(self)).unwrap_or(0),
            // the item maker's buttons and pick handlers (enchanting.rs)
            a if crate::enchanting::handles(a) => {
                use crate::itemmaker::MakerHooks;
                return Screens(self).call(m, a, args);
            }
            // the magic-item list (the "use magic item" action 1Fh):
            // opening 5D74A, frame 5D876, closing 5D97C
            0x5_D74A => {
                let _ = crate::icons::open(m, &mut Screens(self));
                return 0;
            }
            0x5_D876 => {
                let _ = crate::icons::frame(m, &mut Screens(self));
                return 0;
            }
            0x5_D97C => {
                crate::icons::close(m);
                return 0;
            }
            // the bank's opening 6B376 and closing 6B510 (its frame is
            // frame.rs's), and a book's 59B7B / 59E2B (the reader's frame
            // likewise)
            0x6_B376 => {
                let forced = args.first().copied().unwrap_or(0);
                return crate::bankscreen::open(m, &mut Screens(self), forced).unwrap_or(0);
            }
            0x6_B510 => {
                let _ = crate::bankscreen::close(m, &mut Screens(self));
                return 0;
            }
            0x5_9B7B => {
                let _ = crate::book::open(m, &mut Screens(self), args.first().copied().unwrap_or(0));
                return 0;
            }
            0x5_9E2B => {
                let _ = crate::book::close(m, &mut Screens(self));
                return 0;
            }
            // a page's picture 5A1C8 (loaded for real) and the jump to a
            // page 5A3BC (book.rs)
            0x5_A1C8 => {
                let _ = crate::book::picture(m, &mut Screens(self), args.first().copied().unwrap_or(0));
                return 0;
            }
            0x5_A3BC => {
                let _ = crate::book::jump(m, &mut Screens(self));
                return 0;
            }
            // 7B222, the save and load screen (savescreen.rs): its loop
            // waits for a key or a click, so only under a feed
            0x7_B222 if self.feed.is_some() => {
                let save = args.first().copied().unwrap_or(0);
                let _ = crate::savescreen::run(m, &mut Screens(self), save);
                return 0;
            }
            // 3EC2A, the message box: shown for real when the front end
            // feeds the frames inside a turn (its text kept either way;
            // a caller that gives only the text gives kind 1)
            0x3_EC2A if self.feed.is_some() => {
                let text = args.first().copied().unwrap_or(0);
                if text != 0 {
                    self.messages.push(cstr(m, text));
                }
                let kind = args.get(1).copied().unwrap_or(1);
                let _ = crate::msgbox::open(m, &mut Screens(self), text, kind);
                return 0;
            }
            // 3F09F, TEXT.RSC's record in the box: likewise shown for real
            // under a feed (msgbox.rs; the frame's hooks log the id alone,
            // and a kind not given is 1, as 3EC2A's)
            // 51DCF, a movie (the daedra's summonings): played for real
            // when the front end feeds the frames inside a turn (pflc.rs;
            // the caller's 2Ch-byte record is the Engine's scratch)
            0x5_1DCF if self.feed.is_some() => {
                let a = |i: usize| args.get(i).copied().unwrap_or(0);
                return crate::pflc::play(m, &mut Movie(self), a(0), MOVIE_REC, a(1), a(2)).unwrap_or(0);
            }
            // C1500, XnGine's VID player, and intro.c's movies (the intro
            // 3A325, the new game's 3AF3F): played for real under a feed
            // (vid.rs)
            0xC_1500 if self.feed.is_some() => {
                let a = |i: usize| args.get(i).copied().unwrap_or(0);
                return crate::vid::play(m, &mut Vid::new(self), a(0), a(1), a(2), a(3)).unwrap_or(0);
            }
            0x3_A325 | 0x3_AF3F if self.feed.is_some() => {
                let mut v = Vid::new(self);
                let _ = if addr == 0x3_A325 { crate::vid::intro(m, &mut v) } else { crate::vid::new_game(m, &mut v) };
                return 0;
            }
            // 3A3CE: main's restart into intro.c's new game (intro.rs),
            // its frames fed (enginequiz.rs `Restart`)
            0x3_A3CE if self.feed.is_some() && !self.in_setup => {
                let _ = m.guard(|m| crate::intro::new_game(m, &mut crate::enginequiz::Restart(self)));
                return 0;
            }
            // 2CE9E, a quest symbol's text, for real (quest.rs): a new
            // game's tutorial expands its symbols in its messages
            0x2_CE9E => {
                let a = |i: usize| args.get(i).copied().unwrap_or(0);
                return crate::quest::symbol(m, self, a(0), a(1), a(2)).unwrap_or(0);
            }
            0x3_F09F if self.feed.is_some() => {
                let id = args.first().copied().unwrap_or(0);
                let kind = args.get(1).copied().unwrap_or(1);
                let _ = crate::msgbox::open_record(m, &mut Screens(self), id, kind);
                return 0;
            }
            // 3F181: the same box only put up (its frames the caller's: no
            // input taken, so with or without a feed)
            0x3_F181 => {
                // (the spellmaker's help box, frame.rs's one caller to give
                // only the record: 38911 passes 4, a box its page closes)
                let id = args.first().copied().unwrap_or(0);
                let kind = args.get(1).copied().unwrap_or(4);
                let _ = crate::msgbox::put_up_record(m, &mut Screens(self), id, kind);
                return 0;
            }
            // 880F8: the location a map item reveals (area.rs)
            0x8_80F8 => {
                let _ = crate::area::map_location(m, self, args.first().copied().unwrap_or(0));
                return 0;
            }
            // 3EDF4 (quest q's message) and 3EEE0 (the quest file named's):
            // the box shown for real under a feed, as 3F09F (msgbox.rs)
            0x3_EDF4 if self.feed.is_some() => {
                let a = |i: usize| args.get(i).copied().unwrap_or(0);
                let _ = crate::msgbox::open_quest(m, &mut Screens(self), a(0), a(1), a(2));
                return 0;
            }
            0x3_EEE0 if self.feed.is_some() => {
                let a = |i: usize| args.get(i).copied().unwrap_or(0);
                let _ = crate::msgbox::open_named(m, &mut Screens(self), a(0), a(1), a(2));
                return 0;
            }
            // the travel map: its opening 9A993 (kind) and its buttons'
            // handlers (the frame 9AC43 is FrameHooks::screen's)
            0x9_A993 => return crate::travelbuttons::open(m, &mut Screens(self), args.first().copied().unwrap_or(0)).unwrap_or(0),
            0x9_B2E2 | 0x9_BD31 | 0x9_BEA6 | 0x9_C229 | 0x9_C27F | 0x9_C29C | 0x9_C3E7 | 0x9_D487 | 0x9_D6F8
            | 0x9_D8BD => {
                let n = args.first().copied().unwrap_or(0);
                let _ = crate::travelbuttons::button(m, &mut Screens(self), addr, n);
                return 0;
            }
            // 85163: a 3D model through the model cache (model.rs, with
            // XnGine's preparation xnmodel.rs): read from ARCH3D.BSA
            // 5ABE6: a spell cast, for real (enginecast.rs)
            0x5_ABE6 => {
                let a = |i: usize| args.get(i).copied().unwrap_or(0);
                crate::enginecast::cast(self, m, a(0), a(1), a(2));
                return 0;
            }
            // 1664A(alt): the conversation's answer said into 190FE4, the
            // text expander's %hnt and %hnt2 (talk::hint, with the
            // conversation screen's hooks); 0 where the original faults
            0x1_664A => {
                return crate::talk::hint(m, &mut Screens(self), args.first().copied().unwrap_or(0)).unwrap_or(0);
            }
            // 5A72F: a minute of a creature's effects (enginecast.rs)
            0x5_A72F => {
                crate::enginecast::tick(self, m, args.first().copied().unwrap_or(0));
                return 0;
            }
            0x8_5163 => return crate::model::lookup(m, self, args.first().copied().unwrap_or(0)).unwrap_or(0),
            // 234EB(o, _, mv): the object moves with collisions (collide.rs,
            // with XnGine's model tests in modeltest.rs). A refusal (10h:
            // nothing in reach, e.g. falling through the open) moves
            // nothing, as the original's
            0x2_34EB => {
                let a = |i: usize| args.get(i).copied().unwrap_or(0);
                return crate::collide::walk_move(m, self, a(0), a(2)).unwrap_or(0);
            }
            _ => {}
        }
        *self.answered.entry(addr).or_insert(0) += 1;
        note_default(addr, self.answered[&addr]);
        match addr {
            // 50069, the fatal box (the caller has set the exit): its text
            0x5_0069 => {
                if let Some(&p) = args.first() {
                    self.errors.push(format!("fatal: {}", cstr(m, p)));
                }
                0
            }
            // messages: a message (3F09F), a box (3EC2A), text drawn
            // (7CA1F): kept as text (the message lines 7CBA1 / 7CB4F are
            // answered above, by enginedraw / engineui; C2D81 by view.rs)
            0x3_F09F | 0x3_EC2A | 0x7_CA1F => {
                match args.first() {
                    Some(&p) if p != 0 => self.messages.push(cstr(m, p)),
                    _ => {}
                }
                0
            }
            // everything else: 0
            _ => 0,
        }
    }
}

impl Defaults {
    /// moninit.rs's calls: frees and archive reads for real, 8E3F7's
    /// walks through `answer`.
    fn pictures_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0xA_0024 => {
                crate::heap::release(m, args[0], args[1], args[2]);
                0
            }
            0x1_2FCE => crate::archive::find(m, self, args[0], args[1], args[2]).unwrap_or(0),
            0x1_3260 => crate::archive::load(m, args[0], args[1], args[2]),
            _ => self.answer(m, addr, args),
        }
    }
}

/// With ENGINE_DEFAULTS=FILE: each address answered by default, with the
/// port's routines that reached it (the first frames of the crate's own
/// outside engine.rs), appended to FILE for its first few answers - the
/// inventory of what's still defaulted (docs/rounds/wholeframe-5.md).
fn note_default(addr: u32, count: u64) {
    note_line(addr, count, "");
}

thread_local! {
    /// `noop`'s count per address (the inventory's first few of each).
    static NOOPS: std::cell::RefCell<BTreeMap<u32, u64>> = const { std::cell::RefCell::new(BTreeMap::new()) };
}

/// A hook that stands for the routine at `addr` and does nothing on
/// purpose (the display's copy, the mouse's drawing, a stale stack word
/// left 0, a trait's default where its port isn't wired): no answer, but
/// with ENGINE_DEFAULTS listed as `noop` beside the defaulted addresses,
/// so a hook left empty by mistake shows in the inventory
/// (tools/defaults_inventory.sh; tools/silent_hooks.py lists any hook
/// that does nothing without this; docs/rounds/last-6.md).
pub fn noop(addr: u32) {
    if std::env::var_os("ENGINE_DEFAULTS").is_none() {
        return;
    }
    let count = NOOPS.with(|n| {
        let mut n = n.borrow_mut();
        let c = n.entry(addr).or_insert(0);
        *c += 1;
        *c
    });
    note_line(addr, count, "\tnoop");
}

fn note_line(addr: u32, count: u64, kind: &str) {
    let Some(path) = std::env::var_os("ENGINE_DEFAULTS") else { return };
    if count > 4 {
        return;
    }
    let bt = std::backtrace::Backtrace::force_capture().to_string();
    let frames: Vec<&str> = bt
        .lines()
        .filter_map(|l| l.trim().split_once(": ").map(|(_, f)| f))
        .filter(|f| f.starts_with("daggerfall::") && !f.starts_with("daggerfall::engine::"))
        .take(3)
        .collect();
    let test = std::thread::current().name().unwrap_or("").to_string();
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        // one write (O_APPEND): the test threads' lines don't interleave
        let _ = f.write_all(format!("{addr:x}\t{test}\t{}{kind}\n", frames.join(" < ")).as_bytes());
    }
}

/// The paper doll's frame: its copy of a hood or cloak lives at ebp - A8h.
const DOLL_FRAME: u32 = 0x3F_1000;

/// The paper doll's calls: the pictures loaded onto the heap and freed
/// for real (6CB53, A0024); the rest to `Defaults`.
struct Dolling<'a>(&'a mut Defaults);

impl crate::doll::DollHooks for Dolling<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x6_CB53 => disk::load_file(m, self.0, args[0], args[1]).unwrap_or(0),
            0xA_0024 => {
                crate::heap::release(m, args[0], args[1], args[2]);
                0
            }
            _ => self.0.answer(m, addr, args),
        }
    }
}

impl crate::music::MusicHooks for Defaults {
    fn play(&mut self, m: &mut Machine, name: u32) {
        self.answer(m, 0x6_974E, &[name]);
    }
}

impl crate::ongoing::OngoingHooks for Defaults {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            // 67A1D: a condition's bonus (disease.rs), XnGine's distance
            // C7FD9 as attack::across
            0x6_7A1D => {
                let kind = args.get(1).copied().unwrap_or(0);
                crate::disease::add_condition(m, kind, &mut |_, a, b, c, d| crate::attack::across(a, b, c, d) as i32);
                0
            }
            0x8_BD50 => crate::names::building_name(m, self, args[0]).unwrap_or(0),
            _ => self.answer(m, addr, args),
        }
    }
}

impl crate::ambient::AmbientHooks for Defaults {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.answer(m, addr, args)
    }
}

impl crate::weapon::WeaponHooks for Defaults {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x6_CB53 => disk::load_file(m, self, args[0], args[1]).unwrap_or(0),
            0xA_0024 => {
                crate::heap::release(m, args[0], args[1], args[2]);
                0
            }
            _ => self.answer(m, addr, args),
        }
    }
}

impl crate::walk::WalkHooks for Defaults {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.answer(m, addr, args)
    }
    // 81343 (the steering regions), 804C8 (their cursor) and 80A72 (a
    // click) run the ports (walk::region/cursor/click, the trait's
    // defaults): the mouse steers. Their XnGine calls (the cursor's
    // 144E84/144FB4, the mouse's 12B47E) and the pick 13F4B, 74024 and
    // 5BCDE come back through `call` (a pick answers nothing: no hit).
}

impl crate::collide::CollideHooks for Defaults {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.answer(m, addr, args)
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
        if addr == 0xC_E70D {
            crate::enginerare::ahead(m, args, out);
            return 0;
        }
        self.answer(m, addr, args)
    }
    /// No stale stack: a front end has none to model (0).
    /// A stack word the original finds stale: 0, but for the swing's
    /// pick (13F4B) its buffer (733AD's local) and the two dwords there.
    fn stale(&mut self, m: &mut Machine, addr: u32) -> u32 {
        if addr != 0x1_3F4B {
            return 0;
        }
        let k = self.pick_stale;
        self.pick_stale = (k + 1) % 3;
        match k {
            0 => PICK_LOCAL,
            n => m.r32(PICK_LOCAL + 4 * (n as u32 - 1)),
        }
    }
    /// The screens drawn and fed by `Screens` (see `answer`).
    fn screen(&mut self, m: &mut Machine, addr: u32) -> bool {
        match addr {
            0x4_193C | 0x4_33DA | 0x5_6004 | 0x5_D876 | 0x7_5968 | 0x7_5BF2 | 0x7_6826 | 0x7_5101 | 0x1_4EA8
            | 0x8_F31F => {
                self.answer(m, addr, &[]);
                true
            }
            0x9_AC43 => {
                let _ = crate::travelmap::frame(m, &mut Screens(self));
                true
            }
            _ => false,
        }
    }
}

impl crate::picture::PictureHooks for Defaults {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.answer(m, addr, args)
    }
}

impl ArchiveHooks for Defaults {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.errors.push(format!("archive: {}", cstr(m, msg)));
    }
}

/// 13FE15's exits (a model that isn't one): the shut-downs answer as any
/// routine; the DOS message is kept as an error.
impl crate::xnmodel::PrepHooks for Defaults {
    fn shutdown(&mut self, m: &mut Machine, addr: u32) {
        self.answer(m, addr, &[]);
    }
    fn dos_print(&mut self, m: &mut Machine, msg: u32) {
        let text = cstr(m, msg);
        self.errors.push(format!("dos: {}", text.split('$').next().unwrap_or("")));
    }
}

impl RegionHooks for Defaults {
    /// 86314: the region's area left for real (enter.rs: the automap
    /// saved, 86D37, the location table freed).
    fn leave_area(&mut self, m: &mut Machine) {
        let _ = crate::enter::leave_region(m, self);
    }
    /// The region's tables, really read (1DD39).
    fn load_region(&mut self, m: &mut Machine, region: u32) {
        let _ = map::load_region(m, self, region);
    }
}

impl MapHooks for Defaults {
    /// 1DC12 for real (map.rs): the old region's discovery bits saved,
    /// a rand() a location.
    fn save_bits(&mut self, m: &mut Machine, region: u32) {
        let _ = map::save_bits(m, self, region);
    }
    fn location_id(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        self.answer(m, 0xC_2D81, &[x, z])
    }
}

/// Reads other towns on its own thread: each batch a copy of the machine
/// and the locations to read; each answered on `done`.
/// The distant ground's grower: a thread of its own with its own copy of
/// the machine, growing 2 x 2 blocks of cells as the original does
/// (xnworld.rs `grow_block`) and handing back their ground.
struct FarGrower {
    work: std::sync::mpsc::Sender<FarWork>,
    /// (the copy's number, the block, its ground)
    done: std::sync::mpsc::Receiver<FarDone>,
    /// The ground's texture file (and the terrain mode) the copy was made
    /// with, and the copy's number (blocks grown on an older one dropped).
    file: Option<u32>,
    copies: u32,
}

/// A grown block: the copy's number, the block, its ground.
type FarDone = (u32, (u32, u32), Option<std::sync::Arc<crate::scene::Ground>>);

enum FarWork {
    Copy(Box<Machine>),
    Grow((u32, u32)),
}

/// A distant block grown as the game would have it: its cells loaded
/// (xnworld.rs `grow_block`), then each quarter as 88732 takes a new one
/// (enter.rs `quarters`): the location in its cell, if the loaded region
/// has one there, its ground flattened (88281, C3FCB), then its nature
/// flats (C3A60).
pub fn grow_far_block(m: &mut Machine, k: (u32, u32)) {
    let h = &mut Defaults::default();
    // (the nature flats' texture file the game set by the climate: the cells'
    // headers, read over it, carry none)
    let flats = m.r16(0xC_287D);
    let file = m.r16(0xC_287F);
    crate::xnworld::grow_block(h, m, k.0, k.1);
    m.w16(0xC_287D, flats);
    // (and the ground file's season: a cell's header names its climate's
    // summer file, nn2, the game's ground the season's, nn2..nn4)
    let cell = m.r16(0xC_287F);
    m.w16(0xC_287F, cell - cell % 100 + file % 100);
    let saved = m.r32(crate::map::CURRENT_LOCATION);
    for q in 0..4u32 {
        let cell = m.r32(0xC_2893 + 4 * q);
        let rec = crate::map::find_location(m, cell);
        if rec != 0 {
            m.w32(crate::map::CURRENT_LOCATION, rec);
            let at = ((q >> 1) << 15) | ((q & 1) << 7);
            let (a, b) = (m.r32(0xC_28BC).wrapping_add(at), m.r32(0xC_28C0).wrapping_add(at));
            if crate::enter::flatten(m, a, b).is_none() {
                break;
            }
            crate::xnworld::diagonals(m);
        }
        crate::xnworld::tile_quarter(m, q);
    }
    m.w32(crate::map::CURRENT_LOCATION, saved);
}

impl FarGrower {
    fn spawn() -> FarGrower {
        let (work, rx) = std::sync::mpsc::channel::<FarWork>();
        let (tx, done) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (mut copy, mut n): (Option<Box<Machine>>, u32) = (None, 0);
            for w in rx {
                match w {
                    FarWork::Copy(m) => {
                        copy = Some(m);
                        n += 1;
                    }
                    FarWork::Grow(k) => {
                        let g = copy.as_deref_mut().and_then(|m| {
                            grow_far_block(m, k);
                            (!m.faulted()).then(|| crate::scene::Ground::read(m)).flatten().map(std::sync::Arc::new)
                        });
                        // (a copy that faulted grows no more)
                        if copy.as_ref().is_some_and(|m| m.faulted()) {
                            copy = None;
                        }
                        if tx.send((n, k, g)).is_err() {
                            return;
                        }
                    }
                }
            }
        });
        FarGrower { work, done, file: None, copies: 0 }
    }
}

struct TownReader {
    work: std::sync::mpsc::Sender<(Machine, Vec<u32>)>,
    done: std::sync::mpsc::Receiver<(u32, Option<std::sync::Arc<crate::scene::TownMesh>>)>,
    /// Ready for a batch (at the start and after each).
    spare: std::sync::mpsc::Receiver<()>,
    /// Locations of the batch sent not yet answered (0: idle).
    busy: usize,
}

impl TownReader {
    fn spawn() -> TownReader {
        let (work, rx) = std::sync::mpsc::channel::<(Machine, Vec<u32>)>();
        let (tx, done) = std::sync::mpsc::channel();
        let (back, spare) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = back.send(());
            let mut h = Defaults::default();
            let mut meshes = crate::scene::Meshes::new();
            for (mut m, ids) in rx {
                for id in ids {
                    let t = read_town(&mut m, &mut h, id, &mut meshes).map(|(i, ground)| std::sync::Arc::new(crate::scene::TownMesh { ground, ..crate::scene::TownMesh::bake(id, &i) }));
                    if tx.send((id, t)).is_err() {
                        return;
                    }
                }
                drop(m);
                let _ = back.send(());
            }
        });
        TownReader { work, done, spare, busy: 0 }
    }
}

/// Location `id`'s blocks' ground (streets, yards) as a town read for a
/// modern renderer takes it, on a copy of `m`.
pub fn town_ground(m: &Machine, id: u32) -> Vec<crate::townblock::BlockGround> {
    let mut copy = m.sparse_copy();
    read_town(&mut copy, &mut Defaults::default(), id, &mut crate::scene::Meshes::new()).map_or(Vec::new(), |t| t.1)
}

/// Location `id`'s buildings, read as entering it reads them (area 1E3D3
/// into the world and location records, the blocks 86B0B) in a
/// speculative run (nothing kept): the models of the block objects (kind
/// 2Bh) it made, at their places and headings.
fn read_town(m: &mut Machine, h: &mut Defaults, id: u32, meshes: &mut crate::scene::Meshes) -> Option<(Vec<crate::scene::Instance>, Vec<crate::townblock::BlockGround>)> {
    let mut out = Vec::new();
    let mut ground = Vec::new();
    h.far_pass = true;
    m.speculate((0, 0), |m| {
        let _ = m.guard(|m| -> Option<()> {
            let world = m.r32(crate::enter::WORLD);
            let blocks = |m: &mut Machine| {
                let mut v = Vec::new();
                crate::object::post_order(m, world, &mut |m, o| {
                    if m.r8(o) == 0x2B {
                        v.push(o);
                    }
                    0
                });
                v
            };
            let before = blocks(m);
            crate::area::town(m, h, crate::area::CURRENT, id)?;
            for (to, from, n) in [
                (m.r32(crate::enter::WORLD), m.r32(crate::area::CURRENT + 0xC), 0x37),
                (m.r32(crate::enter::LOCATION), m.r32(crate::area::CURRENT + 0x10), 0x30),
            ] {
                for k in 0..n {
                    let b = m.r8(from + k);
                    m.w8(to + k, b);
                }
            }
            let (r, laid) = crate::townblock::capture(|| crate::enter::EnterHooks::town_blocks(h, m));
            ground = laid;
            r?;
            for o in blocks(m) {
                if before.contains(&o) {
                    continue;
                }
                let mut at = m.r32(o + 0x4C);
                for _ in 0..m.r8(o + 0x47) {
                    let model = crate::view::model_of(m, h, m.r16(at) as u32, m.r8(at + 2) as u32);
                    let r = at + 4;
                    let s = |a: u32| m.r32(a) as i32 as f64;
                    let pos = [s(r + 0x20), s(r + 0x24), s(r + 0x28)];
                    let heads = [m.r32(r + 0x2C), m.r32(r + 0x30), m.r32(r + 0x34)];
                    if let Some(i) = crate::scene::instance(m, model, pos, heads, meshes) {
                        out.push(i);
                    }
                    at = at.wrapping_add(0x42);
                }
            }
            Some(())
        });
    });
    h.far_pass = false;
    h.messages.clear();
    h.errors.clear();
    (!out.is_empty()).then_some((out, ground))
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
        e.m.fixes = opts.fixes;
        e.m.playing = true;
        e.m.terrain = opts.terrain;
        e.h.kept = opts.kept.clone();
        if opts.sound {
            let dir = Image::path().parent().map(|p| p.to_path_buf()).unwrap_or_default();
            e.h.audio = Some(Box::new(crate::engineaudio::Audio::load(&dir)?));
        }
        e.setup(opts)?;
        Ok(e)
    }

    /// `new_game` with the front end's input feeding creation's screens
    /// (`Creation::intro` and the rest take their input from `feed` rather
    /// than their scripts, as a modal loop inside a turn does); the feed
    /// stays set afterwards.
    pub fn new_game_fed(img: &Image, opts: &Options, feed: Feed) -> Result<Engine, String> {
        let b = boot::boot(img, &["Z.CFG"], &["PATH=C:\\"]).ok_or("boot")?;
        let mut e = Engine { m: b.m, h: Defaults { feed: Some(feed), ..Defaults::default() } };
        e.m.fixes = opts.fixes;
        e.m.playing = true;
        e.m.terrain = opts.terrain;
        e.h.kept = opts.kept.clone();
        if opts.sound {
            let dir = Image::path().parent().map(|p| p.to_path_buf()).unwrap_or_default();
            e.h.audio = Some(Box::new(crate::engineaudio::Audio::load(&dir)?));
        }
        e.setup(opts)?;
        Ok(e)
    }

    /// The session harness/scene.py builds (main's own set-up, the
    /// original's whole-frame vectors' start): Z.CFG, main's start-up
    /// (`init_game`), then only a new character's figures (50220) and the
    /// start position (4F4B7), with the character the booted data holds.
    /// No FACTION.TXT, no world updates, the clock as 4ED36 left it.
    pub fn scene(img: &Image) -> Result<Engine, String> {
        Engine::scene_at(img, None)
    }

    /// `scene` started elsewhere (scene.py's `start`): the region, the
    /// index into its locations and b'd' (a dungeon) or b't' (outdoors).
    pub fn scene_at(img: &Image, start: Option<(u8, u32, u8)>) -> Result<Engine, String> {
        let b = boot::boot(img, &["Z.CFG"], &["PATH=C:\\"]).ok_or("boot")?;
        let mut e = Engine { m: b.m, h: Defaults::default() };
        e.prepare()?;
        let (m, h) = (&mut e.m, &mut e.h);
        m.guard(|m| newgame::finish_character(m, h)).flatten().ok_or("character")?;
        if let Some((region, location, kind)) = start {
            m.w8(0x1A_5C2B, region);
            m.w32(0x1A_5BDC, location);
            m.w8(0x19_5C50, kind);
        }
        m.guard(|m| newgame::start_position(m, h)).flatten().ok_or_else(|| format!("start position {:?}", h.errors))?;
        if m.exit_code.is_some() {
            return Err(format!("start: game ended {:?}", h.errors));
        }
        Ok(e)
    }

    /// Z.CFG, the disk tables and main's start-up (`init_game`).
    fn prepare(&mut self) -> Result<(), String> {
        let (m, h) = (&mut self.m, &mut self.h);
        put_str(m, NAME, "Z.CFG");
        m.guard(|m| config::load(m, h, NAME)).flatten().ok_or("Z.CFG")?;
        if m.exit_code.is_some() {
            return Err(format!("Z.CFG: {:?}", h.errors));
        }
        if let Some(bytes) = h.kept.take().and_then(|d| kept_file(&d, &crate::controls::file_name(m))) {
            let at = format!("C:\\DAGGER\\ARENA2\\{}", crate::controls::file_name(m));
            let f = m.dos.create(&at).map_err(|e| format!("{at}: dos {e}"))?;
            m.dos.write(f, &bytes).map_err(|e| format!("{at}: dos {e}"))?;
            m.dos.close(f).map_err(|e| format!("{at}: dos {e}"))?;
        }
        // the steering regions from the view's size (intrface.c's init
        // calls 8036E; the booted view is 320x200 at 0, 0)
        crate::walk::set_regions(m);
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
        m.w32(0x19_5C44, WORK);
        m.w32(0x14_7954, NAMEBUF);
        self.init_game()
    }

    fn setup(&mut self, opts: &Options) -> Result<(), String> {
        self.prepare()?;
        // main's steps after the game's init (10125..10133): the palette
        // to the DAC (4FF11) and its tables (4BA70); the intro 3A325 is the
        // front end's (`Engine::intro`)
        let (m, h) = (&mut self.m, &mut self.h);
        h.answer(m, 0x4_FF11, &[]);
        crate::shutdown::main_tables(m);
        if opts.title {
            // the world, FACTION.TXT and the player's objects are the
            // init's (4ED36); then the updates. The restart is the title
            // menu's own (`restart`, `load_started`): it passes a minute,
            // which needs a character
            m.guard(|m| mainloop::world_updates(m, h)).flatten().ok_or_else(|| format!("world updates {:?}", h.errors))?;
            // the frame's step stays 0 until the first frame's 7E097: each
            // box of a character's making walks the player once as it
            // closes (3F25E's 81425), and a step of its own had them fall a
            // little further each time and land, hurt or dead, in the
            // game's first turn
            return Ok(());
        }
        let m = &mut self.m;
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
        if let Some(c) = &opts.creation {
            self.create_character(c, &opts.name)?;
        } else {
            let p = m.r32(PLAYER);
            for (i, a) in opts.character.attributes.iter().enumerate() {
                m.w16(p + 0x20 + 2 * i as u32, *a);
            }
            m.w8(p + 0x81, opts.character.level);
            let class = m.r32(newgame::CLASS);
            m.w8(class + 0x34, opts.character.hit_die);
        }
        let m = &mut self.m;
        let p = m.r32(PLAYER);
        // generate.c's screens name the character and finish it themselves
        if opts.creation.as_ref().is_none_or(|c| c.screens.is_none() && c.intro.is_none()) {
            for (i, b) in opts.name.bytes().take(0x1F).chain([0]).enumerate() {
                m.w8(p + i as u32, b);
            }
            finish_generation(m);
        }
        let (m, h) = (&mut self.m, &mut self.h);
        m.guard(|m| newgame::finish_character(m, h)).flatten().ok_or("character")?;
        self.boot_world()?;
        let (m, h) = (&mut self.m, &mut self.h);
        if let Some(t) = opts.clock {
            m.w32(CLOCK, t);
        }
        m.guard(|m| newgame::start_position(m, h)).flatten().ok_or_else(|| format!("start position {:?}", h.errors))?;
        if m.exit_code.is_some() {
            return Err(format!("start: game ended {:?}", h.errors));
        }
        // the clock a new game starts at (50E3F's 7EC2Ah minutes, kept at
        // [195998] too; the intro's screens set it in the original)
        let start = opts.clock.unwrap_or(0x7_EC2A);
        m.w32(CLOCK, start);
        m.w32(0x19_5998, start);
        // the intro's last step, the start quests (4BCFA, "_*.qbn"), run
        // here once the world is up
        if opts.creation.as_ref().is_some_and(|c| c.intro.is_some()) {
            m.guard(|m| crate::qcom::load_starts(m, h)).flatten().ok_or_else(|| format!("start quests {:?}", h.errors))?;
            if m.exit_code.is_some() {
                return Err(format!("start quests: game ended {:?}", h.errors));
            }
        }
        // the restart main runs before its loop
        h.in_setup = true;
        mainloop::restart(m, h, 0);
        h.in_setup = false;
        // the first frame's step until 7E097 counts the timer
        m.w32(FRAME_MS, 55);
        Ok(())
    }

    /// Bind game action `action` to scan or mouse code `code`.
    pub fn bind(&mut self, action: u32, code: u8) {
        self.m.w8(input::BINDINGS + action, code);
    }

    /// Raise `n` of SOS's timer interrupts (sound on): the song's ticks,
    /// the OPL writes and the voices for the front end
    /// (`Defaults::audio`). The timer's rate is `audio_rate`.
    pub fn audio_ticks(&mut self, n: u32) {
        crate::engineaudio::ticks(&mut self.m, &mut self.h, n);
    }

    /// A turn's frame shown: its timer interrupts raised and its sound given
    /// to the front end (`Defaults::listener`), as `present` does for the
    /// frames inside a turn.
    pub fn sound_frame(&mut self) {
        crate::engineaudio::frame(&mut self.m, &mut self.h);
    }

    /// The input's keys taken as a keyboard's from here on (`Keyboard`), for a
    /// front end someone plays; off, the scan table is what each turn's
    /// input says, as the harness's sessions write it.
    pub fn keyboard(&mut self) {
        self.h.counted.keyboard = Some(Default::default());
    }

    /// Start a quest by its file ("S0000977.QBN"), as a running quest's own
    /// start step does (4BDB7), for the front end's `--quest`. False where
    /// it would not load.
    pub fn start_quest(&mut self, name: &str) -> bool {
        let at = 0x19_11E4; // the start step's own name buffer
        for (i, b) in name.bytes().take(12).chain([0]).enumerate() {
            self.m.w8(at + i as u32, b);
        }
        let (m, h) = (&mut self.m, &mut self.h);
        m.guard(|m| crate::qcom::load(m, h, at)).flatten().is_some_and(|r| r != 0)
    }

    /// Play a song of MIDI.BSA's by name ("30FM.HMI"), as the game's own
    /// chooser would (6974E), for the front end's `--song`.
    pub fn play_song(&mut self, name: &str) {
        let at = crate::disk::SCRATCH;
        for (i, b) in name.bytes().take(12).chain([0]).enumerate() {
            self.m.w8(at + i as u32, b);
        }
        crate::music::MusicHooks::play(&mut self.h, &mut self.m, at);
    }

    /// The timer interrupts a second (from SOS's PIT divisor).
    pub fn audio_rate(&self) -> f64 {
        crate::engineaudio::timer_rate(&self.m)
    }

    /// One turn of main's loop with `inp` held: about one BIOS tick passes.
    /// None where the game stopped (a fault in the ported core, or the
    /// game ended: `Engine::m.exit_code`).
    /// The intro (3A325: ANIM0001.VID from the CD's ARENA2) played through
    /// the front end's feed (`Defaults::feed`; none: nothing played). A
    /// click or a key skips it. None where the game stopped.
    pub fn intro(&mut self) -> Option<()> {
        if self.h.feed.is_none() {
            return Some(());
        }
        let m = &mut self.m;
        let r = crate::vid::intro(m, &mut Vid::new(&mut self.h));
        if m.latched() { None } else { r }
    }

    pub fn turn(&mut self, inp: &Input) -> Option<()> {
        let m = &mut self.m;
        if self.h.mouse_at_read {
            apply_keys(m, inp, self.h.frame_counts, &mut self.h.counted);
            self.h.pending_mouse = Some(Input { keys: Vec::new(), ..inp.clone() });
        } else {
            apply_input(m, inp, self.h.frame_counts, &mut self.h.counted);
        }
        self.h.moved(inp);
        self.h.mouse_reads = 0;
        self.h.next_mouse = None;
        let h = &mut self.h;
        let r = m.guard(|m| mainloop::iteration(m, h)).flatten();
        if let Some(msg) = m.unhooked_fatal.take() {
            self.h.errors.push(format!("fatal: {}", cstr(m, msg)));
        }
        if m.latched() || m.exit_code.is_some() { None } else { r }
    }

    /// main's restart (10178..101B4) as main reaches it after the world
    /// updates, before its loop: intro.c's 3A3CE (the title menu, a game
    /// loaded or a new character made and started) on the feed, which must
    /// be set (`Defaults::feed`; without one 3A3CE is answered 0). The
    /// turns go on from there, as the original's loop does. None where
    /// the original stops.
    pub fn restart(&mut self) -> Option<()> {
        let m = &mut self.m;
        let h = &mut self.h;
        m.guard(|m| mainloop::restart(m, h, 0));
        if let Some(msg) = m.unhooked_fatal.take() {
            self.h.errors.push(format!("fatal: {}", cstr(m, msg)));
        }
        if m.latched() || m.exit_code.is_some() { None } else { Some(()) }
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

// ---- saving and loading (7A638 / 7A983) ----

impl crate::save::SaveHooks for Defaults {
    fn error(&mut self, m: &mut Machine, text: u32) {
        self.errors.push(format!("save: {}", cstr(m, text)));
    }
}

impl crate::qcom::QcomHooks for Defaults {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.answer(m, addr, args)
    }
}

impl crate::save::TreeLoadHooks for Defaults {
    /// 20057 (settle the loaded position on the terrain): by default.
    fn place_player(&mut self, m: &mut Machine, x: u32, z: u32) {
        self.answer(m, 0x2_0057, &[x, z]);
    }
    fn area_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.answer(m, addr, args)
    }
    /// C2FF5 (XnGine's camera): by default.
    fn reset_camera(&mut self, m: &mut Machine) {
        self.answer(m, 0xC_2FF5, &[]);
    }
}

// ---- character creation's ported pieces ----

/// The questionnaire's hooks for a scripted creation: the answers in
/// order, everything else to `Defaults` (draws and messages by default).
pub(crate) struct Creating<'a> {
    pub(crate) h: &'a mut Defaults,
    pub(crate) answers: std::collections::VecDeque<u16>,
}

/// 24AB1's calls under a feed: the mouse read a frame fed (the frame
/// shown CDD81 is that same frame: nothing more), the cursor moved for
/// real (12B2D3), the click sound by address.
struct Clicking<'a>(&'a mut Defaults);

impl crate::biography::BioHooks for Clicking<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            0x12_B136 => {
                self.0.present(m);
                0
            }
            0x12_B2D3 => {
                let _ = crate::xninit::move_pointer(m, args[0], args[1]);
                0
            }
            0xC_DD81 => 0,
            _ => self.0.answer(m, addr, args),
        }
    }
}

impl crate::archive::ArchiveHooks for Creating<'_> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        crate::archive::ArchiveHooks::error(self.h, m, msg);
    }
}

impl crate::text::TextHooks for Creating<'_> {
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

impl crate::itemgen::ItemHooks for Creating<'_> {
    /// 60430: a magic item, by default (magicitem.rs isn't wired here).
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.h.answer(m, 0x6_0430, &[item, arg]);
    }
    /// 6077F: an artifact, by default.
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.h.answer(m, 0x6_077F, &[item, arg]);
    }
    /// 5F75B: a book's id and value, by default.
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        self.h.answer(m, 0x5_F75B, &[item, kind]);
    }
}

impl crate::character::CareerHooks for Creating<'_> {
    /// 6CB53: the file loaded for real (BIOGnnTx.TXT, CLASSnn.CFG).
    fn load_file(&mut self, m: &mut Machine, name: u32, dest: u32) {
        let _ = disk::load_file(m, self, name, dest);
    }
    /// 192EE: the faction, for real.
    fn faction(&mut self, m: &mut Machine, id: i32) -> u32 {
        crate::faction::find(m, id as u32)
    }
    /// 4633F: the text expander, for real.
    fn expand(&mut self, m: &mut Machine, fmt: u32, dest: u32) {
        crate::text::expand(m, self, fmt, dest);
    }
}

impl crate::character::StoryHooks for Creating<'_> {
    fn draw(&mut self, m: &mut Machine, text: u32, x: i32, y: i32) {
        self.h.answer(m, 0x7_CA1F, &[text, x as u32, y as u32, 0x91, 0x8D]);
    }
    /// 24AB1: with the front end's feed, the click on an answer for real
    /// (biography.rs), each mouse read a frame fed; else the next scripted
    /// answer (0 when the script runs out).
    fn choose(&mut self, m: &mut Machine) -> u16 {
        if self.h.feed.is_some() {
            self.h.answer(m, 0x2_4AB1, &[]);
            return m.r16(0x19_0D66);
        }
        self.answers.pop_front().unwrap_or(0)
    }
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.h.answer(m, 0x3_F09F, &[id, flag]);
    }
}

impl Engine {
    /// Creation's ported pieces in the order the intro's screens take them
    /// (the screens and the routine that sequences them are not ported, so
    /// that order is not differentially checked; each piece is): the
    /// standard class's CLASSnn.CFG loaded into the class record [195BEC]
    /// (6CB53), the player's eight attributes from the class record's +3Ah
    /// (the attribute roll that follows on the original's screen is not
    /// ported), level 1, then the background questionnaire (245EF:
    /// biography, BIO.DAT, its effects on reputations, skills and items).
    fn create_character(&mut self, c: &Creation, name: &str) -> Result<(), String> {
        if let Some(script) = &c.intro {
            let mut i = crate::enginequiz::Intro {
                h: &mut self.h,
                mouse: script.mouse.iter().copied().collect(),
                keys: script.keys.iter().copied().collect(),
                boxes: script.boxes.iter().copied().collect(),
                quiz: c.quiz.clone().unwrap_or_default(),
                answers: c.answers.clone().unwrap_or_default(),
                screens: c.screens.clone().unwrap_or_default(),
                name: name.to_string(),
            };
            let m = &mut self.m;
            m.guard(|m| crate::intro::new_game(m, &mut i)).flatten().ok_or_else(|| format!("intro {:?}", i.h.errors))?;
            if m.exit_code.is_some() {
                return Err(format!("intro: game ended {:?}", self.h.errors));
            }
            return Ok(());
        }
        if c.class > 17 {
            return Err(format!("class {} (standard classes are 0..17)", c.class));
        }
        let mut c = c.clone();
        if let Some(quiz) = &c.quiz {
            let m = &mut self.m;
            let k = crate::enginequiz::run(m, &mut self.h, quiz).ok_or("class questionnaire")?;
            if k > 17 {
                return Err(format!("class questionnaire: class {k:x}"));
            }
            c.class = k as u8;
        }
        let c = &c;
        let m = &mut self.m;
        let class = m.r32(newgame::CLASS);
        put_str(m, NAME, &format!("class{:02}.cfg", c.class));
        let mut k = Creating { h: &mut self.h, answers: c.answers.clone().unwrap_or_default().into() };
        m.guard(|m| disk::load_file(m, &mut k, NAME, class)).flatten().ok_or("class file")?;
        let p = m.r32(PLAYER);
        for i in 0..8 {
            m.w16(p + 0x20 + 2 * i, m.r16(class + 0x3A + 2 * i));
        }
        m.w8(p + 0x81, 1);
        let shown = c.answers.is_some();
        m.guard(|m| crate::character::questionnaire(m, &mut k, c.class as i32, shown))
            .flatten()
            .ok_or_else(|| format!("questionnaire {:?}", k.h.errors))?;
        if m.exit_code.is_some() {
            return Err(format!("creation: game ended {:?}", k.h.errors));
        }
        if let Some(script) = &c.screens {
            crate::enginequiz::generate(m, &mut self.h, script, name).ok_or("generate.c's screens")?;
            if m.exit_code.is_some() {
                return Err(format!("generate: game ended {:?}", self.h.errors));
            }
        }
        Ok(())
    }
}

// ---- main's start-up: the clip window, XnGine's init, the game's init ----

impl crate::xninit::XnHooks for Defaults {
    /// int 33h 1Bh (CE8A0's read) answers in BX, CX the speeds CE88D last
    /// set - the driver's power-on 32h each before any (DX's threshold
    /// not given: CE8A0 pops EDX over it); the rest harness/dos.py's model.
    fn int(&mut self, m: &mut Machine, n: u8, r: &mut crate::xninit::Regs) {
        let read = n == 0x33 && r.eax & 0xFFFF == 0x1B;
        crate::xninit::model_int(m, n, r);
        if read {
            let (x, y) = self.mouse_speed.unwrap_or((0x32, 0x32));
            (r.ebx, r.ecx) = (x, y);
        }
    }
    fn call(&mut self, m: &mut Machine, addr: u32, eax: u32) -> u32 {
        self.answer(m, addr, &[eax])
    }
}

impl crate::texture::TexHooks for Defaults {
    fn call(&mut self, m: &mut Machine, addr: u32) {
        self.answer(m, addr, &[]);
    }
}

impl crate::gameinit::GameInitHooks for Defaults {
    fn game_call(&mut self, m: &mut Machine, addr: u32, eax: u32) -> u32 {
        match addr {
            // 68A1D, the sound start-up: as with sound (harness/scene.py's
            // answer; 0 ends the game in the "no sound" box)
            0x6_8A1D => crate::engineaudio::start(m, self),
            _ => self.answer(m, addr, &[eax]),
        }
    }
    /// 153500's driver call: by default, taken (no carry).
    fn driver(&mut self, m: &mut Machine, target: u32, eax: u32) -> bool {
        self.answer(m, target, &[eax]);
        false
    }
}

impl Engine {
    /// main's steps after Z.CFG (harness/scene.py's session): its
    /// copyfile.dat check, the clip window 5A661, XnGine's init 4FDB8, the
    /// version read 44D03 and the game's init 4ED36 (gameinit.rs) - the
    /// fonts, the data files, the archives (ARCH3D, MAPS, DAGGER.SND,
    /// MONSTER), texture memory, the key bindings, XnGine's tables and the
    /// game's set-ups, with only the hardware and driver calls answered by
    /// `Defaults`.
    fn init_game(&mut self) -> Result<(), String> {
        let (m, h) = (&mut self.m, &mut self.h);
        m.guard(|m| crate::gameinit::copy_check(h, m)).flatten().ok_or("main's copyfile.dat check")?;
        crate::gameinit::set_clip(m, 0, 0, 0x13F, 199);
        m.guard(crate::xninit::init_default).flatten().ok_or("XnGine init 4FDB8")?;
        m.guard(crate::gameinit::version).flatten().ok_or("version 44D03")?;
        let r = m.guard(|m| crate::gameinit::init(h, m)).flatten();
        if r.is_none() || m.exit_code.is_some() {
            return Err(format!("init 4ED36: {:?}", h.errors));
        }
        Ok(())
    }
}

// ---- the key bindings (init.c's controls, 4F07D..4F19C) ----

impl crate::controls::ControlsHooks for Defaults {
    /// CE8A0 (XnGine's mouse sensitivities into the two bytes): run, the
    /// driver answering what CE88D last set (`answer`).
    fn mouse_get(&mut self, m: &mut Machine, x: u32, y: u32) {
        self.answer(m, 0xC_E8A0, &[x, y]);
    }
    /// CE88D (set them): by default.
    fn mouse_set(&mut self, m: &mut Machine, x: u32, y: u32) {
        self.answer(m, 0xC_E88D, &[x, y]);
    }
}

/// The number of game actions with a binding.
pub const ACTIONS: u32 = 0x26;

impl Engine {
    /// The scan or mouse code bound to game action `action` (0..25h):
    /// below C8h a scan code, CAh/CBh the mouse buttons, CCh..CFh mouse
    /// motion.
    pub fn binding(&self, action: u32) -> u8 {
        self.m.r8(input::BINDINGS + action)
    }

    /// An input holding game actions `actions` down by their bindings
    /// (keys and mouse buttons; motion bindings give no input here).
    pub fn input_for(&self, actions: &[u32]) -> Input {
        let mut inp = Input::default();
        for &a in actions {
            match self.binding(a) {
                0xCA => inp.left = true,
                0xCB => inp.right = true,
                c if c < 0xC8 && c != 0 => inp.keys.push(c),
                _ => {}
            }
        }
        inp
    }
}

// ---- the world updates main runs before its loop (10133..10178) ----

impl crate::text::TextHooks for Defaults {
    /// 2CE9E (a quest symbol's text): as `answer` routes it.
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32> {
        Some(self.answer(m, 0x2_CE9E, &[name, kind, other]))
    }
    /// 342E3, the building's keeper: the real routine.
    fn building_npc(&mut self, m: &mut Machine, building: u32) -> u32 {
        crate::quest::building_keeper(m, building)
    }
    /// 50069, the fatal box: as `answer` keeps it.
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.answer(m, 0x5_0069, &[msg]);
    }
    /// 1664A (%hnt, %hnt2): the conversation's answer, for real
    /// (talk::hint, routed in `answer`).
    fn hint(&mut self, m: &mut Machine, alt: u32) -> Option<u32> {
        crate::talk::hint(m, &mut Screens(self), alt)
    }
    /// 37856 (%sp): the spellmaker's name entry (enginelast.rs's route).
    fn spell_name(&mut self, m: &mut Machine) -> Option<u32> {
        Some(self.answer(m, 0x3_7856, &[]))
    }
}

impl crate::faction::FactionHooks for Defaults {
    /// 1CF3E: the rumour written to RUMOR.DAT, for real.
    fn rumour(&mut self, m: &mut Machine, a: u32, b: u32, amount: u32, kind: u32, text: u32) -> Option<()> {
        crate::rumour::write(m, self, a, b, amount, kind, text)
    }
}

impl crate::world::WorldHooks for Defaults {
    /// 1D8AD, 1D113, 1D176: RUMOR.DAT compacted, opened, closed, for real
    /// (a fault there stops nothing else: the update carries on, as
    /// time.rs's adapter lets it).
    fn rumours_compact(&mut self, m: &mut Machine) {
        let _ = crate::rumour::compact(m, self);
    }
    fn rumours_open(&mut self, m: &mut Machine) {
        let _ = crate::rumour::open(m);
    }
    fn rumours_close(&mut self, m: &mut Machine) {
        crate::rumour::close(m);
    }
}

impl Engine {
    /// FACTION.TXT read (1B69D, as main's start-up reads it) and main's
    /// twelve world updates (10133..10178), before the game starts. Err
    /// where the faction file ends the game or an update stops.
    fn boot_world(&mut self) -> Result<(), String> {
        let (m, h) = (&mut self.m, &mut self.h);
        m.guard(|m| crate::factiontxt::load_text(m, h)).flatten().ok_or_else(|| format!("FACTION.TXT {:?}", h.errors))?;
        if m.exit_code.is_some() {
            return Err(format!("FACTION.TXT: game ended {:?}", h.errors));
        }
        m.guard(|m| mainloop::world_updates(m, h)).flatten().ok_or_else(|| format!("world updates {:?}", h.errors))?;
        Ok(())
    }
}

/// The DOS key of a save slot's directory, as 7A638's "save%d\" makes it
/// (relative to the game's directory).
fn slot_dir(slot: u32) -> String {
    crate::dos::Dos::key(&format!("save{slot}\\"))
}

impl Engine {
    /// Save into slot `slot` (0..5) under `name`, as the game's save
    /// screen does (7A638). The files live in the DOS model
    /// (`save_files` hands them out).
    pub fn save(&mut self, slot: u32, name: &str) -> Result<(), String> {
        let (m, h) = (&mut self.m, &mut self.h);
        put_str(m, NAME, name);
        let r = m.guard(|m| crate::save::save_game(m, h, slot, NAME)).flatten();
        if r.is_none() || m.latched() || m.exit_code.is_some() {
            return Err(format!("save: stopped {:?}", h.errors));
        }
        Ok(())
    }

    /// Load slot `slot` (7A983) into this game. Err where the game stopped
    /// (a bad save ends the game in the original: the error box).
    pub fn load(&mut self, slot: u32) -> Result<(), String> {
        let (m, h) = (&mut self.m, &mut self.h);
        let r = m.guard(|m| crate::save::load_game(m, h, slot)).flatten();
        if let Some(msg) = m.unhooked_fatal.take() {
            h.errors.push(format!("fatal: {}", cstr(m, msg)));
        }
        if r.is_none() || m.latched() || m.exit_code.is_some() {
            return Err(format!("load: stopped {:?}", h.errors));
        }
        Ok(())
    }

    /// main's restart with slot `slot` loaded in its title menu's place: a
    /// game started by `Options::title` goes straight into a save.
    pub fn load_started(&mut self, slot: u32) -> Result<(), String> {
        self.load(slot)?;
        self.h.in_setup = true;
        let r = self.restart();
        self.h.in_setup = false;
        r.ok_or_else(|| format!("restart: stopped {:?}", self.h.errors))
    }

    /// Whether slot `slot` holds a saved game (`load` of an empty one does
    /// nothing, as the original's).
    pub fn has_save(&mut self, slot: u32) -> bool {
        let d = &mut self.m.dos;
        d.open(&format!("C:\\{}\\SAVETREE.DAT", slot_dir(slot))).map(|fh| d.close(fh)).is_ok()
    }

    /// The files of save slot `slot`, by name (SAVETREE.DAT, SAVEVARS.DAT
    /// ...), as the last save wrote them.
    pub fn save_files(&self, slot: u32) -> Vec<(String, Vec<u8>)> {
        let prefix = format!("{}\\", slot_dir(slot));
        self.m
            .dos
            .written_files()
            .into_iter()
            .filter_map(|(k, v)| k.strip_prefix(&prefix).map(|n| (n.to_string(), v.to_vec())))
            .collect()
    }

    /// Put save files into slot `slot` (a host save directory's files, or
    /// another engine's `save_files`): the next `load(slot)` reads them.
    pub fn put_save_files(&mut self, slot: u32, files: &[(String, Vec<u8>)]) -> Result<(), String> {
        let dir = slot_dir(slot);
        for (name, bytes) in files {
            let d = &mut self.m.dos;
            let fh = d.create(&format!("C:\\{dir}\\{name}")).map_err(|e| format!("{name}: dos {e}"))?;
            d.write(fh, bytes).map_err(|e| format!("{name}: dos {e}"))?;
            d.close(fh).map_err(|e| format!("{name}: dos {e}"))?;
        }
        Ok(())
    }

    /// Start from a save directory on the host (a game's SAVEn): a new
    /// game is set up (the world, the disk, the region tables, as the title
    /// screen's load starts from), then the directory's files are loaded
    /// (through slot 5, which the game's six slots leave free).
    pub fn load_dir(img: &Image, opts: &Options, dir: &std::path::Path) -> Result<Engine, String> {
        let mut e = Engine::new_game(img, opts)?;
        let mut files = Vec::new();
        for ent in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let ent = ent.map_err(|e| e.to_string())?;
            if ent.path().is_file() {
                let name = ent.file_name().to_string_lossy().to_ascii_uppercase();
                files.push((name, std::fs::read(ent.path()).map_err(|e| e.to_string())?));
            }
        }
        e.put_save_files(5, &files)?;
        e.load(5)?;
        Ok(e)
    }
}

// ---- the screens the port opens itself (the frame draws them for real) ----

impl crate::charsheet::SheetOpenHooks for Defaults {
    /// 42F0F: the action's key, for real (input.rs).
    fn key(&mut self, m: &mut Machine, a: u32) -> u32 {
        input::down(m, a)
    }
    /// 6CB53: the picture file loaded for real onto the heap (0 if it
    /// failed; the fatal box ends the game as the original's does).
    fn load(&mut self, m: &mut Machine, name: u32) -> u32 {
        disk::load_file(m, self, name, 0).unwrap_or(0)
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        self.answer(m, 0x6_9938, &[sound, source, volume]);
    }
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32) {
        self.answer(m, 0x3_EC2A, &[text, flag]);
    }
    /// The escape key 3B436 waits on, let go: frames fed until it is
    /// (`let_go`); without a feed, at once.
    fn release_key(&mut self, m: &mut Machine) {
        self.let_go(m, 1);
    }
}

impl crate::logbook::GatherHooks for Defaults {
    fn load_into(&mut self, m: &mut Machine, name: u32, dest: u32) -> Option<u32> {
        disk::load_file(m, self, name, dest)
    }
}

impl crate::logbook::LogOpenHooks for Defaults {
    fn key(&mut self, m: &mut Machine, a: u32) -> u32 {
        input::down(m, a)
    }
    fn load(&mut self, m: &mut Machine, name: u32) -> u32 {
        crate::charsheet::SheetOpenHooks::load(self, m, name)
    }
    /// 6ABA8 (the quests' log gathered): by default, none.
    fn gather(&mut self, m: &mut Machine) {
        self.answer(m, 0x6_ABA8, &[]);
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        self.answer(m, 0x6_9938, &[sound, source, volume]);
    }
    /// The escape key 6A852 waits on, let go (as the sheet's).
    fn release_key(&mut self, m: &mut Machine) {
        self.let_go(m, 1);
    }
    /// 3B1F3(1): the sheet reopened, for real.
    fn sheet(&mut self, m: &mut Machine) {
        let _ = crate::charsheet::open(m, self, 1);
    }
}

// ---- the screens the frame reaches by address, run as the ports ----

impl Defaults {
    /// A frame shown inside a turn (CDD81 in a modal loop): the front end
    /// sees it and answers the next frame's input. Without a feed, nothing.
    pub(crate) fn present(&mut self, m: &mut Machine) {
        if let Some(f) = self.feed.as_mut() {
            if m.ended_stop() {
                return;
            }
            if let Some(tap) = &self.dac_tap {
                tap.lock().unwrap().clone_from(&self.dac);
            }
            m.frame_shown();
            let inp = f(m);
            crate::engineaudio::frame(m, self);
            apply_input(m, &inp, self.frame_counts, &mut self.counted);
            self.moved(&inp);
            self.next_mouse = None;
        }
    }

    /// `present` for a loop that notes the held buttons ([196279]) and
    /// polls the mouse (12B136) itself each pass: the frame's input taken,
    /// its mouse kept for that poll, as the driver's state is - written at
    /// once, the loop would note a click as already held and never see it.
    pub(crate) fn present_unread(&mut self, m: &mut Machine) {
        if let Some(f) = self.feed.as_mut() {
            if m.ended_stop() {
                return;
            }
            if let Some(tap) = &self.dac_tap {
                tap.lock().unwrap().clone_from(&self.dac);
            }
            m.frame_shown();
            let inp = f(m);
            crate::engineaudio::frame(m, self);
            apply_keys(m, &inp, self.frame_counts, &mut self.counted);
            self.moved(&inp);
            self.next_mouse = Some(inp);
        }
    }

    /// XnGine's mouse pointer for real (xninit.rs): moved to (x, y)
    /// (12B2D3), hidden (12B2EB) or shown (12B3ED) - drawn into the
    /// screen as the original's; nothing where the caller stubs it
    /// (tests/creation.rs, as gen_creation does).
    pub(crate) fn pointer(&mut self, m: &mut Machine, addr: u32, x: i32, y: i32) {
        if self.stubbed.contains(&addr) {
            return;
        }
        let _ = match addr {
            0x12_B2D3 => crate::xninit::move_pointer(m, x as u32, y as u32),
            0x12_B2EB => crate::xninit::hide_pointer(m),
            _ => crate::xninit::show_pointer(m),
        };
    }

    /// 425F2, a frame's input, for real (input.rs: the box buttons' keys
    /// and clicks among it), as main's loop runs it.
    pub(crate) fn frame_input(&mut self, m: &mut Machine) {
        let _ = input::frame_input(m, &mut mainloop::Via { h: self });
    }

    /// 3F358, the message box's frame, for real (msgbox.rs).
    pub(crate) fn box_frame(&mut self, m: &mut Machine) {
        let _ = crate::msgbox::frame(m, &mut Screens(self));
    }

    /// A spin while scan code `code` is down (the keyboard interrupt lets
    /// it go): frames fed until it is let go; without a feed, at once.
    pub(crate) fn let_go(&mut self, m: &mut Machine, code: u32) {
        while self.feed.is_some() && m.r8(input::KEYS + code) != 0 {
            self.present(m);
        }
        m.w8(input::KEYS + code, 0);
    }

    /// A frame's mouse motion noted for the driver's read, with what came
    /// within a BIOS tick (8 counts) before it.
    fn moved(&mut self, inp: &Input) {
        let counts = if self.frame_counts == 0 { 8 } else { self.frame_counts };
        self.motion.push_back((counts, inp.dx, inp.dy));
        self.motion_taken = false;
        while self.motion.len() > 1 && self.motion.iter().map(|f| f.0).sum::<u32>() > 8 {
            self.motion.pop_front();
        }
    }

    /// 12B47E's motion (int 33h 0Bh's CX, DX): a unit a screen pixel
    /// across, two down (measured in the original: its cursor moved 50
    /// pixels reads 51, 14 rows 28), once a frame. With the attack held
    /// (action 21h) it is the last BIOS tick's: a swing asks for 2Dh units
    /// in one frame (72AC7), a flick of the hand at the frame rates of the
    /// original's day, out of reach in a frame of 1/73 s.
    fn motion_read(&mut self, m: &mut Machine) -> (i32, i32) {
        let taken = std::mem::replace(&mut self.motion_taken, true);
        let frames = if taken {
            0
        } else if input::down(m, 0x21) != 0 {
            self.motion.len()
        } else {
            1
        };
        let (x, y) = self.motion.iter().rev().take(frames).fold((0, 0), |(x, y), f| (x + f.1, y + f.2));
        (x, 2 * y)
    }

    /// 12B136, the mouse driver's read: with a feed, a held button takes
    /// the next frame's input; without, the turn's first read finds the
    /// buttons as the turn holds them and a later one (a wait for the
    /// click's release) finds them let go.
    pub(crate) fn mouse_read(&mut self, m: &mut Machine) {
        if let Some(inp) = self.pending_mouse.take() {
            write_mouse(m, &inp);
        }
        // the frame just shown brought the mouse's state: no other frame
        if let Some(inp) = self.next_mouse.take() {
            write_mouse(m, &inp);
            self.mouse_reads += 1;
            return;
        }
        if self.feed.is_some() && m.r8(MOUSE) != 0 && !(self.feed_view && self.mouse_reads == 0) {
            self.present(m);
        } else if self.mouse_reads != 0 {
            m.w8(MOUSE, 0);
        }
        self.mouse_reads += 1;
    }
}

/// The record 51DCF's caller keeps on its stack.
pub(crate) const MOVIE_REC: u32 = crate::disk::SCRATCH + 0xC100;

/// A movie's hooks in the Engine: the file opened where 6D13E says, the
/// palette read back from and sent to the Engine's DAC, each mouse read a
/// frame fed to the front end (its input a BIOS tick on), the text read
/// for real.
pub(crate) struct Movie<'a>(pub(crate) &'a mut Defaults);

impl crate::pflc::FlcHooks for Movie<'_> {
    fn open(&mut self, m: &mut Machine, name: u32) -> u32 {
        crate::disk::open(m, name).unwrap_or(u32::MAX)
    }
    fn close(&mut self, m: &mut Machine, h: u32) {
        crate::clib::close(m, h as u16 as i16 as i32 as u32);
    }
    fn dac_read(&mut self, m: &mut Machine, buf: u32) {
        for i in 0..0x300u32 {
            let v = self.0.dac.get(i as usize).copied().unwrap_or(0);
            m.w8(buf.wrapping_add(i), v);
        }
    }
    fn palette(&mut self, m: &mut Machine, pal: u32, from: u32, n: u32) {
        crate::enginedraw::set_dac(m, &mut self.0.dac, pal, from, n);
    }
    /// The film's frame copied to the VGA page (A1023): the front end's
    /// screen, its input taken in `mouse`.
    fn present(&mut self, _: &mut Machine, _: u32) {
        noop(0xA_1023);
    }
    fn mouse(&mut self, m: &mut Machine) {
        self.0.present(m);
    }
    /// The wait for every key to be let go, on the feed: frames fed until
    /// none is held (the answer's key must not end its film, nor answer
    /// the next question).
    fn keys_up(&mut self, m: &mut Machine) {
        while self.0.feed.is_some() && !m.stopped() && (0..0x80).any(|c| m.r8(input::KEYS + c) != 0) {
            self.0.present(m);
        }
    }
    fn text_record(&mut self, m: &mut Machine, id: u32) {
        let _ = crate::text::text_record(m, self.0, id, 0, 0);
    }
    fn quest_message(&mut self, m: &mut Machine, quest: u32, msg: u32) {
        let _ = crate::text::quest_message(m, self.0, quest, msg, 0);
    }
    fn fatal(&mut self, m: &mut Machine, name: u32) {
        let s = cstr(m, name);
        self.0.errors.push(format!("movie {s} not found"));
    }
}

/// A VID movie's hooks in the Engine: the file read through the DOS model
/// (a name not found is taken from the CD's ARENA2 - the original plays
/// its movies with that directory current),
/// the palette to the Engine's DAC, each screen shown a frame fed to the
/// front end (a BIOS tick) and the 60 Hz timer's ticks in it (C1CDC),
/// the last key read
/// through XnGine's tables; SOS's call when a sound block has played
/// (C1D00) made once the block's length has passed at its rate, the next
/// block handed to the sound as SOS would. The rest goes to
/// `Defaults::answer`.
pub struct Vid<'a> {
    d: &'a mut Defaults,
    /// The sound block playing: its length and rate, the ticks it has had.
    block: Option<(u32, u32, u32)>,
    /// The last block's voice.
    voice: u32,
    /// A frame was fed since the last mouse read (the read finds its
    /// input; a read after another feeds the next frame).
    fed: bool,
    /// The 60 Hz timer's phase: a fed frame is a BIOS tick (18.2 Hz) by
    /// default, so 600/182 of its ticks pass a frame (75 a timer count of
    /// the frame's `frame_counts`).
    phase: u32,
}

impl<'a> Vid<'a> {
    pub fn new(d: &'a mut Defaults) -> Vid<'a> {
        Vid { d, block: None, voice: 0, fed: false, phase: 0 }
    }
}

impl Drop for Vid<'_> {
    /// The movie over: its last block's voice let go.
    fn drop(&mut self) {
        if let Some(a) = self.d.audio.as_mut() {
            a.voices.retain(|v| v.handle != self.voice);
        }
    }
}

impl crate::vid::VidHooks for Vid<'_> {
    fn plays(&mut self) -> bool {
        !self.d.stubbed.contains(&0xC_1500)
    }
    fn int(&mut self, m: &mut Machine, r: &mut crate::xninit::Regs) {
        let (ah, name) = ((r.eax >> 8) & 0xFF, cstr(m, r.edx));
        crate::xninit::model_int(m, 0x21, r);
        if ah == 0x3D && r.cf {
            let base = name.rsplit(['\\', ':']).next().unwrap_or("");
            // (or in Steam's copy of the CD, DFCD)
            let at = ["ARENA2", "DFCD\\DAGGER\\ARENA2"].iter().find_map(|d| m.dos.open(&format!("C:\\{d}\\{base}")).ok());
            if let Some(h) = at {
                r.cf = false;
                r.eax = h as u32;
            }
        }
    }
    fn dac(&mut self, m: &mut Machine, pal: u32) {
        // out 3C9h: the values as they are (six bits kept)
        let dac = &mut self.d.dac;
        dac.resize(0x300, 0);
        for (i, v) in dac.iter_mut().enumerate() {
            *v = m.r8(pal.wrapping_add(i as u32)) & 0x3F;
        }
    }
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            // DPMI's lock and unlock, the 140 Hz timer slot added and
            // removed: nothing to keep (the slot is the game's own)
            0x9_94F0 | 0x9_957D | 0x6_9B0E | 0x6_9B53 => {
                noop(addr);
                0
            }
            0x12_B136 => {
                if !std::mem::replace(&mut self.fed, false) {
                    self.d.present(m);
                }
                0
            }
            0x14_395C => {
                self.d.present(m);
                self.fed = true;
                // a BIOS tick's 600 (182 a 60 Hz tick), by the frame's
                // share of one (Defaults' frame_counts)
                self.phase += 75 * if self.d.frame_counts == 0 { 8 } else { self.d.frame_counts };
                let mut n = 0;
                while self.phase >= 182 {
                    self.phase -= 182;
                    crate::vid::tick(m);
                    n += 1;
                }
                if let Some((len, rate, t)) = self.block.as_mut() {
                    *t += n;
                    // the block's ticks at 60 Hz: len / rate seconds
                    if u64::from(*t) * u64::from((*rate).max(1)) >= u64::from(*len) * 60 {
                        self.block = None;
                        // one already waiting: the player restarts the
                        // sound itself (C1D6E) at its next frame
                        let waiting = m.r8(0xC_1123) == 1;
                        crate::vid::block_end(m, crate::vid::SAMPLE);
                        if !waiting {
                            let digi = m.r32(0x18_DD60);
                            self.call(m, 0xA_2504, &[digi, crate::vid::SAMPLE]);
                        }
                    }
                }
                0
            }
            // the last key; without XnGine's key tables (the Engine's
            // set-up leaves [142393] 0) its scan code, taken
            0x14_27A8 => {
                if m.r8(0x14_2306) != 0 && m.r32(0x14_2393) != 0 {
                    crate::textfield::last_key(m) as u32
                } else {
                    let k = m.r8(0x14_2307);
                    m.w8(0x14_2307, 0);
                    k as u32
                }
            }
            0xA_2504 => {
                let s = args.get(1).copied().unwrap_or(0);
                self.block = Some((m.r32(s.wrapping_add(0xC)), m.r32(s.wrapping_add(0x34)), 0));
                let voice = self.d.answer(m, addr, args);
                if let Some(a) = self.d.audio.as_mut() {
                    // the block before has played: its voice done with
                    a.voices.retain(|v| v.handle != self.voice);
                    if let Some(v) = a.voices.iter_mut().find(|v| v.handle == voice) {
                        v.stream = true;
                        v.follows = self.voice;
                    }
                    self.voice = voice;
                }
                voice
            }
            // the player stops the voice it started: the block now playing
            0xA_2687 if self.voice != 0 => {
                let voice = std::mem::take(&mut self.voice);
                self.d.answer(m, addr, &[args.first().copied().unwrap_or(0), voice])
            }
            _ => self.d.answer(m, addr, args),
        }
    }
}

/// The hooks of the screens the Engine runs for real: the spellbook, the
/// options, the item maker and the modal message box. Their drawing is
/// screen.rs's, their files load for real, the waits for a key or the
/// mouse let go take the front end's input (`Defaults::feed`), and the
/// rest goes to `Defaults::answer`.
pub(crate) struct Screens<'a>(pub(crate) &'a mut Defaults);

impl Screens<'_> {
    fn load_file(&mut self, m: &mut Machine, name: u32) -> u32 {
        disk::load_file(m, self.0, name, 0).unwrap_or(0)
    }
}

impl crate::text::TextHooks for Screens<'_> {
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

impl crate::msgbox::ModalHooks for Screens<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            // CDD81 (1; 0 for a long box's pages): the box's frame shown,
            // the next input taken
            0xC_DD81 => {
                self.0.present(m);
                crate::screen::after_shown(m, args.first().copied().unwrap_or(1));
                0
            }
            0x12_B136 => {
                self.0.mouse_read(m);
                0
            }
            _ => self.0.answer(m, addr, args),
        }
    }
}

impl crate::automap::AutomapHooks for Screens<'_> {
    type View = Defaults;
    fn view(&mut self) -> &mut Defaults {
        self.0
    }
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            // the town map (townmap.rs): the screen, its pan and click
            0x2_7A10 => {
                let _ = crate::townmap::screen(m, self);
                0
            }
            0x2_814E => {
                crate::townmap::pan(m, args.first().copied().unwrap_or(0));
                0
            }
            0x2_8547 => {
                crate::townmap::click(m, self);
                0
            }
            // the maps' loops poll the mouse themselves each frame
            0xC_DD81 => {
                self.0.present_unread(m);
                0
            }
            _ => crate::msgbox::ModalHooks::call(self, m, addr, args),
        }
    }
    fn release_key(&mut self, m: &mut Machine) {
        self.0.let_go(m, 1);
    }
    /// The buffer as the last pick left it: the stack's leftovers, which
    /// the port doesn't keep (2747E's local).
    fn stale_pick(&mut self, _: &mut Machine, _: u32) {
        noop(0x2_747E);
    }
}

impl crate::savescreen::SaveScreenHooks for Screens<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        match addr {
            // CDD81: the screen's frame shown, the next input taken
            // (its loop polls the mouse itself)
            0xC_DD81 => {
                self.0.present_unread(m);
                0
            }
            0x12_B136 => {
                self.0.mouse_read(m);
                0
            }
            0x6_CB53 => self.load_file(m, a(0)),
            // the C runtime's open, read and close, on the DOS model
            0x9_DC59 => crate::clib::open(m, a(0), a(1), 0),
            0xA_00CB => crate::clib::read(m, a(0), a(1), a(2)),
            0x9_DEA7 => crate::clib::close(m, a(0)),
            // the game saved and loaded (save.rs)
            0x7_A638 => crate::save::save_game(m, self.0, a(0), a(1)).unwrap_or(0),
            0x7_A983 => crate::save::load_game(m, self.0, a(0)).unwrap_or(0),
            _ => self.0.answer(m, addr, args),
        }
    }
}

impl crate::options::OptionsHooks for Screens<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            crate::options::SPIN_OPEN | crate::options::SPIN_CLOSE => {
                self.0.let_go(m, 1);
                0
            }
            0x6_CB53 => self.load_file(m, args[0]),
            _ => self.0.answer(m, addr, args),
        }
    }
}

impl crate::optscreens::OptScreenHooks for Screens<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            // CDD81: the sub-screen's frame shown, the next input taken
            // (its loop polls the mouse itself)
            0xC_DD81 => {
                self.0.present_unread(m);
                crate::screen::after_shown(m, args.first().copied().unwrap_or(1));
                0
            }
            0x12_B136 => {
                self.0.mouse_read(m);
                0
            }
            crate::optscreens::SPIN_CONTROLS => {
                self.0.let_go(m, 1);
                0
            }
            0x6_CB53 => self.load_file(m, args[0]),
            _ => self.0.answer(m, addr, args),
        }
    }
}

impl crate::bankscreen::BankOpenHooks for Screens<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            crate::bankscreen::SPIN_CLOSE => {
                self.0.let_go(m, 1);
                0
            }
            0x6_CB53 => self.load_file(m, args[0]),
            0x12_B136 => {
                self.0.mouse_read(m);
                0
            }
            // 6B987: the ships offered, for real (bank.rs)
            0x6_B987 => {
                crate::bank::offer_ships(m, self);
                0
            }
            _ => self.0.answer(m, addr, args),
        }
    }
}

impl crate::bank::BankHooks for Screens<'_> {
    fn message(&mut self, m: &mut Machine, id: u32, wait: u32) {
        self.0.answer(m, 0x3_F09F, &[id, wait]);
    }
    fn notice(&mut self, m: &mut Machine, text: u32, wait: u32) {
        self.0.answer(m, 0x3_EC2A, &[text, wait]);
    }
    fn ask_amount(&mut self, m: &mut Machine) -> u32 {
        self.0.answer(m, 0x6_CA5C, &[])
    }
    fn confirm(&mut self, m: &mut Machine, id: u32) -> u32 {
        self.0.answer(m, 0x6_C9E2, &[id])
    }
    fn load_model(&mut self, m: &mut Machine, id: u32) -> u32 {
        self.0.answer(m, 0x8_5163, &[id])
    }
}

impl crate::book::BookOpenHooks for Screens<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            crate::book::SPIN_CLOSE => {
                self.0.let_go(m, 1);
                0
            }
            0x6_CB53 => self.load_file(m, args[0]),
            _ => self.0.answer(m, addr, args),
        }
    }
}

impl crate::icons::IconsHooks for Screens<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            crate::icons::SPIN => {
                self.0.let_go(m, 1);
                0
            }
            crate::icons::POLL => {
                self.0.mouse_read(m);
                0
            }
            0x6_CB53 => self.load_file(m, args[0]),
            _ => self.0.answer(m, addr, args),
        }
    }
}

impl crate::time::TimeHooks for Screens<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.answer(m, addr, args)
    }
}

/// The conversation screen's hooks: its drawing screen.rs's, its pictures
/// loaded for real, the spins on escape and the mouse fed.
impl crate::talk::TalkHooks for Screens<'_> {
    fn message(&mut self, m: &mut Machine, id: u32) {
        self.0.answer(m, 0x3_F09F, &[id]);
    }
    fn question(&mut self, m: &mut Machine, id: u32) {
        self.0.answer(m, 0x3_F09F, &[id, 5]);
    }
    fn notice(&mut self, m: &mut Machine, text: u32) {
        self.0.answer(m, 0x7_CBA1, &[text]);
    }
    fn person_block(&mut self, m: &mut Machine, obj: u32) -> u32 {
        self.0.answer(m, 0x5_9973, &[obj])
    }
    fn distance(&mut self, m: &mut Machine, x1: u32, z1: u32, x2: u32, z2: u32) -> u32 {
        self.0.answer(m, 0xC_7FD9, &[x1, z1, x2, z2])
    }
    fn line_of_sight(&mut self, m: &mut Machine, a: u32, b: u32) -> u32 {
        self.0.answer(m, 0x2_3C72, &[a, b])
    }
    fn send_guards(&mut self, m: &mut Machine, reason: u32) {
        self.0.answer(m, 0x4_0C87, &[reason]);
    }
    fn mode(&mut self, m: &mut Machine, n: u32) {
        crate::screen::font_select(m, n);
    }
    fn load_image(&mut self, m: &mut Machine, name: u32) -> u32 {
        self.load_file(m, name)
    }
    fn draw_text(&mut self, m: &mut Machine, text: u32, x: u32, y: u32, colour: Option<u32>, width: u32) {
        let _ = crate::screen::text_in(m, text, x as i32, y as i32, colour.unwrap_or(0) as u8, width as u8);
    }
    fn drain(&mut self, m: &mut Machine) {
        self.0.mouse_read(m);
    }
    fn pressed(&mut self, m: &mut Machine, code: u32) -> u32 {
        crate::input::key_pressed(m, code as u8)
    }
}

impl crate::talkscreen::TalkScreenHooks for Screens<'_> {
    fn screen(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            crate::talkscreen::SPIN_END | crate::talkscreen::SPIN_HELD => {
                self.0.let_go(m, 1);
                0
            }
            0x12_B136 => {
                self.0.mouse_read(m);
                0
            }
            _ => self.0.answer(m, addr, args),
        }
    }
}

/// The Talk button's calls: the menu's close 76952 for real.
impl crate::lastports::LastHooks for Screens<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        if addr == 0x7_6952 {
            let _ = crate::clickscreen::close(m, self, crate::clickscreen::Screen::Menu);
            return 0;
        }
        self.0.answer(m, addr, args)
    }
}

impl crate::building::BuildingHooks for Screens<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            crate::clickscreen::SPIN_REPAIR | crate::clickscreen::SPIN_DAEDRA | crate::clickscreen::SPIN_MENU => {
                self.0.let_go(m, 1);
                0
            }
            0x12_B136 => {
                self.0.mouse_read(m);
                0
            }
            0x6_CB53 => self.load_file(m, args[0]),
            _ => self.0.answer(m, addr, args),
        }
    }
}

impl crate::item::ItemHooks for Screens<'_> {
    /// 3A0C0: the spell's cost, for real.
    fn spell_cost(&mut self, m: &mut Machine, spell: u32, caster: u32) -> u32 {
        crate::spell::spell_cost(m, spell, caster).unwrap_or(0) as u32
    }
}

impl crate::itemmaker::MakerHooks for Screens<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        match addr {
            crate::itemmaker::SPIN_PICKED | crate::itemmaker::SPIN_CANCEL | crate::itemmaker::SPIN_CLOSE => {
                self.0.let_go(m, 1);
                0
            }
            0x6_CB53 => self.load_file(m, args[0]),
            0x12_B136 => {
                self.0.mouse_read(m);
                0
            }
            // 39E5F: a spell class's names, for its parameter list
            0x3_9E5F => crate::spellmaker::library_names_by_id(m, &mut crate::frame::ByCall::new(self.0), args[0]).unwrap_or(0),
            // itemmakr.c's buttons and pick handlers (enchanting.rs)
            a if crate::enchanting::handles(a) => {
                let _ = crate::enchanting::run(m, self, a, args.first().copied().unwrap_or(0));
                0
            }
            _ => self.0.answer(m, addr, args),
        }
    }
}

impl crate::disease::ScheduleHooks for Screens<'_> {
    fn message(&mut self, m: &mut Machine, text: u32) {
        self.0.answer(m, 0x7_CBA1, &[text]);
    }
    fn notice(&mut self, m: &mut Machine, text: u32, flag: u32) {
        self.0.answer(m, 0x3_EC2A, &[text, flag]);
    }
    fn paper_doll(&mut self, m: &mut Machine) {
        self.0.answer(m, 0x5_8E15, &[0, 0]);
    }
    fn hands(&mut self, m: &mut Machine) {
        self.0.answer(m, 0x7_28D2, &[]);
    }
}

impl crate::spellbook::BookHooks for Screens<'_> {
    fn open(&mut self, m: &mut Machine, forced: u32) -> u32 {
        crate::spellbook::open(m, self, forced).unwrap_or(0)
    }
    /// 144FB4 of the picture record: at its own x and y.
    fn picture(&mut self, m: &mut Machine, pic: u32) {
        let w = |m: &Machine, at: u32| m.r16(pic.wrapping_add(at)) as i32;
        let (x, y, ww, hh) = (w(m, 0), w(m, 2), w(m, 4), w(m, 6));
        let _ = crate::screen::picture(m, x, y, ww, hh, pic.wrapping_add(0xC));
    }
    fn text(&mut self, m: &mut Machine, text: u32, x: u32, y: u32, a: u32, b: u32) {
        let _ = crate::screen::text_in(m, text, x as i32, y as i32, a as u8, b as u8);
    }
    fn font(&mut self, m: &mut Machine, n: u32) {
        crate::screen::font_select(m, n);
    }
    /// 7D53F, the pick list, for real (-1, still browsing, where it stops).
    fn poll(&mut self, m: &mut Machine, list: u32) -> u32 {
        crate::picklist::run(m, list).unwrap_or(u32::MAX)
    }
    fn show(&mut self, m: &mut Machine, record: u32) {
        let _ = crate::spellbook::page(m, record);
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        self.0.answer(m, 0x6_9938, &[sound, source, volume]);
    }
    fn say(&mut self, m: &mut Machine, text: u32) {
        self.0.answer(m, 0x7_CBA1, &[text]);
    }
    fn broadcast(&mut self, m: &mut Machine, kind: u32, obj: u32) {
        self.0.answer(m, 0x4_BC43, &[kind, obj]);
    }
    fn cast(&mut self, m: &mut Machine, spell: u32, target: u32, forced: u32) {
        self.0.answer(m, 0x5_ABE6, &[spell, target, forced]);
    }
}

impl crate::picklist::PickHooks for Screens<'_> {
    fn blit(&mut self, m: &mut Machine, x: u32, y: u32, w: u32, h: u32, pic: u32) {
        self.0.answer(m, 0x14_4E84, &[x, y, w, h, pic, 0]);
    }
}

impl crate::spellbook::ShelfHooks for Screens<'_> {
    fn button(&mut self, m: &mut Machine, handler: u32) {
        self.0.answer(m, handler, &[]);
    }
    fn help(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.0.answer(m, 0x3_F09F, &[id, flag]);
    }
    /// 42F0F: the action's key, for real.
    fn key(&mut self, m: &mut Machine, code: u32) -> u32 {
        input::down(m, code)
    }
    fn not_ready(&mut self, m: &mut Machine, text: u32) {
        self.0.answer(m, 0x7_CB4F, &[text]);
    }
    fn load(&mut self, m: &mut Machine, name: u32) -> u32 {
        self.load_file(m, name)
    }
    /// The escape key 41D27 waits on, let go.
    fn release_key(&mut self, m: &mut Machine) {
        self.0.let_go(m, 1);
    }
    fn mouse(&mut self, m: &mut Machine) {
        self.0.mouse_read(m);
    }
    fn back(&mut self, m: &mut Machine, addr: u32, args: &[u32]) {
        self.0.answer(m, addr, args);
    }
}

/// The travel map's frame (travelmap.rs): opening by 9A993's port, the
/// journey planned (9CC3F, travel.rs), the buttons' handlers as the
/// ports (travelbuttons.rs), the rest by address.
impl crate::travelmap::MapHooks for Screens<'_> {
    fn open(&mut self, m: &mut Machine, forced: u32) -> u32 {
        crate::travelbuttons::open(m, self, forced).unwrap_or(0)
    }
    fn message(&mut self, m: &mut Machine, id: u32, arg: u32) {
        self.0.answer(m, 0x3_F09F, &[id, arg]);
    }
    fn question(&mut self, m: &mut Machine, id: u32) {
        crate::travelbuttons::ButtonHooks::call(self, m, 0x7_DDC9, &[id]);
    }
    fn plan(&mut self, m: &mut Machine) {
        crate::travel::plan_journey(m, self);
    }
    fn button(&mut self, m: &mut Machine, handler: u32, n: u32) {
        if crate::travelbuttons::button(m, self, handler, n) == Some(false) {
            self.0.answer(m, handler, &[n]);
        }
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        self.0.answer(m, 0x6_9938, &[sound, source, volume]);
    }
    fn flush(&mut self, m: &mut Machine) {
        self.0.answer(m, 0x14_2790, &[]);
    }
    fn field(&mut self, m: &mut Machine, buf: u32, n: u32) {
        self.0.answer(m, 0x8_C566, &[buf, n]);
    }
    fn release_key(&mut self, m: &mut Machine, at: u32) {
        self.0.answer(m, at, &[]);
    }
    fn message_box(&mut self, m: &mut Machine, s: u32, kind: u32) {
        self.0.answer(m, 0x3_EC2A, &[s, kind]);
    }
}

/// The travel map's buttons' calls: its files loaded for real, the fare
/// and the gold (money.rs), the journey (travel.rs) and the place entered
/// (enter.rs 876AD) for real, the region's locations and names (map.rs),
/// the box's yes/no (7DDC9) as the front end answers it, the rest by
/// address.
impl crate::travelbuttons::ButtonHooks for Screens<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        match addr {
            0x6_CB53 => disk::load_file(m, self.0, a(0), a(1)).unwrap_or(0),
            0x7_F2A8 => crate::money::can_afford(m, a(0)),
            0x7_F1E3 => {
                let _ = crate::money::take_gold(m, a(0));
                0
            }
            0x9_CC3F => {
                crate::travel::plan_journey(m, self);
                0
            }
            0x9_CEC4 => crate::travel::travel_time(m, self, a(0), a(1), a(2), a(3), a(4)).unwrap_or(u32::MAX),
            0x8_76AD => {
                let _ = crate::enter::relocate(m, &mut crate::qcom::Enter(self.0), a(0), a(1), a(2), a(3));
                0
            }
            0x1_DD39 => {
                let _ = map::load_region(m, self.0, a(0));
                0
            }
            0x1_DF08 => {
                let _ = map::load_names(m, self.0, a(0));
                0
            }
            0x1_DFA2 => {
                map::drop_names(m);
                0
            }
            // 7DDC9: a yes/no box; the answer [196271] yes (1) unless the
            // front end feeds frames to answer it
            0x7_DDC9 => {
                m.w8(0x19_6271, 1);
                self.0.answer(m, addr, args)
            }
            // CDD81 (the map closed, the journey's fades) is the palette
            // shown, not a modal loop's frame: no input is taken there
            // (gen_turns presents frames only in the boxes', the save
            // screen's and the automap's loops)
            _ => self.0.answer(m, addr, args),
        }
    }
}

impl crate::travel::TravelHooks for Screens<'_> {
    fn terrain(&mut self, m: &mut Machine, x: u32, z: u32) -> u32 {
        map::terrain_at(m, x, z)
    }
    fn terrain_here(&mut self, m: &mut Machine) {
        map::terrain_here(m);
    }
}
