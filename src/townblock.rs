//! A town's blocks (maploads.c 1EC32 and objlib.c): on arriving in a town
//! (86B0B) every block of the location's grid is read from BLOCKS.BSA
//! (an .RMB record) and made into objects in the world's pool - the block
//! (kind 26h), each building's outside and, for the buildings that are
//! not closed, its inside (kind 2Bh, the RMB section copied with its
//! models, flats and section-3 records moved to the block's place and
//! turned to its heading), the people (kind 8), flats (21h), lights (7),
//! editor markers (22h) and doors (20h) they hold, and the block's own
//! models and flats (kind 38h). The buildings are numbered in the order
//! the location's building list has them (each checked against the list's
//! id, else the fatal "Invalid map data"), shops of a kind 11h..14h may
//! be closed by a roll seeded with their id, and the location's records
//! get their faction (+12h). The ground textures and scenery of each
//! block go into XnGine's terrain maps (88551) and its automap squares
//! into the automap buffer (888C2).
//!
//! The line between state and 3D: everything above is game state (the
//! kept area, saves, quests and the click/building code read these
//! objects and records). What stays a hook is XnGine's: the ground height
//! under a point (14B45B), a model's 3D object and size (85163 through
//! bank.rs's 8523E, CE808), a light's picture record (135DE4, waited on
//! with 135E39) and a door's orientation matrix (C7F07, written at the
//! door's +53h).
//!
//! RMB layout (as loaded into [196A2C]): +0 the section count, +1/+2 the
//! block's own model and flat counts, +3 per section 14h bytes of
//! position (+0Bh x, +0Fh z, +13h heading), +295h per section 1Ah bytes
//! (+0 the guild word, +6 the kind), +5C3h the sections' addresses (set
//! here), +643h their sizes, +6C3h/+6C7h the block's models and flats
//! (set here), +6CBh/+7CBh the 16 x 16 ground and scenery bytes, +8CBh
//! the 64 x 64 automap, +18CBh 1ADh bytes for the block object, +18D8h
//! the section names (0Dh each), +1A78h the sections. A section: five
//! counts (models 42h bytes, flats 11h, section-3 10h, people 11h, doors
//! 13h) and the records.
use crate::archive::{self, ArchiveHooks};
use crate::bank::{self, BankHooks};
use crate::cstring::{memcpy_at, stricmp, strcpy_at};
use crate::disk::sprintf_at;
use crate::enter::{LOCATION, WORLD};
use crate::machine::Machine;
use crate::object::create_child;
use crate::printf::ltoa;
use crate::qinit::building_kind;
use crate::random::{rand, srand};

const MAPLOADS_C: u32 = 0x17_04CC;
const OBJLIB_C: u32 = 0x17_6C20;
/// The RMB buffer ([147954], copied to [196A2C]) and BLOCKS.BSA's handle.
pub const RMB_BUFFER: u32 = 0x14_7954;
pub const RMB: u32 = 0x19_6A2C;
const BSA: u32 = 0x19_6AA0;
const BSA_NAME: u32 = 0x17_053F;
/// The block's corner being built (x, z).
pub const BLOCK_X: u32 = 0x19_6AA4;
pub const BLOCK_Z: u32 = 0x19_6AA8;
/// The buildings numbered so far and the odds a shop is closed.
pub const NUMBER: u32 = 0x19_6808;
pub const ODDS: u32 = 0x19_6800;
/// The section being built: its place, heading and RMB words.
const SEC_A: u32 = 0x19_6804;
const SEC_B: u32 = 0x19_67EC;
pub const SEC_X: u32 = 0x19_67F8;
pub const SEC_Z: u32 = 0x19_67F0;
pub const SEC_Y: u32 = 0x19_67F4;
pub const SEC_ANGLE: u32 = 0x19_67FC;
/// The RMB cursor 84A7C reads sections from, and the last id it gave.
pub const CURSOR: u32 = 0x19_6888;
const LAST_ID: u32 = 0x1A_9438;
/// 1E614's tables (filled by 1E3D3): each grid square's block kind,
/// flags and number; the town's letter; the kinds' name templates.
const BLOCK_KIND: u32 = 0x19_68BD;
const BLOCK_FLAGS: u32 = 0x19_693D;
const BLOCK_NUMBER: u32 = 0x19_68FD;
const TOWN_LETTER: u32 = 0x19_68BA;
const LETTERS: u32 = 0x17_9E10;
const TEMPLATES: u32 = 0x18_437F;
const NAME: u32 = 0x19_03A4;
const NAME_FMT: u32 = 0x17_0530;
/// A fixed block name ([1A5C26] set: 1A5B38 instead of the template).
pub const FIXED: u32 = 0x1A_5C26;
const FIXED_NAME: u32 = 0x1A_5B38;
const KRAVE: u32 = 0x17_0533;
const INVALID: u32 = 0x17_054A;
/// The automap buffer.
pub const AUTOMAP: u32 = 0x19_6DA4;
/// XnGine's quarters (as enter.rs's 88732): the location id at the
/// camera, the quarters' ids, the quarter chosen, each quarter's offset
/// and the two terrain maps.
pub const HERE: u32 = 0x1A_94C4;
const QUARTERS: u32 = 0xC_2893;
const QUARTER: u32 = 0x1A_94C0;
const QUARTER_AT: u32 = 0x18_7F30;
pub const TERRAIN_B: u32 = 0xC_28C0;
pub const TERRAIN_C: u32 = 0xC_28C4;
/// The flags word whose bit 2 hides some flats ([195BF8]).
pub const FLAGS: u32 = 0x19_5BF8;
pub const REGION: u32 = 0x19_6268;
const FACTION_A: u32 = 0x18_7D30;
const FACTION_B: u32 = 0x18_7CB4;
pub const HARBOUR: u32 = 0x19_68BB;
pub const CLIMATE: u32 = 0x19_627B;
pub const CLIMATE_LOW: u32 = 0x1A_949C;
pub const TEXTURE_SET: u32 = 0x1A_94D0;
/// The heading tables (800h entries; 1.0 = 10000000h).
const COS: u32 = 0x15_0A00;
const SIN: u32 = 0x15_0200;

