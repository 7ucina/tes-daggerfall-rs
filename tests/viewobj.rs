//! One object into XnGine's queues, 830C7 (src/view.rs `object`), against
//! the original's (harness/gen_viewobj.py; the identity view in half the
//! cases, the doors' list and the deletion queue compared too): on the scene session
//! (Engine::scene), the case's object in the scratch at 1F00000 and the
//! globals 830C7 reads, then 830C7 with EBX 0; EAX, XnGine's state, the
//! scratch and the calls to the routines still answered by address
//! (73B3E with the case's answer, 5C6A2, the sound 699D8) compared. A model
//! that isn't one ends the original's game (the fatal box): the port must
//! report the archive's error. Every eighth case is the moving doors
//! 99A37 (src/view.rs `doors`) on the case's list at 1AA604, and every
//! eighth from the fourth the player's light 86149 (`player_light`). The
//! aimed cases after the random ones end with the whole objects pass
//! 82DF6 (`objects`, KIND 102) under the case's area, sun count, climate
//! table bytes and world objects' flags.
mod common;

use daggerfall::archive::ArchiveHooks;
use daggerfall::engine::{Defaults, Engine};
use daggerfall::machine::Machine;
use daggerfall::view;

const BUF: u32 = 0x1F0_0000;
const BUF_LEN: usize = 0x1000;

struct Hooks<'a> {
    d: &'a mut Defaults,
    r73: u32,
    calls: Vec<String>,
}

impl daggerfall::picture::PictureHooks for Hooks<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        match addr {
            0x7_3B3E => {
                common::log(m, &mut self.calls, format!("73b3e {:x}", a(0)));
                self.r73
            }
            0x5_C6A2 => {
                common::log(m, &mut self.calls, format!("{addr:x} {:x}", a(0)));
                0
            }
            0x6_9938 => {
                common::log(m, &mut self.calls, format!("69938 {:x} {:x} {:x}", a(0), a(1), a(2)));
                0
            }
            0x6_99D8 => {
                let s = format!("699d8 {:x} {:x} {:x} {:x} {:x}", a(0), a(1), a(2), a(3), a(4));
                common::log(m, &mut self.calls, s);
                0
            }
            _ => self.d.answer(m, addr, args),
        }
    }
}

impl daggerfall::texture::TexHooks for Hooks<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32) {
        daggerfall::texture::TexHooks::call(self.d, m, addr)
    }
}

impl daggerfall::xninit::XnHooks for Hooks<'_> {
    fn call(&mut self, m: &mut Machine, addr: u32, eax: u32) -> u32 {
        daggerfall::xninit::XnHooks::call(self.d, m, addr, eax)
    }
}

impl ArchiveHooks for Hooks<'_> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.d.error(m, msg)
    }
}

impl daggerfall::xnmodel::PrepHooks for Hooks<'_> {
    fn shutdown(&mut self, m: &mut Machine, addr: u32) {
        self.d.shutdown(m, addr)
    }
    fn dos_print(&mut self, m: &mut Machine, msg: u32) {
        self.d.dos_print(m, msg)
    }
}

fn state(m: &Machine, surf0: u32) -> String {
    let mut xn = m.mem[0xC_0000..0x16_0000].to_vec();
    xn[0xBA8..0xBAC].fill(0);
    let mut q = m.mem[0x1A_A604..0x1A_A644].to_vec();
    q.extend_from_slice(&m.mem[0x19_5D68..0x19_5D6C]);
    q.extend_from_slice(&m.mem[0x1A_51E8..0x1A_5228]);
    // the model cache's nodes and record 3E6h's own record
    q.extend_from_slice(&m.mem[0x1A_5C2C..0x1A_949C]);
    // the surfaces queued (outside XnGine's state: in the arena)
    let n = m.r32(0xC_EA64).wrapping_sub(surf0).min(0x64 * 0x10) as usize;
    q.extend_from_slice(&m.mem[surf0 as usize..surf0 as usize + n]);
    format!(
        "xn {:08x} buf {:08x} q {:08x}",
        common::fnv(&xn),
        common::fnv(&m.mem[BUF as usize..BUF as usize + BUF_LEN]),
        common::fnv(&q)
    )
}

