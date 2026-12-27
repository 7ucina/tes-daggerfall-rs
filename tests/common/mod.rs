//! Shared test setup: the player's FALL.EXE, or skip.
#![allow(dead_code)]

use daggerfall::exe::Image;
use daggerfall::machine::Machine;

/// The image. A missing FALL.EXE fails the test (silent skips hid broken
/// worktrees in the Arena port) unless DAGGER_SKIP is set.
pub fn image() -> Option<Image> {
    let p = Image::path();
    match Image::load(&p) {
        Ok(i) => Some(i),
        Err(e) if std::env::var_os("DAGGER_SKIP").is_some() => {
            eprintln!("skipping: {} ({e})", p.display());
            None
        }
        Err(e) => panic!("{}: {e}; set DAGGER_EXE (or DAGGER_SKIP=1)", p.display()),
    }
}

pub fn machine() -> Option<Machine> {
    image().map(|i| Machine::new(&i))
}

/// Run a port routine as the original runs it: one guard around the whole
/// call, so a fault inside any nested guard keeps the machine stopped to
/// the end (later writes rolled back, later calls skipped - see `log`) and
/// the result is None when a fault latched, even where the port's caller
/// carried on past a nested guard's None. The original never returns
/// from a fault.
pub fn run<T>(m: &mut Machine, f: impl FnOnce(&mut Machine) -> Option<T>) -> Option<T> {
    let r = m.guard(f).flatten();
    if m.latched() { None } else { r }
}

/// Push a call log line unless the machine has stopped at a fault: the
/// original made no calls after its faulting instruction.
pub fn log(m: &Machine, calls: &mut Vec<String>, s: String) {
    if !m.stopped() {
        calls.push(s);
    }
}

/// A call time passing (time.rs, run for real) routes to `call`, logged
/// as harness/timestubs.py logs the stubs: "addr args..." (hex). Every
/// stub answers 0 (4C274's no quest).
pub fn time_call(log: &mut Vec<String>, addr: u32, args: &[u32]) -> u32 {
    let mut s = format!("{addr:x}");
    for a in args {
        s += &format!(" {a:x}");
    }
    log.push(s);
    0
}

/// timestubs.time_digest: the log's length and digest, "count:digest".
pub fn time_digest(log: &[String]) -> String {
    format!("{}:{:08x}", log.len(), fnv(log.join("\n").as_bytes()))
}

pub fn fnv(b: &[u8]) -> u32 {
    b.iter().fold(0x811C_9DC5u32, |h, &x| (h ^ x as u32).wrapping_mul(0x0100_0193))
}

/// harness/fill.py: low bytes of successive splitmix64 outputs.
pub fn fill(seed: u64, n: usize) -> Vec<u8> {
    let mut s = seed;
    (0..n)
        .map(|_| {
            s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            (z ^ (z >> 31)) as u8
        })
        .collect()
}

pub fn hex(s: &str) -> u32 {
    u32::from_str_radix(s, 16).unwrap()
}

/// harness/fill.py Bufs: buffer k is fill(seed0 + k), then the line's
/// overrides "k+off:size=val,..." (hex; "-" for none).
pub fn bufs(seed0: u64, sizes: &[usize], over: &str) -> Vec<Vec<u8>> {
    let mut b: Vec<Vec<u8>> = sizes.iter().enumerate().map(|(k, &s)| fill(seed0 + k as u64, s)).collect();
    if over != "-" {
        for tok in over.split(',') {
            let (kp, val) = tok.split_once('=').unwrap();
            let (k, rest) = kp.split_once('+').unwrap();
            let (off, size) = rest.split_once(':').unwrap();
            let (k, off, size) = (hex(k) as usize, hex(off) as usize, hex(size) as usize);
            let v = u64::from_str_radix(val, 16).unwrap();
            b[k][off..off + size].copy_from_slice(&v.to_le_bytes()[..size]);
        }
    }
    b
}

/// Copy buffers into memory at the given addresses.
pub fn place(m: &mut daggerfall::machine::Machine, at: &[u32], b: &[Vec<u8>]) {
    for (&a, b) in at.iter().zip(b) {
        m.mem[a as usize..a as usize + b.len()].copy_from_slice(b);
    }
}

