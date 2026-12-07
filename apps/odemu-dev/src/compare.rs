//! `compare`, only in a build with the `firmware` feature: the BIOS from a dump of the developer's
//! own console, against ours, call by call, watched only where it meets the game (forge's
//! `forge-firmware`, the harness's `guides/firmware.md`; `docs/development.md`, "Watching the
//! original"). This is what forge-firmware needs to know of the Odyssey².
//!
//! The 8048's stack grows up, in RAM 8 to 23, and forge-firmware's grows down. So the stack is
//! shown to it upside down: its address `0x100 - r` is RAM byte `r`, and the stack pointer is
//! `0x100 - (8 + 2 * SP)`, which falls as the stack grows.

use std::borrow::Cow;

use forge_firmware::{Call, Known, Memory, Register, Watched};
use odemu_core::{Console, Input};

/// The dumps that this is known to work with.
pub const KNOWN: [Known; 1] =
    [Known { sha1: "b2e1955d957a475de2411770452eff4ea19f4cee", name: "Odyssey² BIOS (o2bios)" }];

/// The console, with the BIOS to put in place of the original's.
#[derive(Clone)]
pub struct Odyssey2 {
    /// The console, running the original.
    pub console: Console,
    /// Our BIOS.
    pub ours: &'static [u8; 1024],
}

/// The bits of player 1's input, as forge-firmware passes it: the joystick in the low byte, held
/// on both sticks (games read one or the other), and the keys' bits from bit 8.
#[must_use]
pub fn input(bits: u32) -> Input {
    Input { joysticks: [bits as u8, bits as u8], keys: u64::from(bits >> 8) }
}

impl Odyssey2 {
    fn stack_pointer(&self) -> u32 {
        0x100 - (8 + 2 * u32::from(self.console.cpu.sp()))
    }
}

impl Watched for Odyssey2 {
    fn begin_frame(&mut self, bits: u32) -> u64 {
        self.console.begin_frame(input(bits))
    }

    fn end_frame(&mut self) {
        self.console.end_frame();
    }

    fn step(&mut self) -> bool {
        self.console.step()
    }

    fn cycles(&self) -> u64 {
        self.console.cpu.cycles()
    }

    fn frame_cycles(&self) -> u64 {
        let video = self.console.settings().video;
        let (cpu, line, lines) = video.timing();
        line * lines / cpu
    }

    fn pc(&self) -> u32 {
        self.console.cpu.pc.into()
    }

    fn sp(&self) -> u32 {
        self.stack_pointer()
    }

    fn in_firmware(&self, address: u32) -> bool {
        address < 0x400
    }

    fn entered(&self, from: u32) -> Option<Call> {
        let cpu = &self.console.cpu;
        if from < 0x400 || cpu.pc >= 0x400 {
            return None;
        }
        // An interrupt goes to 3 or 7 and is the console's own, not a call from the game.
        let opcode = self.console.bus.cartridge.read(from as u16, self.console.bus.p1);
        let call = opcode & 0x1F == 0x14;
        let jump = opcode & 0x1F == 0x04 || opcode == 0xB3;
        if !call && !jump {
            return None;
        }
        Some(Call {
            entry: cpu.pc.into(),
            from,
            back: self.stack_pointer() + if call { 2 } else { 0 },
        })
    }

    fn registers(&self) -> Vec<Register> {
        let cpu = &self.console.cpu;
        let byte =
            |name, value: u8| Register { name, value: value.into(), bytes: 1, compared: 0xFF };
        let mut registers = vec![
            byte("A", cpu.a),
            // The carry, auxiliary carry, F0 and the register bank; the stack pointer is the place.
            Register { name: "PSW", value: cpu.read_psw().into(), bytes: 1, compared: 0xF0 },
            byte("F1", cpu.f1.into()),
            byte("T", cpu.t),
            byte("IE", u8::from(cpu.ie) | u8::from(cpu.tie) << 1),
            byte("P1", cpu.p1),
            byte("P2", cpu.p2),
        ];
        const NAMES: [&str; 16] = [
            "R0", "R1", "R2", "R3", "R4", "R5", "R6", "R7", "R0'", "R1'", "R2'", "R3'", "R4'",
            "R5'", "R6'", "R7'",
        ];
        for (i, name) in NAMES.iter().enumerate() {
            let at = if i < 8 { i } else { 24 + i - 8 };
            registers.push(byte(name, cpu.ram[at]));
        }
        registers
    }

    fn take_registers(&mut self, from: &Self) {
        let mine = &from.console.cpu;
        let theirs = &mut self.console.cpu;
        theirs.a = mine.a;
        theirs.psw = (theirs.psw & 0x0F) | (mine.psw & 0xF0);
        (theirs.f1, theirs.t, theirs.ie, theirs.tie) = (mine.f1, mine.t, mine.ie, mine.tie);
        (theirs.p1, theirs.p2) = (mine.p1, mine.p2);
        theirs.ram[..8].copy_from_slice(&mine.ram[..8]);
        theirs.ram[24..32].copy_from_slice(&mine.ram[24..32]);
        self.console.bus.p1 = from.console.bus.p1;
        self.console.bus.p2 = from.console.bus.p2;
    }

    fn memories(&self) -> Vec<Memory<'_>> {
        let ram = &self.console.cpu.ram;
        // The stack, upside down: address 0x100 - r is RAM byte r, for r from 23 down to 8.
        let stack: Vec<u8> = (8..24).rev().map(|r| ram[r]).collect();
        vec![
            // The CPU's RAM above its registers and stack.
            Memory {
                name: "iram",
                base: 32,
                bytes: Cow::Owned(ram[32..64].to_vec()),
                stack: false,
                followed: true,
            },
            Memory {
                name: "stack",
                base: 0x100 - 23,
                bytes: Cow::Owned(stack),
                stack: true,
                followed: false,
            },
            Memory {
                name: "xram",
                base: 0,
                bytes: Cow::Borrowed(&self.console.bus.ram[..]),
                stack: false,
                followed: true,
            },
            Memory {
                name: "vdc",
                base: 0,
                bytes: Cow::Borrowed(&self.console.bus.vdc.regs[..]),
                stack: false,
                followed: false,
            },
        ]
    }

    fn take_memory(&mut self, name: &str, from: &Self) {
        match name {
            "iram" => self.console.cpu.ram[32..64].copy_from_slice(&from.console.cpu.ram[32..64]),
            "xram" => self.console.bus.ram = from.console.bus.ram,
            _ => {}
        }
    }

    fn note_reads(&mut self) {
        self.console.bus.bios_reads = Some(Vec::new());
    }

    fn take_reads(&mut self) -> Vec<u32> {
        self.console
            .bus
            .bios_reads
            .take()
            .unwrap_or_default()
            .into_iter()
            .map(|(a, _)| u32::from(a))
            .collect()
    }

    fn firmware_byte(&self, address: u32) -> u8 {
        self.console.bus.bios[address as usize & 0x3FF]
    }

    fn use_ours(&mut self) {
        self.console.set_bios(self.ours);
    }
}
