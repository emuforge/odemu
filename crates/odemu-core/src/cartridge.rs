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
    /// Philips Videopac 4 KB XROM layout (3 KB linear code at `$400..$FFF` with A10 connected,
    /// plus 1 KB external data ROM at `$000..$3FF` read via `MOVX` when P1.0 is low and neither
    /// VDC nor RAM is selected).
    xrom: bool,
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
        // A 4 KB XROM places its entry vectors at $400 (with the standard BIOS IRQ trampoline
        // `JMP $009` = 04 09 at $402), whereas a standard 2×2 KB banked 4 KB cartridge starts in
        // bank 1 at offset $800.
        let xrom = data.len() == 2 * BANK
            && data[0x402..0x404] == [0x04, 0x09]
            && data[0x802..0x804] != [0x04, 0x09];
        let banks = data.len().div_ceil(BANK).next_power_of_two();
        let mut rom = data.to_vec();
        rom.resize(banks * BANK, 0xFF);
        Ok(Self { rom, banks, xrom, sha1: crate::lab::identify(data) })
    }

    /// Its banks of 2 KB.
    #[must_use]
    pub fn banks(&self) -> usize {
        self.banks
    }

    /// Whether this cartridge uses the 4 KB XROM layout (3 KB linear code + 1 KB external data).
    #[must_use]
    pub fn is_xrom(&self) -> bool {
        self.xrom
    }

    /// The SHA-1 of the file's data, which names the title.
    #[must_use]
    pub fn sha1(&self) -> &str {
        &self.sha1
    }

    /// The byte that the CPU fetches at `address` ($400 and up), with port 1 as `p1`.
    #[must_use]
    pub fn read(&self, address: u16, p1: u8) -> u8 {
        if self.xrom {
            return self.rom[usize::from(address & 0xFFF)];
        }
        let offset = usize::from(address & 0x3FF) | (usize::from(address >> 1) & 0x400);
        let bank = usize::from(p1 & 3) & (self.banks - 1);
        self.rom[bank * BANK + offset]
    }

    /// Reads a byte from an XROM cartridge's 1 KB external data area (`$000..$3FF`) using the
    /// low 2 bits of port 2 as A8..A9 and `address` as A0..A7.
    #[must_use]
    pub fn read_xrom(&self, address: u8, p2: u8) -> u8 {
        let index = (usize::from(p2 & 3) << 8) | usize::from(address);
        self.rom[index]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_kilobyte_xrom_cartridge_is_detected_and_reads_linear_code_and_data() {
        let mut rom = vec![0u8; 2 * BANK];
        // XROM places the IRQ trampoline `JMP $009` (04 09) at $402, not $802.
        rom[0x402] = 0x04;
        rom[0x403] = 0x09;
        // Distinct bytes in external data area ($000..$3FF) and linear code ($400..$FFF).
        rom[0x234] = 0xAB;
        rom[0x912] = 0xCD;
        let cart = Cartridge::load(&rom).unwrap();
        assert!(cart.is_xrom());
        assert_eq!(cart.read(0x912, 0xFF), 0xCD);
        assert_eq!(cart.read_xrom(0x34, 0xF2), 0xAB);

        // A standard 4 KB banked cartridge has `04 09` at $802 (bank 1 entry) and is not XROM.
        let mut banked = vec![0u8; 2 * BANK];
        banked[0x402] = 0x04;
        banked[0x403] = 0x09;
        banked[0x802] = 0x04;
        banked[0x803] = 0x09;
        assert!(!Cartridge::load(&banked).unwrap().is_xrom());
    }
}