pub trait TownHooks: ArchiveHooks {
    /// An unported callee: 14B45B(x, z) the ground's height, CE808(model)
    /// a model's size, 85163(id) a model's 3D object (through 8523E),
    /// 135DE4(file, frame) a picture's record, 135E39 (wait for one),
    /// C7F07(0, heading, 0, matrix) a door's orientation.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// 8523E's model load goes to the town hooks.
struct Models<'a, H: TownHooks>(&'a mut H);

impl<H: TownHooks> ArchiveHooks for Models<'_, H> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.error(m, msg);
    }
}

impl<H: TownHooks> BankHooks for Models<'_, H> {
    fn message(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!()
    }
    fn notice(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!()
    }
    fn ask_amount(&mut self, _: &mut Machine) -> u32 {
        unreachable!()
    }
    fn confirm(&mut self, _: &mut Machine, _: u32) -> u32 {
        unreachable!()
    }
    fn load_model(&mut self, m: &mut Machine, id: u32) -> u32 {
        self.0.call(m, 0x8_5163, &[id])
    }
}

/// CE74F: a 4.28 fixed-point product.
fn fmul(a: u32, b: u32) -> u32 {
    ((a as i32 as i64 * b as i32 as i64) >> 28) as u32
}

/// 8302D: turn the point (x at `px`, z at `pz`) by `angle` (800h a turn).
pub fn rotate(m: &mut Machine, px: u32, pz: u32, angle: u32) {
    let a = angle & 0x7FF;
    let (x, z) = (m.r32(px), m.r32(pz));
    let (c, s) = (m.r32(COS + 4 * a), m.r32(SIN + 4 * a));
    m.w32(px, fmul(x, c).wrapping_sub(fmul(z, s)));
    m.w32(pz, fmul(z, c).wrapping_add(fmul(x, s)));
}

/// An object id: the world's id plus the location's counter at `at`
/// (+25h, or +27h for some markers), counted on.
fn next_id(m: &mut Machine, at: u32) -> u32 {
    let loc = m.r32(LOCATION);
    let n = m.r16(loc + at);
    m.w16(loc + at, n.wrapping_add(1));
    m.r32(m.r32(WORLD) + 0x1F).wrapping_add(n as u32)
}

/// The flat-hiding test of 845F1 and 84A7C: the building kind's +6 bit 1
/// with bit 2 of the word at [195BF8].
fn hidden(m: &Machine, kind: u32) -> bool {
    let k = building_kind(m, kind);
    m.r8(k + 6) & 2 != 0 && m.r16(m.r32(FLAGS)) & 4 != 0
}

fn add(m: &mut Machine, at: u32, v: u32) {
    m.w32(at, m.r32(at).wrapping_add(v));
}

/// 1EC32: the town's blocks (see the module doc). None where the game
/// ends (a name not in BLOCKS.BSA, a building not the list's) or a pool
/// allocation faults.
pub fn blocks(m: &mut Machine, h: &mut impl TownHooks) -> Option<()> {
    let mut list = m.r32(m.r32(LOCATION) + 0x2B);
    m.w32(NUMBER, 0);
    m.w32(RMB, m.r32(RMB_BUFFER));
    let bsa = archive::open(m, BSA_NAME, 0, false)?;
    m.w32(BSA, bsa);
    let loc = m.r32(LOCATION);
    let odds = match m.r8(loc + 0x22) {
        0 if m.r8(loc + 0x21) as u32 * m.r8(loc + 0x20) as u32 == 0x40 => 0x42,
        0 => 0x32,
        1 => 0x21,
        _ => 0,
    };
    m.w32(ODDS, odds);
    let mut row = 0i32;
    while m.r8(m.r32(LOCATION) + 0x21) as i32 > row {
        let mut col = 0i32;
        while m.r8(m.r32(LOCATION) + 0x20) as i32 > col {
            let world = m.r32(WORLD);
            m.w32(BLOCK_X, ((col as u32) << 12).wrapping_add(m.r32(world + 7)));
            m.w32(BLOCK_Z, m.r32(world + 0xF).wrapping_add(((row + 1) as u32) << 12));
            let block = block_object(m, h)?;
            let wide = m.r8(m.r32(LOCATION) + 0x20) as u32;
            load(m, h, wide.wrapping_mul(row as u32).wrapping_add(col as u32))?;
            index(m);
            let high = m.r8(m.r32(LOCATION) + 0x21) as i32;
            automap(m, col as u32, (high - row - 1) as u32);
            ground(m, m.r32(BLOCK_X), m.r32(BLOCK_Z));
            let mut i = 0i32;
            while m.r8(m.r32(RMB)) as i32 > i {
                section_at(m, h, list, i as u32);
                let b = building(m, h, block, i as u32)?;
                if m.r16(b + 0x15) & 8 == 0 {
                    let want = m.r32(m.r32(m.r32(LOCATION) + 0x2B) + m.r16(b + 0x1B) as u32 * 0x1A + 0x14);
                    if m.r32(b + 0x1F) == want {
                        m.w16(b + 0x17, m.r8(list + 0x18) as u16);
                        list = list.wrapping_add(0x1A);
                    } else if m.fatal_box(|m| h.error(m, INVALID)) {
                        return None;
                    }
                }
                if m.r16(b + 0x15) & 8 != 0 {
                    m.w8(b + 0x15, m.r8(b + 0x15) & 0xF7);
                }
                i += 1;
            }
            misc(m, h, block)?;
            col += 1;
        }
        row += 1;
    }
    archive::close(m, m.r32(BSA));
    if m.faulted() { None } else { Some(()) }
}

