//! The terrain mode (`--terrain`; a change to the game, off by default -
//! not the original's): regions given ground shaped to their lore, the
//! ground the player walks on, not a picture of it.
//!
//! The original grows each world cell's 128 x 128 height map from five by
//! five seeds with its own diamond-square noise (xnworld.rs C355D) and
//! keeps a byte a tile corner, its height one of the 128 levels at C29B8
//! (0..7760 units: some 190 m). Mountains need more than that, and more
//! steps than 128, so in the terrain mode a shaped region's ground has its
//! own heights, in world units, a pure function of the place (`level`;
//! per loaded cell kept in `tile`): collision (collide.rs), the triangle
//! split (C3FCB), the original's ground pass (terrain.rs), the modern
//! renderer's ground and the long view read them there in place of the
//! byte's level. The bytes stay the original's, so the tile kinds,
//! textures and trees that come from them by band are its own.
//!
//! Shaped so far: the Wrothgarian Mountains (region 16, by POLITIC.PAK):
//! the world file's elevation map (WOODS.WLD's 1000 x 500 bytes) as the
//! plateau, ranges up to a kilometre over it (broad massifs, ridged crests
//! on them running roughly east-west as the map draws the range), fading
//! out over a cell and a half at the region's border and level about every
//! location (its rectangle, easing out over 500 m, at the ranges' height
//! at its middle), so towns and dungeon entrances sit on the level ground the game
//! expects.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// World cells across and down; the map's z origin (z flipped from it).
const WIDTH: usize = 1000;
const HEIGHT: usize = 500;
pub const ORIGIN_Z: f64 = (HEIGHT as f64) * 32768.0;
/// The shaped region's number (POLITIC.PAK's value less 80h).
pub const WROTHGARIAN: u8 = 16;
/// The ranges' greatest rise over the plateau (world units; 40 a metre).
const RISE: f64 = 40_000.0;
/// How far from a location the ground is levelled toward its height.
const NEAR: f64 = 20_000.0;
/// The original's 128 levels (C29B8: static data, read from the game).
static LEVELS: OnceLock<[f64; 128]> = OnceLock::new();
/// The loaded cells' tile-corner levels (by cell id), made with the
/// locations noted so far (their count).
type Tiles = HashMap<u32, (usize, Arc<Vec<f32>>)>;
static TILES: Mutex<Option<Tiles>> = Mutex::new(None);

/// The maps the shape is drawn from, read once.
struct Maps {
    region: Vec<u8>,
    elevation: Vec<u8>,
}

static MAPS: OnceLock<Option<Maps>> = OnceLock::new();
/// The loaded region's locations (x0, zz0, x1, zz1 in world units, zz the
/// flipped z), by region; noted from the game's location table.
static LOCATIONS: Mutex<Vec<(u8, Vec<[f64; 4]>)>> = Mutex::new(Vec::new());

fn maps() -> Option<&'static Maps> {
    MAPS.get_or_init(|| {
        let dir = crate::exe::Image::path().parent()?.join("ARENA2");
        let p = std::fs::read(dir.join("POLITIC.PAK")).ok()?;
        let w = std::fs::read(dir.join("WOODS.WLD")).ok()?;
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
        let elevation = w.get(0x1E_8910..0x1E_8910 + WIDTH * HEIGHT)?.to_vec();
        Some(Maps { region, elevation })
    })
    .as_ref()
}

/// The region of world cell (col, row): POLITIC.PAK's value less 80h
/// (none for the sea and off the map).
pub fn region(col: i64, row: i64) -> Option<u8> {
    let m = maps()?;
    if col < 0 || row < 0 || col as usize >= WIDTH || row as usize >= HEIGHT {
        return None;
    }
    m.region[row as usize * WIDTH + col as usize].checked_sub(0x80)
}

/// Note region `region`'s locations (the game's table [196A9C], 11h bytes
/// each: x at +4, z at +8 with the width and height in 1000h units).
pub fn note_locations(m: &crate::machine::Machine) {
    LEVELS.get_or_init(|| std::array::from_fn(|b| m.r32(0xC_29B8 + 4 * b as u32) as i32 as f64));
    let region = m.r8(crate::map::LOADED_REGION);
    let mut all = LOCATIONS.lock().unwrap();
    if all.iter().any(|(r, _)| *r == region) {
        return;
    }
    let (table, n) = (m.r32(crate::map::LOCATIONS), m.r32(crate::map::LOCATION_COUNT).min(5000));
    let mut rects = Vec::new();
    for i in 0..n {
        let rec = table.wrapping_add(i * 0x11);
        if rec as usize + 0x11 > m.mem.len() {
            break;
        }
        let x = (m.r32(rec + 4) & 0x1FF_FFFF) as f64;
        let w = m.r32(rec + 8);
        let z = (w & 0xFF_FFFF) as f64;
        let (dx, dz) = ((((w << 4) >> 28) as f64) * 4096.0, ((w >> 28) as f64) * 4096.0);
        rects.push([x, ORIGIN_Z - z - dz, x + dx, ORIGIN_Z - z]);
    }
    if !rects.is_empty() {
        all.push((region, rects));
    }
}

