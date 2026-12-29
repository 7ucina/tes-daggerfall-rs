//! The long view, the special graphics mode (`--enhanced`; an enhancement,
//! off by default, not the original's): the whole of the location about
//! the player, the trees and the terrain far beyond the original's reach,
//! with the game played exactly as the original's.
//!
//! Outdoors the original draws only the 32 x 32 ground tiles about the
//! camera and what lies within its cut-off [CEA24] (about 3000 units, 75 m,
//! by day at full detail). With the long view on, outdoors where the
//! frame's light (50C23) set no fog short of the cut-off (`clear`: in fog
//! there is nothing more to see), the engine's answer to the renderer
//! 12A870 first draws, in this order, behind what the original will draw:
//!
//! - **The far terrain** (`draw`): the sky is in the frame by then and the
//!   renderer outdoors (mode 2) fills nothing between its spans, so all the
//!   original draws lands over this layer and only the sky it leaves shows
//!   it. It starts at nine tenths of the original's own cut-off, inside its
//!   ground.
//! - **The far trees** (`draw_trees`): the nature flats 13E69C makes from
//!   the tile map, for every tile of the four loaded cells (at least 400 m
//!   about the camera) outside the original's own 32 x 32, within `trees`
//!   (they are specks past a few hundred metres). Each stands upright on its
//!   tile's corner at its height, sized as 154E20 sizes it (the picture's
//!   width and height times its record's scale + 100h, over 100h), hidden
//!   where the far terrain is nearer, far to near. The trees drawn are those
//!   the original will draw when the player gets there (the tile map is the
//!   loaded cells', made at their load).
//! - **The far objects** (the engine's `far_objects`): the frame's own
//!   drawing (135E90 .. 12A870, without the location's update) run again
//!   with the cut-off at `objects` units and the fog moved out with it,
//!   the near plane at four fifths of the original's cut-off and no ground
//!   pass (the original draws those itself, over it), speculatively
//!   (`Machine::speculate`): every write it makes but the screen's is
//!   undone after it, with the guards' latches, the arena and DOS's files.
//!   Its queues filling or its frame refused cost nothing but its pixels.
//!   Only the loaded location's blocks are there to see: other locations
//!   stay unloaded.
//!
//! Then the original's renderer runs on its own state, untouched: the game
//! (its picks, caches, queues and every byte of its memory but the screen)
//! is the original's (tests/farview.rs compares it turn by turn).
//! The far layer is lit as the original lights its own: the ground through
//! the light's shade row (the level 12A4F0 patches into 155636), the trees
//! as a flat (that row, none at full light or with a kind-8 light in the
//! scene), and hazed towards the sky's colour above the horizon.
//!
//! The heights are WOODS.WLD's own, read from the file: each world cell
//! (8000h units a side, 128 tiles) holds either 5 x 5 seeds (a fractal
//! cell: the seed s at tiles 0, 20h .. 80h, height s below 80h, else 0)
//! or its whole 128 x 128 height map, sampled at the same 5 x 5 places;
//! between them bilinear (the cells within reach gathered into one grid a
//! frame), and within the loaded cells their own 256 x 256 heights
//! [C28BC], the ones the original's ground is drawn from, so the two meet
//! level. A height byte's world y is minus its level (C29B8). The world
//! is gentle (the median rise within 4 km is a level or two), so `relief`
//! can scale the distant heights over the camera's ground, eased in from
//! the original's ground outward. The ground's colour is the average of
//! the ground texture file's record for the height's band (C3B87's bands;
//! records 0..3), lit by the slope and hazed towards the sky's colour above
//! the horizon, each pixel the palette's nearest colour.
//!
//! The terrain is marched column by column, near to far (a height-field
//! ray cast): each column's sample past the last row drawn fills up to it,
//! so nearer hills hide farther ones; a column ends where even the highest
//! ground in reach would no longer show over what it has drawn.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

use crate::machine::Machine;

const CAMERA: u32 = 0xC_23C4;
const ORIGIN_Z: u32 = 0xC_23D4;
const MATRIX: u32 = 0x13_6E24;
const FAR: u32 = 0xC_EA24;
const LEVELS: u32 = 0xC_29B8;
const BANDS: u32 = 0xC_23E9;
const GROUND_FILE: u32 = 0xC_287F;
/// The nature flats' texture file (13E69C draws none when it is 0 or 1).
const FLAT_FILE: u32 = 0xC_287D;
/// The terrain maps (256 x 256, by (z >> 8 & FFh) << 8 | x >> 8 & FFh, the
/// four loaded cells' quarters): heights and tiles, and the cells loaded.
const HEIGHTS: u32 = 0xC_28BC;
const ROTATIONS: u32 = 0xC_28C4;
const TILES: u32 = 0xC_28C0;
const SLOTS: u32 = 0xC_2893;
const AREA: u32 = 0x17_89FA;
/// The view's half width and half height.
const VIEW_W: u32 = 0xC_EA30;
const VIEW_H: u32 = 0xC_EA34;
/// The scene's light as 12A4F0 patches it into the flats' set-up 155636: a
/// row of the shade tables (100h bytes a level), and the level at which
/// flats are drawn unshaded [13691D] (flatdraw.rs `setup`).
const LIGHT: u32 = 0x15_5636;
const FULL_LIGHT: u32 = 0x13_691D;
/// The scene's lights (1Dh bytes each, [13690D] of them, 32 at most): a
/// kind-8 light (+18h) with a strength (+0Ch) lights flats fully (155610
/// adds it again and again until the full level).
const LIGHTS: u32 = 0x13_6540;
const LIGHT_COUNT: u32 = 0x13_690D;
/// The projection's immediates (poly.rs `imm`): x scale and centre (1/32
/// pixel after >> 3), y scale and centre (a row after >> 8).
const PROJ: [u32; 4] = [0x15_84AD, 0x15_84B5, 0x15_84C3, 0x15_84CB];

