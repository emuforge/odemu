//! The 8244's sound: a 24-bit shift register that is played a bit at a time, at one of two
//! rates, with a volume, and noise (Dan Boris, 4.10; `docs/hw/sound.md` says what was measured).
//!
//! Measured in MAME with test programs of our own (`docs/hw/sound.md`):
//! - The register is played from bit 0 of $A9 up to bit 7 of $A7.
//! - A bit lasts 16 lines (983.4 Hz on NTSC, 972.3 Hz on PAL), and 4 at the fast rate,
//!   matching Dan Boris's 983 Hz and 3933 Hz and MAME's 8244/8245 timing (`docs/hw/sound.md`).
//! - The register goes round all the time, and is heard only while the sound is on.
//! - Every 24 bits the register "needs service", with the sound on or off and whatever was
//!   written to it: writing does not start the count again. The status register's bit 2 shows it
//!   only while $A0's bit 2 is set, and reading the status register clears it.
//! - Noise: the register's low 16 bits become a generator, bit 15 taking bit 0 xor bit 5 as they
//!   move down (x^16 + x^5 + 1); the high 8 bits are not played. A register of 0 is silent.
//! - The volume is linear, 0 to 15.
//!
//! - $AA's bit 6 changes nothing: the register goes round either way. Dan Boris's document says
//!   that with it clear the register is played once and the sound stops; played that way, Super
//!   Cobra's engine stops after the first explosion and its explosions are cut short, while it
//!   sounds the same as in MAME when the bit does nothing (`docs/hw/sound.md`).

use forge_state::{StateIo, Stateful};

/// The bits of $AA.
pub mod bits {
    /// The volume, 0 to 15.
    pub const VOLUME: u8 = 0x0F;
    /// Noise.
    pub const NOISE: u8 = 0x10;
    /// The faster rate.
    pub const FAST: u8 = 0x20;
    /// "Recirculation" in Dan Boris's document: with it clear, the register would be played once.
    /// Nothing that it does was seen: the register is played again and again either way.
    pub const LOOP: u8 = 0x40;
    /// Sound on.
    pub const ON: u8 = 0x80;
}

/// The loudest sample, at volume 15.
const FULL: i32 = 15 * 1500;

/// The sound part of the chip, and what it played.
#[derive(Clone, Debug, Default)]
pub struct Sound {
    shift: u32,
    control: u8,
    /// Lines into the current bit.
    lines: u8,
    /// Bits played since the last service, 0 to 23.
    played: u8,
    service: bool,
    bit: bool,
    /// The samples since the last [`Sound::clear`], one a line.
    pub samples: Vec<i16>,
}

impl Sound {
    /// Forgets the samples.
    pub fn clear(&mut self) {
        self.samples.clear();
    }

    /// Whether 24 bits have gone by since the last time the status register was read.
    #[must_use]
    pub fn needs_service(&self) -> bool {
        self.service
    }

    /// Scanlines (`tick_line` calls) from now until `service` becomes true (0 if already set).
    #[must_use]
    pub fn lines_until_service(&self) -> u64 {
        if self.service {
            return 0;
        }
        let period = if self.control & bits::FAST != 0 { 4u64 } else { 16u64 };
        let first = period.saturating_sub(u64::from(self.lines)).max(1);
        let remaining_steps = u64::from(23u8.wrapping_sub(self.played));
        first + remaining_steps * period
    }

    /// For developers' measurements: the lines played of the current bit, so that a tool can
    /// tell where the next bit begins.
    #[must_use]
    pub fn lines_into_bit(&self) -> u8 {
        self.lines
    }

    /// For developers' measurements: starts the current bit again, so that nothing moves for the
    /// next 4 lines.
    pub fn restart_bit(&mut self) {
        self.lines = 0;
    }

    /// A read of the status register.
    pub fn status_read(&mut self) {
        self.service = false;
    }

