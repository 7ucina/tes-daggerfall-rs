//! The world as a modern renderer draws it: what the original is about to
//! draw this frame, read out of its own state (an enhancement's; nothing
//! here writes the machine).
//!
//! `capture` runs where the renderer 12A870 is called (the engine's
//! answer), after the frame's object pass (82DF6) and ground pass (13E600)
//! have filled XnGine's queues:
//!
//! - **The camera**: XnGine's (x, y, z at C23C4; y grows downwards), the view
//!   matrix [136E24] (2.28 after the coordinates' x16; its rows carry the
//!   view's aspect) and the projection's patched immediates (poly.rs `imm`:
//!   1/z = 2^40 / z; column = (x xs 256 / z + xc) / 256, row = (y ys 256 /
//!   z + yc) / 256), the view's half width and height [CEA30]/[CEA34].
//! - **The models**: the object queue (8-byte entries from 13F784, [13F76C]
//!   of them, at most C8h): each entry's record +0 the model, +20h..+28h
//!   its world position, +2Ch..+34h its three headings. A vertex v of the
//!   model (in 256ths of a world unit) is at position + H v / 256 in the
//!   world, H the headings' matrix
//!   (137000 from the sine and cosine tables at 150200/150A00). The model
//!   (xnmodel.rs): +4 vertices, +8 planes, +30h the vertices (12 bytes),
//!   +3Ch the planes (a byte point count, +2 the texture: file << 7 |
//!   record, 100h and up textured; points from +8, 8 bytes, +0 the vertex's
//!   offset), +18h the planes' texture axes (18h bytes each: u's and v's,
//!   three dwords each). A point's texture place is the plane's origin (its
//!   +0Ch dword, shifted left 4 by 13FE15: u its low word, v the high) plus
//!   the axes dotted with its offset from the first point, over 2^33 (both
//!   in 16ths of a texel).
//! - **The flats** (billboards): the flats queue (8 bytes from 153C44,
//!   [154C48] of them, at most 200h): each surface's +0 picture (file << 7
//!   | record), +4Ch frame, +14h kind (4..7 upright: standing on its place;
//!   0..1 facing: centred on it), +44h scale (the picture's own added when
//!   drawn, 154E20), +50h..+58h its place in view space (256ths of a unit).
//! - **The ground** (`Ground`, kept from frame to frame while its maps
//!   stay the same): the loaded cells' maps (256 x 256 by tile, (z & FFh)
//!   << 8 | x & FFh): heights [C28BC] (bit 7 the tile's diagonal, the low 7
//!   a level of C29B8; world y minus it) and rotations
//!   [C28C4] (the ground texture's record in the low 6 bits, its turn in
//!   the top 2), the ground's texture file [C287F]; the cells loaded
//!   [C2893..].
//! - **The palette** and **the light**: the DAC, and the shade row
//!   12A4F0 patched into 155636 (none from the full level [13691D]).

use std::collections::HashMap;
use std::sync::Arc;

use crate::machine::Machine;

const CAMERA: u32 = 0xC_23C4;
const ORIGIN_Z: u32 = 0xC_23D4;
const VIEW: u32 = 0x13_6E24;
const PROJ: [u32; 4] = [0x15_84AD, 0x15_84B5, 0x15_84C3, 0x15_84CB];
const HALF_W: u32 = 0xC_EA30;
const HALF_H: u32 = 0xC_EA34;
const OBJECTS: u32 = 0x13_F76C;
const OBJECT_QUEUE: u32 = 0x13_F784;
const FLATS: u32 = 0x15_4C48;
const FLAT_QUEUE: u32 = 0x15_3C44;
const SIN: u32 = 0x15_0200;
const COS: u32 = 0x15_0A00;
const HEIGHTS: u32 = 0xC_28BC;
const ROTATIONS: u32 = 0xC_28C4;
const TILES: u32 = 0xC_28C0;
const FLAT_FILE: u32 = 0xC_287D;
const LEVELS: u32 = 0xC_29B8;
const GROUND_FILE: u32 = 0xC_287F;
const SLOTS: u32 = 0xC_2893;
const AREA: u32 = 0x17_89FA;
const LIGHT: u32 = 0x15_5636;
const FULL_LIGHT: u32 = 0x13_691D;

/// A vertex: world position (x, y, z; y down), texture place in texels,
/// and the picture (file << 7 | record; frame in the high half).
#[derive(Clone, Copy, Debug, Default)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
    pub pic: u32,
    /// The plane's own light (its +1 byte, shade levels added to the
    /// scene's: 15BC71 draws it unlit from the full level on - windows and
    /// lamps by night).
    pub glow: u8,
}

/// A model's mesh: its planes as triangles (three vertices each) in the
/// model's own space (world units), made once for its data's fingerprint.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub key: u64,
    pub verts: Vec<Vertex>,
}

/// A model placed: its mesh, world position and turn (rows).
#[derive(Clone, Debug)]
pub struct Instance {
    pub mesh: Arc<Mesh>,
    pub pos: [f64; 3],
    pub rot: [[f32; 3]; 3],
}

/// The meshes made so far, by fingerprint (kept by the capturer across
/// frames; cleared past MESHES_KEPT).
pub type Meshes = HashMap<u64, Arc<Mesh>>;
const MESHES_KEPT: usize = 4096;

/// A billboard: its world place, picture, frame, whether it stands on its
/// place (upright) or is centred on it, and its size scale (100h = 1).
#[derive(Clone, Copy, Debug)]
pub struct Billboard {
    pub pos: [f64; 3],
    pub pic: u32,
    pub frame: u32,
    pub upright: bool,
    pub scale: u32,
    /// The flat's own light (+44h's third byte, shade levels added to the
    /// scene's by 155610).
    pub glow: u8,
}