/// A world cell's 5 x 5 heights (height bytes, 0..7Fh) and climate.
#[derive(Clone, Copy)]
struct Cell {
    h: [[u8; 5]; 5],
    climate: u8,
}

/// WOODS.WLD, read where asked.
struct World {
    file: File,
    width: u32,
    height: u32,
    cells: HashMap<u32, Cell>,
}

impl World {
    fn open(path: &PathBuf) -> Option<World> {
        let mut file = File::open(path).ok()?;
        let mut head = [0u8; 12];
        file.read_exact(&mut head).ok()?;
        let w = |i: usize| u32::from_le_bytes(head[i..i + 4].try_into().unwrap());
        Some(World { file, width: w(4), height: w(8), cells: HashMap::new() })
    }

    fn cell(&mut self, col: i32, row: i32) -> Option<Cell> {
        if col < 0 || row < 0 || col as u32 >= self.width || row as u32 >= self.height {
            return None;
        }
        let id = row as u32 * self.width + col as u32;
        if let Some(c) = self.cells.get(&id) {
            return Some(*c);
        }
        let c = self.read(id).unwrap_or(Cell { h: [[0; 5]; 5], climate: 0 });
        self.cells.insert(id, c);
        Some(c)
    }

    fn read(&mut self, id: u32) -> Option<Cell> {
        let f = &mut self.file;
        let mut b = [0u8; 4];
        f.seek(SeekFrom::Start(0x90 + 4 * id as u64)).ok()?;
        f.read_exact(&mut b).ok()?;
        f.seek(SeekFrom::Start(u32::from_le_bytes(b) as u64)).ok()?;
        let mut head = [0u8; 0x16];
        f.read_exact(&mut head).ok()?;
        let (climate, kind) = (head[8], head[9]);
        let mut h = [[0u8; 5]; 5];
        if kind & 0x1F == 0 {
            let mut s = [0u8; 25];
            f.read_exact(&mut s).ok()?;
            for (i, v) in s.iter().enumerate() {
                h[i / 5][i % 5] = if *v < 0x80 { *v } else { 0 };
            }
        } else {
            let mut map = vec![0u8; 0x4000];
            f.read_exact(&mut map).ok()?;
            for (r, row) in h.iter_mut().enumerate() {
                for (c, v) in row.iter_mut().enumerate() {
                    *v = map[(r * 32).min(127) * 128 + (c * 32).min(127)] & 0x7F;
                }
            }
        }
        Some(Cell { h, climate })
    }
}

/// The long view's state: the world file, the colours worked out for the
/// palette in use, and how far it reaches.
pub struct FarView {
    world: Option<World>,
    /// World units the terrain reaches (8000h a cell).
    pub reach: f32,
    /// The distant terrain's heights scaled up (1: the world file's own),
    /// eased in from 1 at the near ground's edge to this at twice its
    /// distance.
    pub relief: f32,
    /// World units the original's own drawing reaches with the long view
    /// on (its cut-off [CEA24] raised for the frame's drawing alone).
    pub objects: f32,
    /// The palette the colours were worked out for, and the nearest
    /// palette entry of each 5:5:5 colour.
    dac: Vec<u8>,
    nearest: Nearest,
    /// The ground file and palette the four bands' colours are for.
    ground: Option<GroundColours>,
    /// The same as `draw` takes them: the ground file, the bands' records,
    /// the shade row's base and the colours through it.
    shaded: Option<ShadedColours>,
    /// World units the trees reach (they are specks past a few hundred
    /// metres), and the nature file's pictures.
    pub trees: f32,
    sprites: Option<(u16, Vec<Option<Sprite>>)>,
    /// The last land made: the camera's cell, ground file and palette.
    last_land: Option<LastLand>,
    /// The loaded cells' tree tiles (made again when the cells change):
    /// tile x and flipped z, level and record.
    forest: Option<([u32; 4], Vec<Tree>)>,
    /// The far terrain's distance at each pixel of the view (the trees
    /// behind a hill are hidden), infinite where it drew none.
    depth: Vec<f32>,
}

/// A tree tile: tile x and flipped z, its level and its record.
type Tree = (i64, i64, f64, usize);

/// The ground file, palette, four bands' colours and their records.
type GroundColours = (u16, Vec<u8>, [[f32; 3]; 4], [u8; 4]);
/// The ground file, the bands' records, the shade row's base and the bands'
/// colours through it.
type ShadedColours = (u16, [u8; 4], Option<usize>, [[f32; 3]; 4]);

/// The last land made, with what it was made for: the camera's cell, the
/// ground file and the palette.
type LastLand = ((i64, i64), u16, Vec<u8>, std::sync::Arc<Land>);

/// The coarse land for a modern renderer (`FarView::land`): places `step`
/// units apart (8192; 4096 in the terrain mode) from world x `x0` and
/// flipped z `z0` (the map's z origin less z), `n` a side, each one's level
/// (world units up) and colour.
#[derive(Clone, Debug)]
pub struct Land {
    pub x0: f64,
    pub z0: f64,
    pub step: f64,
    pub n: usize,
    pub level: Vec<f32>,
    pub colour: Vec<[u8; 3]>,
    /// Each place's band (0..3), and each band's record of the ground file
    /// (as the loaded ground shows it: `band_records`).
    pub band: Vec<u8>,
    pub records: [u8; 4],
    /// Each place's share of tiles under nature flats (0..255), as C3A60
    /// draws them: its chance [C2BB8] where the height lies within the
    /// climate's bounds, none elsewhere.
    pub woods: Vec<u8>,
    pub origin_z: f64,
    /// Changes when the grid moves (a new mesh).
    pub key: u64,
}

