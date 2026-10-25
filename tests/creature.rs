//! Creature creation 78566, animation slots 63003, the chance scroll 79867
//! and treasure 5FA0E, and the spawn 63495, against the original (harness/gen_creature.py).
use daggerfall::archive::ArchiveHooks;
use daggerfall::creature::*;
use daggerfall::disk;
use daggerfall::itemgen::ItemHooks;
use daggerfall::machine::Machine;
use daggerfall::monster::MonsterHooks;
use daggerfall::object::{create_child, init};
use daggerfall::random::SEED;
mod common;
use common::hex;

const NAME_BUF: u32 = 0x3F_0000;
const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;
const BOOK: u32 = 0x33_0000;
const TEX: u32 = 0x37_0000;
const MSG: u32 = 0x37_2000;
const CSIZE: u32 = 0x300;
const PSIZE: u32 = 0x200;

struct Rec {
    calls: Vec<String>,
    waits: u32,
    place: u32,
}

impl ItemHooks for Rec {
    fn magic_item(&mut self, _: &mut Machine, item: u32, arg: u32) {
        self.calls.push(format!("M {item:x} {arg:x}"));
    }
    fn artifact(&mut self, _: &mut Machine, item: u32, arg: u32) {
        self.calls.push(format!("R {item:x} {arg:x}"));
    }
    fn book(&mut self, _: &mut Machine, item: u32, kind: u32) {
        self.calls.push(format!("B {item:x} {kind:x}"));
    }
}

impl MonsterHooks for Rec {
    fn outfitted(&mut self, _: &mut Machine, creature: u32) {
        self.calls.push(format!("O {creature:x}"));
    }
}

impl ArchiveHooks for Rec {
    fn error(&mut self, _: &mut Machine, msg: u32) {
        self.calls.push(format!("Err {msg:x}"));
    }
}

/// 797E2's wear goes back on (a negative amount): nothing breaks.
impl daggerfall::inventory::InvHooks for Rec {
    fn break_item(&mut self, _: &mut Machine, item: u32) -> Option<()> {
        panic!("96F95 {item:x}: 797E2's wear never breaks")
    }
    fn message(&mut self, _: &mut Machine, id: u32, _: u32) {
        panic!("3F09F {id:x}")
    }
    fn quest_call(&mut self, _: &mut Machine, addr: u32, _: &[u32]) -> u32 {
        panic!("{addr:x}")
    }
    fn remove_effect(&mut self, _: &mut Machine, effect: u32) {
        panic!("8A4E4 {effect:x}")
    }
    fn start_spell(&mut self, _: &mut Machine, obj: u32) {
        panic!("5AFD5 {obj:x}")
    }
}

