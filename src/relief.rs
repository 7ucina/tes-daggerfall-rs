//! The terrain mode (`--terrain`; a change to the game, off by default -
//! not the original's): regions given ground shaped to their lore, the
//! ground the player walks on, not a picture of it.
//!
//! The original grows each world cell's 128 x 128 height map from five by
//! five seeds with its own diamond-square noise (xnworld.rs C355D) and
//! keeps a byte a tile corner, its height one of the 128 levels at C29B8
//! (0..7760 units: some 190 m). Mountains need more than that, and more
//! steps than 128, so in the terrain mode a shaped region's ground rises
//! over the original's by `rise` (world units, a pure function of the
//! place; per loaded cell kept in `tile`): collision (collide.rs), the
//! triangle split (C3FCB), the original's ground pass (terrain.rs), the
//! modern renderer's ground and the long view read the byte's level plus
//! it. The bytes stay the original's, so the tile kinds, textures and
//! trees that come from them by band are its own; and the rise is nothing
//! at the shore (easing in over a cell and a half), so the land meets the
//! original's beaches and sea floor without a step.
//!
//! Every region the map has land for has a shape (`profile`, by
//! POLITIC.PAK's map), by its lore: the Wrothgarian Mountains and the
//! Orsinium area ranges up to a kilometre high (broad massifs, ridged
//! crests running roughly east-west as the map draws the range), the
//! Dragontail Mountains and the lands under them lower and sharper ones,
//! High Rock's north high hills, its heartland and the Ilessan Hills
//! rolling ones, its west and Hammerfell's rock bluffs (stepped), the moors
//! gentle swells, the deserts dunes. Where regions meet their shapes blend
//! by nearness, half and half on the border; the hills have knolls on them
//! a few hundred metres across. About every location the rise is level
//! (its rectangle, easing out over 200 m for a one-block place to 500 m
//! for a town, at the rise at its middle), so towns and dungeon entrances
//! sit on ground as level as the original's.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// World cells across and down; the map's z origin (z flipped from it).
const WIDTH: usize = 1000;
const HEIGHT: usize = 500;
pub const ORIGIN_Z: f64 = (HEIGHT as f64) * 32768.0;
/// How far from a location the rise is levelled toward its own, at most
/// (a town of 4 blocks or more; a smaller place less: `reach`).
const NEAR: f64 = 20_000.0;

/// How far from a location of `blocks` blocks a side (its larger) the rise
/// eases to its own: 200 m for one block, 500 m from four.
fn reach(blocks: f64) -> f64 {
    (8_000.0 + 4_000.0 * (blocks - 1.0)).clamp(8_000.0, NEAR)
}
/// How far in from a region's border its rise eases in.
const EDGE: f64 = 49_152.0;

/// A region's shape: its greatest rise (world units; 40 a metre), the
/// form, its features' size (world units across) and their stretch (east-
/// west over north-south).
#[derive(Clone, Copy)]
struct Profile {
    rise: f64,
    form: Form,
    size: f64,
    stretch: f64,
}

#[derive(Clone, Copy)]
enum Form {
    /// Broad massifs with ridged crests on them.
    Ranges,
    /// Smooth rolling hills.
    Hills,
    /// Rolling hills cut into steps (escarpments).
    Bluffs,
    /// Long ridged dunes.
    Dunes,
}

