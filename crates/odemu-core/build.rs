//! Assembles our own BIOS: `src/bios/bios.s` into the 1 KB of the CPU's ROM, and
//! `src/bios/bios_ext.s` into its second bank (`docs/hw/bios.md`), each after `src/bios/common.s`.
use std::path::PathBuf;

const COMMON: &str = "src/bios/common.s";

/// One bank: `common.s` and the file, assembled, with what no line writes as RET (a routine
/// that is not written yet returns at once). Errors name the file and its own line.
fn bank(path: &str, common: &str) -> (Vec<u8>, String, String) {
    println!("cargo::rerun-if-changed={path}");
    let source = std::fs::read_to_string(path).expect(path);
    let common_lines = common.lines().count();
    let image = match forge_mcs48::asm::assemble(&format!("{common}\n{source}")) {
        Ok(image) => image,
        Err(errors) => {
            for e in &errors {
                if e.line > common_lines + 1 {
                    println!(
                        "cargo::error={path}:line {}: {}",
                        e.line - common_lines - 1,
                        e.message
                    );
                } else {
                    println!("cargo::error={COMMON}:line {}: {}", e.line, e.message);
                }
            }
            std::process::exit(1);
        }
    };
    assert!(image.bytes.len() <= 0x400, "{path} is larger than 1 KB");
    let rom: Vec<u8> = (0..0x400)
        .map(|a| if image.written.get(a) == Some(&true) { image.bytes[a] } else { 0x83 })
        .collect();
    let labels: String = image
        .labels
        .iter()
        .filter(|(n, _)| !n.contains('.'))
        .map(|(n, v)| format!("{n} {v:03X}\n"))
        .collect();
    // Where nothing is written, for whoever places a routine: runs of 3 bytes or more.
    let mut free = String::new();
    let mut a = 0;
    while a < 0x400 {
        if image.written.get(a) == Some(&true) {
            a += 1;
            continue;
        }
        let start = a;
        while a < 0x400 && image.written.get(a) != Some(&true) {
            a += 1;
        }
        if a - start >= 3 {
            free.push_str(&format!("{start:03X} {}\n", a - start));
        }
    }
    (rom, labels, free)
}

fn main() {
    println!("cargo::rerun-if-changed={COMMON}");
    let common = std::fs::read_to_string(COMMON).expect(COMMON);
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let (rom, labels, free) = bank("src/bios/bios.s", &common);
    std::fs::write(out.join("bios.bin"), &rom).expect("bios.bin");
    std::fs::write(out.join("bios.labels"), labels).expect("bios.labels");
    std::fs::write(out.join("bios.free"), free).expect("bios.free");
    let (rom, labels, free) = bank("src/bios/bios_ext.s", &common);
    std::fs::write(out.join("bios_ext.bin"), &rom).expect("bios_ext.bin");
    std::fs::write(out.join("bios_ext.labels"), labels).expect("bios_ext.labels");
    std::fs::write(out.join("bios_ext.free"), free).expect("bios_ext.free");
}