/// A nature flat's picture: its size, the record's scale (100h added: the
/// world units per texel x 100h, as 154E20 takes it) and the texels (0
/// clear).
struct Sprite {
    w: usize,
    h: usize,
    scale: f64,
    px: Vec<u8>,
}

impl FarView {
    /// The long view reaching `km` kilometres (40 units a metre).
    pub fn new(km: f32) -> FarView {
        let path = crate::exe::Image::path().parent().map(|p| p.join("ARENA2").join("WOODS.WLD")).unwrap_or_default();
        FarView { world: World::open(&path), reach: km * 40_000.0, relief: 1.0, objects: 0x8000 as f32, dac: Vec::new(), nearest: Nearest::default(), ground: None, shaded: None, trees: 32_000.0, last_land: None, sprites: None, forest: None, depth: Vec::new() }
    }

    /// The coarse land about the camera for a modern renderer (scene.rs):
    /// the world file's heights at places 8192 units apart out to `reach`,
    /// each place's level and its band's colour (the ground texture
    /// file's record for the band, averaged). None indoors or without the
    /// world file.
    pub fn land(&mut self, m: &Machine, dac: &[u8]) -> Option<std::sync::Arc<Land>> {
        if m.r8(AREA) != 1 || dac.len() != 768 {
            return None;
        }
        // the same while the camera stays in its cell under the same
        // ground and palette
        let s = |a: u32| m.r32(a) as i32 as f64;
        let cell = ((s(CAMERA) / 32768.0).floor() as i64, ((s(ORIGIN_Z) - s(CAMERA + 8)) / 32768.0).floor() as i64);
        let file = m.r16(GROUND_FILE);
        if let Some((c, f, d, l)) = &self.last_land {
            if *c == cell && *f == file && d == dac {
                return Some(l.clone());
            }
        }
        let l = std::sync::Arc::new(self.land_new(m, dac)?);
        self.last_land = Some((cell, file, dac.to_vec(), l.clone()));
        Some(l)
    }

    fn land_new(&mut self, m: &Machine, dac: &[u8]) -> Option<Land> {
        let file = m.r16(GROUND_FILE);
        let bands: Vec<u8> = (0..0x40).map(|i| m.r8(BANDS + i)).collect();
        let records = band_records(m, &bands);
        if self.ground.as_ref().is_none_or(|g| g.0 != file || g.1 != dac || g.3 != records) {
            self.ground = Some((file, dac.to_vec(), ground_colours(file, dac, records, None), records));
        }
        let colours = self.ground.as_ref()?.2;
        let s = |a: u32| m.r32(a) as i32 as f64;
        let (x, zz) = (s(CAMERA), s(ORIGIN_Z) - s(CAMERA + 8));
        let levels: Vec<f64> = (0..128).map(|b| s(LEVELS + 4 * b)).collect();
        let world = self.world.as_mut()?;
        // (in the terrain mode twice as fine: its ranges have more to show)
        let g = Grid::build(world, x, zz, self.reach as f64, &levels, &bands, None, m.terrain, if m.terrain { 8 } else { 4 });
        let colour = g.band.iter().map(|&b| colours[b as usize].map(|v| v.clamp(0.0, 255.0) as u8)).collect();
        let band = g.band.clone();
        // (C3A60: a tile takes a flat by chance under [C2BB8] of 100, its
        // height above the climate's first bound and under its last)
        let chance = (m.r8(0xC_2BB8) as f64 / 100.0).clamp(0.0, 1.0);
        let woods = g
            .height
            .iter()
            .zip(&g.climate)
            .map(|(&h, &c)| {
                let c = (c as usize * 4).min(bands.len() - 4);
                let hb = (h & 0x7F) as i8;
                ((hb > bands[c] as i8 && hb < bands[c + 3] as i8) as u8 as f64 * chance * 255.0) as u8
            })
            .collect();
        Some(Land {
            x0: g.x0,
            z0: g.z0,
            step: g.step,
            n: g.n,
            level: g.level,
            colour,
            band,
            records,
            woods,
            origin_z: s(ORIGIN_Z),
            key: ((g.x0 / 32768.0) as i64 as u64) << 32 ^ ((g.z0 / 32768.0) as i64 as u64) ^ (file as u64) << 56,
        })
    }

    /// Outdoors with no fog short of the cut-off (as the frame's light
    /// 50C23 set them: a fog from 200h short of the end is none), the
    /// cut-off the far objects' pass draws to (world units): `objects`, or
    /// the original's own where that is farther. None: the long view draws
    /// nothing this frame (indoors, or a fog that hides the distance).
    pub fn clear(&self, m: &Machine) -> Option<u32> {
        let (far, start) = (m.r32(FAR) >> 8, m.r32(crate::fog::FOG_START));
        if m.r8(AREA) != 1 || (start as i32).wrapping_add(0x200) < far as i32 {
            return None;
        }
        Some((self.objects as u32).max(far))
    }

