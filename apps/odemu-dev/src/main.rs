//! Runs the core without a window, for developers: to time it, see its pictures and watch what a
//! game asks of the BIOS. It only reads games (`docs/development.md`).
#![forbid(unsafe_code)]

#[cfg(feature = "firmware")]
mod compare;
mod notes;

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use forge_app::files;
use odemu_core::input::{key, stick};
use odemu_core::{Cartridge, Console, HEIGHT, Input, Settings, Video, WIDTH};

const USAGE: &str = "\
usage: odemu-dev COMMAND GAME [options]

  run      runs the frames, and says how long they took and what the last picture's hash is,
           with us, the CPU time of a frame in microseconds, and ram, a hash of the RAM
  verify   hashes of each frame's memory, picture, sound and state, 8 bytes each, to --out
  core     a hash of each frame's memory and state, 8 bytes, to --out
  reload   fails unless the game goes on the same after states are loaded in the middle
  shot     pictures after the frames --at (with commas), to --out-N.ppm
  wav      the sound of the frames, to the WAV file --out
  bios     what the game asks of the BIOS: each address below $400 that the cartridge calls or
           jumps to, how often, from where and with which registers, and which bytes of the BIOS
           it reads as data (MOVP3). --calls N prints the first N in the order that they came
  taps     each MOVX of the frames from --from (default: only the last): what, the time since the frame before ended, in lines,
           the cartridge's instruction (one in the BIOS is shown only as bios), and where it went
           by port 1: vdc, ram, both, copy, or none; and each read and write of ports 1 and 2 and
           the bus (IN, OUT)
  compare  only in a build with the `firmware` feature, and with --firmware: runs the game with
           the dump's BIOS, and at each call from the game runs the same call with ours from the
           same state, and says where they differ: registers, return, the CPU's RAM, the RAM, the
           8244. Values that could be the BIOS's own bytes are never shown. --calls N prints the
           first N calls that differed (--only ADDR: of that address), and --watch MEMORY:ADDR
           (iram, xram, vdc) the 8 bytes there before each, and after it on each side
  vblanks  the state where each frame's V-blank begins, for frames --at (or all to --frames): the
           CPU, its RAM, the RAM and the 8244's registers, as a reference's debugger dumps them
  handoff  the state when the cartridge first runs after power on: the CPU, its RAM, the RAM
           and the 8244's registers; with --only ADDR, when the CPU first reaches ADDR (from frame
           --from on)
  notes    the BIOS's note routine (--only, default $04B) with each A in --values (hexadecimal, with
           commas: only values that games are seen to pass), from the first time the game jumps or
           calls there (from frame --from on): what the 8244 then plays, listened to a bit at a time (silent, noise, or a
           tone and its shape), its rate and volume, the registers that make it in our 8244, and
           R3, R4 (bank 0) and the flags at $3F after the call. With --firmware the dump's routine,
           without it ours. --vary R0 to R7 puts the value in that register of the bank in use
           instead of A, and --set R1=25 (again for more) sets a register, or 3F=01 the CPU's RAM,
           ram:7F=02 the RAM, or IE=0 the interrupts (off), for every value.
           --keys 0,1,space,...,none holds each key through the call instead, and shows A, the PSW and
           bank 0's registers that it gives back; --regs shows those and the bank in use for each
           value instead of the sound, with the CPU's RAM from $10 and the RAM at $60 to $7F. --returns
           waits for the call to come back (for a routine that waits for frames)
  regs     the 8244's registers after the frames, as hexadecimal
  charset  `odemu-dev charset FILE`: writes our character set as the 8244's 512 bytes, for a
           reference emulator that needs a file in the chip's place

  --frames N      N frames (default 600)
  --at A,B,...    `shot`: after which frames
  --out PREFIX    where the pictures or the sound go (default: shot, or sound.wav)
  --plays         buttons: key 1 and fire at first to pass SELECT GAME, then movement and fire
  --hold F:NAMES  from frame F on (F-G: up to frame G), these are held, with commas: up, down,
                  left, right, fire (stick 0), 2up ... 2fire (stick 1), or a key of the keyboard
                  (0-9, A-Z, space, enter, clear, yes, no, + - * / = . ?); several spans with ;
  --pal           the PAL machine (Videopac, 8245)
  --firmware F    with the `firmware` feature only: runs the BIOS from F, a dump of your own
                  console, in place of ours, to watch it where it meets the game
                  (docs/development.md). `run` refuses it, as every measured run does

It ends with status 3 when the core refuses the game.
";