/// 1E576: the block's object (kind 26h, 1ADh bytes, a child of the
/// world) at the block's corner, 8 under the ground there, its z 1000h
/// back.
pub fn block_object(m: &mut Machine, h: &mut impl TownHooks) -> Option<u32> {
    let o = create_child(m, m.r32(WORLD), 0, 0x1AD)?;
    m.w8(o, 0x26);
    m.w32(o + 7, m.r32(BLOCK_X));
    let y = h.call(m, 0x14_B45B, &[m.r32(BLOCK_X), m.r32(BLOCK_Z)]);
    m.w32(o + 0xB, y.wrapping_sub(8));
    m.w32(o + 0xF, m.r32(BLOCK_Z).wrapping_sub(0x1000));
    m.w16(o + 0x13, 0x8000);
    let id = next_id(m, 0x25);
    m.w32(o + 0x1F, id);
    Some(o)
}

/// 1E614: grid square `i`'s block read into the RMB buffer: the name made
/// from its kind's template (the 5th letter A or, flagged 10h, the town's;
/// the 6th from the flags' bits 5..6; then the number in two digits, or
/// for kinds 0Dh/0Eh a letter from the flags' low bits and one digit),
/// or the fixed name when [1A5C26] is set; found in BLOCKS.BSA by its
/// first 8 characters and loaded.
pub fn load(m: &mut Machine, h: &mut impl TownHooks, i: u32) -> Option<()> {
    let kind = m.r8(BLOCK_KIND.wrapping_add(i)) as u32;
    let flags = m.r8(BLOCK_FLAGS.wrapping_add(i));
    let t = TEMPLATES.wrapping_add(kind * 0xD);
    let letter = if flags & 0x10 == 0 { 0x41 } else { m.r8(TOWN_LETTER) };
    m.w8(t + 4, letter);
    m.w8(t + 5, m.r8(LETTERS + ((flags & 0x7F) >> 5) as u32));
    let n = m.r8(BLOCK_NUMBER.wrapping_add(i));
    let digits = ltoa(n as u32, 10);
    let d0 = digits[0];
    let d1 = digits.get(1).copied().unwrap_or(0);
    if kind == 0xD || kind == 0xE {
        m.w8(t + 6, (flags & 0xF).wrapping_add(0x41));
        m.w8(t + 7, d0);
    } else if n < 10 {
        m.w8(t + 6, 0x30);
        m.w8(t + 7, d0);
    } else {
        m.w8(t + 6, d0);
        m.w8(t + 7, d1);
    }
    if m.r8(FIXED) == 0 {
        sprintf_at(m, MAPLOADS_C, 0x1DC, NAME, NAME_FMT, &[t])?;
    } else {
        strcpy_at(m, NAME, FIXED_NAME, 0xA0, MAPLOADS_C, 0x1DE);
    }
    let bsa = m.r32(BSA);
    let rec = archive::find(m, h, bsa, NAME, 8)?;
    archive::load(m, m.r32(BSA), rec, m.r32(RMB));
    Some(())
}

/// 1E7A8: the RMB's section addresses (from +1A78h by their sizes) and
/// the block's models and flats after them.
pub fn index(m: &mut Machine) {
    let rmb = m.r32(RMB);
    let mut p = rmb.wrapping_add(0x1A78);
    let mut i = 0u32;
    while m.r8(m.r32(RMB)) as u32 > i {
        let rmb = m.r32(RMB);
        m.w32(rmb + 0x5C3 + 4 * i, p);
        p = p.wrapping_add(m.r32(m.r32(RMB) + 0x643 + 4 * i));
        i += 1;
    }
    let rmb = m.r32(RMB);
    m.w32(rmb + 0x6C3, p);
    let rmb = m.r32(RMB);
    m.w32(rmb + 0x6C7, (m.r8(rmb + 1) as u32 * 0x42).wrapping_add(m.r32(rmb + 0x6C3)));
}

