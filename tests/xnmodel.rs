//! XnGine's preparation of a loaded model (13FE15) against the original
//! (harness/gen_xnmodel.py).
use daggerfall::archive;
use daggerfall::disk;
use daggerfall::machine::Machine;
use daggerfall::object;
use daggerfall::xnmodel::{self, PrepHooks};
mod common;
use common::{fnv, hex};

const NAME: u32 = 0x3F_0000;
const FILES_AREA: u32 = 0x36_0000;
const DIRS_AREA: u32 = 0x36_8000;
const BUF: u32 = 0x70_0000;
const AREA: u32 = 0x2_0000;
const TOP: u32 = 0x200_0000;
const SCRATCH: u32 = 0x12_0288;
const SCRATCH_LEN: u32 = 0x2C;

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
}

impl PrepHooks for Rec {
    fn shutdown(&mut self, _: &mut Machine, addr: u32) {
        self.calls.push(format!("C {addr:x}"));
    }
    fn dos_print(&mut self, _: &mut Machine, msg: u32) {
        self.calls.push(format!("M {msg:x}"));
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn dig(m: &Machine, a: u32, n: u32) -> u32 {
    fnv(&m.mem[a as usize..(a + n) as usize])
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    object::init(&mut m).unwrap();
    put(&mut m, disk::HD_PATH, b"c:\\dagger\\arena2\\\0");
    put(&mut m, disk::CD_PATH, b"d:\\dagger\\arena2\\\0");
    m.w32(disk::DIRS_END, DIRS_AREA);
    m.w32(disk::DIRS, DIRS_AREA);
    m.w32(disk::FILES_END, FILES_AREA);
    m.w32(disk::FILES, FILES_AREA);
    m.w32(disk::FILE_COUNT, 0);
    put(&mut m, NAME, b"ARCH3D.BSA\0");
    disk::add_file(&mut m, NAME);
    put(&mut m, NAME, b"dummy\0");
    disk::add_dir(&mut m, NAME);
    put(&mut m, NAME, b"ARCH3D.BSA\0");
    let bsa = archive::open(&mut m, NAME, 0, false).unwrap();
    let dos = m.dos.clone();
    // a misparsed model writes anywhere: every case starts from all of
    // memory as set up (the generator puts back the pages a case wrote)
    let base = m.mem.clone();
    let top = m.dpmi_top;
    let mut kinds = std::collections::BTreeMap::new();
    for line in common::vectors("xnmodel.txt").lines() {
        common::leak_case(&mut m);
        m.mem.copy_from_slice(&base);
        m.dpmi_top = top;
        let p: Vec<&str> = line.split(" | ").collect();
        m.dos = dos.clone();
        m.exit_code = None;
        let mut h = Rec::default();
        let w: Vec<u32> = p[1].split(' ').map(hex).collect();
        let (rec, buf) = (w[0], w[1]);
        let n = AREA.min(TOP - buf);
        m.mem[SCRATCH as usize..(SCRATCH + SCRATCH_LEN) as usize].fill(0);
        // both places a record goes (the generator clears them: the
        // archive's reads are DOS's writes, which its snapshot misses)
        m.mem[BUF as usize..(BUF + AREA) as usize].fill(0);
        m.mem[(TOP - AREA) as usize..TOP as usize].fill(0);
        archive::load(&mut m, bsa, rec, buf);
        if p[2] != "-" {
            for s in p[2].split(' ') {
                let f: Vec<&str> = s.split(':').collect();
                let (off, wd, v) = (hex(f[0]), f[1].parse::<u32>().unwrap(), hex(f[2]));
                if buf + off + wd > TOP {
                    continue;
                }
                match wd {
                    1 => m.w8(buf + off, v as u8),
                    2 => m.w16(buf + off, v as u16),
                    _ => m.w32(buf + off, v),
                }
            }
        }
        let got = match common::run(&mut m, |m| xnmodel::prepare(m, &mut h, buf)) {
            Some(()) => "ok",
            None if m.exit_code.is_some() => {
                h.calls.push(format!("X {:x}", m.exit_code.unwrap()));
                "exit"
            }
            None => "fault",
        };
        *kinds.entry(got).or_insert(0) += 1;
        assert_eq!(got, p[3], "result: {line:.300}");
        let calls = format!("{} {:08x}", h.calls.len(), fnv(h.calls.join("\n").as_bytes()));
        assert_eq!(calls, p[4], "calls {:?}: {line:.300}", h.calls);
        let d = [dig(&m, buf, n), dig(&m, SCRATCH, SCRATCH_LEN)];
        let d: Vec<String> = d.iter().map(|x| format!("{x:08x}")).collect();
        assert_eq!(d.join(" "), p[5], "digests: {line:.300}");
    }
    eprintln!("{kinds:?}");
    assert!(kinds.len() == 3);
}