struct Options {
    frames: usize,
    at: Vec<usize>,
    out: Option<String>,
    holds: Vec<(usize, usize, Input)>,
    plays: bool,
    video: Video,
    firmware: Option<String>,
    calls: usize,
    from: Option<usize>,
    only: Option<u32>,
    watch: Option<(String, u32)>,
    vary: Option<u8>,
    values: Vec<u8>,
    set: Vec<(u8, u8)>,
    set_ram: Vec<(u8, u8)>,
    set_ie: Option<bool>,
    keys: Vec<String>,
    regs: bool,
    returns: bool,
}

/// One state for `vblanks`: a heading, then the CPU, its RAM, the RAM and the 8244's registers.
fn print_state(console: &odemu_core::Console, heading: &str) {
    let cpu = &console.cpu;
    println!(
        "{heading} PC={:03X} A={:02X} PSW={:02X} P1={:02X} P2={:02X}",
        cpu.pc,
        cpu.a,
        cpu.read_psw(),
        cpu.p1,
        cpu.p2
    );
    let dump = |name: &str, bytes: &[u8]| {
        for (i, row) in bytes.chunks(16).enumerate() {
            let b: Vec<String> = row.iter().map(|b| format!("{b:02x}")).collect();
            println!("{name} {:02x}:{}", i * 16, b.join(","));
        }
    };
    dump("intram", &cpu.ram[..64]);
    dump("extram", &console.bus.ram);
    dump("video", &console.bus.vdc.regs);
}

fn parse_holds(text: &str) -> Result<Vec<(usize, usize, Input)>, String> {
    let mut holds = Vec::new();
    for span in text.split(';').filter(|s| !s.is_empty()) {
        let (frames, names) = span.split_once(':').ok_or("--hold F:NAMES")?;
        let (from, to) = match frames.split_once('-') {
            Some((a, b)) => (a.parse().map_err(|_| "a frame")?, b.parse().map_err(|_| "a frame")?),
            None => (frames.parse().map_err(|_| "a frame")?, usize::MAX),
        };
        let mut input = Input::default();
        for name in names.split(',') {
            let (s, n) = match name.strip_prefix('2') {
                Some(rest) if !rest.is_empty() => (1, rest),
                _ => (0, name),
            };
            let bit = match n {
                "up" => Some(stick::UP),
                "down" => Some(stick::DOWN),
                "left" => Some(stick::LEFT),
                "right" => Some(stick::RIGHT),
                "fire" => Some(stick::FIRE),
                _ => None,
            };
            match bit {
                Some(b) => input.joysticks[s] |= b,
                None => input.keys |= key(name).ok_or_else(|| format!("no key {name}"))?,
            }
        }
        holds.push((from, to, input));
    }
    Ok(holds)
}

fn plays(frame: usize) -> Input {
    let at = frame % 240;
    let mut input = Input::default();
    if frame < 1200 {
        if (60..68).contains(&at) {
            input.keys |= key("1").unwrap_or(0);
        }
        if (120..128).contains(&at) {
            input.joysticks[0] |= stick::FIRE;
        }
        return input;
    }
    if at < 170 {
        input.joysticks[0] |= stick::RIGHT;
    } else if (180..200).contains(&at) {
        input.joysticks[0] |= stick::UP;
    } else if (200..220).contains(&at) {
        input.joysticks[0] |= stick::LEFT;
    }
    if frame % 37 < 4 {
        input.joysticks[0] |= stick::FIRE;
    }
    input
}