    /// The far terrain into the frame (outdoors only), before the renderer.
    pub fn draw(&mut self, m: &mut Machine, dac: &[u8]) {
        if m.r8(AREA) != 1 || dac.len() != 768 || self.world.is_none() {
            return;
        }
        if self.dac != dac {
            self.dac = dac.to_vec();
            self.nearest = Nearest::new(dac);
            self.ground = None;
            self.shaded = None;
        }
        let file = m.r16(GROUND_FILE);
        let records = band_records(m, &(0..0x40).map(|i| m.r8(BANDS + i)).collect::<Vec<_>>());
        // the light: the shade row the original's ground and flats take
        // (none at full light)
        let light = m.r32(LIGHT);
        let ground = (light < m.r32(FULL_LIGHT) && (light as usize | 0xFF) < m.mem.len()).then_some(light as usize & !0xFF);
        if self.shaded.as_ref().is_none_or(|g| (g.0, g.1, g.2) != (file, records, ground)) {
            // each texel through the row, then their average, as the
            // ground about the player shows: the average's own nearest
            // entry can be of another hue, and its shade far off (winter's
            // snow came out teal)
            let row = ground.map(|b| &m.mem[b..b + 0x100]);
            self.shaded = Some((file, records, ground, ground_colours(file, dac, records, row)));
        }
        let colours = self.shaded.as_ref().unwrap().3;
        let rgb = |i: u8| -> [f32; 3] {
            let i = i as usize * 3;
            [dac[i] as f32 * 4.05, dac[i + 1] as f32 * 4.05, dac[i + 2] as f32 * 4.05]
        };

        let s = |a: u32| m.r32(a) as i32 as f64;
        let cam = [s(CAMERA), s(CAMERA + 4), s(CAMERA + 8)];
        let origin_z = s(ORIGIN_Z);
        // the view matrix (2.28 after the coordinates' x16) and its inverse
        let mut mt = [[0f64; 3]; 3];
        for (i, v) in mt.iter_mut().flatten().enumerate() {
            *v = s(MATRIX + 4 * i as u32) / (1u64 << 28) as f64;
        }
        let Some(inv) = invert(&mt) else { return };
        let [xs, xc, ys, yc] = PROJ.map(|a| m.r32(a) as f64);
        // [CEA30]/[CEA34] are the view's half width and height
        let (w, h) = ((2 * m.r32(VIEW_W)).min(320) as usize, (2 * m.r32(VIEW_H)).min(200) as usize);
        let screen = m.r32(crate::render::SCREEN) as usize;
        let pitch = m.r32(crate::render::PITCH) as usize;
        if w == 0 || h == 0 || screen + pitch * h > m.mem.len() {
            return;
        }
        let levels: Vec<f64> = (0..128).map(|b| s(LEVELS + 4 * b)).collect();
        let n = (m.r32(LIGHT_COUNT) as i32).clamp(0, 0x20) as u32;
        let ambient = (0..n).any(|i| m.r32(LIGHTS + 0x1D * i + 0x18) == 8 && m.r32(LIGHTS + 0x1D * i + 0xC) as i32 > 0);
        // the flats (the trees) take the ground's row, or none where a
        // kind-8 light lights them fully
        let shade = ground.filter(|_| !ambient);
        let bands: Vec<u8> = (0..0x40).map(|i| m.r8(BANDS + i)).collect();
        let own = m.r32(FAR) as i32 as f64;
        let start = (own / 256.0 * 0.9).max(256.0);
        let reach = self.reach as f64;
        if reach <= start {
            return;
        }
        let world = self.world.as_mut().unwrap();
        let heights = m.r32(HEIGHTS) as usize;
        let local = (heights + 0x1_0000 <= m.mem.len()).then(|| Local {
            cells: [0, 1, 2, 3].map(|i| m.r32(SLOTS + 4 * i)),
            width: world.width,
            map: m.mem[heights..heights + 0x1_0000].to_vec(),
            levels: levels.iter().map(|&l| l as f32).collect(),
            relief: crate::relief::map_levels(m),
        });
        let grid = Grid::build(world, cam[0], origin_z - cam[2], reach, &levels, &bands, local, m.terrain, 4);
        // the horizon's row: a far point straight ahead at the eye's height
        let ahead = inv_dir(&inv, 0.0, 0.0);
        let far_pt = [ahead[0] * 1e6, 0.0, ahead[2] * 1e6];
        let v = mul(&mt, far_pt);
        let horizon = if v[2] > 1.0 { ((v[1] * ys * 256.0 / v[2] + yc) / 256.0).clamp(1.0, h as f64 - 1.0) } else { 1.0 };
        // the ground's level under the camera
        let base = grid.at(cam[0], origin_z - cam[2]).map_or(0.0, |g| g.0) as f64;
        let relief = self.relief as f64;
        let (ys, yc) = (ys * 256.0, yc);
        // the highest level anywhere in reach, raised as the relief raises
        let top = grid.level.iter().fold(0f32, |a, &b| a.max(b)) as f64;
        let top = -(base + (top - base) * relief.max(1.0)) - cam[1];
        self.depth.clear();
        self.depth.resize(w * h, f32::INFINITY);
        for col in 0..w {
            // the world direction of this column's ray, flattened; the
            // column's centre: (x * xs * 256 / z + xc) >> 3 is in 1/32
            // pixels
            let d = inv_dir(&inv, ((col as f64 + 0.5) * 256.0 - xc) / (xs * 256.0), 0.0);
            let len = (d[0] * d[0] + d[2] * d[2]).sqrt();
            if len < 1e-9 {
                continue;
            }
            let (dx, dz) = (d[0] / len, d[2] / len);
            // the view's depth and row terms along the ray: v = M (p - cam)
            // is linear in t and in the height
            let (ry, rz) = (mt[1][0] * dx + mt[1][2] * dz, mt[2][0] * dx + mt[2][2] * dz);
            let (hy, hz) = (mt[1][1], mt[2][1]);
            // the haze's colour: the sky just above the horizon here
            let sky_row = (horizon as usize).saturating_sub(2).min(h - 1);
            let sky = rgb(m.mem[screen + sky_row * pitch + col]);
            let mut lowest = h as i32;
            let mut t = start;
            while t < reach && lowest > 0 {
                // past where even the highest ground would show above what
                // is drawn, the column is done
                let vt = rz * t + hz * top;
                if vt > 1.0 && (((ry * t + hy * top) * ys / vt + yc) as i32 >> 8) >= lowest {
                    break;
                }
                let (x, z) = (cam[0] + dx * t, cam[2] + dz * t);
                let Some((level, slope, band)) = grid.at(x, origin_z - z) else { break };
                let lift = 1.0 + (relief - 1.0) * ((t - start) / start).clamp(0.0, 1.0);
                // the relief scales the height over the ground the camera
                // stands on, not the plateau under both
                let dy = -(base + (level as f64 - base) * lift) - cam[1];
                let vz = rz * t + hz * dy;
                if vz > 1.0 {
                    let row = ((ry * t + hy * dy) * ys / vz + yc) as i32 >> 8;
                    if row < lowest {
                        let mut c = colours[band as usize];
                        // level ground as the ground about the player
                        let light = (1.0 - slope * 0.12).clamp(0.55, 1.35);
                        for v in c.iter_mut() {
                            *v *= light;
                        }
                        let haze = (((t - start) / (reach - start)) as f32).powf(0.7).min(1.0) * 0.85;
                        for k in 0..3 {
                            c[k] = c[k] * (1.0 - haze) + sky[k] * haze;
                        }
                        let p = self.nearest.get(quant(c));
                        for r in row.max(0)..lowest {
                            m.mem[screen + r as usize * pitch + col] = p;
                            self.depth[r as usize * w + col] = t as f32;
                        }
                        lowest = row.max(0);
                    }
                }
                t += (t * 0.035).max(48.0);
            }
        }
        let view = View { mt, xs, xc, ys, yc, w, h, screen, pitch, cam, origin_z, horizon, start, reach, shade };
        self.draw_trees(m, &view, &levels);
    }