/// The view as the original projects it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Camera {
    pub pos: [f64; 3],
    /// World offset (x, y, z) to view space, rows (the aspect included).
    pub view: [[f64; 3]; 3],
    /// xs, xc, ys, yc as poly.rs's projection takes them.
    pub proj: [f64; 4],
    pub half_w: f64,
    pub half_h: f64,
}

/// One frame's world.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    pub camera: Camera,
    /// 1 outdoors, 2 a building, 3 a dungeon.
    pub area: u8,
    /// The models placed.
    pub models: Vec<Instance>,
    /// Other towns' buildings, out to kilometres (a modern renderer's
    /// distance: read by the engine's town reader), each town baked.
    pub towns: Vec<Arc<TownMesh>>,
    pub billboards: Vec<Billboard>,
    /// The palette (768 6-bit values) and the shade row's base (none at
    /// full light).
    pub dac: Vec<u8>,
    pub shade: Option<u32>,
    /// The screen (320 x 200, palette indices) just before and just after
    /// the original drew its view (the engine fills them): the sky behind,
    /// and what changes after it is the interface over the view.
    pub before: Vec<u8>,
    pub after: Vec<u8>,
    /// The shade row's 256 entries (the light's palette index for each),
    /// or none at full light.
    pub shade_row: Option<Vec<u8>>,
    /// The loaded cells' ground (outdoors), shared from frame to frame
    /// while its maps stay the same.
    pub ground: Option<Arc<Ground>>,
    /// The coarse land beyond it, out to kilometres (a modern renderer's
    /// distance; farview.rs `land`).
    pub land: Option<Arc<crate::farview::Land>>,
    /// The distant cells' ground about the loaded ones, grown as the
    /// original grows them (engine.rs `far_ground`: on a copy of the
    /// machine), each a 2 x 2 block of cells; the loaded cells among them
    /// are drawn from `ground`.
    pub far: Vec<Arc<Ground>>,
    /// The flats are drawn unshaded: the light at its full level, or a
    /// kind-8 light in the scene (155610 adds it until the full level).
    pub flats_unlit: bool,
    /// The sun's direction as the sky works it out (35129 at 1985C8: x, y
    /// down, z), toward the sun.
    pub sun: [f32; 3],
    /// The scene's point lights (136AF0's records, not the kind-8 ones; the
    /// player's own among them): world position, count (strength, at most
    /// 20h) and reach (world units: the square root of +14h, the squared
    /// distance 155610 lights within). Within it a light adds count x 256
    /// / distance shade levels (of 3Fh).
    pub lights: Vec<([f32; 3], f32, f32)>,
    /// The day sky's panorama (none by night or overcast, or where it
    /// doesn't reproduce the original's 320 columns): its two pictures
    /// (512 x rows each, side by side) and where the view sits in it.
    pub sky: Option<Arc<SkyPanorama>>,
    /// The pictures' clock [1343C0] (animated flats by the clock).
    pub clock: u32,
    /// The weather the original drew over the view (3533F): 0 none, 4 rain
    /// (C9CB9), 5 snow (C9A89); the screen just after it, and the pixels it
    /// changed (a modern renderer draws its own and leaves those out of the
    /// interface laid over).
    pub weather: u8,
    /// The sky's weather (sky.rs `weather_now`: the kind, 80h overcast).
    pub sky_weather: u8,
    /// The original's fog outdoors (fog.rs 50C23): where it starts and the
    /// view's far end (world units) and its colour (the background's
    /// palette entry), when it starts short of the far end - a fog, not
    /// the usual fade at the edge.
    pub fog: Option<(f32, f32, u8)>,
    pub weather_after: Vec<u8>,
    pub weather_drawn: Vec<bool>,
    /// The light's brightness: its level (0..3Fh, the shade row 12A4F0
    /// patches in) over the day's 1Fh.
    pub brightness: f32,
}

/// The sky's panorama, by day or night (sky.rs `DaySky`): the pictures A | B (1024
/// wide), their rows, and the view's place.
#[derive(Clone, Debug)]
pub struct SkyPanorama {
    pub texels: Vec<u8>,
    pub rows: u32,
    pub other: u32,
    pub start: u32,
    pub off_rows: u32,
    pub down: u32,
    pub fill: u8,
}

impl SkyPanorama {
    /// The colour at virtual screen column `x` (any), row `y`.
    pub fn at(&self, x: i32, y: u32) -> u8 {
        if y >= self.down {
            return self.fill;
        }
        // (the original leaves each picture's last column out at a seam:
        // 511 a picture, and the one after the fourth is never the second)
        let col = (self.start & 0x1FF) as i32 + x;
        let half = (self.start >> 9) as i32 + col.div_euclid(511);
        let half = if half == 4 { 4 } else { half & 3 };
        let pic = if half as u32 == self.other { 1 } else { 0 };
        let row = (self.off_rows + y).min(self.rows - 1);
        self.texels[(row * 1024 + pic * 512 + col.rem_euclid(511) as u32) as usize]
    }
}