#[test]
fn objects_match_the_original() {
    let Some(img) = common::image() else { return };
    let mut bad = Vec::new();
    let mut n = 0;
    // one session, its memory put back before each case; a new one after
    // a fault or an exit
    let mut e = Engine::scene(&img).expect("scene");
    let base = e.m.mem.clone();
    for line in common::vectors("viewobj.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let case = f[0].trim_start_matches("case ");
        let g: Vec<u32> = f[2].split(' ').map(common::hex).collect();
        if e.m.faulted() || !e.h.errors.is_empty() {
            e = Engine::scene(&img).expect("scene");
        }
        e.m.mem.copy_from_slice(&base);
        let m = &mut e.m;
        m.mem[BUF as usize..BUF as usize + BUF_LEN].fill(0);
        for run in f[3].trim_start_matches("mem").split_whitespace() {
            let (off, hex) = run.split_once(':').unwrap();
            let at = BUF as usize + usize::from_str_radix(off, 16).unwrap();
            for i in 0..hex.len() / 2 {
                m.mem[at + i] = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap();
            }
        }
        m.w8(0x1A_949D, g[0] as u8);
        m.w8(0x1A_5C25, g[1] as u8);
        m.w8(0x1A_949C, g[2] as u8);
        m.w32(0x19_9808, g[3]);
        m.w32(0x13_43C0, g[4]);
        m.w32(0x46C, g[5]);
        m.w16(0x19_59AC, g[6] as u16);
        m.w32(0x19_5D68, 0);
        m.w32(daggerfall::random::SEED, g[8]);
        m.w8(0x17_89FA, g[9] as u8);
        let cam = m.r32(0x19_5AA4);
        m.w16(cam + 3, g[10] as u16);
        m.w32(0x19_59BC, g[11]);
        if g[12] != 0 {
            for i in 0..9 {
                m.w32(0x13_6E24 + 4 * i, if i % 4 == 0 { 1 << 20 } else { 0 });
            }
        }
        m.w32(0xC_5404, g[13]);
        m.w32(0x13_690D, g[14]);
        m.w32(0x13_F76C, g[15]);
        m.w32(daggerfall::flats::ON, g[16]);
        for (i, v) in f[4].trim_start_matches("slots ").split(' ').enumerate() {
            m.w32(daggerfall::attack::MOVING + 4 * i as u32, common::hex(v));
        }
        let doors = f[1] == "100";
        let light = f[1] == "101";
        let objs = f[1] == "102";
        if objs {
            // the whole pass: the sun's count, the climate table's two
            // bytes at its kind, the world's first objects' flags bit 0
            m.w32(0x19_857C, g[17]);
            let k = 0x19_5E2A + m.r8(0x17_9D74 + m.r8(0x19_627B) as u32) as u32;
            m.w8(k, g[18] as u8);
            m.w8(k + 1, (g[18] >> 8) as u8);
            let mut c = m.r32(m.r32(0x19_5AC4) + 0x3F);
            for i in 0..16 {
                if c == 0 {
                    break;
                }
                if g[19] >> i & 1 != 0 {
                    m.w16(c + 0x15, m.r16(c + 0x15) ^ 1);
                }
                c = m.r32(c + 0x37);
            }
        }
        let surf0 = m.r32(0xC_EA64);
        let mut h = Hooks { d: &mut e.h, r73: g[7], calls: Vec::new() };
        let r = m.guard(|m| {
            if doors {
                view::doors(m, &mut h);
                None
            } else if light {
                view::player_light(m);
                None
            } else if objs {
                view::objects(m, &mut h)?;
                None
            } else {
                Some(view::object_ebx(m, &mut h, BUF, 0))
            }
        });
        let calls = h.calls.join(";");
        let exited = !h.d.errors.is_empty();
        let m = &e.m;
        let got = match r {
            _ if exited => "exit".to_string(),
            Some(eax) if !m.faulted() => {
                let eax = eax.map_or("-".to_string(), |v| format!("{v:08x}"));
                format!("ok | eax {eax} {} | calls {calls}", state(m, surf0))
            }
            _ if m.bounded() => format!("bound {} | calls {calls}", state(m, surf0)),
            _ => format!("fault {} | calls {calls}", state(m, surf0)),
        };
        let want = f[5..].join(" | ");
        let want = if want.starts_with("exit") {
            "exit".to_string()
        } else if let Some(rest) = want.strip_prefix("fault") {
            format!("fault {}", &rest[rest.find(" xn ").unwrap() + 1..])
        } else {
            want
        };
        if got != want {
            bad.push(format!("case {case} (kind {}): want {want}\n                     got  {got}", f[1]));
        }
        n += 1;
    }
    assert!(n > 0);
    assert!(bad.is_empty(), "{} of {n} differ:\n{}", bad.len(), bad.join("\n"));
}