/// FNV digests of memory regions, as harness lines print them.
pub fn digests(m: &daggerfall::machine::Machine, at: &[u32], sizes: &[usize]) -> String {
    at.iter().zip(sizes).map(|(&a, &s)| format!("{:08x}", fnv(&m.mem[a as usize..a as usize + s]))).collect::<Vec<_>>().join(" ")
}

/// Scripted answers for the DamageHooks a test records (harness/dmgstubs.py:
/// guards 40AFD, infected 67270).
#[derive(Default, Clone, Copy)]
pub struct DmgAnswers {
    pub guards: u32,
    pub infected: u32,
}

/// `damage_hooks!(Type)`: DamageHooks for a recorder with `calls:
/// Vec<String>` and `dmg: common::DmgAnswers`, logging the lines
/// harness/dmgstubs.py's stubs print.
#[macro_export]
macro_rules! damage_hooks {
    ($t:ty) => {
        impl daggerfall::damage::DamageHooks for $t {
            fn open_case(&mut self, m: &mut daggerfall::machine::Machine, crime: u32) -> Option<()> {
                $crate::common::log(m, &mut self.calls, format!("case {crime:x}"));
                Some(())
            }
            fn screen(&mut self, m: &mut daggerfall::machine::Machine, addr: u32, _: &[u32]) -> u32 {
                assert_eq!(addr, 0xC_D53C, "the hurt flash's XnGine call");
                $crate::common::log(m, &mut self.calls, format!("cd53c {:x}", m.r16(0x14_294C)));
                0
            }
            fn faction_event(&mut self, m: &mut daggerfall::machine::Machine, faction: u32, delta: u32) {
                $crate::common::log(m, &mut self.calls, format!("fevent {faction:x} {delta:x}"));
            }
            fn message_id(&mut self, m: &mut daggerfall::machine::Machine, id: u32, flag: u32) {
                $crate::common::log(m, &mut self.calls, format!("msgid {id:x} {flag:x}"));
            }
            fn hurt_effect(&mut self, m: &mut daggerfall::machine::Machine, obj: u32) {
                $crate::common::log(m, &mut self.calls, format!("hurt {obj:x} 0 2"));
            }
            fn transform(&mut self, m: &mut daggerfall::machine::Machine, item: u32, obj: u32) {
                $crate::common::log(m, &mut self.calls, format!("transform {item:x} {obj:x}"));
            }
            fn quest_call(&mut self, m: &mut daggerfall::machine::Machine, addr: u32, args: &[u32]) -> u32 {
                let tag = if addr == 0x3_EDF4 { "qmsg" } else { "qtext" };
                $crate::common::log(m, &mut self.calls, format!("{tag} {}", args.iter().map(|a| format!("{a:x}")).collect::<Vec<_>>().join(" ")));
                0
            }
            fn sound(&mut self, m: &mut daggerfall::machine::Machine, id: u32, obj: u32, vol: u32) {
                $crate::common::log(m, &mut self.calls, format!("sound {id:x} {obj:x} {vol:x}"));
            }
            fn message(&mut self, m: &mut daggerfall::machine::Machine, text: u32) {
                $crate::common::log(m, &mut self.calls, format!("msg {text:x}"));
            }
            fn loot(&mut self, m: &mut daggerfall::machine::Machine, obj: u32, place: u32) {
                let d = $crate::common::fnv(&m.mem[place as usize..place as usize + 0x1C]);
                $crate::common::log(m, &mut self.calls, format!("loot {obj:x} 0 {d:08x} 0"));
            }
            fn break_item(&mut self, m: &mut daggerfall::machine::Machine, item: u32) -> Option<()> {
                $crate::common::log(m, &mut self.calls, format!("break {item:x}"));
                Some(())
            }
            fn infected(&mut self, m: &mut daggerfall::machine::Machine) -> u32 {
                $crate::common::log(m, &mut self.calls, format!("infected {:x}", self.dmg.infected));
                self.dmg.infected
            }
            fn strike_cast(&mut self, m: &mut daggerfall::machine::Machine, spell: u32, target: u32) {
                $crate::common::log(m, &mut self.calls, format!("cast {spell:x} {target:x}"));
            }
            fn strike_effect(&mut self, m: &mut daggerfall::machine::Machine, attacker: u32, target: u32, spell: u32) {
                $crate::common::log(m, &mut self.calls, format!("effect {attacker:x} {target:x} {spell:x}"));
            }
        }
    };
}