/// The day sky's panorama as sky.rs last drew it, checked against the
/// original's screen `before` (its sky rows); `last` kept when the same.
pub fn panorama(m: &Machine, before: &[u8], last: Option<&Arc<SkyPanorama>>) -> Option<Arc<SkyPanorama>> {
    let d = crate::sky::last_day()?;
    let rows = 0x1_AA02u32 / 0x200;
    let make = |last: Option<&Arc<SkyPanorama>>| -> Option<Arc<SkyPanorama>> {
        let (a, b) = (d.pics[0] as usize, d.pics[1] as usize);
        let n = (rows * 512) as usize;
        let (pa, pb) = (m.mem.get(a..a + n)?, m.mem.get(b..b + n)?);
        if let Some(l) = last {
            let same = (0..rows as usize).all(|r| l.texels[r * 1024..r * 1024 + 512] == pa[r * 512..r * 512 + 512]
                && l.texels[r * 1024 + 512..r * 1024 + 1024] == pb[r * 512..r * 512 + 512]);
            if same {
                return Some(Arc::new(SkyPanorama { start: d.start, off_rows: d.off_rows, down: d.down, other: d.other, fill: d.fill, texels: l.texels.clone(), rows }));
            }
        }
        let mut texels = vec![0u8; (rows * 1024) as usize];
        for r in 0..rows as usize {
            texels[r * 1024..r * 1024 + 512].copy_from_slice(&pa[r * 512..r * 512 + 512]);
            texels[r * 1024 + 512..r * 1024 + 1024].copy_from_slice(&pb[r * 512..r * 512 + 512]);
        }
        Some(Arc::new(SkyPanorama { texels, rows, other: d.other, start: d.start, off_rows: d.off_rows, down: d.down, fill: d.fill }))
    };
    let p = make(last)?;
    // it must give the original's sky where it drew it
    let n = d.down.min(200);
    let ok = before.len() == 64000 && (0..n).step_by(7).all(|y| (0..320).step_by(13).all(|x| p.at(x, y) == before[(y * 320 + x as u32) as usize]));
    ok.then_some(p)
}

/// The screen [143550] as it stands (320 x 200).
pub fn screen(m: &Machine) -> Vec<u8> {
    let at = m.r32(crate::render::SCREEN) as usize;
    m.mem.get(at..at + 320 * 200).map_or_else(|| vec![0; 320 * 200], |s| s.to_vec())
}

impl Camera {
    /// A world point to the screen (column, row, view z), the original's
    /// way.
    pub fn project(&self, p: [f64; 3]) -> Option<[f64; 3]> {
        let d = [p[0] - self.pos[0], p[1] - self.pos[1], p[2] - self.pos[2]];
        let v = |r: usize| self.view[r][0] * d[0] + self.view[r][1] * d[1] + self.view[r][2] * d[2];
        let (x, y, z) = (v(0), v(1), v(2));
        if z <= 1.0 {
            return None;
        }
        let [xs, xc, ys, yc] = self.proj;
        Some([(x * xs * 256.0 / z + xc) / 256.0, (y * ys * 256.0 / z + yc) / 256.0, z])
    }
}

fn s(m: &Machine, a: u32) -> f64 {
    m.r32(a) as i32 as f64
}

/// The headings' matrix (137000), in floating point from the same tables.
fn headings(m: &Machine, a: u32, b: u32, c: u32) -> [[f64; 3]; 3] {
    let t = |base: u32, x: u32| s(m, base + ((x & 0x7FF) << 2)) / (1u64 << 28) as f64;
    let (sp, cp) = (t(SIN, a), t(COS, a));
    let (ss, cs) = (t(SIN, b), t(COS, b));
    let (sd, cd) = (t(SIN, c), t(COS, c));
    let k0 = sd * ss;
    let k1 = ss * cd;
    let k2 = sp * cs;
    [
        [sp * k0 + cd * cs, -sd * cp, sd * k2 - k1],
        [-sp * k1 + sd * cs, cp * cd, -cd * k2 - k0],
        [ss * cp, sp, cp * cs],
    ]
}

/// The frame's world, read out of the machine (see the module doc);
/// `last` the previous frame's ground, kept when the maps are the same.
pub fn capture(m: &Machine, dac: &[u8], last: Option<&Arc<Ground>>, meshes: &mut Meshes) -> Scene {
    let mut sc = Scene { area: m.r8(AREA), dac: dac.to_vec(), ..Scene::default() };
    let mut view = [[0f64; 3]; 3];
    for (i, v) in view.iter_mut().flatten().enumerate() {
        *v = s(m, VIEW + 4 * i as u32) / (1u64 << 28) as f64;
    }
    sc.camera = Camera {
        pos: [s(m, CAMERA), s(m, CAMERA + 4), s(m, CAMERA + 8)],
        view,
        proj: PROJ.map(|a| m.r32(a) as f64),
        half_w: s(m, HALF_W),
        half_h: s(m, HALF_H),
    };
    let light = m.r32(LIGHT);
    sc.shade = (light < m.r32(FULL_LIGHT)).then_some(light & !0xFF);
    sc.shade_row = sc.shade.and_then(|b| m.mem.get(b as usize..b as usize + 256).map(|r| r.to_vec()));
    sc.clock = m.r32(0x13_43C0);
    sc.sky_weather = crate::sky::weather_now(m);
    let (far, start) = (m.r32(crate::fog::FAR) >> 8, m.r32(crate::fog::FOG_START));
    if sc.area == 1 && (start as i32).wrapping_add(0x200) < far as i32 {
        sc.fog = Some((start as f32, far as f32, m.r8(crate::fog::BACKGROUND)));
    }
    sc.sun = [s(m, 0x19_85C8) as f32, s(m, 0x19_85CC) as f32, s(m, 0x19_85D0) as f32];
    // the light's level: its shade row (the full level 3Fh at [13691D]),
    // over the day's 1Fh
    let full = m.r32(FULL_LIGHT);
    let level = ((light as i64 - (full as i64 - 0x3F00)) >> 8).clamp(0, 0x3F);
    sc.brightness = level as f32 / 31.0;
    let n = (m.r32(0x13_690D) as i32).clamp(0, 0x20) as u32;
    for i in 0..n {
        let r = 0x13_6540 + 0x1D * i;
        if m.r32(r + 0x18) != 8 && m.r32(r + 0xC) as i32 > 0 {
            let reach = (m.r32(r + 0x14) as i32).max(0) as f32;
            sc.lights.push(([s(m, r) as f32, s(m, r + 4) as f32, s(m, r + 8) as f32], m.r32(r + 0xC) as f32, reach.sqrt()));
        }
    }
    sc.flats_unlit = sc.shade.is_none()
        || (0..n).any(|i| m.r32(0x13_6540 + 0x1D * i + 0x18) == 8 && m.r32(0x13_6540 + 0x1D * i + 0xC) as i32 > 0);
    models_skipping(m, &mut sc, &[], meshes);
    billboards(m, &mut sc);
    if sc.area == 1 {
        sc.ground = match last {
            Some(l) if l.same(m) => Some(l.clone()),
            _ => Ground::read(m).map(Arc::new),
        };
    }
    sc
}

