//! The Rust LE loader rebuilds the same image the emulator runs
//! (harness/gen_image.py).
mod common;

#[test]
fn matches_harness_loader() {
    let Some(img) = common::image() else { return };
    let mut lines = include_str!("vectors/image.txt").lines();
    let entry = u32::from_str_radix(lines.next().unwrap().strip_prefix("entry ").unwrap(), 16).unwrap();
    assert_eq!(img.entry, entry);
    let mut pages = 0;
    for line in lines {
        let (a, h) = line.split_once(' ').unwrap();
        let (a, h) = (u32::from_str_radix(a, 16).unwrap(), u32::from_str_radix(h, 16).unwrap());
        let o = img.objects.iter().find(|o| a >= o.base && a < o.base + o.data.len() as u32).unwrap();
        let at = (a - o.base) as usize;
        assert_eq!(common::fnv(&o.data[at..at + 0x1000]), h, "page {a:x}");
        pages += 1;
    }
    assert_eq!(pages, img.objects.iter().map(|o| o.data.len() / 0x1000).sum::<usize>());
}