/// 888C2: the block's 64 x 64 automap squares into the automap buffer at
/// block column `x`, row `y` (the town [195BDC]+20h blocks wide).
pub fn automap(m: &mut Machine, x: u32, y: u32) {
    let wide = (m.r8(m.r32(LOCATION) + 0x20) as i32) << 6;
    let (x0, y0) = ((x << 6) as i32, (y << 6) as i32);
    let mut k = 0u32;
    for r in y0..y0.wrapping_add(0x40) {
        for c in x0..x0.wrapping_add(0x40) {
            let v = m.r8(m.r32(RMB).wrapping_add(k).wrapping_add(0x8CB));
            k += 1;
            let at = (r.wrapping_mul(wide).wrapping_add(c) as u32).wrapping_add(m.r32(AUTOMAP));
            m.w8(at, v);
        }
    }
}

/// A town block's ground as 88551 lays it into XnGine's maps: the block's
/// corner (x, z: world units), its 16 x 16 ground bytes (the rotation map's,
/// where not FFh and their low 6 bits under 38h) and scenery bytes (the tile
/// map's, under 84h; FFh: the tile's low 2 bits kept), row by row from the
/// corner.
#[derive(Clone, Debug)]
pub struct BlockGround {
    pub x: u32,
    pub z: u32,
    pub ground: [u8; 256],
    pub scenery: [u8; 256],
}

thread_local! {
    static CAPTURE: std::cell::RefCell<Option<Vec<BlockGround>>> = const { std::cell::RefCell::new(None) };
}

/// The blocks' ground laid while `f` runs (on this thread), taken.
pub fn capture<T>(f: impl FnOnce() -> T) -> (T, Vec<BlockGround>) {
    CAPTURE.with(|c| *c.borrow_mut() = Some(Vec::new()));
    let r = f();
    (r, CAPTURE.with(|c| c.borrow_mut().take()).unwrap_or_default())
}

/// 88551: the block's ground into the terrain quarter showing location
/// [1A94C4] (none: nothing): from the block's corner (x, z), 16 rows of
/// 16 (15 rows when z's low 15 bits are 1, then 2 less), XnGine's map C
/// takes each ground byte not FFh whose low 6 bits are under 38h, map B
/// each scenery byte under 84h (FFh: its low 2 bits kept).
pub fn ground(m: &mut Machine, x: u32, z: u32) {
    // (a distant town read for a modern renderer takes its blocks' ground
    // as it goes: `capture`)
    CAPTURE.with(|c| {
        if let Some(v) = c.borrow_mut().as_mut() {
            let rmb = m.r32(RMB);
            let read = |m: &Machine, a: u32| std::array::from_fn(|i| m.r8(a.wrapping_add(i as u32)));
            v.push(BlockGround { x, z, ground: read(m, rmb.wrapping_add(0x6CB)), scenery: read(m, rmb.wrapping_add(0x7CB)) });
        }
    });
    m.w32(QUARTER, 4);
    for i in 0..4u32 {
        if m.r32(HERE) == m.r32(QUARTERS + 4 * i) {
            m.w32(QUARTER, i);
        }
    }
    let q = m.r32(QUARTER);
    if q == 4 {
        return;
    }
    let at = m.r32(QUARTER_AT.wrapping_add(q << 2));
    let mut b = at.wrapping_add(m.r32(TERRAIN_B));
    let mut c = at.wrapping_add(m.r32(TERRAIN_C));
    let (z, rows) = if z & 0x7FFF == 1 { (z.wrapping_sub(2), 0xF0) } else { (z, 0x100) };
    let off = (((0x80 - ((z & 0x7FFF) as i32 >> 8)) << 8) as u32).wrapping_add((x & 0x7FFF) >> 8);
    b = b.wrapping_add(off);
    c = c.wrapping_add(off);
    let rmb = m.r32(RMB);
    let (mut g, mut s) = (rmb.wrapping_add(0x6CB), rmb.wrapping_add(0x7CB));
    for i in 0..rows {
        let v = m.r8(g);
        if v != 0xFF && v & 0x3F < 0x38 {
            m.w8(c, v);
        }
        let w = m.r8(s);
        if w == 0xFF {
            m.w8(b, m.r8(b) & 3);
        } else if w >> 2 < 0x21 {
            m.w8(b, w);
        }
        if (i + 1) % 0x10 == 0 {
            c = c.wrapping_add(0xF0);
            b = b.wrapping_add(0xF0);
        }
        c = c.wrapping_add(1);
        b = b.wrapping_add(1);
        g = g.wrapping_add(1);
        s = s.wrapping_add(1);
    }
}

