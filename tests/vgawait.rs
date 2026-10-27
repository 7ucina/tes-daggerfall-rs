//! XnGine's VGA retrace waits CD308 / CD31A (xnvga::wait_retrace,
//! wait_display) against the original (harness/gen_vgawait.py): the
//! port's reads fed the same status bytes, as many reads, and the
//! registers given back as they were passed.
use daggerfall::xnvga;
mod common;
use common::hex;

#[test]
fn matches_original() {
    let mut n = 0;
    for line in common::vectors("vgawait.txt").lines() {
        let parts: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = parts[0].split(' ').collect();
        let regs: Vec<u32> = head[1..5].iter().map(|s| hex(s)).collect();
        let status: Vec<u8> = if parts[1] == "-" { vec![] } else { parts[1].split(' ').map(|s| hex(s) as u8).collect() };
        // past the list the generator answers the bit the wait wants
        // (its other bits random: only bit 3 is looked at)
        let want = if head[0] == "retrace" { 8 } else { 0 };
        let mut i = 0;
        let mut feed = || {
            let b = status.get(i).copied().unwrap_or(want);
            i += 1;
            b
        };
        let reads = match head[0] {
            "retrace" => xnvga::wait_retrace(&mut feed),
            _ => xnvga::wait_display(&mut feed),
        };
        assert_eq!(format!("reads {reads}"), parts[2], "{line}");
        // EAX EDX EBX ECX as passed (AX and DX pushed and popped), ESI
        // EDI EBP the call's zeros
        let out = format!("eax {:x} edx {:x} ebx {:x} ecx {:x} esi 0 edi 0 ebp 0", regs[0], regs[1], regs[2], regs[3]);
        assert_eq!(out, parts[3], "{line}");
        n += 1;
    }
    assert_eq!(n, 600);
}