/// The object queue's records (to skip them in a second capture).
pub fn queued_models(m: &Machine) -> Vec<u32> {
    (0..m.r32(OBJECTS).min(0xC7)).map(|i| m.r32(OBJECT_QUEUE + 8 * i + 4)).collect()
}

/// The models of the object queue (those in `skip` left out) into `sc`.
pub fn models_into(m: &Machine, sc: &mut Scene, skip: &[u32], meshes: &mut Meshes) {
    models_skipping(m, sc, skip, meshes);
}

/// The flats queue's billboards (those already in `sc` left out) into it.
pub fn billboards_into(m: &Machine, sc: &mut Scene) {
    let had = sc.billboards.len();
    // the flats' places are in the pass's own view (a wider one, maybe)
    let mut camera = sc.camera;
    for (i, v) in camera.view.iter_mut().flatten().enumerate() {
        *v = s(m, VIEW + 4 * i as u32) / (1u64 << 28) as f64;
    }
    let mut far = Scene { camera, ..Scene::default() };
    billboards(m, &mut far);
    let near: Vec<(u32, [i64; 3])> =
        sc.billboards[..had].iter().map(|b| (b.pic, b.pos.map(|v| v as i64))).collect();
    sc.billboards.extend(far.billboards.into_iter().filter(|b| !near.contains(&(b.pic, b.pos.map(|v| v as i64)))));
}

fn models_skipping(m: &Machine, sc: &mut Scene, skip: &[u32], meshes: &mut Meshes) {
    let n = m.r32(OBJECTS).min(0xC7);
    let len = m.mem.len() as u32;
    if meshes.len() > MESHES_KEPT {
        meshes.clear();
    }
    for i in 0..n {
        let rec = m.r32(OBJECT_QUEUE + 8 * i + 4);
        if rec == 0 || rec + 0x38 > len || skip.contains(&rec) {
            continue;
        }
        let model = m.r32(rec);
        if model == 0 || model + 0x40 > len {
            continue;
        }
        let Some(key) = fingerprint(m, model) else { continue };
        let mesh = meshes.entry(key).or_insert_with(|| Arc::new(Mesh { key, verts: mesh(m, model) })).clone();
        let h = headings(m, m.r32(rec + 0x2C), m.r32(rec + 0x30), m.r32(rec + 0x34));
        sc.models.push(Instance {
            mesh,
            pos: [s(m, rec + 0x20), s(m, rec + 0x24), s(m, rec + 0x28)],
            rot: h.map(|r| r.map(|v| v as f32)),
        });
    }
}

/// A town's buildings baked into one mesh: their triangles placed (turned
/// and moved) about `origin`, the town's place.
#[derive(Clone, Debug, Default)]
pub struct TownMesh {
    pub id: u32,
    pub origin: [f64; 3],
    pub verts: Vec<Vertex>,
    /// The pictures its triangles use.
    pub pics: Vec<u32>,
    /// Its blocks' ground (streets, yards), to lay over the distant ground
    /// under it (`Ground::with_blocks`).
    pub ground: Vec<crate::townblock::BlockGround>,
}

impl TownMesh {
    /// The instances baked about the first one's place.
    pub fn bake(id: u32, instances: &[Instance]) -> TownMesh {
        let origin = instances.first().map_or([0.0; 3], |i| i.pos);
        let mut verts = Vec::with_capacity(instances.iter().map(|i| i.mesh.verts.len()).sum());
        for i in instances {
            let t = [(i.pos[0] - origin[0]) as f32, (i.pos[1] - origin[1]) as f32, (i.pos[2] - origin[2]) as f32];
            let r = i.rot;
            for v in &i.mesh.verts {
                let p = v.pos;
                let w = [0, 1, 2].map(|k| r[k][0] * p[0] + r[k][1] * p[1] + r[k][2] * p[2] + t[k]);
                verts.push(Vertex { pos: w, ..*v });
            }
        }
        let mut pics: Vec<u32> = verts.iter().map(|v| v.pic).collect();
        pics.sort_unstable();
        pics.dedup();
        TownMesh { id, origin, verts, pics, ground: Vec::new() }
    }
}

/// The model at `model` placed at `pos` with the headings `heads` (137000's
/// three), its mesh made or found in `meshes`.
pub fn instance(m: &Machine, model: u32, pos: [f64; 3], heads: [u32; 3], meshes: &mut Meshes) -> Option<Instance> {
    if model == 0 || model as usize + 0x40 > m.mem.len() {
        return None;
    }
    let key = fingerprint(m, model)?;
    let mesh = meshes.entry(key).or_insert_with(|| Arc::new(Mesh { key, verts: mesh(m, model) })).clone();
    let h = headings(m, heads[0], heads[1], heads[2]);
    Some(Instance { mesh, pos, rot: h.map(|r| r.map(|v| v as f32)) })
}

