//! The 8244's sound: a 24-bit shift register that is played a bit at a time, at one of two
//! rates, with a volume, and noise (Dan Boris, 4.10).
//!
//! What is a guess, as no document read gives it: the rates come from the line (a quarter and a
//! sixteenth of the line rate, which on NTSC are Dan Boris's 3933 Hz and 983 Hz); the register
//! is played from bit 0 of $A9 up to bit 7 of $A7; the noise is a 15-bit generator that replaces
//! the register's bit while it is on; and "needs service" is set when all 24 bits have been
//! played, and cleared by a write to the register.

use forge_state::{StateIo, Stateful};

use crate::vdc::Video;

/// The bits of $AA.
pub mod bits {
    /// The volume, 0 to 15.
    pub const VOLUME: u8 = 0x0F;
    /// Noise.
    pub const NOISE: u8 = 0x10;
    /// The faster rate.
    pub const FAST: u8 = 0x20;
    /// The register is played again and again.
    pub const LOOP: u8 = 0x40;
    /// Sound on.
    pub const ON: u8 = 0x80;
}

/// The sound part of the chip, and what it played.
#[derive(Clone, Debug)]
pub struct Sound {
    shift: u32,
    control: u8,
    lines: u8,
    played: u8,
    service: bool,
    noise: u16,
    bit: bool,
    /// The samples since the last [`Sound::clear`], one a line.
    pub samples: Vec<i16>,
}

impl Default for Sound {
    fn default() -> Self {
        Self {
            shift: 0,
            control: 0,
            lines: 0,
            played: 0,
            service: false,
            noise: 1,
            bit: false,
            samples: Vec::new(),
        }
    }
}

impl Sound {
    /// Forgets the samples.
    pub fn clear(&mut self) {
        self.samples.clear();
    }

    /// Whether all 24 bits have been played.
    #[must_use]
    pub fn needs_service(&self) -> bool {
        self.service
    }

    /// A write of $A7 to $AA.
    pub fn write(&mut self, address: u8, value: u8) {
        match address {
            0xA7 => self.shift = (self.shift & 0x00_FFFF) | u32::from(value) << 16,
            0xA8 => self.shift = (self.shift & 0xFF_00FF) | u32::from(value) << 8,
            0xA9 => self.shift = (self.shift & 0xFF_FF00) | u32::from(value),
            _ => {
                self.control = value;
                return;
            }
        }
        self.played = 0;
        self.service = false;
    }

    /// One line: maybe a bit is played, and a sample is made.
    pub fn line(&mut self, _video: Video) {
        if self.control & bits::ON != 0 {
            self.lines += 1;
            let period = if self.control & bits::FAST != 0 { 4 } else { 16 };
            if self.lines >= period {
                self.lines = 0;
                let out = self.shift & 1 != 0;
                self.shift >>= 1;
                if self.control & bits::LOOP != 0 && out {
                    self.shift |= 1 << 23;
                }
                self.played += 1;
                if self.played == 24 {
                    self.played = 0;
                    self.service = true;
                }
                let feedback = (self.noise ^ (self.noise >> 1)) & 1;
                self.noise = (self.noise >> 1) | (feedback << 14);
                self.bit = if self.control & bits::NOISE != 0 { self.noise & 1 != 0 } else { out };
            }
        } else {
            self.bit = false;
        }
        let level = if self.bit { i16::from(self.control & bits::VOLUME) * 1500 } else { 0 };
        self.samples.push(level);
    }
}

impl Stateful for Sound {
    fn state(&mut self, io: &mut StateIo) {
        self.shift.state(io);
        self.control.state(io);
        self.lines.state(io);
        self.played.state(io);
        self.service.state(io);
        self.noise.state(io);
        self.bit.state(io);
    }
}