fn held(options: &Options, frame: usize) -> Input {
    let mut input = if options.plays { plays(frame) } else { Input::default() };
    for (from, to, i) in &options.holds {
        if (*from..=*to).contains(&frame) {
            input.joysticks[0] |= i.joysticks[0];
            input.joysticks[1] |= i.joysticks[1];
            input.keys |= i.keys;
        }
    }
    input
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut o = Options {
        frames: 600,
        at: Vec::new(),
        out: None,
        holds: Vec::new(),
        plays: false,
        video: Video::Ntsc,
        firmware: None,
        calls: 0,
        from: None,
        only: None,
        watch: None,
        vary: None,
        values: Vec::new(),
        set: Vec::new(),
        set_ram: Vec::new(),
        set_ie: None,
        keys: Vec::new(),
        regs: false,
        returns: false,
    };
    let mut i = 0;
    while i < args.len() {
        let value = || args.get(i + 1).cloned().ok_or(format!("{} needs a value", args[i]));
        match args[i].as_str() {
            "--frames" => o.frames = value()?.parse().map_err(|_| "--frames N")?,
            "--at" => {
                o.at = value()?
                    .split(',')
                    .map(|f| f.parse().map_err(|_| "--at A,B"))
                    .collect::<Result<_, _>>()?
            }
            "--out" => o.out = Some(value()?),
            "--values" => {
                o.values = value()?
                    .split(',')
                    .map(|v| u8::from_str_radix(v.trim_start_matches('$'), 16))
                    .collect::<Result<_, _>>()
                    .map_err(|_| "--values XX,YY (hexadecimal)")?
            }
            "--returns" => {
                o.returns = true;
                i -= 1;
            }
            "--regs" => {
                o.regs = true;
                i -= 1;
            }
            "--keys" => o.keys = value()?.split(',').map(str::to_string).collect(),
            "--set" => {
                let v = value()?;
                let (r, x) = v.split_once('=').ok_or("--set R1=25")?;
                // IE=0 or IE=1: the CPU's interrupt enable.
                if r == "IE" {
                    o.set_ie = Some(x == "1");
                    i += 2;
                    continue;
                }
                // ram:7F=02: the RAM outside the CPU.
                if let Some(a) = r.strip_prefix("ram:") {
                    let a = u8::from_str_radix(a, 16)
                        .ok()
                        .filter(|&a| a < 0x80)
                        .ok_or("--set ram:7F=02")?;
                    o.set_ram.push((a, u8::from_str_radix(x, 16).map_err(|_| "--set ram:7F=02")?));
                    i += 2;
                    continue;
                }
                // R0 to R7, or an address of the CPU's RAM in hexadecimal (as 0x80 and up).
                let r = match r.strip_prefix('R') {
                    Some(n) => n.parse().ok().filter(|&n: &u8| n < 8),
                    None => u8::from_str_radix(r, 16).ok().filter(|&a| a < 0x80).map(|a| a | 0x80),
                }
                .ok_or("--set R0 to R7, or an address of the CPU's RAM")?;
                o.set.push((r, u8::from_str_radix(x, 16).map_err(|_| "--set R1=25")?));
            }
            "--vary" => {
                let v = value()?;
                o.vary = match v.as_str() {
                    "A" => None,
                    r => Some(
                        r.strip_prefix('R')
                            .and_then(|n| n.parse().ok())
                            .filter(|&n: &u8| n < 8)
                            .ok_or("--vary A or R0 to R7")?,
                    ),
                }
            }
            "--hold" => o.holds.extend(parse_holds(&value()?)?),
            "--only" => {
                o.only = Some(
                    u32::from_str_radix(value()?.trim_start_matches('$'), 16)
                        .map_err(|_| "--only ADDR")?,
                )
            }
            "--watch" => {
                let v = value()?;
                let (memory, at) = v.split_once(':').ok_or("--watch MEMORY:ADDR")?;
                o.watch = Some((
                    memory.to_string(),
                    u32::from_str_radix(at, 16).map_err(|_| "--watch MEMORY:ADDR")?,
                ));
            }
            "--from" => o.from = Some(value()?.parse().map_err(|_| "--from N")?),
            "--calls" => o.calls = value()?.parse().map_err(|_| "--calls N")?,
            "--firmware" => o.firmware = Some(value()?),
            "--pal" => {
                o.video = Video::Pal;
                i -= 1;
            }
            "--plays" => {
                o.plays = true;
                i -= 1;
            }
            "--headless" => {
                i -= 1;
            }
            other => return Err(format!("unknown option {other}")),
        }
        i += 2;
    }
    if let Some(&last) = o.at.iter().max() {
        o.frames = o.frames.max(last);
    }
    Ok(o)
}

fn console(game: &[u8], options: &Options) -> Result<Console, String> {
    let settings = Settings { video: options.video, ..Settings::default() };
    let cartridge = Cartridge::load(game).map_err(|e| e.to_string())?;
    let bios = match &options.firmware {
        None => Box::new(*odemu_core::BIOS),
        Some(path) => firmware(path)?,
    };
    Ok(Console::with_bios(cartridge, bios, &settings))
}

#[cfg(feature = "firmware")]
fn firmware(path: &str) -> Result<Box<[u8; 1024]>, String> {
    let data = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    match forge_firmware::identify(&data, &compare::KNOWN) {
        Ok(name) => eprintln!("firmware: {name}"),
        Err(sha1) => eprintln!("firmware: not a known dump (SHA-1 {sha1}); going on"),
    }
    let bytes: [u8; 1024] = data.try_into().map_err(|_| "the BIOS is 1024 bytes".to_string())?;
    Ok(Box::new(bytes))
}

#[cfg(not(feature = "firmware"))]
fn firmware(_: &str) -> Result<Box<[u8; 1024]>, String> {
    Err("--firmware needs a build with the `firmware` feature (docs/development.md)".into())
}

fn write_ppm(console: &Console, path: &Path) -> Result<(), String> {
    let mut data = format!("P6\n{WIDTH} {HEIGHT}\n255\n").into_bytes();
    data.extend(console.picture_rgb());
    std::fs::write(path, data).map_err(|e| format!("{}: {e}", path.display()))
}