    /// The nature flats past the original's 32 x 32 tiles: each tile of the
    /// loaded cells within `trees` whose tile byte's top six bits are
    /// 1..21h (as 13E69C picks them) stands its record (top six bits less
    /// one) of the nature file upright on the tile's corner at its height,
    /// width and height the picture's times its scale; far to near, behind
    /// the far terrain where it is nearer, hazed as it is.
    fn draw_trees(&mut self, m: &mut Machine, v: &View, levels: &[f64]) {
        let kind = m.r16(FLAT_FILE);
        if kind <= 1 || self.trees <= 0.0 {
            return;
        }
        if self.sprites.as_ref().is_none_or(|s| s.0 != kind) {
            self.sprites = Some((kind, load_sprites(kind)));
        }
        let width = self.world.as_ref().map_or(0, |w| w.width);
        let slots: Vec<u32> = (0..4).map(|i| m.r32(SLOTS + 4 * i)).collect();
        let (tiles, heights) = (m.r32(TILES) as usize, m.r32(HEIGHTS) as usize);
        if tiles + 0x1_0000 > m.mem.len() || heights + 0x1_0000 > m.mem.len() {
            return;
        }
        let zz_cam = v.origin_z - v.cam[2];
        // the loaded cells' tree tiles, gathered once a load
        let key = [slots[0], slots[1], slots[2], slots[3]];
        if self.forest.as_ref().is_none_or(|f| f.0 != key) {
            let mut trees = Vec::new();
            for &cell in &key {
                if cell == 0xFFFF_FFFF || width == 0 {
                    continue;
                }
                let (c0, r0) = ((cell % width) as i64 * 128, (cell / width) as i64 * 128);
                for tz in r0..r0 + 128 {
                    for tx in c0..c0 + 128 {
                        let idx = ((tz as usize & 0xFF) << 8) | (tx as usize & 0xFF);
                        let t = (m.mem[tiles + idx] >> 2) as usize;
                        if t != 0 && t <= 0x21 {
                            trees.push((tx, tz, levels[m.mem[heights + idx] as usize & 0x7F], t - 1));
                        }
                    }
                }
            }
            self.forest = Some((key, trees));
        }
        // the original's own window: 32 x 32 from 13E8C8's first cell
        let (fx, fz) = (((v.cam[0] as i64 >> 8) as u8).wrapping_sub(0x10), ((zz_cam as i64 >> 8) as u8).wrapping_sub(0x10));
        let reach = self.trees as f64;
        // in front, within reach and the view's sides (with a margin)
        let mut list: Vec<(f64, [f64; 3], f64, usize)> = Vec::new();
        for &(tx, tz, level, rec) in &self.forest.as_ref().unwrap().1 {
            if (tx as u8).wrapping_sub(fx) < 0x20 && (tz as u8).wrapping_sub(fz) < 0x20 {
                continue;
            }
            let (x, zz) = (tx as f64 * 256.0, tz as f64 * 256.0);
            let (ddx, ddz) = (x - v.cam[0], zz - zz_cam);
            let d2 = ddx * ddx + ddz * ddz;
            if d2 > reach * reach {
                continue;
            }
            let p = mul(&v.mt, [ddx, -level - v.cam[1], -ddz]);
            if p[2] <= 64.0 || p[0].abs() > p[2] * 1.4 {
                continue;
            }
            list.push((d2.sqrt(), p, level, rec));
        }
        list.sort_by(|a, b| b.0.total_cmp(&a.0));
        let dac = self.dac.clone();
        let rgb = |i: u8| -> [f32; 3] {
            let i = i as usize * 3;
            [dac[i] as f32 * 4.05, dac[i + 1] as f32 * 4.05, dac[i + 2] as f32 * 4.05]
        };
        // the haze in 16 steps towards the horizon's sky (its average
        // across the view): each step's colour for each palette entry
        let sky_row = (v.horizon as usize).saturating_sub(2).min(v.h - 1);
        let mut sky = [0f32; 3];
        for px in 0..v.w {
            let c = rgb(m.mem[v.screen + sky_row * v.pitch + px]);
            for k in 0..3 {
                sky[k] += c[k] / v.w as f32;
            }
        }
        let mut hazed = vec![0u8; 16 * 256];
        for lv in 0..16 {
            let a = lv as f32 / 15.0 * 0.85;
            for i in 0..256 {
                let mut c = rgb(i as u8);
                for k in 0..3 {
                    c[k] = c[k] * (1.0 - a) + sky[k] * a;
                }
                hazed[lv * 256 + i] = self.nearest.get(quant(c));
            }
        }
        let sprites = &self.sprites.as_ref().unwrap().1;
        let hs = (v.mt[0][0] * v.mt[0][0] + v.mt[0][2] * v.mt[0][2]).sqrt();
        for (d, p, _level, rec) in list {
            let Some(Some(sp)) = sprites.get(rec) else { continue };
            let (wu, hu) = (sp.w as f64 * sp.scale, sp.h as f64 * sp.scale);
            // the top: the base moved up by the height through the matrix's
            // y column
            let q = [p[0] - v.mt[0][1] * hu, p[1] - v.mt[1][1] * hu, p[2] - v.mt[2][1] * hu];
            if q[2] <= 1.0 {
                continue;
            }
            // `ys` comes already times 256 (the terrain's row term)
            let base = (p[1] * v.ys / p[2] + v.yc) / 256.0;
            let top = (q[1] * v.ys / q[2] + v.yc) / 256.0;
            let centre = (p[0] * v.xs * 256.0 / p[2] + v.xc) / 256.0;
            let half = wu / 2.0 * hs * v.xs / p[2];
            if base - top < 0.6 {
                continue;
            }
            let (x0, x1) = (centre - half, centre + half);
            let haze = if d > v.start { (((d - v.start) / (v.reach - v.start)) as f32).powf(0.7).min(1.0) } else { 0.0 };
            let lut = &hazed[(haze * 15.0).round() as usize * 256..][..256];
            for py in (top.max(0.0) as usize)..(base.min(v.h as f64).max(0.0) as usize) {
                let ty = (((py as f64 + 0.5 - top) / (base - top)) * sp.h as f64) as usize;
                for px in (x0.max(0.0) as usize)..(x1.min(v.w as f64).max(0.0) as usize) {
                    if d as f32 >= self.depth[py * v.w + px] {
                        continue;
                    }
                    let tx = (((px as f64 + 0.5 - x0) / (x1 - x0)) * sp.w as f64) as usize;
                    let mut texel = sp.px[ty.min(sp.h - 1) * sp.w + tx.min(sp.w - 1)];
                    if texel == 0 {
                        continue;
                    }
                    // lit as the original lights a flat: its shade row's
                    // entry
                    if let Some(b) = v.shade {
                        texel = m.mem[b | texel as usize];
                    }
                    m.mem[v.screen + py * v.pitch + px] = lut[texel as usize];
                }
            }
        }
    }
}