/// The regions' shapes (by number: POLITIC.PAK's value less 80h; the
/// regions the map has land for), by their lore: High Rock's mountains in
/// the north-east, its heartland rolling, its west and the bay's shores
/// cut into bluffs, the moors gentle; Hammerfell's Dragontails and the
/// lands under them rugged, its south and west desert (the Alik'r's dunes)
/// and broken rock.
fn profile(region: u8) -> Option<Profile> {
    let p = |rise, form, size, stretch| Some(Profile { rise, form, size, stretch });
    use Form::*;
    match region {
        // the Wrothgarian Mountains, the Orsinium area in them
        16 => p(40_000.0, Ranges, 330_000.0, 1.65),
        26 => p(30_000.0, Ranges, 300_000.0, 1.4),
        // the Dragontail Mountains, Ephesus and Kozanset under them
        1 => p(32_000.0, Ranges, 220_000.0, 1.2),
        53 => p(18_000.0, Ranges, 200_000.0, 1.1),
        49 => p(15_000.0, Ranges, 180_000.0, 1.0),
        // Tigonus, by the Dragontails
        48 => p(14_000.0, Hills, 200_000.0, 1.2),
        // High Rock's north, under the Wrothgarians: high hills
        40 => p(14_000.0, Hills, 180_000.0, 1.3), // Ykalon
        39 => p(13_000.0, Hills, 170_000.0, 1.2), // Urvaius
        38 => p(12_000.0, Hills, 160_000.0, 1.1), // Phrygias
        37 => p(11_200.0, Hills, 160_000.0, 1.0), // Kambria
        // the Ilessan Hills
        60 => p(11_200.0, Hills, 140_000.0, 1.0),
        // the heartland: rolling hills
        42 => p(9_600.0, Hills, 150_000.0, 1.0), // Shalgora
        17 => p(8_000.0, Hills, 140_000.0, 1.0), // Daggerfall
        36 => p(8_000.0, Hills, 140_000.0, 1.0), // Bhoriane
        23 => p(7_200.0, Hills, 150_000.0, 1.0), // Wayrest
        34 => p(7_200.0, Hills, 130_000.0, 1.0), // Alcaire
        57 => p(7_200.0, Hills, 130_000.0, 1.0), // Gavaudon
        5 => p(6_400.0, Hills, 140_000.0, 1.0),  // Dwynnen
        33 => p(6_400.0, Hills, 130_000.0, 1.0), // Menevia
        35 => p(6_400.0, Hills, 130_000.0, 1.0), // Koegria
        21 => p(5_600.0, Hills, 130_000.0, 1.0), // Anticlere
        41 => p(5_600.0, Hills, 130_000.0, 1.0), // Daenia
        58 => p(5_600.0, Hills, 130_000.0, 1.0), // Tulune
        4 => p(4_800.0, Hills, 110_000.0, 1.0),  // Yeorth Burrowland
        // the islands
        9 => p(4_800.0, Hills, 100_000.0, 1.0), // the Isle of Balfiera
        19 => p(3_200.0, Hills, 90_000.0, 1.0), // Betony
        // the west and the shores: bluffs
        18 => p(8_000.0, Bluffs, 150_000.0, 1.0), // Glenpoint
        22 => p(8_000.0, Bluffs, 140_000.0, 1.0), // Lainlyn
        // the moors
        32 => p(4_000.0, Hills, 120_000.0, 1.0), // Northmoor
        59 => p(4_000.0, Hills, 120_000.0, 1.0), // the Glenumbra Moors
        // Hammerfell's broken rock
        52 => p(9_600.0, Bluffs, 160_000.0, 1.0), // Mournoth
        44 => p(8_000.0, Bluffs, 150_000.0, 1.0), // Kairou
        56 => p(8_000.0, Bluffs, 140_000.0, 1.0), // Bergama
        51 => p(6_400.0, Bluffs, 180_000.0, 1.0), // Totambu
        // Hammerfell's hills and coasts
        47 => p(6_400.0, Hills, 150_000.0, 1.0), // Ayasofya
        55 => p(6_400.0, Hills, 140_000.0, 1.0), // Antiphyllos
        20 => p(4_800.0, Hills, 130_000.0, 1.0), // Sentinel
        43 => p(4_800.0, Hills, 130_000.0, 1.0), // Abibon-Gora
        45 => p(4_800.0, Hills, 120_000.0, 1.0), // Pothago
        61 => p(3_200.0, Hills, 100_000.0, 1.0), // Cybiades
        // the deserts' dunes
        0 => p(1_400.0, Dunes, 18_000.0, 1.0),  // the Alik'r Desert
        11 => p(1_400.0, Dunes, 20_000.0, 1.0), // Dak'fron
        46 => p(1_300.0, Dunes, 18_000.0, 1.0), // Myrkwasa
        50 => p(1_200.0, Dunes, 16_000.0, 1.0), // Satakalaam
        54 => p(1_200.0, Dunes, 16_000.0, 1.0), // Santaki
        _ => None,
    }
}