/// 1E854: section `i`'s place and heading from its RMB position record
/// (x from the block's corner, z back from it, 6 under the ground); a
/// section named KRAVE01.HS2 makes the location's record `rec` a kind 0Bh
/// of faction 19Eh.
pub fn section_at(m: &mut Machine, h: &mut impl TownHooks, rec: u32, i: u32) {
    let p = m.r32(RMB).wrapping_add(i * 0x14);
    m.w32(SEC_A, m.r32(p + 3));
    m.w32(SEC_B, m.r32(p + 7));
    m.w32(SEC_X, m.r32(p + 0xB).wrapping_add(m.r32(BLOCK_X)));
    m.w32(SEC_Z, m.r32(BLOCK_Z).wrapping_sub(m.r32(p + 0xF)));
    let y = h.call(m, 0x14_B45B, &[m.r32(SEC_X), m.r32(SEC_Z)]);
    m.w32(SEC_Y, y.wrapping_sub(6));
    m.w32(SEC_ANGLE, m.r32(p + 0x13));
    if stricmp(m, m.r32(RMB).wrapping_add(0x18D8).wrapping_add(i * 0xD), KRAVE) == 0 {
        m.w8(rec + 0x18, 0xB);
        m.w16(rec + 0x12, 0x19E);
    }
}

/// 84F8F: building `i` of the block: its outside (84A7C from section i's
/// RMB data, flagged 1, +1Dh = i); a shop of kind 11h..14h (but not a
/// guild hall, 2Ah or 6Ch) whose roll seeded by its id's low word is at
/// most the odds, or any of kind 15h/16h, is closed (+15h bit 3, +1Bh
/// FFFFh); else it takes the next number (+1Bh), its inside (84A7C on
/// it) and its record's faction (84E5E).
pub fn building(m: &mut Machine, h: &mut impl TownHooks, block: u32, i: u32) -> Option<u32> {
    m.w32(CURSOR, m.r32((i << 2).wrapping_add(m.r32(RMB)).wrapping_add(0x5C3)));
    let b = section(m, h, block)?;
    m.w16(b + 0x15, 1);
    m.w16(b + 0x1D, i as u16);
    let rec = (i * 0x1A).wrapping_add(m.r32(RMB));
    let kind = m.r8(rec + 0x29B) as u32;
    let closed = match kind {
        0x11..=0x14 => {
            let saved = rand(m);
            srand(m, m.r16(b + 0x1F) as i16 as i32 as u32);
            let roll = rand(m);
            srand(m, saved);
            let g = m.r16((i * 0x1A).wrapping_add(m.r32(RMB)) + 0x295);
            g != 0x2A && g != 0x6C && (roll as i32 % 100) <= m.r32(ODDS) as i32
        }
        0x15 | 0x16 => true,
        _ => false,
    };
    if closed {
        m.w8(b + 0x15, m.r8(b + 0x15) | 8);
        m.w16(b + 0x1B, 0xFFFF);
        return Some(b);
    }
    let n = m.r32(NUMBER);
    m.w32(NUMBER, n.wrapping_add(1));
    m.w16(b + 0x1B, n as u16);
    section(m, h, b)?;
    faction(m, b);
    Some(b)
}

/// 84A7C: the RMB section at the cursor as a child of `parent` (kind 2Bh,
/// the section's place and heading, the next id - also left at [1A9438]):
/// its records copied in after a 11h-byte head (+5/+9/+0Dh the models',
/// flats' and section-3 records' addresses); each model turned and moved
/// to the place (a model id above 10 with a height above 0 gets its 3D
/// object, 8523E, and is set on the ground by its size, CE808), the flats
/// and section-3 records turned and moved (texture 199's flats are editor
/// markers, 849E4; others hidden by building kind lose their texture);
/// then the people (848CA) and doors (847BC) made, and the cursor moved
/// past them. A section with nothing in its first three parts makes
/// nothing (0) and leaves the cursor.
pub fn section(m: &mut Machine, h: &mut impl TownHooks, parent: u32) -> Option<u32> {
    let c = m.r32(CURSOR);
    let size = 0x11 + m.r8(c) as u32 * 0x42 + m.r8(c + 1) as u32 * 0x11 + ((m.r8(c + 2) as u32) << 4);
    if size == 0x11 {
        return Some(0);
    }
    let o = create_child(m, parent, 0, size)?;
    m.w8(o, 0x2B);
    m.w32(o + 7, m.r32(SEC_X));
    m.w32(o + 0xF, m.r32(SEC_Z));
    m.w32(o + 0xB, m.r32(SEC_Y));
    m.w16(o + 3, m.r16(SEC_ANGLE));
    m.w16(o + 0x13, 0x8000);
    let id = next_id(m, 0x25);
    m.w32(o + 0x1F, id);
    m.w32(LAST_ID, m.r32(o + 0x1F));
    let d = o + 0x47;
    memcpy_at(m, d, m.r32(CURSOR), size, OBJLIB_C, 0x323, 4);
    m.w32(d + 5, d + 0x11);
    let mut model = m.r32(d + 5);
    m.w32(d + 9, model.wrapping_add(m.r8(d) as u32 * 0x42));
    let mut flat = m.r32(d + 9);
    m.w32(d + 0xD, flat.wrapping_add(m.r8(d + 1) as u32 * 0x11));
    let mut s3 = m.r32(d + 0xD);
    let mut i = 0i32;
    while m.r8(d) as i32 > i {
        rotate(m, model + 0x24, model + 0x2C, m.r32(SEC_ANGLE));
        add(m, model + 0x24, m.r32(SEC_X));
        add(m, model + 0x2C, m.r32(SEC_Z));
        m.w32(model + 4, 0);
        if (m.r32(model + 0x28) as i32) > 0 && m.r16(model) > 10 {
            let climate = (m.r8(CLIMATE_LOW) as u32).wrapping_add((m.r8(CLIMATE) as u32) << 2);
            let obj = bank::ship_model(m, &mut Models(h), m.r16(model) as u32, m.r8(model + 2) as u32, climate);
            m.w32(model + 4, obj);
            let height = m.r32(model + 0x28).wrapping_neg();
            let size = h.call(m, 0xC_E808, &[m.r32(model + 4)]);
            m.w32(model + 0x28, height.wrapping_sub(((size as i32) >> 8) as u32));
        }
        add(m, model + 0x28, m.r32(SEC_Y));
        add(m, model + 0x34, m.r32(SEC_ANGLE));
        model = model.wrapping_add(0x42);
        i += 1;
    }
    let mut i = 0i32;
    while m.r8(d + 1) as i32 > i {
        rotate(m, flat, flat + 8, m.r32(SEC_ANGLE));
        add(m, flat, m.r32(SEC_X));
        add(m, flat + 8, m.r32(SEC_Z));
        add(m, flat + 4, m.r32(SEC_Y));
        let t = m.r16(flat + 0xC) as u32;
        if t >> 7 == 199 {
            marker(m, parent, flat)?;
        } else if hidden(m, t) {
            m.w16(flat + 0xC, 0);
        }
        flat = flat.wrapping_add(0x11);
        i += 1;
    }
    let mut i = 0i32;
    while m.r8(d + 2) as i32 > i {
        rotate(m, s3, s3 + 8, m.r32(SEC_ANGLE));
        add(m, s3, m.r32(SEC_X));
        add(m, s3 + 8, m.r32(SEC_Z));
        add(m, s3 + 4, m.r32(SEC_Y));
        s3 = s3.wrapping_add(0x10);
        i += 1;
    }
    let people = m.r32(CURSOR).wrapping_add(size);
    let doors = people.wrapping_add(m.r8(m.r32(CURSOR) + 3) as u32 * 0x11);
    people_of(m, parent, people)?;
    doors_of(m, h, parent, doors)?;
    m.w32(CURSOR, doors.wrapping_add(m.r8(m.r32(CURSOR) + 4) as u32 * 0x13));
    Some(o)
}