/// The model's data's fingerprint: its header, vertices, texture axes and
/// planes (the frame an animated one shows is in its header); None where
/// the model doesn't fit in memory.
fn fingerprint(m: &Machine, model: u32) -> Option<u64> {
    let len = m.mem.len();
    let at = |o: u32| model.wrapping_add(m.r32(model + o)) as usize;
    let (nv, np) = (m.r32(model + 4) as usize, (m.r32(model + 8) as usize).min(0x1000));
    // the planes' end, walked
    let mut p = at(0x3C);
    for _ in 0..np {
        p += 8 + 8 * *m.mem.get(p)? as usize;
    }
    let mut h = 0xCBF2_9CE4_8422_2325u64 ^ model as u64;
    let mut eat = |r: std::ops::Range<usize>| -> Option<()> {
        for w in m.mem.get(r.start..r.end.min(len))?.chunks(8) {
            let mut b = [0u8; 8];
            b[..w.len()].copy_from_slice(w);
            h = (h ^ u64::from_le_bytes(b)).wrapping_mul(0x100_0000_01B3).rotate_left(29);
        }
        Some(())
    };
    let m0 = model as usize;
    eat(m0..m0 + 0x40)?;
    eat(at(0x30)..at(0x30) + nv.min(0x10000) * 12)?;
    eat(at(0x18)..at(0x18) + np * 0x18)?;
    eat(at(0x3C)..p)?;
    Some(h)
}

/// The model's textured planes as triangles in its own space (world units),
/// each point's texture place from its plane's origin and axes.
fn mesh(m: &Machine, model: u32) -> Vec<Vertex> {
    let len = m.mem.len() as u32;
    let verts = model.wrapping_add(m.r32(model + 0x30));
    let axes = model.wrapping_add(m.r32(model + 0x18));
    let mut p = model.wrapping_add(m.r32(model + 0x3C));
    let planes = m.r32(model + 8).min(0x1000);
    let mut out = Vec::new();
    let model_v = |m: &Machine, off: u32| -> Option<[f64; 3]> {
        let a = verts.wrapping_add(off);
        (a + 12 <= len).then(|| [s(m, a), s(m, a + 4), s(m, a + 8)])
    };
    for k in 0..planes {
        if p + 8 > len {
            break;
        }
        let count = m.r8(p) as u32;
        let tex = m.r16(p + 2) as u32;
        if count >= 3 && p + 8 + 8 * count <= len && tex >= 0x100 {
            let ax = axes + 0x18 * k;
            let au = [s(m, ax), s(m, ax + 4), s(m, ax + 8)];
            let av = [s(m, ax + 0xC), s(m, ax + 0x10), s(m, ax + 0x14)];
            let origin = m.r32(p + 0xC) >> 4;
            let (u0, v0) = ((origin & 0xFFFF) as u16 as i16 as f64, ((origin >> 16) as u16) as i16 as f64);
            if let Some(v0p) = model_v(m, m.r32(p + 8)) {
                let mut pts = Vec::with_capacity(count as usize);
                for j in 0..count {
                    let Some(mv) = model_v(m, m.r32(p + 8 + 8 * j)) else { break };
                    let d = [mv[0] - v0p[0], mv[1] - v0p[1], mv[2] - v0p[2]];
                    let dot = |a: [f64; 3]| (a[0] * d[0] + a[1] * d[1] + a[2] * d[2]) / (1u64 << 33) as f64;
                    let uv = [((u0 + dot(au)) / 16.0) as f32, ((v0 + dot(av)) / 16.0) as f32];
                    // the vertices are in 256ths of a world unit
                    let pos = [(mv[0] / 256.0) as f32, (mv[1] / 256.0) as f32, (mv[2] / 256.0) as f32];
                    pts.push(Vertex { pos, uv, pic: tex, glow: m.r8(p + 1) });
                }
                // a fan from the first point
                for j in 1..pts.len().saturating_sub(1) {
                    out.extend([pts[0], pts[j], pts[j + 1]]);
                }
            }
        }
        p = p.wrapping_add(8 + 8 * count);
    }
    out
}

fn billboards(m: &Machine, sc: &mut Scene) {
    let n = m.r32(FLATS).min(0x200);
    let len = m.mem.len() as u32;
    let Some(inv) = invert(&sc.camera.view) else { return };
    for i in 0..n {
        let surf = m.r32(FLAT_QUEUE + 8 * i + 4);
        if surf == 0 || surf + 0x5C > len {
            continue;
        }
        let v = [s(m, surf + 0x50), s(m, surf + 0x54), s(m, surf + 0x58)];
        // view space in 256ths of a world unit, as the models' offsets
        let d: Vec<f64> = (0..3).map(|r| (inv[r][0] * v[0] + inv[r][1] * v[1] + inv[r][2] * v[2]) / 256.0).collect();
        let c = sc.camera.pos;
        let kind = m.r32(surf + 0x14) & 0x1F;
        sc.billboards.push(Billboard {
            pos: [c[0] + d[0], c[1] + d[1], c[2] + d[2]],
            pic: m.r32(surf) & 0xFFFF,
            frame: m.r32(surf + 0x4C),
            upright: (4..=7).contains(&kind),
            scale: m.r32(surf + 0x44) & 0xFFFF,
            glow: (m.r32(surf + 0x44) >> 16) as u8,
        });
    }
}

/// The loaded cells' ground: its maps as the frame found them.
#[derive(Clone, Debug)]
pub struct Ground {
    pub heights: Vec<u8>,
    pub rotations: Vec<u8>,
    /// The tile map [C28C0] (a tile's top six bits 1..21h: a nature flat,
    /// 13E69C) and the nature flats' texture file [C287D] (none at 0 or 1).
    pub tiles: Vec<u8>,
    pub flat_file: u32,
    pub slots: [u32; 4],
    pub levels: Vec<f32>,
    /// The terrain mode's level per height map entry (relief.rs), when on.
    pub relief: Option<Vec<f32>>,
    pub origin_z: f64,
    pub file: u32,
    /// The maps' fingerprint (a new mesh when it changes).
    pub key: u64,
}