/// harness/factree.py: where the trees go, a record's size, the most nodes.
pub const FACTREE_BASE: u32 = 0x38_0000;
pub const FACTREE_SIZE: u32 = 0x5C;
pub const FACTREE_MAX: u32 = 40;

/// harness/factree.build: a faction tree from its spec
/// ('type.region.name.parent.rep.power.id.seed' per node, ';'-joined, hex).
pub fn faction_tree(m: &mut daggerfall::machine::Machine, spec: &str) {
    let base = FACTREE_BASE as usize;
    m.mem[base..base + (FACTREE_SIZE * FACTREE_MAX) as usize].fill(0);
    m.w32(0x19_672C, 0);
    let (mut last_top, mut last_child) = (0u32, std::collections::HashMap::new());
    let nodes: Vec<Vec<u32>> =
        spec.split(';').filter(|s| !s.is_empty()).map(|s| s.split('.').map(hex).collect()).collect();
    for (i, nd) in nodes.iter().enumerate() {
        let a = FACTREE_BASE + FACTREE_SIZE * i as u32;
        m.w8(a, nd[0] as u8);
        m.w8(a + 1, nd[1] as u8);
        m.w8(a + 2, nd[2] as u8);
        m.w16(a + 0x1D, nd[4] as u16);
        m.w16(a + 0x1F, nd[5] as u16);
        m.w16(a + 0x21, nd[6] as u16);
        m.w16(a + 0x27, nd[7] as u16);
        let parent = nd[3];
        if parent == 0xFFFF {
            if last_top != 0 {
                m.w32(last_top + 0x50, a);
            } else {
                m.w32(0x19_672C, a);
            }
            last_top = a;
        } else {
            let p = FACTREE_BASE + FACTREE_SIZE * parent;
            m.w32(a + 0x58, p);
            match last_child.get(&parent) {
                Some(&c) => m.w32(c + 0x50, a),
                None => m.w32(p + 0x54, a),
            }
            last_child.insert(parent, a);
        }
    }
    m.w32(0x19_6710, nodes.len() as u32);
}

/// A vector file, read at run time (embedding the multi-megabyte files
/// with include_str! made each test's rustc take over a gigabyte). Leaked,
/// so it lives as long as include_str!'s text did; read once per test.
pub fn vectors(name: &str) -> &'static str {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors").join(name);
    let text = std::fs::read_to_string(&p).unwrap_or_else(|e| {
        panic!("no test data: tests/vectors/{name} ({e}). It is a download of its own, or made from your own game: docs/TESTDATA.md")
    });
    Box::leak(text.into_boxed_str())
}

/// harness/poolworld.py's twin: a booted session with the object system
/// started, restored before each case, where the player, its containers
/// and items are made by the ported 8DCE3 and 5E540 in the generator's
/// order (so the pool, and every object address, matches).
pub struct PoolWorld {
    pub m: Machine,
    low: Vec<u8>,
    image: Vec<u8>,
    stack: Vec<u8>,
    top: u32,
    arena: Vec<u8>,
    dos: daggerfall::dos::Dos,
    /// LEAKCHECK=1 (a diagnostic, as harness dos.Snapshot): all of memory
    /// at the snapshot, put back before every case
    full: Option<Vec<u8>>,
    leak: bool,
}

pub const WORLD: u32 = 0x19_5AC4;
pub const PLAYER_OBJECT: u32 = 0x19_5AA0;
pub const PLAYER: u32 = 0x19_5BE0;
pub const CONTAINERS: u32 = 0x19_59D8;
/// The memory checker's record of the last checked call (poolworld.CHECKER).
pub const CHECKER: [(u32, usize); 4] = [(0x18_8A9B, 9), (0x18_8ABA, 4), (0x18_8AA3, 1), (0x18_8ACC, 1)];

