//! XnGine's direction C2000 and step C2043 against the original
//! (harness/gen_xnvec.py).
use daggerfall::machine::{MEM_TOP, Machine};
use daggerfall::xnvec::{direction, step};
mod common;
use common::hex;

fn plant(m: &mut Machine, a: u32, vals: &[u32]) {
    for (i, &v) in vals.iter().enumerate() {
        let at = a + 4 * i as u32;
        if at + 4 <= MEM_TOP {
            m.w32(at, v);
        }
    }
}

fn dump(m: &Machine, a: u32) -> String {
    (0..3)
        .map(|i| {
            let at = a + 4 * i;
            if at + 4 <= MEM_TOP { format!("{:x}", m.r32(at)) } else { "-".into() }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let (mut cases, mut faults) = (0, 0);
    for line in common::vectors("xnvec.txt").lines() {
        let parts: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = parts[0].split(' ').collect();
        let a: Vec<u32> = head[1..].iter().map(|s| hex(s)).collect();
        let v: Vec<u32> = parts[1].split(' ').map(hex).collect();
        common::fresh_case(&mut m);
        m.mem[0x30_0000..0x30_0100].fill(0);
        let r = match head[0] {
            "dir" => {
                plant(&mut m, a[2], &v[6..9]);
                plant(&mut m, a[0], &v[0..3]);
                plant(&mut m, a[1], &v[3..6]);
                (direction(&mut m, a[0], a[1], a[2]), a[2])
            }
            "step" => {
                plant(&mut m, a[2], &v[3..6]);
                plant(&mut m, a[0], &v[0..3]);
                (step(&mut m, a[0], a[1], a[2]), a[2])
            }
            op => panic!("{op}"),
        };
        let got = match r.0 {
            Some(x) => format!("{x:x} {}", dump(&m, r.1)),
            None => {
                faults += 1;
                format!("fault {}", dump(&m, r.1))
            }
        };
        assert_eq!(got, parts[2], "{line}");
        cases += 1;
    }
    assert!(cases >= 3000 && faults > 50, "{cases} cases, {faults} faults");
}