/// A tile's corners' places in its picture (texels), by the turn in the
/// rotation map's top two bits.
fn turned(r: u8) -> [[f32; 2]; 4] {
    let q = [[0.0, 0.0], [64.0, 0.0], [0.0, 64.0], [64.0, 64.0]];
    match r >> 6 {
        0 => q,
        1 => [q[2], q[0], q[3], q[1]],
        2 => [q[3], q[2], q[1], q[0]],
        _ => [q[1], q[3], q[0], q[2]],
    }
}

/// A ground tile (`Ground::tile`): its corners' heights, its split, its
/// picture and the corners' places in that.
pub type GroundTile = ([f32; 4], bool, u32, [[f32; 2]; 4]);

impl Ground {
    /// Are the machine's maps (and the files they name) still these?
    fn same(&self, m: &Machine) -> bool {
        let at = |a: u32| m.r32(a) as usize;
        let eq = |a: u32, v: &[u8]| m.mem.get(at(a)..at(a) + 0x1_0000).is_some_and(|x| x == v);
        eq(HEIGHTS, &self.heights)
            && eq(ROTATIONS, &self.rotations)
            && eq(TILES, &self.tiles)
            && self.slots == [0, 1, 2, 3].map(|i| m.r32(SLOTS + 4 * i))
            && self.file == m.r16(GROUND_FILE) as u32
            && self.flat_file == m.r16(FLAT_FILE) as u32
    }

    /// These maps with town blocks' ground laid over them, as 88551 lays a
    /// loaded town's (the distant towns' streets and yards on the ground
    /// grown for them).
    pub fn with_blocks(&self, blocks: &[crate::townblock::BlockGround]) -> Ground {
        let mut g = self.clone();
        for b in blocks {
            // (88551's rows: from z's whole tile back from the map's z
            // origin; a corner whose low 15 bits are 1, from 2 less, 15 rows)
            let (z, rows) = if b.z & 0x7FFF == 1 { (b.z.wrapping_sub(2), 0xF0) } else { (b.z, 0x100) };
            let (x0, z0) = ((b.x >> 8) as i64, (self.origin_z as i64 >> 8) - (z >> 8) as i64);
            for i in 0..rows {
                let (tx, tz) = (x0 + (i % 16) as i64, z0 + (i / 16) as i64);
                let k = ((tz as usize & 0xFF) << 8) | (tx as usize & 0xFF);
                let v = b.ground[i];
                if v != 0xFF && v & 0x3F < 0x38 {
                    g.rotations[k] = v;
                }
                let w = b.scenery[i];
                if w == 0xFF {
                    g.tiles[k] &= 3;
                } else if w >> 2 < 0x21 {
                    g.tiles[k] = w;
                }
            }
        }
        g
    }

    /// The level of the height map's entry `i` (the terrain mode's where
    /// it shapes).
    fn level(&self, i: usize) -> f32 {
        match &self.relief {
            Some(r) => r[i],
            None => self.levels[(self.heights[i] & 0x7F) as usize],
        }
    }

    pub fn read(m: &Machine) -> Option<Ground> {
        let (hm, rm) = (m.r32(HEIGHTS) as usize, m.r32(ROTATIONS) as usize);
        let heights = m.mem.get(hm..hm + 0x1_0000)?.to_vec();
        let rotations = m.mem.get(rm..rm + 0x1_0000)?.to_vec();
        let tm = m.r32(TILES) as usize;
        let tiles = m.mem.get(tm..tm + 0x1_0000)?.to_vec();
        let flat_file = m.r16(FLAT_FILE) as u32;
        let slots = [0, 1, 2, 3].map(|i| m.r32(SLOTS + 4 * i));
        let levels: Vec<f32> = (0..128).map(|b| s(m, LEVELS + 4 * b) as f32).collect();
        let file = m.r16(GROUND_FILE) as u32;
        let mut key = 0xCBF2_9CE4_8422_2325u64;
        for v in [&heights, &rotations, &tiles] {
            for w in v.chunks_exact(8) {
                key = (key ^ u64::from_le_bytes(w.try_into().unwrap())).wrapping_mul(0x100_0000_01B3).rotate_left(29);
            }
        }
        for v in slots {
            key = (key ^ v as u64).wrapping_mul(0x100_0000_01B3);
        }
        key ^= (file as u64) << 40 ^ (flat_file as u64) << 52;
        let relief = crate::relief::map_levels(m);
        Some(Ground { heights, rotations, tiles, flat_file, slots, levels, relief, origin_z: s(m, ORIGIN_Z), file, key })
    }

    /// The loaded cells' nature flats as 13E69C stands them (upright on the
    /// tile's corner, record = the tile's top six bits less one), with the
    /// tile each stands on (x, flipped z).
    pub fn trees(&self) -> Vec<(Billboard, (i64, i64))> {
        self.trees_of(None)
    }

    /// `trees`, of the one loaded cell `only` where given.
    pub fn trees_of(&self, only: Option<u32>) -> Vec<(Billboard, (i64, i64))> {
        if self.flat_file <= 1 {
            return Vec::new();
        }
        let mut out = Vec::new();
        for &c in self.slots.iter().filter(|&&c| c != 0xFFFF_FFFF && only.is_none_or(|o| o == c)) {
            let (cx, cz) = ((c % 1000) as i64 * 128, (c / 1000) as i64 * 128);
            for tz in cz..cz + 128 {
                for tx in cx..cx + 128 {
                    let i = ((tz as usize & 0xFF) << 8) | (tx as usize & 0xFF);
                    let t = (self.tiles[i] >> 2) as u32;
                    if t == 0 || t > 0x21 {
                        continue;
                    }
                    let y = -self.level(i);
                    let b = Billboard {
                        pos: [(tx * 256) as f64, y as f64, self.origin_z - (tz * 256) as f64],
                        pic: (self.flat_file << 7) | (t - 1),
                        frame: 0,
                        upright: true,
                        scale: 0x100,
                        glow: 0,
                    };
                    out.push((b, (tx, tz)));
                }
            }
        }
        out
    }