/// 849E4: an editor marker flat (texture 199) whose frame's low 5 bits
/// are 0Ah, 0Bh, 0Fh, 10h, 12h or 13h made (844FB) at the flat's place.
pub fn marker(m: &mut Machine, parent: u32, flat: u32) -> Option<()> {
    let k = ((m.r16(flat + 0xC) & 0x1F) as u32).wrapping_sub(2);
    if !matches!(k, 8 | 9 | 0xD | 0xE | 0x10 | 0x11) {
        return Some(());
    }
    let o = marker_object(m, parent, m.r16(flat + 0xC) as u32)?;
    m.w32(o + 7, m.r32(flat));
    m.w32(o + 0xF, m.r32(flat + 8));
    m.w32(o + 0xB, m.r32(flat + 4));
    Some(())
}

/// 848CA: the section's people (11h-byte records at `rec`, the count at
/// the cursor's +3), each made (845F1) where its record, turned and
/// moved, puts it; record flags 4, 8 and 20h set its +49h bits 8, 20h
/// and 10h.
pub fn people_of(m: &mut Machine, parent: u32, rec: u32) -> Option<()> {
    let mut rec = rec;
    let mut i = 0i32;
    while m.r8(m.r32(CURSOR) + 3) as i32 > i {
        let o = flat_object(m, parent, m.r16(rec + 0xC) as i16 as u32, m.r16(rec + 0xE) as i16 as u32, true)?;
        rotate(m, rec, rec + 8, m.r32(SEC_ANGLE));
        add(m, rec, m.r32(SEC_X));
        m.w32(o + 7, m.r32(rec));
        add(m, rec + 8, m.r32(SEC_Z));
        m.w32(o + 0xF, m.r32(rec + 8));
        add(m, rec + 4, m.r32(SEC_Y));
        m.w32(o + 0xB, m.r32(rec + 4));
        let f = m.r8(rec + 0x10);
        for (bit, set) in [(4, 8), (8, 0x20), (0x20, 0x10)] {
            if f & bit != 0 {
                m.w8(o + 0x49, m.r8(o + 0x49) | set);
            }
        }
        rec = rec.wrapping_add(0x11);
        i += 1;
    }
    Some(())
}