impl PoolWorld {
    pub fn new() -> Option<PoolWorld> {
        let img = image()?;
        let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
        daggerfall::object::init(&mut m).unwrap();
        Some(PoolWorld::snapshot(m))
    }

    /// A pool world whose restore point is machine `m` as it stands.
    pub fn snapshot(m: Machine) -> PoolWorld {
        let top = m.dpmi_top;
        PoolWorld {
            low: m.mem[..0x1_0000].to_vec(),
            image: m.mem[0x1_0000..0x1B_6000].to_vec(),
            stack: m.mem[0x3E_0000..0x40_0000].to_vec(),
            arena: m.mem[0x100_0000..top as usize].to_vec(),
            dos: m.dos.clone(),
            full: None,
            leak: std::env::var_os("LEAKCHECK").is_some(),
            top,
            m,
        }
    }

    /// Back to the session as booted (the ranges dos.Snapshot keeps, low
    /// memory included).
    pub fn restore(&mut self) {
        let m = &mut self.m;
        if m.dpmi_top > self.top {
            m.mem[self.top as usize..m.dpmi_top as usize].fill(0);
        }
        m.dpmi_top = self.top;
        m.mem[..0x1_0000].copy_from_slice(&self.low);
        m.mem[0x1_0000..0x1B_6000].copy_from_slice(&self.image);
        m.mem[0x3E_0000..0x40_0000].copy_from_slice(&self.stack);
        m.mem[0x100_0000..self.top as usize].copy_from_slice(&self.arena);
        if self.leak && self.full.is_none() {
            // taken at the first restore: setup after the snapshot stays
            self.full = Some(m.mem.clone());
        } else if let Some(full) = &self.full {
            // LEAKCHECK_LOG: note the pages a case changed outside the
            // restored ranges - what an earlier case can leave behind
            if let Some(log) = std::env::var_os("LEAKCHECK_LOG") {
                leak_log(&log, &m.mem, full, self.top);
            }
            m.mem.copy_from_slice(full);
        }
        m.dos = self.dos.clone();
        m.exit_code = None;
        m.unhooked_fatal = None;
    }

    /// The player object and its four containers (poolworld.player).
    pub fn player(&mut self) -> u32 {
        self.player_sized(0x200)
    }

    /// The same with a player block of `size` bytes.
    pub fn player_sized(&mut self, size: u32) -> u32 {
        let m = &mut self.m;
        let world = m.r32(WORLD);
        let p = daggerfall::object::create_child(m, world, 0, size).unwrap();
        for k in 0..4 {
            let c = daggerfall::object::create_child(m, world, 0, 0x10).unwrap();
            m.w32(CONTAINERS + 4 * k, c);
        }
        m.w32(PLAYER_OBJECT, p);
        m.w32(PLAYER, p + 0x47);
        p
    }

    /// A blank child object (poolworld.child).
    pub fn child(&mut self, parent: u32, size: u32) -> u32 {
        daggerfall::object::create_child(&mut self.m, parent, 0, size).unwrap()
    }

    /// An item object under `parent` (poolworld.item).
    pub fn item(&mut self, h: &mut impl daggerfall::itemgen::ItemHooks, parent: u32, group: u32, kind: u32) -> u32 {
        let o = self.child(parent, 0x6B);
        self.m.w8(o, 2);
        daggerfall::itemgen::item_of_kind(&mut self.m, h, group, kind, o + 0x47).unwrap();
        o
    }

    /// DGROUP below the stack, the arena, the arena top (poolworld.digests).
    pub fn digests(&self) -> String {
        self.digests_skipping(&[])
    }

    /// The same with the spans in `skip` read as zero.
    pub fn digests_skipping(&self, skip: &[(u32, usize)]) -> String {
        let m = &self.m;
        let mut dg = m.mem[0x17_0000..0x1B_4000].to_vec();
        for &(a, n) in skip {
            let at = (a - 0x17_0000) as usize;
            dg[at..at + n].fill(0);
        }
        format!("{:08x} {:08x} {:x}", fnv(&dg), fnv(&m.mem[0x100_0000..m.dpmi_top as usize]), m.dpmi_top)
    }
}

