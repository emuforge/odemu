//! The cartridge: its ROM, in banks of 2 KB.
//!
//! The cartridge sees the CPU's address lines A0 to A9 and A11, and not A10, so its first byte is
//! at $400, where the CPU's own ROM ends, and $C00 is its second KB (Dan Boris, 2.0). A larger one
//! chooses its bank of 2 KB with port 1's bits 0 and 1: 4 KB with bit 0, 8 KB with both.

use std::fmt;

/// A bank.
pub const BANK: usize = 0x800;

/// Why a file cannot be a cartridge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// It is empty.
    Empty,
    /// It is larger than four banks.
    TooBig(usize),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "the file is empty"),
            Self::TooBig(size) => write!(f, "{size} bytes is more than a cartridge can have"),
        }
    }
}

impl std::error::Error for Error {}

/// A cartridge in the slot.
#[derive(Clone, Debug)]
pub struct Cartridge {
    rom: Vec<u8>,
    banks: usize,
    sha1: String,
}

impl Cartridge {
    /// A cartridge from a file's data. A file that is not a whole number of banks is filled up
    /// with $FF, and the banks to a power of two.
    ///
    /// # Errors
    /// The data cannot be a cartridge.
    pub fn load(data: &[u8]) -> Result<Self, Error> {
        if data.is_empty() {
            return Err(Error::Empty);
        }
        if data.len() > 4 * BANK {
            return Err(Error::TooBig(data.len()));
        }
        let banks = data.len().div_ceil(BANK).next_power_of_two();
        let mut rom = data.to_vec();
        rom.resize(banks * BANK, 0xFF);
        Ok(Self { rom, banks, sha1: crate::lab::identify(data) })
    }

    /// Its banks of 2 KB.
    #[must_use]
    pub fn banks(&self) -> usize {
        self.banks
    }

    /// The SHA-1 of the file's data, which names the title.
    #[must_use]
    pub fn sha1(&self) -> &str {
        &self.sha1
    }

    /// The byte that the CPU fetches at `address` ($400 and up), with port 1 as `p1`.
    #[must_use]
    pub fn read(&self, address: u16, p1: u8) -> u8 {
        let offset = usize::from(address & 0x3FF) | (usize::from(address >> 1) & 0x400);
        let bank = usize::from(p1 & 3) & (self.banks - 1);
        self.rom[bank * BANK + offset]
    }
}