/// 847BC: the section's doors (13h-byte records at `rec`, the count at
/// the cursor's +4), each made (843E0, kind 20h) with its orientation
/// (C7F07 at the door's +53h, the record's heading plus the section's, a
/// signed remainder by 800h), +17h the record's +11h byte, and placed
/// where its record, turned and moved, puts it.
pub fn doors_of(m: &mut Machine, h: &mut impl TownHooks, parent: u32, rec: u32) -> Option<()> {
    let mut rec = rec;
    let mut i = 0i32;
    while m.r8(m.r32(CURSOR) + 4) as i32 > i {
        let o = door(m, parent, m.r16(rec + 0xE) as i16 as u32, m.r8(rec + 0x10) as u32, true)?;
        let a = (m.r16(rec + 0xC) as i16 as i32).wrapping_add(m.r32(SEC_ANGLE) as i32).wrapping_rem(0x800);
        h.call(m, 0xC_7F07, &[0, a as u32, 0, o + 0x53]);
        m.w16(o + 0x17, m.r8(rec + 0x11) as u16);
        rotate(m, rec, rec + 8, m.r32(SEC_ANGLE));
        add(m, rec, m.r32(SEC_X));
        m.w32(o + 7, m.r32(rec));
        add(m, rec + 8, m.r32(SEC_Z));
        m.w32(o + 0xF, m.r32(rec + 8));
        add(m, rec + 4, m.r32(SEC_Y));
        m.w32(o + 0xB, m.r32(rec + 4));
        rec = rec.wrapping_add(0x13);
        i += 1;
    }
    Some(())
}

/// 845F1: a flat of texture word `t` (frame `f`) as a child of `parent`.
/// A person (`person`): kind 8, 3 bytes, +1Bh the texture (0 where its
/// building kind hides it), +47h the faction `f` or, with none, the
/// region's (187D30). Else texture 199 makes a marker (844FB), 210 a
/// light (84480, +1Bh the frame's high byte, +17h its low), any other a
/// plain flat (kind 21h; hidden likewise).
pub fn flat_object(m: &mut Machine, parent: u32, t: u32, f: u32, person: bool) -> Option<u32> {
    let t = t as u16 as i16 as i32 as u32;
    if person {
        let o = create_child(m, parent, 0, 3)?;
        m.w8(o, 8);
        let id = next_id(m, 0x25);
        m.w32(o + 0x1F, id);
        m.w16(o + 0x1B, t as u16);
        m.w16(o + 0x13, 8000);
        if hidden(m, t) {
            m.w16(o + 0x1B, 0);
        }
        let f = if f as u16 == 0 { m.r16(FACTION_A + 2 * m.r8(REGION) as u32) } else { f as u16 };
        m.w16(o + 0x47, f);
        return Some(o);
    }
    match (t as i16 as i32 >> 7) as u32 {
        0xC7 => return marker_object(m, parent, t),
        0xD2 => return light(m, parent, ((f as i16 as i32) >> 8) as u32, f & 0xFF),
        _ => {}
    }
    let o = create_child(m, parent, 0, 0)?;
    m.w8(o, 0x21);
    m.w16(o + 0x13, 8000);
    m.w16(o + 0x1B, t as u16);
    let id = next_id(m, 0x25);
    m.w32(o + 0x1F, id);
    if hidden(m, t) {
        m.w16(o + 0x1B, 0);
    }
    Some(o)
}

/// 844FB: an editor marker (kind 22h; 293h bytes for frames 0Fh/10h,
/// else none), +1Bh the texture word, +15h 1; frames 0Bh and 12h take
/// their id from the location's +27h counter, the rest from +25h.
pub fn marker_object(m: &mut Machine, parent: u32, t: u32) -> Option<u32> {
    let k = (t & 0x1F).wrapping_sub(2);
    let o = create_child(m, parent, 0, if k == 0xD || k == 0xE { 0x293 } else { 0 })?;
    m.w16(o + 0x13, 0);
    m.w8(o, 0x22);
    m.w16(o + 0x1D, 0);
    m.w16(o + 0x13, 0);
    m.w16(o + 0x1B, t as u16);
    let id = next_id(m, if k == 9 || k == 0x10 { 0x27 } else { 0x25 });
    m.w32(o + 0x1F, id);
    m.w16(o + 0x15, 1);
    Some(o)
}

/// 84480: a light (kind 7), +1Bh `a`, +17h `b`.
pub fn light(m: &mut Machine, parent: u32, a: u32, b: u32) -> Option<u32> {
    let o = create_child(m, parent, 0, 0)?;
    m.w8(o, 7);
    m.w16(o + 0x1B, a as u16);
    m.w16(o + 0x17, b as u16);
    m.w16(o + 0x13, 8000);
    let id = next_id(m, 0x25);
    m.w32(o + 0x1F, id);
    Some(o)
}

/// 843E0: a door (kind 20h, or 6 without `door`; 3Eh bytes), +1Dh `a`,
/// +1Bh `b`.
pub fn door(m: &mut Machine, parent: u32, a: u32, b: u32, door: bool) -> Option<u32> {
    let o = create_child(m, parent, 0, 0x3E)?;
    m.w8(o, if door { 0x20 } else { 6 });
    m.w16(o + 0x17, 0);
    m.w16(o + 0x1D, a as u16);
    m.w16(o + 0x1B, b as u16);
    m.w16(o + 0x13, 8000);
    let id = next_id(m, 0x25);
    m.w32(o + 0x1F, id);
    Some(o)
}