fn write_wav(samples: &[i16], rate: u32, path: &Path) -> Result<(), String> {
    let mut data = Vec::new();
    let bytes = (samples.len() * 2) as u32;
    data.extend_from_slice(b"RIFF");
    data.extend_from_slice(&(36 + bytes).to_le_bytes());
    data.extend_from_slice(b"WAVEfmt ");
    data.extend_from_slice(&16u32.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&rate.to_le_bytes());
    data.extend_from_slice(&(rate * 2).to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    data.extend_from_slice(&16u16.to_le_bytes());
    data.extend_from_slice(b"data");
    data.extend_from_slice(&bytes.to_le_bytes());
    for s in samples {
        data.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(path, data).map_err(|e| format!("{}: {e}", path.display()))
}

fn hash(data: &[u8]) -> u64 {
    // FNV-1a: only to tell pictures apart.
    data.iter()
        .fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

fn hash_bytes(mut h: u64, data: &[u8]) -> u64 {
    let (words, rest) = data.as_chunks::<8>();
    for word in words {
        h = (h ^ u64::from_le_bytes(*word)).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
    }
    rest.iter().fold(h, |h, &byte| (h ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

fn ram_hash(console: &Console) -> u64 {
    let h = hash_bytes(1, &console.cpu.ram[..64]);
    hash_bytes(h, &console.bus.ram)
}

fn cpu_time(start: Instant) -> f64 {
    let ran = std::fs::read_to_string("/proc/thread-self/schedstat").ok();
    let ran = ran.and_then(|text| text.split(' ').next()?.parse::<f64>().ok());
    ran.map_or_else(|| start.elapsed().as_secs_f64(), |ns| ns / 1e9)
}

fn frame_hashes(console: &mut Console) -> [u64; 4] {
    let sound: Vec<u8> = console.sound().iter().flat_map(|s| s.to_le_bytes()).collect();
    let state = console.save_state();
    [
        ram_hash(console),
        hash_bytes(1, console.picture()),
        hash_bytes(1, &sound),
        hash_bytes(1, &state),
    ]
}

fn reload(first: &Console, options: &Options) -> Result<usize, String> {
    let (mut old, mut other) = (first.clone(), first.clone());
    let (mut frame, mut checked) = (1, 0);
    while frame <= options.frames {
        old.run_frame(held(options, frame));
        frame += 1;
        if frame < 400 || frame % 500 != 400 {
            continue;
        }
        let state = old.save_state();
        for f in frame..(frame + 90).min(options.frames + 1) {
            other.run_frame(held(options, f));
        }
        other.load_state(&state)?;
        for f in frame..(frame + 60).min(options.frames + 1) {
            old.run_frame(held(options, f));
            other.run_frame(held(options, f));
            if frame_hashes(&mut old) != frame_hashes(&mut other) {
                return Err(format!("frame {f} differs, after the state of frame {frame}"));
            }
            checked += 1;
        }
        frame = (frame + 60).min(options.frames + 1);
    }
    Ok(checked)
}

#[derive(Default)]
struct Entry {
    count: usize,
    from: BTreeMap<u16, usize>,
    first: String,
}

/// What the cartridge asks of the BIOS.
fn bios_log(console: &mut Console, options: &Options) {
    let mut entries: BTreeMap<u16, Entry> = BTreeMap::new();
    let mut reads: BTreeMap<u16, usize> = BTreeMap::new();
    let mut printed = 0;
    let mut interrupts: BTreeMap<u16, usize> = BTreeMap::new();
    let mut last = (0u16, 0u8, false);
    for frame in 1..=options.frames {
        let input = held(options, frame);
        console.bus.bios_reads = Some(Vec::new());
        let mut seen = |cpu: &forge_mcs48::Cpu, bus: &odemu_core::Bus| {
            let (from, sp, in_interrupt) = last;
            let interrupt = cpu.in_interrupt && !in_interrupt;
            if interrupt {
                *interrupts.entry(cpu.pc).or_default() += 1;
            }
            if cpu.pc < 0x400 && from >= 0x400 && !interrupt && cpu.sp() != sp.wrapping_sub(1) & 7 {
                let regs: Vec<String> =
                    (0..8).map(|r| format!("{:02X}", cpu.register(r))).collect();
                let line = format!(
                    "frame {frame} ${:03X} from ${from:03X}: A={:02X} R0-7={} PSW={:02X} P1={:02X} P2={:02X}{}",
                    cpu.pc,
                    cpu.a,
                    regs.join(" "),
                    cpu.read_psw(),
                    bus.p1,
                    bus.p2,
                    if cpu.sp() == (sp + 1) & 7 { " call" } else { " jump" }
                );
                let e = entries.entry(cpu.pc).or_default();
                e.count += 1;
                *e.from.entry(from).or_default() += 1;
                if e.first.is_empty() {
                    e.first.clone_from(&line);
                }
                if printed < options.calls {
                    println!("{line}");
                    printed += 1;
                }
            }
            if cpu.pc >= 0x400 && from < 0x400 && from != 0 && printed < options.calls {
                println!(
                    "frame {frame}   back to ${:03X}: A={:02X} R0-7={} PSW={:02X} P1={:02X} SP {}",
                    cpu.pc,
                    cpu.a,
                    (0..8)
                        .map(|r| format!("{:02X}", cpu.register(r)))
                        .collect::<Vec<_>>()
                        .join(" "),
                    cpu.read_psw(),
                    bus.p1,
                    if cpu.sp() == sp {
                        "same"
                    } else if cpu.sp() == sp.wrapping_sub(1) & 7 {
                        "-1"
                    } else {
                        "other"
                    }
                );
                printed += 1;
            }
            last = (cpu.pc, cpu.sp(), cpu.in_interrupt);
        };
        console.run_frame_stepped(input, &mut seen);
        // Only the cartridge's reads: the BIOS's reads of itself are never shown.
        for (a, by_cartridge) in console.bus.bios_reads.take().unwrap_or_default() {
            if by_cartridge {
                *reads.entry(a).or_default() += 1;
            }
        }
    }
    for (vector, n) in &interrupts {
        println!("interrupt ${vector:03X}: {n} times");
    }
    println!("entries from the cartridge into $000-$3FF:");
    for (address, e) in &entries {
        let from: Vec<String> =
            e.from.iter().take(6).map(|(f, n)| format!("${f:03X}x{n}")).collect();
        println!("  ${address:03X}  {:6} times  from {}", e.count, from.join(" "));
        println!("        first: {}", e.first);
    }
    if !reads.is_empty() {
        println!("bytes of $000-$3FF read as data by the cartridge:");
        for (a, n) in &reads {
            println!("  ${a:03X} x{n}");
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if matches!(args.first().map(String::as_str), Some("-h" | "--help" | "help")) {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let (Some(command), Some(game)) = (args.first(), args.get(1)) else {
        eprint!("{USAGE}");
        return ExitCode::FAILURE;
    };
    if command == "charset" {
        // Our character set as the 8244's 512 bytes, for a closed-box reference that needs one.
        return match std::fs::write(game, odemu_core::charset::CHARSET) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{game}: {e}");
                ExitCode::FAILURE
            }
        };
    }
    let options = match parse(&args[2..]) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}\n\n{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let file = match files::read_game(Path::new(game), &["bin", "rom"]) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{game}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut console = match console(&file, &options) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{game}: {e}");
            return ExitCode::from(3);
        }
    };
    let result = match command.as_str() {
        "run" => {
            if options.firmware.is_some() {
                eprintln!("run is a measured run: it refuses --firmware");
                return ExitCode::FAILURE;
            }
            let start = Instant::now();
            let before = cpu_time(start);
            for frame in 1..=options.frames {
                console.run_frame(held(&options, frame));
            }
            let seconds = start.elapsed().as_secs_f64();
            let us = (cpu_time(start) - before) * 1e6 / options.frames.max(1) as f64;
            let ram = ram_hash(&console);
            println!(
                "{{\"frames\": {}, \"seconds\": {seconds:.4}, \"us\": {us:.2}, \"ram\": \"{ram:016x}\", \"fps\": {:.0}, \"picture\": \"{:016x}\"}}",
                options.frames,
                options.frames as f64 / seconds,
                hash(console.picture())
            );
            Ok(())
        }
        "verify" | "core" => (|| {
            let Some(out) = options.out.as_deref() else {
                return Err("--out is needed".into());
            };
            let mut bytes = Vec::with_capacity(options.frames * 32);
            for frame in 1..=options.frames {
                console.run_frame(held(&options, frame));
                let [ram, picture, sound, state] = frame_hashes(&mut console);
                if command == "core" {
                    bytes.extend(hash_bytes(ram, &state.to_le_bytes()).to_le_bytes());
                } else {
                    [ram, picture, sound, state].iter().for_each(|h| bytes.extend(h.to_le_bytes()));
                }
            }
            std::fs::write(out, bytes)
                .map_err(|e| format!("{out}: {e}"))
                .inspect(|()| println!("{} frames", options.frames))
        })(),
        "reload" => reload(&console, &options)
            .map(|checked| println!("{checked} frames after loading were the same")),
        "shot" => (|| {
            let out = options.out.clone().unwrap_or_else(|| "shot".into());
            let at = if options.at.is_empty() { vec![options.frames] } else { options.at.clone() };
            for frame in 1..=options.frames {
                console.run_frame(held(&options, frame));
                if at.contains(&frame) {
                    write_ppm(&console, Path::new(&format!("{out}-{frame}.ppm")))?;
                }
            }
            Ok(())
        })(),
        "wav" => {
            let mut samples = Vec::new();
            for frame in 1..=options.frames {
                console.run_frame(held(&options, frame));
                samples.extend_from_slice(console.sound());
            }
            let rate = options.video.sound_hz().round() as u32;
            write_wav(&samples, rate, Path::new(options.out.as_deref().unwrap_or("sound.wav")))
        }
        "bios" => {
            bios_log(&mut console, &options);
            Ok(())
        }
        "taps" => {
            // Each MOVX of the last frame: the time since the frame before it ended, in lines, and
            // the cartridge's instruction (an address in the BIOS is shown only as "bios").
            let from = options.from.unwrap_or(options.frames).max(1);
            for frame in 1..from {
                console.run_frame(held(&options, frame));
            }
            let line = console.settings().video.timing().1 as f64;
            for frame in from..=options.frames {
                let start = console.cpu.cycles() * console.bus.ticks();
                console.bus.accesses = Some(Vec::new());
                let mut pcs: Vec<(usize, u16)> = Vec::new();
                // Lines that go between the accesses: the timer, and where the game enters the BIOS
                // and comes back, with the registers of the bank in use and of bank 0.
                let mut marks: Vec<(usize, String)> = Vec::new();
                let mut last_timer = (console.cpu.timer, console.cpu.in_interrupt);
                let mut last_pc = console.cpu.pc;
                let ticks = console.bus.ticks();
                let mut seen = |cpu: &forge_mcs48::Cpu, bus: &odemu_core::Bus| {
                    let index = bus.accesses.as_ref().map_or(0, Vec::len);
                    pcs.push((index, cpu.pc));
                    let at = (cpu.cycles() * ticks - start) as f64 / line;
                    let now = (cpu.timer, cpu.in_interrupt);
                    if now != last_timer {
                        let pc = if cpu.pc < 0x400 {
                            "bios".to_string()
                        } else {
                            format!("{:03X}", cpu.pc)
                        };
                        marks.push((
                            index,
                            format!(
                                "# timer {:?} T={:02X} interrupt {} at {at:8.3} pc {pc} f{frame}",
                                cpu.timer, cpu.t, cpu.in_interrupt
                            ),
                        ));
                        last_timer = now;
                    }
                    let regs = |cpu: &forge_mcs48::Cpu| {
                        let bank: Vec<String> =
                            (0..8).map(|r| format!("{:02X}", cpu.register(r))).collect();
                        let zero: Vec<String> =
                            (0..8).map(|r| format!("{:02X}", cpu.ram[r])).collect();
                        format!(
                            "A={:02X} PSW={:02X} R0-7={} bank0={} P1={:02X} P2={:02X}",
                            cpu.a,
                            cpu.read_psw(),
                            bank.join(" "),
                            zero.join(" "),
                            cpu.p1,
                            cpu.p2
                        )
                    };
                    if cpu.pc < 0x400 && last_pc >= 0x400 {
                        marks.push((
                            index,
                            format!(
                                "# enter ${:03X} from ${last_pc:03X} at {at:8.3} f{frame}: {}",
                                cpu.pc,
                                regs(cpu)
                            ),
                        ));
                    } else if cpu.pc >= 0x400 && last_pc < 0x400 {
                        marks.push((
                            index,
                            format!(
                                "# back at ${:03X} at {at:8.3} f{frame}: {}",
                                cpu.pc,
                                regs(cpu)
                            ),
                        ));
                    }
                    last_pc = cpu.pc;
                };
                console.run_frame_stepped(held(&options, frame), &mut seen);
                let accesses = console.bus.accesses.take().unwrap_or_default();
                let mut p = 0;
                let mut m = 0;
                for (i, a) in accesses.iter().enumerate() {
                    while m < marks.len() && marks[m].0 <= i {
                        println!("{}", marks[m].1);
                        m += 1;
                    }
                    let (tick, address, value) = (&a.tick, a.address, a.value);
                    while p + 1 < pcs.len() && pcs[p + 1].0 <= i {
                        p += 1;
                    }
                    let pc = pcs.get(p).map_or(0, |p| p.1);
                    let at = (*tick - start) as f64 / line;
                    let pc = if pc < 0x400 { "bios".to_string() } else { format!("{pc:03X}") };
                    use odemu_core::bus::AccessKind;
                    match a.kind {
                        AccessKind::Read | AccessKind::Write => println!(
                            "{} {address:02X} {value:02X} at {at:8.3} pc {pc} f{frame} {}",
                            if a.kind == AccessKind::Write { "W" } else { "R" },
                            odemu_core::bus::target_name(a.p1)
                        ),
                        AccessKind::PortIn(n) => {
                            println!("IN P{n} {value:02X} at {at:8.3} pc {pc} f{frame}");
                        }
                        AccessKind::PortOut(n) => {
                            println!("OUT P{n} {value:02X} at {at:8.3} pc {pc} f{frame}");
                        }
                        AccessKind::Bus => {
                            println!("IN BUS {value:02X} at {at:8.3} pc {pc} f{frame}")
                        }
                    }
                }
                for (_, text) in &marks[m..] {
                    println!("{text}");
                }
            }
            Ok(())
        }
        #[cfg(feature = "firmware")]
        "compare" => {
            if options.firmware.is_none() {
                eprintln!("compare needs --firmware");
                return ExitCode::FAILURE;
            }
            let firmware_options = forge_firmware::Options {
                frames: options.frames,
                detail: options.calls,
                only: options.only,
                watch: options.watch.clone(),
                digits: 3,
                ..forge_firmware::Options::default()
            };
            let mut machine = compare::Odyssey2 { console, ours: odemu_core::BIOS };
            let input = |frame: usize| {
                let i = held(&options, frame);
                u32::from(i.joysticks[0]) | (i.keys as u32) << 8
            };
            let report = forge_firmware::compare(&mut machine, &input, &firmware_options);
            print!("{}", report.text());
            Ok(())
        }
        "vblanks" => {
            // The state where each frame's V-blank begins (frames --at, or every one to --frames),
            // or with --only ADDR each time the CPU arrives at ADDR (arrivals --at): the CPU, its
            // RAM, the RAM and the 8244's registers, in the layout of a reference emulator's
            // debugger dumps, to compare line by line.
            let line = console.settings().video.timing().1;
            let mut arrival = 0usize;
            let mut last_pc = console.cpu.pc;
            for frame in 1..=options.frames {
                let start = console.cpu.cycles();
                let until = console.begin_frame(held(&options, frame));
                while console.cpu.cycles() < until {
                    console.step();
                    if let Some(at) = options.only {
                        let pc = console.cpu.pc;
                        if u32::from(pc) == at && pc != last_pc {
                            arrival += 1;
                            if options.at.is_empty() || options.at.contains(&arrival) {
                                let cycle = console.cpu.cycles() - start;
                                print_state(
                                    &console,
                                    &format!(
                                        "arrival {arrival} frame {frame} cycle {cycle} line {:.2}",
                                        (cycle * console.bus.ticks()) as f64 / line as f64
                                    ),
                                );
                            }
                        }
                        last_pc = pc;
                    }
                }
                console.end_frame();
                if options.only.is_none() && (options.at.is_empty() || options.at.contains(&frame))
                {
                    print_state(&console, &format!("frame {frame}"));
                }
            }
            Ok(())
        }
        "handoff" => {
            // The state when the CPU first runs the cartridge after power on: what the BIOS left.
            // With --only ADDR: the first time the CPU reaches ADDR instead (in frame --from or
            // after), with --hold's keys.
            let mut steps = 0u64;
            let mut frame = 1;
            let mut until = console.begin_frame(held(&options, frame));
            let from = options.from.unwrap_or(0);
            let done = |pc: u16, frame: usize| match options.only {
                Some(at) => u32::from(pc) == at && frame >= from,
                None => pc >= 0x400,
            };
            while !done(console.cpu.pc, frame) && steps < 1_000_000_000 {
                if console.cpu.cycles() >= until {
                    console.end_frame();
                    frame += 1;
                    until = console.begin_frame(held(&options, frame));
                }
                console.step();
                steps += 1;
            }
            println!("frame {frame}");
            let cpu = &console.cpu;
            println!(
                "at ${:03X} after {} cycles: A={:02X} PSW={:02X} F1={} MB={} T={:02X} timer={:?} IE={} TIE={} P1={:02X} P2={:02X} BUS={:02X}",
                cpu.pc,
                cpu.cycles(),
                cpu.a,
                cpu.read_psw(),
                cpu.f1,
                cpu.mb,
                cpu.t,
                cpu.timer,
                cpu.ie,
                cpu.tie,
                cpu.p1,
                cpu.p2,
                cpu.bus
            );
            let dump = |name: &str, bytes: &[u8]| {
                for (i, row) in bytes.chunks(16).enumerate() {
                    let b: Vec<String> = row.iter().map(|b| format!("{b:02X}")).collect();
                    println!("{name} {:02X}: {}", i * 16, b.join(" "));
                }
            };
            dump("iram", &cpu.ram[..64]);
            dump("xram", &console.bus.ram);
            dump("vdc ", &console.bus.vdc.regs);
            Ok(())
        }
        "notes" => {
            let at = options.only.unwrap_or(0x04B);
            let mut frame = 1;
            let mut until = console.begin_frame(held(&options, frame));
            let mut last = 0u16;
            // The first entry from the cartridge (from frame --from on), not a way through from
            // inside the BIOS.
            let first = options.from.unwrap_or(1);
            while u32::from(console.cpu.pc) != at || last < 0x400 || frame < first {
                last = console.cpu.pc;
                if frame > options.frames {
                    eprintln!("the game did not reach ${at:03X} in {} frames", options.frames);
                    return ExitCode::FAILURE;
                }
                if console.cpu.cycles() >= until {
                    console.end_frame();
                    frame += 1;
                    until = console.begin_frame(held(&options, frame));
                }
                console.step();
            }
            println!("${at:03X} first reached in frame {frame}");
            for &(a, x) in &options.set_ram {
                console.bus.ram[usize::from(a)] = x;
            }
            if let Some(ie) = options.set_ie {
                console.cpu.ie = ie;
            }
            for &(r, x) in &options.set {
                let at = if r & 0x80 != 0 {
                    usize::from(r & 0x7F)
                } else {
                    console.cpu.register_address(r)
                };
                console.cpu.ram[at] = x;
            }
            if !options.keys.is_empty() {
                // Each key held through the call, and what the routine gives back.
                for name in &options.keys {
                    let input = if name == "none" {
                        Some(Input::default())
                    } else {
                        match parse_holds(&format!("1:{name}")) {
                            Ok(h) => h.first().map(|h| h.2),
                            Err(e) => {
                                eprintln!("{e}");
                                return ExitCode::FAILURE;
                            }
                        }
                    };
                    let n = notes::note(&console, None, None, input, options.returns);
                    let b: Vec<String> = n.bank0.iter().map(|v| format!("{v:02X}")).collect();
                    let cycles =
                        n.cycles.map_or("did not return".to_string(), |c| format!("{c} cycles"));
                    let r: Vec<String> = n.bank.iter().map(|v| format!("{v:02X}")).collect();
                    let q: Vec<String> = n.queue.iter().map(|v| format!("{v:02X}")).collect();
                    let i: Vec<String> = n.iram.iter().map(|v| format!("{v:02X}")).collect();
                    println!(
                        "{name:6} A={:02X} PSW={:02X} R0-7={} bank0={} P2={:02X} {cycles} A0={:02X} IE={} iram10={} ram60={}",
                        n.a,
                        n.psw,
                        r.join(" "),
                        b.join(" "),
                        n.p2,
                        n.control,
                        u8::from(n.ie),
                        i.join(" "),
                        q.join(" ")
                    );
                }
                return ExitCode::SUCCESS;
            }
            if options.values.is_empty() {
                eprintln!("notes needs --values: the values that games are seen to pass");
                return ExitCode::FAILURE;
            }
            for &value in &options.values {
                let n = notes::note(&console, Some(value), options.vary, None, options.returns);
                if options.regs {
                    let hex = |r: &[u8; 8]| {
                        r.iter().map(|v| format!("{v:02X}")).collect::<Vec<_>>().join(" ")
                    };
                    let cycles =
                        n.cycles.map_or("did not return".to_string(), |c| format!("{c} cycles"));
                    let q: Vec<String> = n.queue.iter().map(|v| format!("{v:02X}")).collect();
                    let i: Vec<String> = n.iram.iter().map(|v| format!("{v:02X}")).collect();
                    println!(
                        "{value:02X}: A={:02X} PSW={:02X} R0-7={} bank0={} P2={:02X} {cycles} A0={:02X} IE={} iram10={} ram60={}",
                        n.a,
                        n.psw,
                        hex(&n.bank),
                        hex(&n.bank0),
                        n.p2,
                        n.control,
                        u8::from(n.ie),
                        i.join(" "),
                        q.join(" ")
                    );
                    continue;
                }
                let cycles =
                    n.cycles.map_or("did not return".to_string(), |c| format!("{c} cycles"));
                let [aa, a7, a8, a9] = n.registers;
                println!(
                    "{value:02X}: {:58} = {aa:02X} {a7:02X} {a8:02X} {a9:02X}  R3={:02X} R4={:02X} $3F={:02X} wrote {:5} {cycles} R2={:02X}",
                    n.sound, n.r3, n.r4, n.flags, n.wrote, n.bank0[2]
                );
            }
            Ok(())
        }
        "regs" => {
            for frame in 1..=options.frames {
                console.run_frame(held(&options, frame));
            }
            for row in console.bus.vdc.regs.chunks(16).enumerate() {
                let bytes: Vec<String> = row.1.iter().map(|b| format!("{b:02X}")).collect();
                println!("{:02X}: {}", row.0 * 16, bytes.join(" "));
            }
            Ok(())
        }
        other => Err(format!("unknown command {other}\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