    /// The loaded tile (x, flipped z): its corners' heights (y down; the
    /// first, x + 1, z + 1, both), whether it splits from its second corner
    /// to its third, its ground picture and the corners' places in it; None
    /// where a corner is not loaded.
    pub fn tile(&self, tx: i64, tz: i64) -> Option<GroundTile> {
        let loaded = |x: i64, z: i64| self.slots.iter().any(|&c| c != 0xFFFF_FFFF && (c % 1000) as i64 == x >> 7 && (c / 1000) as i64 == z >> 7);
        let idx = |x: i64, z: i64| ((z as usize & 0xFF) << 8) | (x as usize & 0xFF);
        let at = [(tx, tz), (tx + 1, tz), (tx, tz + 1), (tx + 1, tz + 1)];
        if !at.iter().all(|c| loaded(c.0, c.1)) {
            return None;
        }
        let i = idx(tx, tz);
        let r = self.rotations[i];
        Some((at.map(|c| -self.level(idx(c.0, c.1))), self.heights[i] & 0x80 != 0, (self.file << 7) | (r & 0x3F) as u32, turned(r)))
    }

    /// The ground as triangles, two a tile (split along the diagonal bit
    /// 7 of its first corner picks), textured by the rotation map's record
    /// and turn; positions relative to the returned world origin (the loaded
    /// area's first corner), for precision.
    pub fn mesh(&self) -> ([f64; 3], Vec<Vertex>) {
        self.mesh_of(None, 1)
    }

    /// `mesh`, of the one loaded cell `only` where given (skirted all
    /// round), its quads `step` tiles a side (1, 2, 4..: the tile at a quad's
    /// first corner its texture, repeated over it).
    pub fn mesh_of(&self, only: Option<u32>, step: i64) -> ([f64; 3], Vec<Vertex>) {
        // (y is down: the skirt's depth under the edge, world units)
        const SKIRT: f32 = 6000.0;
        let width = 1000u32;
        let all: Vec<(i64, i64)> = self
            .slots
            .iter()
            .filter(|&&c| c != 0xFFFF_FFFF)
            .map(|&c| ((c % width) as i64 * 128, (c / width) as i64 * 128))
            .collect();
        let cells: Vec<(i64, i64)> = match only {
            Some(c) => vec![((c % width) as i64 * 128, (c / width) as i64 * 128)],
            None => all.clone(),
        };
        let Some(&(x0, z0)) = cells.iter().min() else { return ([0.0; 3], Vec::new()) };
        let (x0, z0) = (cells.iter().map(|c| c.0).min().unwrap_or(x0), cells.iter().map(|c| c.1).min().unwrap_or(z0));
        let origin = [(x0 * 256) as f64, 0.0, self.origin_z - (z0 * 256) as f64];
        let loaded = |tx: i64, tz: i64| all.iter().any(|&(cx, cz)| (cx..cx + 128).contains(&tx) && (cz..cz + 128).contains(&tz));
        let drawn = |tx: i64, tz: i64| cells.iter().any(|&(cx, cz)| (cx..cx + 128).contains(&tx) && (cz..cz + 128).contains(&tz));
        let idx = |tx: i64, tz: i64| ((tz as usize & 0xFF) << 8) | (tx as usize & 0xFF);
        // a corner past the loaded cells (the last row and column's far
        // side): the nearest loaded one's (with the terrain mode's rise there)
        let corner = |tx: i64, tz: i64| -> [f32; 3] {
            let level = if loaded(tx, tz) {
                self.level(idx(tx, tz))
            } else {
                // (the nearest loaded corner's own ground, the rise here)
                let (ix, iz) = if loaded(tx - 1, tz) { (tx - 1, tz) } else if loaded(tx, tz - 1) { (tx, tz - 1) } else { (tx - 1, tz - 1) };
                let i = idx(ix, iz);
                match &self.relief {
                    Some(_) => (self.levels[(self.heights[i] & 0x7F) as usize] + crate::relief::tile(tx, tz).unwrap_or(0.0)).round(),
                    None => self.level(i),
                }
            };
            [((tx - x0) * 256) as f32, -level, -(((tz - z0) * 256) as f32)]
        };
        let mut out = Vec::with_capacity(cells.len() * (128 * 128 * 6) / (step * step) as usize);
        let k = step as f32;
        for &(cx, cz) in &cells {
            for tz in (cz..cz + 128).step_by(step as usize) {
                for tx in (cx..cx + 128).step_by(step as usize) {
                    let i = idx(tx, tz);
                    let rot = self.rotations[i];
                    let pic = (self.file << 7) | (rot & 0x3F) as u32;
                    let uv = turned(rot).map(|q| [q[0] * k, q[1] * k]);
                    let c = [corner(tx, tz), corner(tx + step, tz), corner(tx, tz + step), corner(tx + step, tz + step)];
                    let v = |k: usize| Vertex { pos: c[k], uv: uv[k], pic, glow: 0 };
                    if self.heights[i] & 0x80 != 0 {
                        out.extend([v(0), v(1), v(2), v(1), v(3), v(2)]);
                    } else {
                        out.extend([v(0), v(1), v(3), v(0), v(3), v(2)]);
                    }
                    // a skirt hung under the loaded ground's edge, so no
                    // gap shows between it and the coarse land beyond
                    for (a, b, across) in [(0, 1, (tx, tz - 1)), (1, 3, (tx + step, tz)), (3, 2, (tx, tz + step)), (2, 0, (tx - 1, tz))] {
                        if !drawn(across.0, across.1) {
                            let low = |k: usize| Vertex { pos: [c[k][0], c[k][1] + SKIRT, c[k][2]], uv: uv[k], pic, glow: 0 };
                            out.extend([v(a), v(b), low(b), v(a), low(b), low(a)]);
                        }
                    }
                }
            }
        }
        (origin, out)
    }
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

/// A picture: size, its record's scale (the world units per texel x 100h
/// less 100h, as 154E20 adds it) and texels (0 clear).
#[derive(Clone, Debug)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub scale: i32,
    /// Frame 0's texels (w x h).
    pub px: Vec<u8>,
    /// An animated record's frames past the first (each w x h; the
    /// record's own size), and its frame time (clock ticks a frame).
    pub frames: Vec<Vec<u8>>,
    pub frame_time: u32,
}