/// The region map, read once.
static REGIONS: OnceLock<Option<Vec<u8>>> = OnceLock::new();
/// Every region's locations (x0, zz0, x1, zz1 in world units, zz the
/// flipped z), from MAPS.BSA's location tables (MAPTABLE.nnn), read once:
/// per world cell those within reach of it (the fifth: that reach).
type Near = HashMap<(i64, i64), Vec<[f64; 5]>>;
static LOCATIONS: OnceLock<Near> = OnceLock::new();
/// The loaded cells' tile-corner rises (by cell id).
type Tiles = HashMap<u32, Arc<Vec<f32>>>;
static TILES: Mutex<Option<Tiles>> = Mutex::new(None);

fn regions() -> Option<&'static Vec<u8>> {
    REGIONS
        .get_or_init(|| {
            let p = std::fs::read(crate::exe::Image::path().parent()?.join("ARENA2").join("POLITIC.PAK")).ok()?;
            let mut region = vec![0u8; WIDTH * HEIGHT];
            for r in 0..HEIGHT {
                let mut at = u32::from_le_bytes(p.get(4 * r..4 * r + 4)?.try_into().ok()?) as usize;
                let mut c = 0;
                while c < WIDTH {
                    let (n, v) = (u16::from_le_bytes(p.get(at..at + 2)?.try_into().ok()?) as usize, *p.get(at + 2)?);
                    at += 3;
                    if n == 0 {
                        break;
                    }
                    for k in c..(c + n).min(WIDTH) {
                        region[r * WIDTH + k] = v;
                    }
                    c += n;
                }
            }
            Some(region)
        })
        .as_ref()
}

/// The region of world cell (col, row): POLITIC.PAK's value less 80h
/// (none for the sea and off the map).
pub fn region(col: i64, row: i64) -> Option<u8> {
    let m = regions()?;
    if col < 0 || row < 0 || col as usize >= WIDTH || row as usize >= HEIGHT {
        return None;
    }
    m[row as usize * WIDTH + col as usize].checked_sub(0x80)
}

fn locations() -> &'static Near {
    LOCATIONS.get_or_init(|| {
        let mut near = Near::new();
        let Some(d) = std::fs::read(crate::exe::Image::path().parent().map(|p| p.join("ARENA2").join("MAPS.BSA")).unwrap_or_default()).ok() else {
            return near;
        };
        // a type 100h archive: 12h-byte directory records (a 0Eh-byte name,
        // a dword size) at its end, the records from offset 4 in order
        let r16 = |a: usize| d.get(a..a + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize);
        let r32 = |a: usize| d.get(a..a + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()));
        let count = r16(0);
        let dir = d.len().saturating_sub(count * 0x12);
        let mut at = 4;
        for k in 0..count {
            let e = dir + k * 0x12;
            let size = r32(e + 0x0E) as usize;
            let name = d.get(e..e + 0x0E).unwrap_or_default();
            if name.starts_with(b"MAPTABLE.") {
                // 11h bytes a location: x at +4 (low 25 bits), z at +8
                // (low 24), its width and height (1000h units) in z's top
                for rec in (at..at + size).step_by(0x11).take_while(|&r| r + 0x11 <= at + size) {
                    let x = (r32(rec + 4) & 0x1FF_FFFF) as f64;
                    let w = r32(rec + 8);
                    let z = (w & 0xFF_FFFF) as f64;
                    let (dx, dz) = (((w >> 24) & 0xF) as f64 * 4096.0, (w >> 28) as f64 * 4096.0);
                    let near_by = reach((dx.max(dz) / 4096.0).max(1.0));
                    let q = [x, ORIGIN_Z - z - dz, x + dx, ORIGIN_Z - z, near_by];
                    let cell = |v: f64| (v / 32768.0).floor() as i64;
                    for r in cell(q[1] - near_by)..=cell(q[3] + near_by) {
                        for c in cell(q[0] - near_by)..=cell(q[2] + near_by) {
                            near.entry((c, r)).or_default().push(q);
                        }
                    }
                }
            }
            at += size;
        }
        near
    })
}