/// The frame's view as the passes share it.
struct View {
    mt: [[f64; 3]; 3],
    xs: f64,
    xc: f64,
    ys: f64,
    yc: f64,
    w: usize,
    h: usize,
    screen: usize,
    pitch: usize,
    cam: [f64; 3],
    origin_z: f64,
    horizon: f64,
    start: f64,
    reach: f64,
    /// The light's shade row (None: full light).
    shade: Option<usize>,
}

/// The nature file's pictures (TEXTURE.nnn: 256-byte rows, colour 0 clear);
/// None for a record that can't be read.
fn load_sprites(file: u16) -> Vec<Option<Sprite>> {
    let path = crate::exe::Image::path()
        .parent()
        .map(|p| p.join("ARENA2").join(format!("TEXTURE.{file:03}")))
        .unwrap_or_default();
    let Ok(d) = std::fs::read(path) else { return Vec::new() };
    let r16 = |a: usize| d.get(a..a + 2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]) as i64);
    let r32 = |a: usize| d.get(a..a + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    let count = r16(0).max(0) as usize;
    (0..count)
        .map(|k| {
            let rec = r32(26 + 20 * k + 2);
            let (w, h) = (r16(rec + 4).max(0) as usize, r16(rec + 6).max(0) as usize);
            let data = rec + r32(rec + 14);
            let scale = (0x100 + r16(rec + 24)) as f64 / 256.0;
            if w == 0 || h == 0 || data + (h - 1) * 256 + w > d.len() {
                return None;
            }
            let px = (0..h).flat_map(|y| d[data + y * 256..data + y * 256 + w].to_vec()).collect();
            Some(Sprite { w, h, scale, px })
        })
        .collect()
}

/// The heights about the camera for one frame: the cells within reach,
/// `sub` + 1 places a side each as one grid (`step` units apart; a cell's
/// last row and column are its neighbour's first: with 4, its 5 x 5 seeds;
/// finer, between them bilinear), each place's level and band.
struct Grid {
    /// World x and flipped z of place (0, 0).
    x0: f64,
    z0: f64,
    step: f64,
    n: usize,
    /// Per place: the level (world units up), the band, and its height
    /// byte and climate (nature flats grow by them: `woods`).
    level: Vec<f32>,
    band: Vec<u8>,
    height: Vec<u8>,
    climate: Vec<u8>,
    /// The loaded cells' own heights (the original's ground is drawn from
    /// them), taken over the coarse places where a point lies in them.
    local: Option<Local>,
}

/// The four loaded cells (world ids), the world's width in cells, the
/// height map [C28BC] (256 x 256, by tile (z & FFh) << 8 | x & FFh) and the
/// 128 levels.
struct Local {
    cells: [u32; 4],
    width: u32,
    map: Vec<u8>,
    levels: Vec<f32>,
    /// The terrain mode's level per entry (relief.rs), when on.
    relief: Option<Vec<f32>>,
}

