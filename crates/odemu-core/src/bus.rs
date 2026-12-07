//! What the 8048 is connected to: its own ROM (the console's program), the cartridge, 128 bytes
//! of RAM, the 8244, the keyboard and the joysticks (Dan Boris, 1.1 to 5.0).
//!
//! Port 1 chooses what `MOVX` reaches:
//!
//! | Bit | Low | High |
//! |---|---|---|
//! | 0, 1 | the cartridge's bank | |
//! | 2 | the keyboard and joysticks drive the pins | |
//! | 3 | `MOVX` reaches the 8244 | |
//! | 4 | `MOVX` reaches the RAM | |
//! | 6 | | copy mode: with 3 and 4 low, reads come from the RAM and writes go to the 8244 |
//! | 7 | | the 8244's brighter colours reach the picture (guess: not used here) |

use forge_state::{StateIo, Stateful};

use crate::cartridge::Cartridge;
use crate::input::Input;
use crate::vdc::Vdc;

/// The bits of port 1.
pub mod p1 {
    /// The keyboard and joysticks, when low.
    pub const KEYBOARD: u8 = 0x04;
    /// The 8244, when low.
    pub const VDC: u8 = 0x08;
    /// The RAM, when low.
    pub const RAM: u8 = 0x10;
    /// Copy mode, when high.
    pub const COPY: u8 = 0x40;
}

/// What the CPU did with the outside, for developers' logs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessKind {
    /// A `MOVX` read.
    Read,
    /// A `MOVX` write.
    Write,
    /// A read of port 1 or 2.
    PortIn(u8),
    /// A write of port 1 or 2.
    PortOut(u8),
    /// A read of the bus (`INS A,BUS`): the joysticks.
    Bus,
}

/// One access for developers' logs: when (the tick), what, the address (for a `MOVX`), the value,
/// and port 1 then.
#[derive(Clone, Copy, Debug)]
pub struct Access {
    /// The 8244's tick.
    pub tick: u64,
    /// What it was.
    pub kind: AccessKind,
    /// The address of a `MOVX`, else 0.
    pub address: u8,
    /// The value read or written.
    pub value: u8,
    /// Port 1 at the time.
    pub p1: u8,
}

/// Where a MOVX goes with this port 1, for logs: `vdc`, `ram`, `both`, `copy` or `none`.
#[must_use]
pub fn target_name(p1: u8) -> &'static str {
    if p1 & (p1::COPY | p1::VDC | p1::RAM) == p1::COPY {
        return "copy";
    }
    match (p1 & p1::VDC == 0, p1 & p1::RAM == 0) {
        (true, true) => "both",
        (true, false) => "vdc",
        (false, true) => "ram",
        (false, false) => "none",
    }
}

/// The bus.
#[derive(Clone, Debug)]
pub struct Bus {
    /// The console's program, in the CPU's ROM: ours, or for developers a dump of their own
    /// console's.
    pub bios: Box<[u8; 1024]>,
    /// Our BIOS's second bank (`docs/hw/bios.md`): `MOVD P5,A` inside our BIOS switches to it and
    /// `MOVD P4,A` back, as the console has no 8243 on those pins. A dump has no second bank.
    extension: Box<[u8; 1024]>,
    /// Whether the BIOS is ours, with its second bank.
    banked: bool,
    /// The bank in use, and the one to go back to when an interrupt ends.
    bank: u8,
    saved_bank: u8,
    /// The cartridge.
    pub cartridge: Cartridge,
    /// The 8244.
    pub vdc: Vdc,
    /// The RAM outside the CPU.
    pub ram: [u8; 128],
    /// What the player holds.
    pub input: Input,
    /// Port 1 and 2 as the CPU last wrote them.
    pub p1: u8,
    /// Port 2.
    pub p2: u8,
    /// Ticks of the 8244 in a machine cycle.
    ticks: u64,
    /// For developers: reads of the console's program as data (`MOVP`, `MOVP3`, `JMPP`), as they
    /// come, each with whether the cartridge made it. The console's program's reads of itself are
    /// only for hiding what they read (forge-firmware), and are never shown (the harness's
    /// guides/firmware.md).
    pub bios_reads: Option<Vec<(u16, bool)>>,
    /// Where the last instruction was fetched: the reader of the next program data.
    fetched: u16,
    /// For developers: each `MOVX`.
    pub accesses: Option<Vec<Access>>,
}