    /// A write of $A7 to $AA.
    pub fn write(&mut self, address: u8, value: u8) {
        match address {
            0xA7 => self.shift = (self.shift & 0x00_FFFF) | u32::from(value) << 16,
            0xA8 => self.shift = (self.shift & 0xFF_00FF) | u32::from(value) << 8,
            0xA9 => self.shift = (self.shift & 0xFF_FF00) | u32::from(value),
            _ => self.control = value,
        }
    }

    /// One bit's time: the register moves down by one.
    fn step(&mut self) {
        self.played += 1;
        if self.played == 24 {
            self.played = 0;
            self.service = true;
        }
        let out = self.shift & 1;
        if self.control & bits::NOISE != 0 {
            let low = self.shift & 0xFFFF;
            self.shift = (self.shift & 0xFF_0000) | (low >> 1) | (out ^ (low >> 5) & 1) << 15;
        } else {
            self.shift = (self.shift >> 1) | out << 23;
        }
        self.bit = out != 0;
    }

    /// Advances the shift clock by one scanline (16 lines per bit, or 4 at the fast rate) without
    /// pushing an audio sample.
    pub fn tick_line(&mut self) {
        self.lines += 1;
        let period = if self.control & bits::FAST != 0 { 4 } else { 16 };
        if self.lines >= period {
            self.lines = 0;
            self.step();
        }
    }

    /// Appends one sample at the current output level.
    pub fn sample(&mut self) {
        let level = if self.control & bits::ON != 0 && self.bit {
            i32::from(self.control & bits::VOLUME) * FULL / 15
        } else {
            0
        };
        self.samples.push(level as i16);
    }

    /// One line: advances the shift clock and pushes one sample (used by measurement tools).
    pub fn line(&mut self) {
        self.tick_line();
        self.sample();
    }
}

impl Stateful for Sound {
    fn state(&mut self, io: &mut StateIo) {
        self.shift.state(io);
        self.control.state(io);
        self.lines.state(io);
        self.played.state(io);
        self.service.state(io);
        self.bit.state(io);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn re_enabling_sound_outputs_live_shift_bit_immediately() {
        let mut sound = Sound::default();
        // Fill shift register with 1s (as Frogger does when bit-banging $AA bit 7).
        sound.write(0xA7, 0xFF);
        sound.write(0xA8, 0xFF);
        sound.write(0xA9, 0xFF);
        // Keep sound OFF across a full 16-line shift period so step() runs while OFF.
        sound.write(0xAA, 0x0F);
        for _ in 0..20 {
            sound.tick_line();
        }
        // Turning sound ON must output immediately without waiting up to 15 lines for next step().
        sound.write(0xAA, bits::ON | 0x0F);
        sound.sample();
        assert_eq!(sound.samples.last().copied(), Some(FULL as i16));
        // Turning sound OFF must silence immediately.
        sound.write(0xAA, 0x0F);
        sound.sample();
        assert_eq!(sound.samples.last().copied(), Some(0));
    }

    #[test]
    fn lines_until_service_matches_exact_tick_line_count() {
        for fast in [false, true] {
            for start_lines in [0u8, 1, 3, 4, 10, 15] {
                for start_played in [0u8, 1, 12, 22, 23] {
                    let mut sound = Sound {
                        control: if fast { bits::FAST } else { 0 },
                        lines: start_lines,
                        played: start_played,
                        ..Sound::default()
                    };
                    let expected = sound.lines_until_service();
                    assert!(expected > 0);
                    for i in 1..expected {
                        sound.tick_line();
                        assert!(
                            !sound.needs_service(),
                            "fast={fast} lines={start_lines} played={start_played} early at {i}/{expected}"
                        );
                    }
                    sound.tick_line();
                    assert!(
                        sound.needs_service(),
                        "fast={fast} lines={start_lines} played={start_played} missed at {expected}"
                    );
                    assert_eq!(sound.lines_until_service(), 0);
                }
            }
        }
    }
}
