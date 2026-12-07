//! `odemu-dev notes`: what the BIOS's note routine does with each value that games pass, found by
//! listening to the 8244 afterwards.
//!
//! The game runs (with --hold's keys) until it first jumps or calls to the routine (--only, $04B
//! by default). From that state, for each value: the sound is turned off, the value goes into A
//! (or the register that --vary names), the routine runs until the CPU is back in the cartridge,
//! (the register is set to F0 CC AA and the sound off first, so that a call that writes only
//! $AA is heard too), and the 8244's sound alone is then played on and listened to, a bit at a time from the next
//! bit of its clock. What is printed is what was heard (silent, noise, or a tone of so many bits
//! and its shape), its rate and volume, the register and control that make that sound in our
//! 8244, and what the call left in the BIOS's registers that games see: R3 (the note's frames) and
//! R4 (the place in the tune) of bank 0, and the flags at $3F. With --firmware the routine is the
//! dump's, without it ours: the two lists should be the same.
//!
//! Try only values that games are seen to pass (`odemu-dev bios`): others make the routine play
//! what was never meant as a sound.

use odemu_core::Console;

/// Bits that are listened to.
const BITS: usize = 72;

/// What one call did.
pub struct Note {
    /// What was heard.
    pub sound: String,
    /// $AA, $A7, $A8 and $A9 that make that sound in our 8244 (all 0 when silent).
    pub registers: [u8; 4],
    /// R3, R4 of bank 0 and the flags, after the call.
    pub r3: u8,
    pub r4: u8,
    pub flags: u8,
    /// Which of $A7-$AA the call wrote, as letters (7, 8, 9, A), in order.
    pub wrote: String,
    /// Machine cycles until it was back in the cartridge or out of its interrupt, or None.
    pub cycles: Option<u64>,
    /// A, PSW, bank 0's R0 to R7 and port 2 after it.
    pub a: u8,
    pub psw: u8,
    pub bank0: [u8; 8],
    pub p2: u8,
    /// The registers of the bank in use after it.
    pub bank: [u8; 8],
    /// The RAM's $60 to $7F after it (where the BIOS's update queue grows), and the CPU's RAM's
    /// $10 to $3F.
    pub queue: [u8; 32],
    pub iram: [u8; 48],
    /// The 8244's $A0.
    pub control: u8,
    /// The CPU's interrupt enable after it.
    pub ie: bool,
}

/// Listens to `console`'s 8244 from now on: what it plays, and the registers that make it.
fn listen(console: &Console) -> (String, [u8; 4]) {
    let mut sound = console.bus.vdc.sound.clone();
    let phase = usize::from(sound.lines_into_bit());
    sound.clear();
    for _ in 0..BITS * 16 + 32 {
        sound.line();
    }
    let samples = &sound.samples;
    let max = samples.iter().copied().max().unwrap_or(0);
    if max <= 0 {
        return ("silent".to_string(), [0; 4]);
    }
    let volume = (max / 1500) as u8;
    // The bit's length: the shortest whole run of one level (not the first, which may have begun
    // before), 4 or 16 lines.
    let mut shortest = usize::MAX;
    let mut run = 0;
    let mut whole = false;
    for pair in samples.windows(2) {
        run += 1;
        if pair[0] != pair[1] {
            if whole {
                shortest = shortest.min(run);
            }
            whole = true;
            run = 0;
        }
    }
    // A run of 16 lines can be 4 bits at the fast rate or 1 at the slow one: the service flag,
    // every 24 bits, tells them apart (96 lines or 384).
    let mut timer = console.bus.vdc.sound.clone();
    timer.status_read();
    let mut flags = Vec::new();
    for line in 0..1000 {
        timer.line();
        if timer.needs_service() {
            flags.push(line);
            timer.status_read();
        }
    }
    let fast = flags.windows(2).next().is_some_and(|w| w[1] - w[0] < 200);
    let length: usize = if shortest < 16 || fast { 4 } else { 16 };
    // The first new bit is heard on the line where the count reaches the length.
    let first = length.saturating_sub(phase).max(1) - 1;
    let heard: Vec<bool> =
        (0..BITS).map(|k| samples[first + k * length + length / 2] > 0).collect();
    let fast = length == 4;
    let rate = if fast { "fast" } else { "slow" };
    let text = |bits: &[bool]| bits.iter().map(|&b| if b { '1' } else { '0' }).collect::<String>();
    let period = [1, 2, 3, 4, 6, 8, 12, 24]
        .into_iter()
        .find(|&p| (p..BITS).all(|i| heard[i] == heard[i - p]));
    let (kind, register, noise) = match period {
        Some(p) => (format!("tone {p:2} bits {:24}", text(&heard[..p])), &heard[..24], false),
        None => (format!("noise from {:16}        ", text(&heard[..16])), &heard[..16], true),
    };
    let value = register.iter().enumerate().fold(0u32, |v, (i, &b)| v | u32::from(b) << i);
    let control = 0x80 | u8::from(noise) << 4 | u8::from(fast) << 5 | volume;
    let registers = [control, (value >> 16) as u8, (value >> 8) as u8, value as u8];
    (format!("{kind} {rate}, volume {volume:2}"), registers)
}