impl Bus {
    /// A bus with these parts.
    #[must_use]
    pub fn new(bios: Box<[u8; 1024]>, cartridge: Cartridge, vdc: Vdc, ram_fill: u8) -> Self {
        let ticks = vdc.video().timing().0;
        let banked = *bios == *crate::BIOS;
        Self {
            bios,
            extension: Box::new(*crate::BIOS_EXTENSION),
            banked,
            bank: 0,
            saved_bank: 0,
            cartridge,
            vdc,
            ram: [ram_fill; 128],
            input: Input::default(),
            p1: 0xFF,
            p2: 0xFF,
            ticks,
            bios_reads: None,
            fetched: 0,
            accesses: None,
        }
    }

    /// Puts another BIOS in the CPU's ROM; only ours has the second bank.
    pub fn set_bios(&mut self, bios: &[u8; 1024]) {
        self.bios.copy_from_slice(bios);
        self.banked = *bios == *crate::BIOS;
        if !self.banked {
            self.bank = 0;
            self.saved_bank = 0;
        }
    }

    /// Ticks of the 8244 in a machine cycle.
    #[must_use]
    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    fn log(&mut self, at: u64, kind: AccessKind, value: u8) {
        let p1 = self.p1;
        if let Some(log) = self.accesses.as_mut() {
            log.push(Access { tick: at * self.ticks, kind, address: 0, value, p1 });
        }
    }

    fn catch_up(&mut self, at: u64) {
        self.vdc.run_to(at * self.ticks);
    }

    /// What `MOVX` reaches: the 8244, the RAM, or both.
    fn targets(&self) -> (bool, bool) {
        (self.p1 & p1::VDC == 0, self.p1 & p1::RAM == 0)
    }

    /// The pins of port 2's upper half with the keyboard scanner on: bit 4 low when a key of the
    /// row in bits 0 to 2 is held, and bits 5 to 7 its column (guess: the column as it is, the
    /// lowest held).
    fn keyboard(&self) -> u8 {
        let row = usize::from(self.p2 & 7);
        if self.p1 & p1::KEYBOARD != 0 || row >= 6 {
            return 0xFF;
        }
        let held = (self.input.keys >> (row * 8)) as u8;
        if held == 0 {
            return 0xFF;
        }
        let column = held.trailing_zeros() as u8;
        0x0F | (column << 5)
    }
}

impl Bus {
    fn read_external_now(&mut self, address: u8, at: u64) -> u8 {
        self.catch_up(at);
        if self.p1 & (p1::COPY | p1::VDC | p1::RAM) == p1::COPY {
            return self.ram[usize::from(address & 0x7F)];
        }
        match self.targets() {
            (true, _) => self.vdc.read(address),
            (false, true) => self.ram[usize::from(address & 0x7F)],
            (false, false) => 0xFF,
        }
    }

    fn write_external_now(&mut self, address: u8, value: u8, at: u64) {
        self.catch_up(at);
        if self.p1 & (p1::COPY | p1::VDC | p1::RAM) == p1::COPY {
            self.vdc.write(address, value);
            return;
        }
        let (vdc, ram) = self.targets();
        if vdc {
            self.vdc.write(address, value);
        }
        // The Voice is at $80 to $FF when it is there; without it, those writes go nowhere.
        if ram && address < 0x80 {
            self.ram[usize::from(address)] = value;
        }
    }
}