/// The answers harness/missilestubs.py gives a missile's callees (lists
/// "sight", "way", "col" and "met" in the line's answers).
#[derive(Default)]
pub struct MissileAnswers {
    pub sight: Vec<u32>,
    pub way: Vec<u32>,
    pub col: Vec<u32>,
    pub met: u32,
    /// What 135DE4 answers.
    pub picture: u32,
}

#[allow(dead_code)]
impl MissileAnswers {
    pub fn new(ans: &std::collections::HashMap<&str, &str>, picture: u32) -> MissileAnswers {
        let list = |k: &str| ans.get(k).map_or(vec![], |s| s.split(',').filter(|x| !x.is_empty()).map(hex).collect());
        MissileAnswers { sight: list("sight"), way: list("way"), col: list("col"), met: ans.get("met").map_or(0, |s| hex(s)), picture }
    }

    fn pop(v: &mut Vec<u32>) -> u32 {
        if v.is_empty() { 0 } else { v.remove(0) }
    }

    /// missilestubs.py's stub for `addr` (logging into `calls`), or None
    /// for a callee it only records.
    pub fn call(&mut self, m: &mut daggerfall::machine::Machine, addr: u32, args: &[u32], calls: &mut Vec<String>) -> Option<u32> {
        let hx = |v: &[u32]| v.iter().map(|x| format!("{x:x}")).collect::<Vec<_>>().join(" ");
        Some(match addr {
            0x2_3C72 => {
                let v = Self::pop(&mut self.sight);
                log(m, calls, format!("23c72 {} {v:x}", hx(args)));
                v
            }
            0x2_3EC2 => {
                let v = Self::pop(&mut self.way);
                log(m, calls, format!("23ec2 {} {v:x}", hx(args)));
                if v != 0 {
                    m.w32(0x19_5C48, self.met);
                }
                v
            }
            0x2_19B8 => {
                let v = Self::pop(&mut self.col);
                log(m, calls, format!("219b8 {} {v:x}", hx(args)));
                for i in 0..3 {
                    m.w32(args[0] + 7 + 4 * i as u32, args[1 + i]);
                }
                if v & 0xA != 0 {
                    m.w32(0x19_5C48, self.met);
                }
                v
            }
            0x13_5DE4 => {
                log(m, calls, format!("135de4 {}", hx(args)));
                self.picture
            }
            0xC_2000 => {
                let (x, y, z, out) = (args[1], args[2], args[3], args[4]);
                for (i, v) in [x ^ y, y ^ z, z ^ x].into_iter().enumerate() {
                    m.w32(out + 4 * i as u32, v);
                }
                log(m, calls, format!("c2000 {}", hx(args)));
                0
            }
            0xC_2043 => {
                let (dir, len, out) = (args[0], args[1], args[2]);
                log(m, calls, format!("step {dir:x} {len:x}"));
                let d = [0, 4, 8].map(|k| m.r32(dir + k));
                if (d[0] ^ len) & 7 == 0 {
                    return Some(0);
                }
                for (i, v) in d.iter().enumerate() {
                    let at = out + 4 * i as u32;
                    m.w32(at, m.r32(at).wrapping_add(((*v as i32) >> 3) as u32).wrapping_add(len));
                }
                out
            }
            _ => return None,
        })
    }
}

/// harness/regionworld.py's twin: a pool world whose session also has the
/// data paths and disk tables set, MAPS.BSA open and region `region`'s
/// tables read (1DD39) - the world 86B0B, 86794, 87F76, 1E3D3 and 876AD
/// need. Derefs to its PoolWorld.
pub struct RegionWorld {
    pub pw: PoolWorld,
    pub region: u32,
    pub dungeon_ids: Vec<u32>,
}

/// The hooks the region load reaches (none answer anything that matters).
#[derive(Default)]
struct LoadHooks;

impl daggerfall::archive::ArchiveHooks for LoadHooks {
    fn error(&mut self, _: &mut Machine, _: u32) {
        panic!("region load: error box");
    }
}