/// The terrain mode's rise over the original's ground (world units up) at
/// world x and flipped z, where a shaped region is; none elsewhere.
pub fn rise(x: f64, zz: f64) -> Option<f64> {
    let (col, row) = ((x / 32768.0).floor() as i64, (zz / 32768.0).floor() as i64);
    profile(region(col, row)?)?;
    // level about the locations (within 500 m of one; where two are near,
    // their rises blended by nearness, so the ground runs on between them
    // without a step)
    let mut flat: f64 = 1.0;
    let (mut sum, mut weight) = (0.0, 0.0);
    for q in locations().get(&(col, row)).into_iter().flatten() {
        let dx = (q[0] - x).max(x - q[2]).max(0.0);
        let dz = (q[1] - zz).max(zz - q[3]).max(0.0);
        if dx >= q[4] || dz >= q[4] {
            continue;
        }
        let t = smooth((dx * dx + dz * dz).sqrt() / q[4]);
        if t < 1.0 {
            flat = flat.min(t);
            let w = (1.0 - t) * (1.0 - t);
            sum += w * raised((q[0] + q[2]) / 2.0, (q[1] + q[3]) / 2.0);
            weight += w;
        }
    }
    let here = raised(x, zz);
    Some(if weight > 0.0 { here * flat + sum / weight * (1.0 - flat) } else { here })
}

/// The rise at world x and flipped z before any location is levelled: the
/// shapes of the regions about the point blended by their nearness (each
/// weighs by its nearest cell's distance, fully from inside it to nothing
/// `EDGE` off, so two regions meet half and half on their border), eased
/// in from the sea (nothing on the shore: the distance to the nearest cell
/// with no shape; the map's edge is not a shore).
fn raised(x: f64, zz: f64) -> f64 {
    let (col, row) = ((x / 32768.0).floor() as i64, (zz / 32768.0).floor() as i64);
    let mut sea = EDGE;
    let mut near: Vec<(u8, f64)> = Vec::new();
    for r in row - 2..=row + 2 {
        for c in col - 2..=col + 2 {
            if c < 0 || r < 0 || c >= WIDTH as i64 || r >= HEIGHT as i64 {
                continue;
            }
            let dx = (c as f64 * 32768.0 - x).max(x - (c + 1) as f64 * 32768.0).max(0.0);
            let dz = (r as f64 * 32768.0 - zz).max(zz - (r + 1) as f64 * 32768.0).max(0.0);
            let d = (dx * dx + dz * dz).sqrt();
            match region(c, r).filter(|&g| profile(g).is_some()) {
                None => sea = sea.min(d),
                Some(g) => match near.iter_mut().find(|n| n.0 == g) {
                    Some(n) => n.1 = n.1.min(d),
                    None => near.push((g, d)),
                },
            }
        }
    }
    let coast = smooth(sea / EDGE);
    if coast <= 0.0 {
        return 0.0;
    }
    let (mut sum, mut weight) = (0.0, 0.0);
    for (g, d) in near {
        let w = smooth(1.0 - d / EDGE);
        if w > 0.0 {
            let p = profile(g).unwrap();
            sum += w * p.rise * shape(p, g, x, zz);
            weight += w;
        }
    }
    if weight > 0.0 {
        coast * sum / weight
    } else {
        0.0
    }
}

/// A profile's shape in 0..1 (each region's noise its own, by its number).
fn shape(p: Profile, region: u8, x: f64, zz: f64) -> f64 {
    let (u, v) = (x / p.size + region as f64 * 13.7, zz / (p.size / p.stretch) - region as f64 * 7.3);
    match p.form {
        Form::Ranges => {
            let massif = smooth(0.5 + 0.9 * (noise(u * 0.66 + 3.7, v * 0.57 - 1.3) + 0.5 * noise(u * 1.43, v * 1.25)));
            massif * (0.3 + 0.7 * ridged(u, v).powf(2.2))
        }
        Form::Hills => {
            // the rolling hills, and knolls on them some 400 m across (the
            // ground near the player rising and falling, not only far off)
            let hills = 0.5 + 0.55 * (noise(u, v) + 0.5 * noise(u * 2.1 + 5.2, v * 2.1) + 0.25 * noise(u * 4.3, v * 4.3 - 2.9));
            let knolls = 0.22 * noise(x / 16_000.0 + region as f64 * 3.1, zz / 16_000.0 - 4.4);
            smooth(hills + knolls)
        }
        Form::Bluffs => {
            // terraced: each step's riser steep, its tread nearly level
            let h = smooth(0.5 + 0.55 * (noise(u, v) + 0.5 * noise(u * 2.1 + 5.2, v * 2.1))) * 4.0;
            let (k, f) = (h.floor(), h.fract());
            (k + smooth((f - 0.6) / 0.4)) / 4.0
        }
        Form::Dunes => {
            // crests across the wind (from the west-south-west), wandering
            let w = u * 0.92 + v * 0.38 + 0.35 * noise(u * 0.21, v * 0.21);
            let crest = 1.0 - (w.fract() * 2.0 - 1.0).abs();
            crest.powf(1.6) * smooth(0.5 + 0.8 * noise(u * 0.13 + 7.1, v * 0.13))
        }
    }
}

