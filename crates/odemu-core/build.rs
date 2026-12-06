//! Assembles our own BIOS (`src/bios/bios.s`) into the 1 KB of the CPU's ROM.
use std::path::PathBuf;

fn main() {
    let source_path = "src/bios/bios.s";
    println!("cargo::rerun-if-changed={source_path}");
    let source = std::fs::read_to_string(source_path).expect("src/bios/bios.s");
    let image = match forge_mcs48::asm::assemble(&source) {
        Ok(image) => image,
        Err(errors) => {
            for e in &errors {
                println!("cargo::error={source_path}:{e}");
            }
            std::process::exit(1);
        }
    };
    assert!(image.bytes.len() <= 0x400, "the BIOS is larger than 1 KB");
    // What no line wrote is RET: a routine that is not written yet returns at once.
    let mut rom: Vec<u8> = (0..0x400)
        .map(|a| if image.written.get(a) == Some(&true) { image.bytes[a] } else { 0x83 })
        .collect();
    rom.truncate(0x400);
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    std::fs::write(out.join("bios.bin"), &rom).expect("bios.bin");
    let labels: String = image
        .labels
        .iter()
        .filter(|(n, _)| !n.contains('.'))
        .map(|(n, v)| format!("{n} {v:03X}\n"))
        .collect();
    std::fs::write(out.join("bios.labels"), labels).expect("bios.labels");
}
