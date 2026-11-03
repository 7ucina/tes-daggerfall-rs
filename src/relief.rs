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
//! at a region's border (easing in over a cell and a half), so the shaped
//! ground meets the original's without a step.
//!
//! The regions' shapes (`profile`, by POLITIC.PAK's map): the Wrothgarian
//! Mountains and the Orsinium area ranges up to a kilometre high (broad
//! massifs, ridged crests running roughly east-west as the map draws the
//! range), the Dragontail Mountains a little lower and sharper, Tigonus
//! high hills, the foothills and the Ilessan Hills rolling hills, the
//! bluffs and cliffs low hills with steep faces, Glenumbra's moors gentle
//! swells, the Alik'r dunes. About every location the rise is level (its
//! rectangle, easing out over 500 m, at the rise at its middle), so towns
//! and dungeon entrances sit on ground as level as the original's.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// World cells across and down; the map's z origin (z flipped from it).
const WIDTH: usize = 1000;
const HEIGHT: usize = 500;
pub const ORIGIN_Z: f64 = (HEIGHT as f64) * 32768.0;
/// How far from a location the rise is levelled toward its own.
const NEAR: f64 = 20_000.0;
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

/// The regions' shapes (by number: POLITIC.PAK's value less 80h).
fn profile(region: u8) -> Option<Profile> {
    let p = |rise, form, size, stretch| Some(Profile { rise, form, size, stretch });
    match region {
        // the Wrothgarian Mountains, the Orsinium area in them
        16 => p(40_000.0, Form::Ranges, 330_000.0, 1.65),
        26 => p(30_000.0, Form::Ranges, 300_000.0, 1.4),
        // the Dragontail Mountains
        1 => p(32_000.0, Form::Ranges, 220_000.0, 1.2),
        // Tigonus, by the Dragontails
        48 => p(14_000.0, Form::Hills, 200_000.0, 1.2),
        // the Glenpoint Foothills, the Ilessan Hills
        2 => p(9_000.0, Form::Hills, 160_000.0, 1.0),
        60 => p(7_000.0, Form::Hills, 140_000.0, 1.0),
        // the Daggerfall Bluffs, the Lainlyn Cliffs
        3 | 14 => p(6_000.0, Form::Bluffs, 150_000.0, 1.0),
        // the Glenumbra Moors
        59 => p(2_500.0, Form::Hills, 120_000.0, 1.0),
        // the Alik'r Desert
        0 => p(1_400.0, Form::Dunes, 18_000.0, 1.0),
        _ => None,
    }
}

/// The region map, read once.
static REGIONS: OnceLock<Option<Vec<u8>>> = OnceLock::new();
/// Every region's locations (x0, zz0, x1, zz1 in world units, zz the
/// flipped z), from MAPS.BSA's location tables (MAPTABLE.nnn), read once:
/// per world cell those within `NEAR` of it.
type Near = HashMap<(i64, i64), Vec<[f64; 4]>>;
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
                    let q = [x, ORIGIN_Z - z - dz, x + dx, ORIGIN_Z - z];
                    let cell = |v: f64| (v / 32768.0).floor() as i64;
                    for r in cell(q[1] - NEAR)..=cell(q[3] + NEAR) {
                        for c in cell(q[0] - NEAR)..=cell(q[2] + NEAR) {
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
    let region = region(col, row)?;
    let p = profile(region)?;
    let raised = |x: f64, zz: f64| raised(region, p, x, zz);
    // level about the locations (within 500 m of one; where two are near,
    // their rises blended by nearness, so the ground runs on between them
    // without a step)
    let mut flat: f64 = 1.0;
    let (mut sum, mut weight) = (0.0, 0.0);
    for q in locations().get(&(col, row)).into_iter().flatten() {
        let dx = (q[0] - x).max(x - q[2]).max(0.0);
        let dz = (q[1] - zz).max(zz - q[3]).max(0.0);
        if dx >= NEAR || dz >= NEAR {
            continue;
        }
        let t = smooth((dx * dx + dz * dz).sqrt() / NEAR);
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

/// Region `region`'s rise at world x and flipped z before any location is
/// levelled: its shape, eased in from its border (nothing on it: the
/// distance to the nearest cell of another region or the sea; the map's
/// edge is not a border).
fn raised(region: u8, p: Profile, x: f64, zz: f64) -> f64 {
    let (col, row) = ((x / 32768.0).floor() as i64, (zz / 32768.0).floor() as i64);
    let mut near = EDGE;
    for r in row - 2..=row + 2 {
        for c in col - 2..=col + 2 {
            let off = c < 0 || r < 0 || c >= WIDTH as i64 || r >= HEIGHT as i64;
            if off || self::region(c, r) == Some(region) {
                continue;
            }
            let dx = (c as f64 * 32768.0 - x).max(x - (c + 1) as f64 * 32768.0).max(0.0);
            let dz = (r as f64 * 32768.0 - zz).max(zz - (r + 1) as f64 * 32768.0).max(0.0);
            near = near.min((dx * dx + dz * dz).sqrt());
        }
    }
    let edge = smooth(near / EDGE);
    if edge <= 0.0 {
        return 0.0;
    }
    p.rise * edge * shape(p, x, zz)
}

/// A profile's shape in 0..1.
fn shape(p: Profile, x: f64, zz: f64) -> f64 {
    let (u, v) = (x / p.size, zz / (p.size / p.stretch));
    match p.form {
        Form::Ranges => {
            let massif = smooth(0.5 + 0.9 * (noise(u * 0.66 + 3.7, v * 0.57 - 1.3) + 0.5 * noise(u * 1.43, v * 1.25)));
            massif * (0.3 + 0.7 * ridged(u, v).powf(2.2))
        }
        Form::Hills => smooth(0.5 + 0.55 * (noise(u, v) + 0.5 * noise(u * 2.1 + 5.2, v * 2.1) + 0.25 * noise(u * 4.3, v * 4.3 - 2.9))),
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
    let (x0, z0) = (col * 128, row * 128);
    let l: Vec<f32> = (0..128 * 128).map(|i| rise(((x0 + i % 128) * 256) as f64, ((z0 + i / 128) * 256) as f64).unwrap_or(0.0) as f32).collect();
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