impl daggerfall::map::MapHooks for LoadHooks {
    fn save_bits(&mut self, _: &mut Machine, _: u32) {}
    fn location_id(&mut self, _: &mut Machine, _: u32, _: u32) -> u32 {
        0
    }
}

fn put_str(m: &mut Machine, at: u32, s: &str) {
    for (i, b) in s.bytes().chain([0]).enumerate() {
        m.w8(at + i as u32, b);
    }
}

impl RegionWorld {
    pub const NAME: u32 = 0x3F_0000;
    pub const WORK: u32 = 0x60_0000;
    pub const NAMEBUF: u32 = 0x61_0000;

    pub fn new(region: u32) -> Option<RegionWorld> {
        Self::with(region, false)
    }

    /// The same with POLITIC, CLIMATE and REGFLAT loaded (1FE74;
    /// regionworld's tables=True).
    pub fn with_tables(region: u32) -> Option<RegionWorld> {
        Self::with(region, true)
    }

    fn with(region: u32, tables: bool) -> Option<RegionWorld> {
        const FILES_AREA: u32 = 0x36_0000;
        const DIRS_AREA: u32 = 0x36_8000;
        let img = image()?;
        let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
        put_str(&mut m, 0x19_17E4, "c:\\dagger\\arena2\\");
        put_str(&mut m, 0x19_1834, "d:\\dagger\\arena2\\");
        m.w32(0x1A_49FC, DIRS_AREA);
        m.w32(0x1A_49F8, DIRS_AREA);
        m.w32(0x1A_49F4, FILES_AREA);
        m.w32(0x1A_4A00, FILES_AREA);
        m.w32(0x1A_4A08, 0);
        for name in ["MAPS.BSA", "BLOCKS.BSA", "HAZE.000"] {
            put_str(&mut m, Self::NAME, name);
            daggerfall::disk::add_file(&mut m, Self::NAME);
        }
        put_str(&mut m, Self::NAME, "dummy");
        daggerfall::disk::add_dir(&mut m, Self::NAME);
        put_str(&mut m, 0x1A_5B88, "MAPSAVE.SAV");
        m.w32(0x19_5C44, Self::WORK);
        m.w32(0x14_7954, Self::NAMEBUF);
        put_str(&mut m, Self::NAME, "MAPS.BSA");
        let bsa = daggerfall::archive::open(&mut m, Self::NAME, 0, false).unwrap();
        m.w32(0x19_6AAC, bsa);
        daggerfall::object::init(&mut m).unwrap();
        m.w8(0x19_6268, region as u8);
        daggerfall::map::load_region(&mut m, &mut LoadHooks, region).unwrap();
        daggerfall::area::dungeon(&mut m, &mut LoadHooks, 0x3A_0000, 0).unwrap();
        let n = m.r32(0x19_6A84).min(0x200);
        let dungeon_ids = (0..n).map(|i| m.r32(Self::WORK + 8 * i + 4)).collect();
        if tables {
            for name in ["POLITIC.PAK", "CLIMATE.PAK", "REGFLAT.BIN"] {
                put_str(&mut m, Self::NAME, name);
                daggerfall::disk::add_file(&mut m, Self::NAME);
            }
            daggerfall::map::load_tables(&mut m, &mut LoadHooks).unwrap();
        }
        Some(RegionWorld { pw: PoolWorld::snapshot(m), region, dungeon_ids })
    }
}

impl std::ops::Deref for RegionWorld {
    type Target = PoolWorld;
    fn deref(&self) -> &PoolWorld {
        &self.pw
    }
}

impl std::ops::DerefMut for RegionWorld {
    fn deref_mut(&mut self) -> &mut PoolWorld {
        &mut self.pw
    }
}

/// gen_enter's synthetic tables (gen_enter.SCRATCH) and maplogic.c's name.
pub const ENTER_SCRATCH: u32 = 0x3C_0000;
const ENTER_MAPLOGIC_C: u32 = 0x17_6C94;
/// entercase.py FILEBUF: what an F step writes
const ENTER_FILEBUF: u32 = 0x6D_0000;

