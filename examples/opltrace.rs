//! Development check: replay a trace from the original (lines `m XX XX
//! XX` = a MIDI message to the driver, `o P VV` = an OPL write) through
//! the port's driver and report the first differing write.
//!   cargo run --example opltrace -- GAME_DIR TRACE
use daggerfall::opl3drv::Opl3Driver;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dir = std::path::Path::new(&a[1]);
    let read = |n: &str| std::fs::read(dir.join(n)).unwrap();
    let mut d = Opl3Driver::from_file(&read("HMIMDRV.386")).unwrap();
    let text = std::fs::read_to_string(&a[2]).unwrap();
    let mut want = Vec::new();
    let mut banks = 0;
    for line in text.lines() {
        let p: Vec<&str> = line.split_whitespace().collect();
        match p[0] {
            "c" if p[1] == "e54a" => d.init(),
            "c" if p[1] == "e602" => {
                d.set_bank(read(if banks == 0 { "MELODIC.BNK" } else { "DRUM.BNK" }));
                banks += 1;
            }
            "m" => {
                let b: Vec<u8> = p[1..4].iter().map(|s| u8::from_str_radix(s, 16).unwrap()).collect();
                d.send([b[0], b[1], b[2]]);
            }
            "o" => want.push((u8::from_str_radix(p[1], 16).unwrap(), u8::from_str_radix(p[2], 16).unwrap())),
            _ => {}
        }
    }
    let got = &d.writes;
    match got.iter().zip(&want).position(|(g, w)| g != w) {
        Some(i) => println!("differ at write {i} of {}/{}: got {:?} want {:?}", got.len(), want.len(),
            &got[i..(i + 6).min(got.len())], &want[i..(i + 6).min(want.len())]),
        None if got.len() == want.len() => println!("all {} writes equal", got.len()),
        None => println!("prefix equal; lengths {} vs {}", got.len(), want.len()),
    }
}