/// 84E5E: building `b`'s location record (by its number): a palace (kind
/// 10h) takes faction 354h in a harbour town ([1968BB] bit 4) else F2h,
/// and its people of the region's faction (187D30, compared sign-extended
/// to their unsigned word: a negative one never matches) the region's
/// other (187CB4), 354h to F2h away from a harbour; another record with
/// no faction takes the region's.
pub fn faction(m: &mut Machine, b: u32) {
    let rec = m.r32(m.r32(LOCATION) + 0x2B).wrapping_add(m.r16(b + 0x1B) as u32 * 0x1A);
    let region = m.r8(REGION) as u32 * 2;
    if m.r8(rec + 0x18) != 0x10 {
        if m.r16(rec + 0x12) == 0 {
            m.w16(rec + 0x12, m.r16(FACTION_A + region));
        }
        return;
    }
    m.w16(rec + 0x12, if m.r8(HARBOUR) & 0x10 != 0 { 0x354 } else { 0xF2 });
    let mut p = m.r32(b + 0x3F);
    while p != 0 {
        if m.r8(p) == 8 {
            let w = p + 0x47;
            if m.r16(w) as u32 == m.r16(FACTION_A + region) as i16 as i32 as u32 {
                m.w16(w, m.r16(FACTION_B + region));
            }
            if m.r16(w) == 0x354 && m.r8(HARBOUR) & 0x10 == 0 {
                m.w16(w, 0xF2);
            }
        }
        p = m.r32(p + 0x37);
    }
}

/// 1E928: the block's own models and flats as a child of the block (kind
/// 38h; +1Bh/+17h their counts, the world's id), each moved to the
/// block's corner and set on the ground; a flat with a faction makes a
/// person (845F1) and loses its texture; textures 1F6h..1F8h and 1FEh
/// take the climate's set [1A94D0]; a light (210) its picture's level
/// (135DE4, waited for; at most FFh) at +10h. Then the RMB's 1ADh block
/// bytes go into the block object.
pub fn misc(m: &mut Machine, h: &mut impl TownHooks, block: u32) -> Option<()> {
    let rmb = m.r32(RMB);
    let size = (m.r8(rmb + 1) as u32 * 0x42).wrapping_add(m.r8(rmb + 2) as u32 * 0x11);
    let o = create_child(m, block, 0, size)?;
    m.w8(o, 0x38);
    m.w16(o + 0x1B, m.r8(m.r32(RMB) + 1) as u16);
    m.w16(o + 0x17, m.r8(m.r32(RMB) + 2) as u16);
    m.w32(o + 0x1F, m.r32(m.r32(WORLD) + 0x1F));
    let mut model = o + 0x47;
    let mut flat = model.wrapping_add(m.r8(m.r32(RMB) + 1) as u32 * 0x42);
    let rmb = m.r32(RMB);
    memcpy_at(m, model, m.r32(rmb + 0x6C3), m.r8(rmb + 1) as u32 * 0x42, MAPLOADS_C, 0x235, 4);
    let rmb = m.r32(RMB);
    memcpy_at(m, flat, m.r32(rmb + 0x6C7), m.r8(rmb + 2) as u32 * 0x11, MAPLOADS_C, 0x236, 4);
    let mut i = 0i32;
    while m.r8(m.r32(RMB) + 1) as i32 > i {
        m.w32(model + 4, 0);
        add(m, model + 0x24, m.r32(BLOCK_X));
        add(m, model + 0x2C, m.r32(BLOCK_Z));
        let y = h.call(m, 0x14_B45B, &[m.r32(model + 0x24), m.r32(model + 0x2C)]);
        add(m, model + 0x28, y);
        model = model.wrapping_add(0x42);
        i += 1;
    }
    let mut i = 0i32;
    while m.r8(m.r32(RMB) + 2) as i32 > i {
        add(m, flat, m.r32(BLOCK_X));
        add(m, flat + 8, m.r32(BLOCK_Z));
        let y = h.call(m, 0x14_B45B, &[m.r32(flat), m.r32(flat + 8)]);
        add(m, flat + 4, y);
        if m.r16(flat + 0xE) != 0 {
            let p = flat_object(m, block, m.r16(flat + 0xC) as i16 as u32, m.r16(flat + 0xE) as i16 as u32, true)?;
            m.w32(p + 7, m.r32(flat));
            m.w32(p + 0xB, m.r32(flat + 4));
            m.w32(p + 0xF, m.r32(flat + 8));
            m.w16(flat + 0xC, 0);
        } else {
            let t = m.r16(flat + 0xC) as u32;
            let c = t >> 7;
            if c >= 0x1F6 {
                if c <= 0x1F8 || c == 0x1FE {
                    m.w16(flat + 0xC, ((m.r16(TEXTURE_SET) as u32) << 7).wrapping_add(t & 0x3F) as u16);
                }
            } else if c == 0xD2 {
                let rec = loop {
                    let t = m.r16(flat + 0xC) as u32;
                    let r = h.call(m, 0x13_5DE4, &[t >> 7, t & 0x31]);
                    if r != 0 {
                        break r;
                    }
                    h.call(m, 0x13_5E39, &[]);
                };
                let v = m.r16(rec + 6);
                m.w8(flat + 0x10, if v >= 0xFF { 0xFF } else { v as u8 });
            }
        }
        flat = flat.wrapping_add(0x11);
        i += 1;
    }
    let rmb = m.r32(RMB);
    memcpy_at(m, block + 0x47, rmb + 0x18CB, 0x1AD, MAPLOADS_C, 0x25F, 4);
    Some(())
}