impl forge_mcs48::Bus for Bus {
    fn program(&mut self, address: u16, _at: u64) -> u8 {
        self.fetched = address;
        if address < 0x400 {
            if self.bank == 1 && self.banked {
                self.extension[usize::from(address)]
            } else {
                self.bios[usize::from(address)]
            }
        } else {
            self.cartridge.read(address, self.p1)
        }
    }

    fn program_data(&mut self, address: u16, at: u64) -> u8 {
        if address < 0x400
            && let Some(reads) = self.bios_reads.as_mut()
        {
            reads.push((address, self.fetched >= 0x400));
        }
        let fetched = self.fetched;
        let value = self.program(address, at);
        self.fetched = fetched;
        value
    }

    fn read_external(&mut self, address: u8, at: u64) -> u8 {
        let value = self.read_external_now(address, at);
        if let Some(log) = self.accesses.as_mut() {
            log.push(Access {
                tick: at * self.ticks,
                kind: AccessKind::Read,
                address,
                value,
                p1: self.p1,
            });
        }
        value
    }

    fn write_external(&mut self, address: u8, value: u8, at: u64) {
        if let Some(log) = self.accesses.as_mut() {
            log.push(Access {
                tick: at * self.ticks,
                kind: AccessKind::Write,
                address,
                value,
                p1: self.p1,
            });
        }
        self.write_external_now(address, value, at);
    }

    fn input(&mut self, port: u8, latch: u8, at: u64) -> u8 {
        let value = if port == 2 { latch & self.keyboard() } else { latch };
        self.log(at, AccessKind::PortIn(port), value);
        value
    }

    fn output(&mut self, port: u8, value: u8, at: u64) {
        self.log(at, AccessKind::PortOut(port), value);
        self.catch_up(at);
        if port == 1 {
            self.p1 = value;
        } else {
            self.p2 = value;
        }
    }

    /// The joysticks, with the keyboard scanner on and neither the 8244 nor the RAM: stick 0 when
    /// port 2's bits 0 to 2 are 0, stick 1 when they are 1 (Dan Boris, 1.2), low when held.
    fn bus_input(&mut self, at: u64) -> u8 {
        self.catch_up(at);
        let value = if self.p1 & (p1::KEYBOARD | p1::VDC | p1::RAM) != p1::VDC | p1::RAM {
            0xFF
        } else {
            match self.p2 & 7 {
                s @ 0..=1 => !self.input.joysticks[usize::from(s)],
                _ => 0xFF,
            }
        };
        self.log(at, AccessKind::Bus, value);
        value
    }

    /// `MOVD P4,A` and `MOVD P5,A` inside our BIOS choose its bank; the console has no 8243, so
    /// nothing else is there.
    fn expander(&mut self, port: u8, op: u8, _value: u8, _at: u64) -> u8 {
        if self.banked && op == 1 && self.fetched < 0x400 && port < 2 {
            self.bank = port;
        }
        0x0F
    }

    /// An interrupt runs in the first bank, and the bank in use comes back with `RETR`.
    fn interrupt_state(&mut self, serving: bool, _at: u64) {
        if serving {
            self.saved_bank = self.bank;
            self.bank = 0;
        } else {
            self.bank = self.saved_bank;
        }
    }

    fn t1(&mut self, at: u64) -> bool {
        self.catch_up(at);
        self.vdc.t1(at * self.ticks)
    }

    fn t1_falls(&mut self, from: u64, to: u64) -> u32 {
        self.vdc.t1_falls(from * self.ticks, to * self.ticks)
    }

    fn int(&mut self, at: u64) -> bool {
        self.catch_up(at);
        self.vdc.int()
    }
}

impl Stateful for Bus {
    fn state(&mut self, io: &mut StateIo) {
        io.section(*b"BUS ", 2, |io, version| {
            io.bytes(&mut self.ram[..]);
            self.p1.state(io);
            self.p2.state(io);
            self.input.state(io);
            if version >= 2 {
                self.bank.state(io);
                self.saved_bank.state(io);
            }
        });
        self.vdc.state(io);
    }
}