impl Local {
    /// The level at tile corner (tx, tz), if its cell is loaded.
    fn corner(&self, tx: i64, tz: i64) -> Option<f32> {
        if tx < 0 || tz < 0 || !self.cells.contains(&(((tz >> 7) as u32).wrapping_mul(self.width).wrapping_add((tx >> 7) as u32))) {
            return None;
        }
        let i = ((tz as usize & 0xFF) << 8) | (tx as usize & 0xFF);
        Some(self.relief.as_ref().map_or_else(|| self.levels[self.map[i] as usize & 0x7F], |r| r[i]))
    }

    /// The level at world x and flipped z, bilinear over its tile's four
    /// corners, when all four are loaded.
    fn at(&self, x: f64, zz: f64) -> Option<f32> {
        let (gx, gz) = (x / 256.0, zz / 256.0);
        let (tx, tz) = (gx.floor() as i64, gz.floor() as i64);
        let (fx, fz) = ((gx - tx as f64) as f32, (gz - tz as f64) as f32);
        let h00 = self.corner(tx, tz)?;
        let h01 = self.corner(tx + 1, tz)?;
        let h10 = self.corner(tx, tz + 1)?;
        let h11 = self.corner(tx + 1, tz + 1)?;
        let top = h00 + (h01 - h00) * fx;
        let bot = h10 + (h11 - h10) * fx;
        Some(top + (bot - top) * fz)
    }
}

impl Grid {
    /// `terrain`: the terrain mode's rise added where it shapes (relief.rs);
    /// `sub`: places a cell side (4: the seeds).
    #[allow(clippy::too_many_arguments)]
    fn build(world: &mut World, x: f64, zz: f64, reach: f64, levels: &[f64], bands: &[u8], local: Option<Local>, terrain: bool, sub: usize) -> Grid {
        let k = (reach / 32768.0).ceil() as i32 + 1;
        let (c0, r0) = ((x / 32768.0).floor() as i32 - k, (zz / 32768.0).floor() as i32 - k);
        let cells = (2 * k + 1) as usize;
        let n = cells * sub + 1;
        let step = 32768.0 / sub as f64;
        let (mut level, mut band) = (vec![0f32; n * n], vec![0u8; n * n]);
        let (mut height, mut climate) = (vec![0u8; n * n], vec![0u8; n * n]);
        // a place's cell and its place among the seeds (0..4, fractional)
        let at = |p: usize| ((p / sub).min(cells - 1), if p == n - 1 { 4.0 } else { (p % sub) as f64 * 4.0 / sub as f64 });
        for pi in 0..n {
            for pj in 0..n {
                let (ci, si) = at(pi);
                let (cj, sj) = at(pj);
                let Some(c) = world.cell(c0 + cj as i32, r0 + ci as i32) else { continue };
                let (i0, j0) = ((si as usize).min(3), (sj as usize).min(3));
                let (fi, fj) = (si - i0 as f64, sj - j0 as f64);
                let l = |i: usize, j: usize| levels[c.h[i][j] as usize & 0x7F];
                let top = l(i0, j0) * (1.0 - fj) + l(i0, j0 + 1) * fj;
                let bot = l(i0 + 1, j0) * (1.0 - fj) + l(i0 + 1, j0 + 1) * fj;
                level[pi * n + pj] = (top * (1.0 - fi) + bot * fi) as f32;
                let hb = c.h[si.round() as usize][sj.round() as usize];
                band[pi * n + pj] = band_of(bands, hb as f64, c.climate) as u8;
                height[pi * n + pj] = hb;
                climate[pi * n + pj] = c.climate;
                let place = ((c0 + cj as i32) as f64 * 32768.0 + sj * 8192.0, (r0 + ci as i32) as f64 * 32768.0 + si * 8192.0);
                if let Some(r) = terrain.then(|| crate::relief::rise(place.0, place.1)).flatten() {
                    level[pi * n + pj] += r as f32;
                }
            }
        }
        Grid { x0: c0 as f64 * 32768.0, z0: r0 as f64 * 32768.0, step, n, level, band, height, climate, local }
    }

    /// The level, the slope (levels over a place's spacing, summed both
    /// ways; the places', not the loaded cells' tiles', whose steps are far
    /// steeper than the lie of the land) and the nearest place's band at
    /// world x and flipped z; None outside the grid.
    fn at(&self, x: f64, zz: f64) -> Option<(f32, f32, u8)> {
        let (gx, gz) = ((x - self.x0) / self.step, (zz - self.z0) / self.step);
        if gx < 0.0 || gz < 0.0 || gx >= (self.n - 1) as f64 || gz >= (self.n - 1) as f64 {
            return None;
        }
        let (j, i) = (gx as usize, gz as usize);
        let (fx, fz) = ((gx - j as f64) as f32, (gz - i as f64) as f32);
        let a = i * self.n + j;
        let (h00, h01, h10, h11) = (self.level[a], self.level[a + 1], self.level[a + self.n], self.level[a + self.n + 1]);
        let top = h00 + (h01 - h00) * fx;
        let bot = h10 + (h11 - h10) * fx;
        let near = a + if fz > 0.5 { self.n } else { 0 } + (fx > 0.5) as usize;
        let level = self.local.as_ref().and_then(|l| l.at(x, zz)).unwrap_or(top + (bot - top) * fz);
        Some((level, ((h01 - h00) + (h10 - h00)) / 64.0 * (8192.0 / self.step) as f32, self.band[near]))
    }
}

/// C3B87's band for a height byte in a climate: the first of its four
/// bounds the height doesn't pass (no random step down here).
fn band_of(bands: &[u8], hb: f64, climate: u8) -> usize {
    let c = (climate as usize * 4).min(bands.len() - 4);
    (0..3).find(|&i| hb <= bands[c + i] as f64).unwrap_or(3)
}