/// The rise at world tile corner (tx, flipped tz) in the terrain mode,
/// from its cell's kept rises (made on the first ask); none outside the
/// shaped regions.
pub fn tile(tx: i64, tz: i64) -> Option<f32> {
    if tx < 0 || tz < 0 {
        return None;
    }
    Some(cell_rises(tx >> 7, tz >> 7)?[((tz & 0x7F) * 128 + (tx & 0x7F)) as usize])
}

/// Make (on a thread of their own) the kept rises of the shaped cells
/// about world cell (col, row) - two each way - not yet kept, so a cell
/// the camera comes to has its rises ready (the same rises: they are a
/// function of the place). One such thread at a time.
pub fn prefetch(col: i64, row: i64) {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if BUSY.swap(true, std::sync::atomic::Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(move || {
        for r in row - 2..=row + 2 {
            for c in col - 2..=col + 2 {
                cell_rises(c, r);
            }
        }
        BUSY.store(false, std::sync::atomic::Ordering::Release);
    });
}

/// World cell (col, row)'s 128 x 128 tile-corner rises, kept.
fn cell_rises(col: i64, row: i64) -> Option<Arc<Vec<f32>>> {
    profile(region(col, row)?)?;
    let cell = (row * WIDTH as i64 + col) as u32;
    let kept = TILES.lock().ok()?.get_or_insert_with(HashMap::new).get(&cell).cloned();
    if let Some(l) = kept {
        return Some(l);
    }
    // (sampled every 4 tiles - 35 x 35, a ring of the next cells' too -
    // and a Catmull-Rom curve between: the ground walked on, smooth through
    // the samples, a little off `rise` only at the ranges' sharpest crests)
    let (x0, z0) = (col * 128, row * 128);
    let samples: Vec<f64> = (0..35 * 35)
        .map(|i| rise(((x0 + 4 * (i % 35) - 4) * 256) as f64, ((z0 + 4 * (i / 35) - 4) * 256) as f64).unwrap_or(0.0))
        .collect();
    let curve = |p: [f64; 4], t: f64| {
        let (a, b, c, d) = (p[0], p[1], p[2], p[3]);
        b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
    };
    let l: Vec<f32> = (0..128 * 128)
        .map(|i| {
            let (x, z) = (i % 128, i / 128);
            let (j, k, fx, fz) = (x / 4 + 1, z / 4 + 1, (x % 4) as f64 / 4.0, (z % 4) as f64 / 4.0);
            let row = |r: usize| curve([0, 1, 2, 3].map(|q| samples[r * 35 + j + q - 1]), fx);
            curve([0, 1, 2, 3].map(|q| row(k + q - 1)), fz) as f32
        })
        .collect();
    let l = Arc::new(l);
    let mut t = TILES.lock().ok()?;
    let t = t.get_or_insert_with(HashMap::new);
    if t.len() > 96 {
        // (the cells far from this one let go)
        t.retain(|&k, _| ((k % WIDTH as u32) as i64 - col).abs() <= 4 && ((k / WIDTH as u32) as i64 - row).abs() <= 4);
    }
    t.insert(cell, l.clone());
    Some(l)
}

/// The terrain mode's levels for the whole height map ([C28BC]'s 10000h
/// entries, by tile (z & FFh) << 8 | x & FFh): each byte's level, plus the
/// rise where a loaded cell (the slots, C2893) is shaped; none when the
/// mode is off.
pub fn map_levels(m: &crate::machine::Machine) -> Option<Vec<f32>> {
    if !m.terrain {
        return None;
    }
    let heights = m.r32(0xC_28BC);
    let mut out: Vec<f32> = (0..0x1_0000u32).map(|i| m.r32(0xC_29B8 + 4 * (m.r8(heights.wrapping_add(i)) & 0x7F) as u32) as i32 as f32).collect();
    for s in 0..4u32 {
        let cell = m.r32(0xC_2893 + 4 * s);
        if cell == 0xFFFF_FFFF {
            continue;
        }
        let (col, row) = ((cell % WIDTH as u32) as i64, (cell / WIDTH as u32) as i64);
        let Some(l) = cell_rises(col, row) else { continue };
        let (x0, z0) = (((col * 128) & 0x80) as usize, ((row * 128) & 0x80) as usize);
        for z in 0..128 {
            for x in 0..128 {
                let o = &mut out[((z0 + z) << 8) | (x0 + x)];
                *o = (*o + l[z * 128 + x]).round();
            }
        }
    }
    Some(out)
}

/// The terrain mode's level for the height map's entry `i` (its byte's
/// level plus the rise there); none when the mode is off or the cell it is
/// in (found by the slots) is not shaped.
pub fn at_index(m: &crate::machine::Machine, i: u32) -> Option<i32> {
    if !m.terrain {
        return None;
    }
    let (x, z) = ((i & 0xFF) as i64, ((i >> 8) & 0xFF) as i64);
    for s in 0..4u32 {
        let cell = m.r32(0xC_2893 + 4 * s);
        if cell == 0xFFFF_FFFF {
            continue;
        }
        let (tx0, tz0) = ((cell % WIDTH as u32) as i64 * 128, (cell / WIDTH as u32) as i64 * 128);
        if tx0 & 0x80 == x & 0x80 && tz0 & 0x80 == z & 0x80 {
            let r = tile(tx0 + (x & 0x7F), tz0 + (z & 0x7F))?;
            let b = m.r8(m.r32(0xC_28BC).wrapping_add(i)) & 0x7F;
            return Some((m.r32(0xC_29B8 + 4 * b as u32) as i32 as f32 + r).round() as i32);
        }
    }
    None
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Ridged noise in 0..1 (four octaves; crests where the noise crosses 0).
fn ridged(x: f64, z: f64) -> f64 {
    let (mut sum, mut amp, mut norm, mut f) = (0.0, 1.0, 0.0, 1.0);
    let mut weight = 1.0;
    for o in 0..4 {
        let n = 1.0 - noise(x * f + o as f64 * 17.3, z * f - o as f64 * 9.1).abs();
        let n = n * n * weight;
        weight = (n * 1.5).clamp(0.0, 1.0);
        sum += n * amp;
        norm += amp;
        amp *= 0.5;
        f *= 2.07;
    }
    sum / norm
}

/// Gradient noise in about -1..1 (a fixed hash: the same ground for everyone).
fn noise(x: f64, z: f64) -> f64 {
    let (xi, zi) = (x.floor(), z.floor());
    let (fx, fz) = (x - xi, z - zi);
    let grad = |i: f64, j: f64, dx: f64, dz: f64| {
        let mut h = (i as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (j as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
        h ^= h >> 29;
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 32;
        let a = (h & 0xFFFF) as f64 / 65536.0 * std::f64::consts::TAU;
        a.cos() * dx + a.sin() * dz
    };
    let u = fx * fx * fx * (fx * (fx * 6.0 - 15.0) + 10.0);
    let v = fz * fz * fz * (fz * (fz * 6.0 - 15.0) + 10.0);
    let n00 = grad(xi, zi, fx, fz);
    let n10 = grad(xi + 1.0, zi, fx - 1.0, fz);
    let n01 = grad(xi, zi + 1.0, fx, fz - 1.0);
    let n11 = grad(xi + 1.0, zi + 1.0, fx - 1.0, fz - 1.0);
    let a = n00 + (n10 - n00) * u;
    let b = n01 + (n11 - n01) * u;
    (a + (b - a) * v) * 1.6
}
