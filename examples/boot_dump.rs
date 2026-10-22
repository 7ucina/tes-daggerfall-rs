//! Write the booted machine's memory range to a file (debugging aid;
//! BOOT_ENV holds the environment, '~' between strings):
//! boot_dump ADDR LEN OUT [ARGS...]
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let img = daggerfall::exe::Image::load(&daggerfall::exe::Image::path()).unwrap();
    let args: Vec<&str> = a[4..].iter().map(|s| s.as_str()).collect();
    let env = std::env::var("BOOT_ENV").unwrap_or("PATH=C:\\".into());
    let env: Vec<&str> = env.split('~').collect();
    let b = daggerfall::boot::boot(&img, &args, &env).unwrap();
    eprintln!("argc {} argv {:x} environ {:x}", b.argc, b.argv, b.m.r32(0x18_D768));
    let at = usize::from_str_radix(&a[1], 16).unwrap();
    let n = usize::from_str_radix(&a[2], 16).unwrap();
    std::fs::write(&a[3], &b.m.mem[at..at + n]).unwrap();
}