fn mul(mt: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    let r = |i: usize| mt[i][0] * v[0] + mt[i][1] * v[1] + mt[i][2] * v[2];
    [r(0), r(1), r(2)]
}

/// A view-space direction (x/z, y/z, 1) back into the world.
fn inv_dir(inv: &[[f64; 3]; 3], xz: f64, yz: f64) -> [f64; 3] {
    mul(inv, [xz, yz, 1.0])
}

fn invert(a: &[[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let det = a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
    if det.abs() < 1e-12 {
        return None;
    }
    let c = |r0: usize, c0: usize, r1: usize, c1: usize| a[r0][c0] * a[r1][c1] - a[r0][c1] * a[r1][c0];
    Some([
        [c(1, 1, 2, 2) / det, -c(0, 1, 2, 2) / det, c(0, 1, 1, 2) / det],
        [-c(1, 0, 2, 2) / det, c(0, 0, 2, 2) / det, -c(0, 0, 1, 2) / det],
        [c(1, 0, 2, 1) / det, -c(0, 0, 2, 1) / det, c(0, 0, 1, 1) / det],
    ])
}

fn quant(c: [f32; 3]) -> usize {
    let q = |v: f32| (v.clamp(0.0, 255.0) as usize) >> 3;
    q(c[0]) << 10 | q(c[1]) << 5 | q(c[2])
}

/// The palette's nearest entry to each 5:5:5 colour, worked out the first
/// time it is asked (a new palette - the sky's entry at dawn and dusk - costs
/// nothing until its colours are drawn). Entries 0 and FFh are the
/// engine's own (black, the sky's) and never answered.
#[derive(Default)]
struct Nearest {
    pal: Vec<[i32; 3]>,
    table: Vec<u16>,
}

impl Nearest {
    fn new(dac: &[u8]) -> Nearest {
        let pal = dac.chunks(3).map(|c| [c[0] as i32 * 4, c[1] as i32 * 4, c[2] as i32 * 4]).collect();
        Nearest { pal, table: vec![u16::MAX; 32768] }
    }

    fn get(&mut self, q: usize) -> u8 {
        if self.table[q] == u16::MAX {
            let c = [((q >> 10) & 31) as i32 * 8 + 4, ((q >> 5) & 31) as i32 * 8 + 4, (q & 31) as i32 * 8 + 4];
            let d = |p: &[i32; 3]| {
                let (a, b, e) = (p[0] - c[0], p[1] - c[1], p[2] - c[2]);
                a * a * 3 + b * b * 4 + e * e * 2
            };
            self.table[q] = (1..255).min_by_key(|&i| d(&self.pal[i])).unwrap_or(0) as u16;
        }
        self.table[q] as u8
    }
}

/// Each band's record of the ground file as the loaded ground shows it:
/// the record most of the band's tiles take (the rotation map [C28C4]'s
/// low 6 bits; a band not among them, the next band's, else the band's
/// own number).
fn band_records(m: &Machine, bands: &[u8]) -> [u8; 4] {
    let (h, r) = (m.r32(HEIGHTS) as usize, m.r32(ROTATIONS) as usize);
    let c = (m.r8(0xC_2881) as usize * 4).min(bands.len() - 4);
    let mut count = [[0u32; 64]; 4];
    if let (Some(hs), Some(rs)) = (m.mem.get(h..h + 0x1_0000), m.mem.get(r..r + 0x1_0000)) {
        for (&hb, &rb) in hs.iter().zip(rs) {
            let b = (0..3).find(|&i| hb & 0x7F <= bands[c + i]).unwrap_or(3);
            count[b][(rb & 0x3F) as usize] += 1;
        }
    }
    let best = |b: usize| count[b].iter().enumerate().max_by_key(|e| e.1).filter(|e| *e.1 > 0).map(|e| e.0 as u8);
    std::array::from_fn(|b| best(b).or_else(|| (b + 1..4).chain((0..b).rev()).find_map(best)).unwrap_or(b as u8))
}

/// The average colour of the ground file's records `records` (its four
/// bands' tiles), from TEXTURE.nnn on disk; grey where it can't be read.
/// Each texel through the shade row `row` first, if one is given.
fn ground_colours(file: u16, dac: &[u8], records: [u8; 4], row: Option<&[u8]>) -> [[f32; 3]; 4] {
    let path = crate::exe::Image::path()
        .parent()
        .map(|p| p.join("ARENA2").join(format!("TEXTURE.{file:03}")))
        .unwrap_or_default();
    let mut out = [[128.0, 128.0, 128.0]; 4];
    let Ok(d) = std::fs::read(path) else { return out };
    let r16 = |a: usize| d.get(a..a + 2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]) as i32);
    let r32 = |a: usize| d.get(a..a + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    let count = r16(0).max(0) as usize;
    for (o, &k) in out.iter_mut().zip(&records) {
        let k = k as usize;
        if k >= count {
            continue;
        }
        let rec = r32(26 + 20 * k + 2);
        let (w, h) = (r16(rec + 4).max(0) as usize, r16(rec + 6).max(0) as usize);
        let data = rec + r32(rec + 14);
        let mut sum = [0f64; 3];
        let mut n = 0f64;
        for y in 0..h {
            for x in 0..w {
                // rows padded to 256 bytes, as Daggerfall stores textures
                if let Some(&i) = d.get(data + y * 256 + x) {
                    let i = row.map_or(i, |r| r[i as usize]);
                    for c in 0..3 {
                        sum[c] += dac[i as usize * 3 + c] as f64 * 4.05;
                    }
                    n += 1.0;
                }
            }
        }
        if n > 0.0 {
            *o = [(sum[0] / n) as f32, (sum[1] / n) as f32, (sum[2] / n) as f32];
        }
    }
    out
}