/// Runs the routine at the CPU's place with A (or `register` of the bank in use) = `value`,
/// and `input` held, from `start`.
pub fn note(
    start: &Console,
    value: Option<u8>,
    register: Option<u8>,
    input: Option<odemu_core::Input>,
    returns: bool,
) -> Note {
    let mut console = start.clone();
    if let Some(input) = input {
        console.bus.input = input;
    }
    // The 8244 runs behind the CPU until something reads or writes it: bring it up to now
    // (a read of the 8244's colour register, which changes nothing).
    let now = console.cpu.cycles();
    forge_mcs48::Bus::read_external(&mut console.bus, 0xA3, now);
    // A known register, so that a call that writes only $AA is heard, tone or noise, and at
    // which rate: F0 CC AA, off.
    for (a, v) in [(0xA7, 0xF0), (0xA8, 0xCC), (0xA9, 0xAA)] {
        console.bus.vdc.sound.write(a, v);
    }
    console.bus.vdc.sound.write(0xAA, 0);
    // The call takes less than 4 lines: started at the beginning of a bit, the register does not
    // move while it is written, and the first bit heard afterwards is its bit 0.
    console.bus.vdc.sound.restart_bit();
    if let Some(value) = value {
        match register {
            Some(r) => {
                let at = console.cpu.register_address(r);
                console.cpu.ram[at] = value;
            }
            None => console.cpu.a = value,
        }
    }
    console.bus.accesses = Some(Vec::new());
    let from = console.cpu.cycles();
    let mut cycles = None;
    let in_interrupt = console.cpu.in_interrupt;
    let depth = console.cpu.sp();
    let limit = if returns { 2_000_000 } else { 50_000 };
    while console.cpu.cycles() - from < limit {
        console.step();
        // Back in the cartridge, or out of the interrupt that it was called in (RETR); with
        // `returns`, only once the stack is below where the call left it (a routine that waits
        // for frames sees interrupts that go to the cartridge meanwhile).
        let back = if returns {
            console.cpu.pc >= 0x400 && console.cpu.sp() < depth
        } else {
            console.cpu.pc >= 0x400 || (in_interrupt && !console.cpu.in_interrupt)
        };
        if back {
            cycles = Some(console.cpu.cycles() - from);
            break;
        }
    }
    let wrote: String = console
        .bus
        .accesses
        .take()
        .unwrap_or_default()
        .iter()
        .filter(|a| {
            a.kind == odemu_core::bus::AccessKind::Write
                && (0xA7..=0xAA).contains(&a.address)
                && !matches!(odemu_core::bus::target_name(a.p1), "ram" | "none")
        })
        .map(|a| match a.address {
            0xA7 => '7',
            0xA8 => '8',
            0xA9 => '9',
            _ => 'A',
        })
        .collect();
    let (sound, registers) = listen(&console);
    Note {
        sound,
        registers,
        r3: console.cpu.ram[3],
        r4: console.cpu.ram[4],
        flags: console.cpu.ram[0x3F],
        wrote,
        cycles,
        a: console.cpu.a,
        psw: console.cpu.read_psw(),
        bank0: console.cpu.ram[..8].try_into().unwrap_or_default(),
        p2: console.cpu.p2,
        bank: std::array::from_fn(|r| console.cpu.register(r as u8)),
        queue: console.bus.ram[0x60..0x80].try_into().unwrap_or_default(),
        iram: console.cpu.ram[0x10..0x40].try_into().unwrap_or([0; 48]),
        control: console.bus.vdc.read(0xA0),
        ie: console.cpu.ie,
    }
}
