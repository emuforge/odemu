//! `odemu-dev notes`: what the BIOS's note routine does with each value of A, measured from the
//! sound that the 8244 then makes, never from the bytes that the BIOS writes.
//!
//! The game runs (with --hold's keys) until the CPU first reaches the routine (--only, $04B by
//! default). From that state, for each A from 0 to 255: the sound is turned off, the routine runs
//! until the CPU is back in the cartridge, and the 8244's sound alone is then played on for 16
//! times its register's length. What is printed is what that sound is (silent, noise, or a tone
//! of so many bits, with its shape), its rate and volume, and what the call left in the BIOS's
//! registers that games see: R3 (the note's frames) and R4 (the place in the tune) of bank 0, and
//! the flags at $3F. With --firmware the routine is the dump's, without it ours: the two lists
//! should be the same.
//!
//! A tone's shape (its bits) is shown only with --shape and only for our BIOS: from the dump's, a
//! shape can be the original's own bytes, which are never shown (the harness's
//! guides/firmware.md). Try only values that games are seen to pass (`odemu-dev bios`): others
//! make the routine read what is not meant as a sound.

use odemu_core::Console;

/// Lines of sound that are measured: 16 times the 24 bits at the slow rate.
const LINES: usize = 24 * 16 * 16;

/// What one call did.
pub struct Note {
    /// What the sound is.
    pub sound: String,
    /// R3, R4 of bank 0 and the flags, after the call.
    pub r3: u8,
    pub r4: u8,
    pub flags: u8,
    /// Which of $A7-$AA the call wrote, as letters (7, 8, 9, A), in order.
    pub wrote: String,
    /// Machine cycles until it was back in the cartridge, or None.
    pub cycles: Option<u64>,
}

/// The sound of `samples`, one a line: what it is.
fn describe(samples: &[i16], show_shape: bool) -> String {
    let max = samples.iter().copied().max().unwrap_or(0);
    if max <= 0 {
        return "silent".to_string();
    }
    // The bit's length: the shortest run of one level, which is 4 or 16 lines.
    let mut shortest = usize::MAX;
    let mut run = 1;
    for pair in samples.windows(2) {
        if pair[0] == pair[1] {
            run += 1;
        } else {
            shortest = shortest.min(run);
            run = 1;
        }
    }
    if shortest == usize::MAX {
        return format!("steady, volume {}", max / 1500);
    }
    let bit = if shortest < 16 { 4 } else { 16 };
    let rate = if bit == 4 { "fast" } else { "slow" };
    // One sample a bit, from the middle of each, after the first edge.
    let first = samples.iter().position(|&s| s != samples[0]).unwrap_or(0);
    let bits: Vec<bool> =
        (first + bit / 2..samples.len()).step_by(bit).map(|i| samples[i] > 0).collect();
    let period = (1..=24).find(|&p| (p..bits.len()).all(|i| bits[i] == bits[i - p]));
    match period {
        Some(p) => {
            // Its shape: the turn of one period that is smallest when read as a number.
            let one: Vec<bool> = bits[..p].to_vec();
            let shape = (0..p)
                .map(|r| {
                    (0..p).map(|i| if one[(i + r) % p] { '1' } else { '0' }).collect::<String>()
                })
                .min()
                .unwrap_or_default();
            if show_shape {
                format!("tone {p:2} bits {shape:24} {rate}, volume {}", max / 1500)
            } else {
                format!(
                    "tone {p:2} bits, {} high, {rate}, volume {}",
                    shape.matches('1').count(),
                    max / 1500
                )
            }
        }
        None => format!("noise {rate}, volume {}", max / 1500),
    }
}

/// Runs the routine at the CPU's place with A (or `register` of the bank in use) = `value`,
/// from `start`.
pub fn note(start: &Console, value: u8, register: Option<u8>, show_shape: bool) -> Note {
    let mut console = start.clone();
    console.bus.vdc.sound.write(0xAA, 0);
    match register {
        Some(r) => {
            let at = console.cpu.register_address(r);
            console.cpu.ram[at] = value;
        }
        None => console.cpu.a = value,
    }
    console.bus.accesses = Some(Vec::new());
    let from = console.cpu.cycles();
    let mut cycles = None;
    while console.cpu.cycles() - from < 50_000 {
        console.step();
        if console.cpu.pc >= 0x400 {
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
        .filter(|a| a.1 && (0xA7..=0xAA).contains(&a.2) && a.4 & 0x08 == 0)
        .map(|a| match a.2 {
            0xA7 => '7',
            0xA8 => '8',
            0xA9 => '9',
            _ => 'A',
        })
        .collect();
    let mut sound = console.bus.vdc.sound.clone();
    sound.clear();
    for _ in 0..LINES {
        sound.line();
    }
    Note {
        sound: describe(&sound.samples, show_shape),
        r3: console.cpu.ram[3],
        r4: console.cpu.ram[4],
        flags: console.cpu.ram[0x3F],
        wrote,
        cycles,
    }
}