impl CreatureHooks for Rec {
    fn texture(&mut self, _: &mut Machine, id: u32) -> u32 {
        let t = if self.waits > 0 {
            self.waits -= 1;
            0
        } else {
            TEX
        };
        self.calls.push(format!("T {id:x} 5 0 {t:x}"));
        t
    }
    fn texture_wait(&mut self, _: &mut Machine) {
        self.calls.push("W".into());
    }
    fn extra_pictures(&mut self, _: &mut Machine, id: u32) {
        self.calls.push(format!("X {id:x}"));
    }
    fn animation(&mut self, _: &mut Machine, creature: u32) {
        self.calls.push(format!("A {creature:x} 0 30"));
    }
    fn treasure_extra(&mut self, _: &mut Machine, creature: u32) {
        self.calls.push(format!("E {creature:x}"));
    }
    fn place(&mut self, _: &mut Machine, creature: u32) -> u32 {
        self.calls.push(format!("P {creature:x} 60 12c {:x}", self.place));
        self.place
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn digest(m: &Machine, a: u32, n: u32) -> String {
    format!("{:08x}", common::fnv(&m.mem[a as usize..(a + n) as usize]))
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    init(&mut m).unwrap();
    put(&mut m, disk::HD_PATH, b"c:\\dagger\\arena2\\\0");
    put(&mut m, disk::CD_PATH, b"d:\\dagger\\arena2\\\0");
    m.w32(disk::DIRS_END, DIRS_AREA);
    m.w32(disk::DIRS, DIRS_AREA);
    m.w32(disk::FILES_END, FILES_AREA);
    m.w32(disk::FILES, FILES_AREA);
    m.w32(disk::FILE_COUNT, 0);
    let files: Vec<String> = std::iter::once("MONSTER.BSA".to_string()).chain((0..19).map(|i| format!("CLASS{i:02}.CFG"))).collect();
    for f in &files {
        put(&mut m, NAME_BUF, &[f.as_bytes(), &[0]].concat());
        disk::add_file(&mut m, NAME_BUF);
    }
    put(&mut m, NAME_BUF, b"dummy\0");
    disk::add_dir(&mut m, NAME_BUF);
    put(&mut m, NAME_BUF, b"MONSTER.BSA\0");
    let bsa = daggerfall::archive::open(&mut m, NAME_BUF, 0, false).unwrap();
    m.w32(MONSTER_BSA, bsa);
    m.w32(0x19_5C44, MSG);
    // each case starts from this session: memory below the stack top
    // region, the arena, the DOS state
    let top = m.dpmi_top;
    let base = m.mem[0x1_0000..0x40_0000].to_vec();
    let arena = m.mem[0x100_0000..top as usize].to_vec();
    let dos = m.dos.clone();
    let mut cases = 0;
    for line in common::vectors("creature.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem[0x1_0000..0x40_0000].copy_from_slice(&base);
        let grown = m.dpmi_top as usize;
        m.mem[top as usize..grown].fill(0);
        m.mem[0x100_0000..top as usize].copy_from_slice(&arena);
        m.dpmi_top = top;
        m.dos = dos.clone();
        let head: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = head[0].parse().unwrap();
        let world = m.r32(0x19_5AC4);
        let player = create_child(&mut m, world, 0, PSIZE).unwrap();
        let cre = create_child(&mut m, world, 0, CSIZE).unwrap();
        let pb = player + 0x47;
        put(&mut m, cre + 0x47, &common::fill(n * 2, (CSIZE - 0x47) as usize));
        put(&mut m, pb, &common::fill(n * 2 + 1, (PSIZE - 0x47) as usize));
        let mut ids = Vec::new();
        for f in p[1].split(' ') {
            if let Some(b) = f.strip_prefix("book:") {
                ids = (0..b.len()).step_by(2).map(|i| u8::from_str_radix(&b[i..i + 2], 16).unwrap()).collect();
                continue;
            }
            let v: Vec<&str> = f.split(':').collect();
            match v[0] {
                "a" => {
                    let blk = daggerfall::heap::alloc(&mut m, hex(v[1]), 0x17_5934, 1);
                    m.w32(ANIM_SLOTS + 4 * hex(v[2]), blk);
                }
                "o" => {
                    let o = create_child(&mut m, world, 0, 0x100).unwrap();
                    m.w8(o, 0x12);
                    m.w8(o + 0x92, hex(v[1]) as u8);
                }
                _ => {
                    let (a, w, x) = (hex(v[0]), v[1].parse::<u32>().unwrap(), hex(v[2]));
                    match w {
                        1 => m.w8(a, x as u8),
                        2 => m.w16(a, x as u16),
                        _ => m.w32(a, x),
                    }
                }
            }
        }
        let nbook = ids.len().max(1);
        put(&mut m, BOOK, &common::fill(n + 900_000, nbook * 0x59));
        for (i, &sid) in ids.iter().enumerate() {
            m.w8(BOOK + i as u32 * 0x59 + 0x49, sid);
        }
        m.w32(SEED, hex(head[1]));
        let op: Vec<&str> = p[2].split(' ').collect();
        let mut h = Rec { calls: Vec::new(), waits: 0, place: 0 };
        let res = match op[0] {
            "create" => {
                h.waits = hex(op[2]);
                let stale = m.r32(0x3F_0000 - 0x24);
                create(&mut m, &mut h, cre, hex(op[1]), stale).map(|_| 0)
            }
            "spawn" => {
                h.waits = hex(op[2]);
                h.place = hex(op[3]);
                spawn(&mut m, &mut h, hex(op[1]), hex(op[4]))
            }
            "treasure" => treasure(&mut m, &mut h, hex(op[1]), cre, hex(op[2]), hex(op[3])).map(|_| 0),
            "slot" => Some(free_anim_slot(&mut m)),
            "turn" => {
                h.waits = hex(op[1]);
                transform(&mut m, &mut h, player, cre).map(|_| 0)
            }
            _ => maybe_scroll(&mut m, &mut h, cre, hex(op[1])).map(|_| 0),
        };
        let r: Vec<&str> = p[3].splitn(2, ' ').collect();
        if r[0] == "fault" {
            // the calls and state up to the fault are compared below
            assert_eq!((res, m.exit_code), (None, None), "case {n}: {}", p[2]);
        } else if r[0] == "exit" {
            // the fatal error box ended the game: the state is where it stopped
            assert_eq!((res, m.exit_code.take()), (None, Some(10)), "case {n}: {}", p[2]);
        } else {
            let res = res.unwrap_or_else(|| panic!("case {n}: None for {}", p[2]));
            // results of void routines are whatever EAX held; only the slot
            // and the spawned object are answers
            if op[0] == "slot" || op[0] == "spawn" {
                assert_eq!(format!("{res:x}"), r[0], "case {n}: {}", p[2]);
            }
        }
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, r.get(1).copied().unwrap_or("-"), "case {n}: {}", p[2]);
        let ds = [
            digest(&m, cre, CSIZE),
            digest(&m, pb, PSIZE - 0x47),
            digest(&m, ANIM_SLOTS, 0x200),
            digest(&m, 0x19_0FE4, 0x80),
            digest(&m, NAME, 0x40),
            digest(&m, 0x18_8A40, 0x90),
            digest(&m, MSG, 0x80),
            digest(&m, 0x100_0000, m.dpmi_top - 0x100_0000),
        ]
        .join(" ");
        assert_eq!(format!("{ds} {:x}", m.r32(SEED)), p[4], "case {n}: {}", p[2]);
        cases += 1;
    }
    assert_eq!(cases, 1300);
}