/// POLITIC and CLIMATE with one run a row (gen_enter.tables).
pub fn enter_tables(m: &mut Machine, region: u32, climate: u32) {
    for (base, v) in [(ENTER_SCRATCH, region), (ENTER_SCRATCH + 0x1000, climate)] {
        for i in 0..500 {
            m.w32(base + 4 * i, 2000);
        }
        m.w8(base + 2000, 0xFF);
        m.w8(base + 2001, 0x7F);
        m.w8(base + 2002, v as u8);
    }
    m.w32(0x19_6B00, ENTER_SCRATCH);
    m.w32(0x19_6B04, ENTER_SCRATCH + 0x1000);
}

/// A case's world from its steps (harness/entercase.py's build): gen_enter's
/// and the arrival code's callers' region-backed cases.
pub fn build_steps(pw: &mut PoolWorld, steps: &str, objs: &mut Vec<u32>) {
    for s in steps.split(' ') {
        let f: Vec<&str> = s.split(':').collect();
        if f[0] == "S" {
            let at = hex(f[1]) as usize;
            let b: Vec<u8> = (0..f[2].len() / 2).map(|i| u8::from_str_radix(&f[2][2 * i..2 * i + 2], 16).unwrap()).collect();
            pw.m.mem[at..at + b.len()].copy_from_slice(&b);
            continue;
        }
        let a: Vec<u32> = f[1..].iter().map(|x| hex(x)).collect();
        match f[0] {
            "p" => {
                let p = pw.player_sized(a[0]);
                objs.push(p);
            }
            "c" => {
                let o = pw.child(objs[a[0] as usize], a[1]);
                pw.m.w8(o, a[2] as u8);
                pw.m.w32(o + 0x1F, a[3]);
                objs.push(o);
            }
            "l" => {
                let (x, y) = (objs[a[0] as usize], objs[a[1] as usize]);
                pw.m.w32(x + 0x33, y);
            }
            "w" => pw.m.w32(a[0], a[1]),
            "h" => pw.m.w16(a[0], a[1] as u16),
            "b" => pw.m.w8(a[0], a[1] as u8),
            "o" => {
                let v = objs[a[1] as usize] + a[2];
                pw.m.w32(a[0], v);
            }
            "x" => pw.m.w32(objs[a[0] as usize] + a[1], a[2]),
            "y" => pw.m.w16(objs[a[0] as usize] + a[1], a[2] as u16),
            "z" => pw.m.w8(objs[a[0] as usize] + a[1], a[2] as u8),
            "q" => {
                let at = (objs[a[0] as usize] + a[1]) as usize;
                let b = fill(a[2] as u64, a[3] as usize);
                pw.m.mem[at..at + b.len()].copy_from_slice(&b);
            }
            "v" => pw.m.mem[a[0] as usize..(a[0] + a[1]) as usize].fill(a[2] as u8),
            "f" => {
                let b = fill(a[1] as u64, a[2] as usize);
                pw.m.mem[a[0] as usize..a[0] as usize + b.len()].copy_from_slice(&b);
            }
            "T" => enter_tables(&mut pw.m, a[0], a[1]),
            "a" => {
                let p = daggerfall::heap::alloc(&mut pw.m, a[1], ENTER_MAPLOGIC_C, 1);
                pw.m.w32(a[0], p);
            }
            "F" => {
                // entercase.py's F: a file named by the string at a[0]
                let b = fill(a[1] as u64, a[2] as usize);
                pw.m.mem[ENTER_FILEBUF as usize..ENTER_FILEBUF as usize + b.len()].copy_from_slice(&b);
                daggerfall::disk::write_file(&mut pw.m, a[0], ENTER_FILEBUF, a[2]);
            }
            o => panic!("step {o}"),
        }
    }
}

/// LEAKCHECK=1 for tests that reset by hand (harness/leakcheck.py's
/// twin): call first thing in each case's loop body. The first call at a
/// call site keeps all of `m`'s memory as it stands; every later call there
/// puts it back, so no case sees what an earlier case left. Does nothing
/// with LEAKCHECK unset. A new machine at the site (one per case) starts a
/// new picture.
#[track_caller]
#[allow(dead_code)]
pub fn leak_case(m: &mut Machine) {
    let at = std::panic::Location::caller();
    leak_case_at(m, (at.file(), at.line()));
}