/// The terrain mode's level (world units up) at world x and flipped z,
/// where a shaped region is; none elsewhere (the original's).
pub fn level(x: f64, zz: f64) -> Option<f64> {
    let (col, row) = ((x / 32768.0).floor() as i64, (zz / 32768.0).floor() as i64);
    if region(col, row) != Some(WROTHGARIAN) {
        return None;
    }
    let raised = |x: f64, zz: f64| raised(x, zz).unwrap_or(0.0);
    // flat about the locations, at the ranges' height at their middle
    // (within 500 m of one; where two are near, their heights blended by
    // nearness, so the ground runs on between them without a step)
    let mut flat: f64 = 1.0;
    let (mut sum, mut weight) = (0.0, 0.0);
    if let Ok(all) = LOCATIONS.lock() {
        for (_, rects) in all.iter() {
            for q in rects {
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
        }
    }
    let here = raised(x, zz);
    Some(if weight > 0.0 { here * flat + sum / weight * (1.0 - flat) } else { here })
}

/// The level at world tile corner (tx, flipped tz) in the terrain mode,
/// from its cell's kept levels (made on the first ask); none outside the
/// shaped regions.
pub fn tile(tx: i64, tz: i64) -> Option<f32> {
    if tx < 0 || tz < 0 {
        return None;
    }
    Some(cell_levels(tx >> 7, tz >> 7)?[((tz & 0x7F) * 128 + (tx & 0x7F)) as usize])
}

/// World cell (col, row)'s 128 x 128 tile-corner levels, kept.
fn cell_levels(col: i64, row: i64) -> Option<Arc<Vec<f32>>> {
    region(col, row).filter(|&r| r == WROTHGARIAN)?;
    let cell = (row * WIDTH as i64 + col) as u32;
    let noted = LOCATIONS.lock().map_or(0, |l| l.len());
    let kept = TILES.lock().ok()?.get_or_insert_with(HashMap::new).get(&cell).filter(|k| k.0 == noted).map(|k| k.1.clone());
    let levels = match kept {
        Some(l) => l,
        None => {
            let (x0, z0) = (col * 128, row * 128);
            let l: Vec<f32> = (0..128 * 128).map(|i| level(((x0 + i % 128) * 256) as f64, ((z0 + i / 128) * 256) as f64).unwrap_or(0.0) as f32).collect();
            let l = Arc::new(l);
            let mut t = TILES.lock().ok()?;
            let t = t.get_or_insert_with(HashMap::new);
            if t.len() > 64 {
                t.clear();
            }
            t.insert(cell, (noted, l.clone()));
            l
        }
    };
    Some(levels)
}

/// The terrain mode's levels for the whole height map ([C28BC]'s 10000h
/// entries; the byte's level where it does not shape); none when it is off.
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
        let Some(l) = cell_levels(col, row) else { continue };
        let (x0, z0) = (((col * 128) & 0x80) as usize, ((row * 128) & 0x80) as usize);
        for z in 0..128 {
            for x in 0..128 {
                out[((z0 + z) << 8) | (x0 + x)] = l[z * 128 + x].round();
            }
        }
    }
    Some(out)
}

/// The terrain mode's level for the height map's entry `i` ([C28BC], by
/// tile (z & FFh) << 8 | x & FFh): the loaded cell it is in found by the
/// slots (C2893); none when the mode is off or it is not shaped.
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
            return tile(tx0 + (x & 0x7F), tz0 + (z & 0x7F)).map(|l| l.round() as i32);
        }
    }
    None
}

/// The ranges' level at world x and flipped z before any location is
/// levelled: the plateau (the elevation map's level, bilinear between cell
/// centres), the ranges over it faded out at the region's border (over a
/// cell and a half; off the map's edge counts as the region).
fn raised(x: f64, zz: f64) -> Option<f64> {
    let maps = maps()?;
    let (gx, gz) = (x / 32768.0 - 0.5, zz / 32768.0 - 0.5);
    let (c0, r0) = (gx.floor(), gz.floor());
    let (fx, fz) = (gx - c0, gz - r0);
    let bilinear = |f: &dyn Fn(i64, i64) -> f64| {
        let (c, r) = (c0 as i64, r0 as i64);
        (f(c, r) * (1.0 - fx) + f(c + 1, r) * fx) * (1.0 - fz) + (f(c, r + 1) * (1.0 - fx) + f(c + 1, r + 1) * fx) * fz
    };
    let base = bilinear(&|c, r| {
        let (c, r) = (c.clamp(0, WIDTH as i64 - 1) as usize, r.clamp(0, HEIGHT as i64 - 1) as usize);
        maps.elevation[r * WIDTH + c] as f64
    })
    .min(126.0);
    let levels = LEVELS.get()?;
    let base = levels[base as usize] + (levels[base as usize + 1] - levels[base as usize]) * base.fract();
    let edge = smooth((bilinear(&share) - 0.55) / 0.4);
    Some(base + RISE * edge * ranges(x, zz))
}

/// How much of the cells about world cell (col, row) are the shaped region
/// (0..1, nearer cells weighing more).
fn share(col: i64, row: i64) -> f64 {
    let mut inside = 0.0;
    let mut total = 0.0;
    for dr in -2..=2i64 {
        for dc in -2..=2i64 {
            let w = 1.0 / (1.0 + (dr * dr + dc * dc) as f64);
            total += w;
            let (c, r) = (col + dc, row + dr);
            let off = c < 0 || r < 0 || c >= WIDTH as i64 || r >= HEIGHT as i64;
            if off || region(c, r) == Some(WROTHGARIAN) {
                inside += w;
            }
        }
    }
    inside / total
}

/// The ranges' rise in 0..1: broad massifs (smooth noise some 15 cells
/// across) and ridged crests on them, stretched east-west.
fn ranges(x: f64, zz: f64) -> f64 {
    let massif = smooth(0.5 + 0.9 * (noise(x / 500_000.0 + 3.7, zz / 350_000.0 - 1.3) + 0.5 * noise(x / 230_000.0, zz / 160_000.0)));
    let r = ridged(x / 330_000.0, zz / 200_000.0);
    massif * (0.3 + 0.7 * r.powf(2.2))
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