impl Picture {
    /// The frame 135D00 shows for its argument `arg` (negative: by the
    /// clock [1343C0] over the frame time) at `clock`.
    pub fn frame_index(&self, arg: u32, clock: u32) -> usize {
        let n = self.frames.len() + 1;
        if n == 1 {
            return 0;
        }
        let f = if (arg as i32) < 0 { clock / self.frame_time.max(1) } else { arg };
        f as usize % n
    }

    /// Frame `k`'s texels.
    pub fn texels(&self, k: usize) -> &[u8] {
        if k == 0 { &self.px } else { self.frames.get(k - 1).map_or(&self.px, |f| f) }
    }
}

/// The game's TEXTURE.nnn files' pictures, read from disk and kept. Made
/// with `background`, a file is read on a thread of its own the first time
/// it is asked for (`get` answers none until it has come: a renderer's frame
/// never waits on the disk); by default, there and then.
#[derive(Default)]
pub struct Pictures {
    files: HashMap<u32, Vec<Option<Picture>>>,
    loader: Option<Loader>,
}

/// The reader thread: files asked for, and files read.
struct Loader {
    ask: std::sync::mpsc::Sender<u32>,
    read: std::sync::mpsc::Receiver<(u32, Vec<Option<Picture>>)>,
    asked: std::collections::HashSet<u32>,
}

impl Pictures {
    /// Pictures whose files are read on a thread of their own.
    pub fn background() -> Pictures {
        let (ask, rx) = std::sync::mpsc::channel::<u32>();
        let (tx, read) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for file in rx {
                if tx.send((file, read_texture_file(file))).is_err() {
                    return;
                }
            }
        });
        Pictures { files: HashMap::new(), loader: Some(Loader { ask, read, asked: Default::default() }) }
    }

    /// Is picture `pic`'s file in (asking for it if not)?
    pub fn ready(&mut self, pic: u32) -> bool {
        let file = pic >> 7;
        if let Some(l) = self.loader.as_mut() {
            while let Ok((f, recs)) = l.read.try_recv() {
                self.files.insert(f, recs);
            }
            if !self.files.contains_key(&file) {
                if l.asked.insert(file) {
                    let _ = l.ask.send(file);
                }
                return false;
            }
            return true;
        }
        self.files.entry(file).or_insert_with(|| read_texture_file(file));
        true
    }

    /// Are all of `pics`' files in (asking for those not)?
    pub fn all_ready(&mut self, pics: impl IntoIterator<Item = u32>) -> bool {
        pics.into_iter().fold(true, |all, p| self.ready(p) && all)
    }

    /// The picture `pic` (file << 7 | record), frame 0; none while its file
    /// is still being read.
    pub fn get(&mut self, pic: u32) -> Option<&Picture> {
        if !self.ready(pic) {
            return None;
        }
        let (file, rec) = (pic >> 7, (pic & 0x7F) as usize);
        self.files.get(&file)?.get(rec).and_then(|p| p.as_ref())
    }
}

/// TEXTURE.nnn's records: 256-byte rows from each record's data offset;
/// frames past the first (run-length coded) are not read.
fn read_texture_file(file: u32) -> Vec<Option<Picture>> {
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
            if w == 0 || h == 0 || w > 256 || data > d.len() {
                return None;
            }
            let frames_n = r16(rec + 0x14).max(1) as usize;
            let scale = r16(rec + 24) as i32;
            if frames_n > 1 {
                // the frames' offsets (from the data) and run-length rows
                // (136282: per row, zeros then literal bytes until its width)
                let mut all = Vec::with_capacity(frames_n);
                for f in 0..frames_n {
                    let src = data + r32(data + 4 * f);
                    let (fw, fh) = (r16(src).max(0) as usize, r16(src + 2).max(0) as usize);
                    let mut px = vec![0u8; w * h];
                    let mut at = src + 4;
                    for y in 0..fh {
                        let mut x = 0;
                        while x < fw {
                            let (Some(&z), Some(&n)) = (d.get(at), d.get(at + 1)) else { break };
                            let (z, n) = (z as usize, n as usize);
                            x += z;
                            for i in 0..n {
                                if y < h && x + i < w {
                                    px[y * w + x + i] = d.get(at + 2 + i).copied().unwrap_or(0);
                                }
                            }
                            at += 2 + n;
                            x += n;
                            if z == 0 && n == 0 {
                                break;
                            }
                        }
                    }
                    all.push(px);
                }
                let px = all.remove(0);
                return Some(Picture { w, h, scale, px, frames: all, frame_time: r16(rec + 0x16).max(1) as u32 });
            }
            if data + (h - 1) * 256 + w > d.len() {
                return None;
            }
            let px = (0..h).flat_map(|y| d[data + y * 256..data + y * 256 + w].to_vec()).collect();
            Some(Picture { w, h, scale, px, frames: Vec::new(), frame_time: 1 })
        })
        .collect()
}