#[allow(dead_code)]
fn leak_case_at(m: &mut Machine, key: (&'static str, u32)) {
    use std::cell::RefCell;
    use std::collections::HashMap;
    type Pictures = HashMap<(&'static str, u32), (usize, Vec<u8>)>;
    thread_local! {
        static FULL: RefCell<Pictures> = RefCell::new(HashMap::new());
        static ON: bool = std::env::var_os("LEAKCHECK").is_some();
    }
    if !ON.with(|on| *on) {
        return;
    }
    let id = m.mem.as_ptr() as usize;
    FULL.with(|f| {
        let mut f = f.borrow_mut();
        match f.get(&key) {
            Some((held, full)) if *held == id && full.len() == m.mem.len() => m.mem.copy_from_slice(full),
            _ => {
                f.insert(key, (id, m.mem.clone()));
            }
        }
    });
}

/// harness/leakcheck.py fresh's twin: the per-case reset for tests that
/// kept none (or only part). The first call at a call site keeps low
/// memory, the image, the case buffers at 300000h..3E0000h, the stack
/// page and the arena below the DPMI top as
/// they stand; every later call puts them back (zeroing arena growth, the
/// top restored). Also does leak_case's LEAKCHECK.
#[track_caller]
#[allow(dead_code)]
pub fn fresh_case(m: &mut Machine) {
    use std::cell::RefCell;
    use std::collections::HashMap;
    type Kept = HashMap<(&'static str, u32), (usize, u32, Vec<(usize, Vec<u8>)>)>;
    thread_local! {
        static KEPT: RefCell<Kept> = RefCell::new(HashMap::new());
    }
    let at = std::panic::Location::caller();
    let key = (at.file(), at.line());
    let id = m.mem.as_ptr() as usize;
    KEPT.with(|k| {
        let mut k = k.borrow_mut();
        match k.get(&key) {
            Some((held, top, mem)) if *held == id => {
                if m.dpmi_top > *top {
                    m.mem[*top as usize..m.dpmi_top as usize].fill(0);
                }
                m.dpmi_top = *top;
                for (a, b) in mem {
                    m.mem[*a..*a + b.len()].copy_from_slice(b);
                }
            }
            _ => {
                let top = m.dpmi_top;
                let mut ranges = vec![(0, 0x1_0000), (0x1_0000, 0x1B_6000), (0x30_0000, 0x3E_0000), (0x3E_0000, 0x40_0000)];
                if top as usize > 0x100_0000 {
                    ranges.push((0x100_0000, top as usize));
                }
                let mem = ranges.into_iter().map(|(a, b)| (a, m.mem[a..b].to_vec())).collect();
                k.insert(key, (id, top, mem));
            }
        }
    });
    leak_case_at(m, key);
}

/// LEAKCHECK_LOG's line for one case: the runs of 4 KB pages that differ
/// from the snapshot outside the ranges a restore puts back.
pub fn leak_log(log: &std::ffi::OsStr, mem: &[u8], full: &[u8], top: u32) {
    use std::io::Write;
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for p in (0..full.len()).step_by(0x1000) {
        let kept = (0..0x1B_6000).contains(&p) || (0x3E_0000..0x40_0000).contains(&p)
            || (0x100_0000..top as usize).contains(&p);
        if !kept && mem[p..p + 0x1000] != full[p..p + 0x1000] {
            match runs.last_mut() {
                Some(r) if r.1 == p => r.1 = p + 0x1000,
                _ => runs.push((p, p + 0x1000)),
            }
        }
    }
    if runs.is_empty() {
        return;
    }
    let name = std::env::args().next().unwrap_or_default();
    let name = name.rsplit('/').next().unwrap_or("").split('-').next().unwrap_or("").to_string();
    let runs: Vec<String> = runs.iter().map(|(a, b)| format!("{a:x}-{b:x}")).collect();
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(log).unwrap();
    writeln!(f, "{name} {}", runs.join(" ")).unwrap();
}
