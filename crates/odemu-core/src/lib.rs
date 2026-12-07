//! The Magnavox Odyssey² and Philips Videopac G7000 as a library.
//!
//! Every mode of the one binary (standalone, `--core`, the C API and libretro)
//! uses it through emuforge's own interface, and so do the lab and the tests.
//! The core has no window, sound device, gamepad, clock or file dialog: a mode
//! gives it input and shows what it makes. The same settings, game and input
//! give the same output on every machine.
//!
//! It is our own implementation from public documentation and test programs of our own
//! (`ATTRIBUTION.md`). The CPU is forge's `forge-mcs48`. The console's own program is ours too
//! ([`BIOS`]): a game is all that a player needs.
#![forbid(unsafe_code)]

pub mod bus;
pub mod cartridge;
pub mod charset;
pub mod input;
pub mod lab;
pub mod palette;
pub mod sound;
pub mod vdc;

use forge_mcs48::{Cpu, Model};
use forge_state::{StateIo, Stateful};

pub use bus::Bus;
pub use cartridge::{Cartridge, Error};
pub use input::Input;
pub use vdc::{HEIGHT, Video, WIDTH};

/// Our own BIOS, assembled from `src/bios/bios.s`.
pub static BIOS: &[u8; 1024] = include_bytes!(concat!(env!("OUT_DIR"), "/bios.bin"));
/// Its second bank, from `src/bios/bios_ext.s`, which `MOVD P5,A` inside it switches to.
pub static BIOS_EXTENSION: &[u8; 1024] = include_bytes!(concat!(env!("OUT_DIR"), "/bios_ext.bin"));

/// The addresses of our BIOS's labels, one to a line: name and hexadecimal address.
pub static BIOS_LABELS: &str = include_str!(concat!(env!("OUT_DIR"), "/bios.labels"));

/// What has to be the same for two runs to be the same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// NTSC (the Odyssey², 8244) or PAL (the Videopac, 8245).
    pub video: Video,
    /// What every byte of the RAM outside the CPU holds when the console is turned on (guess: no
    /// document read so far says).
    pub ram_fill: u8,
}

/// A console that is on, with a game.
#[derive(Clone, Debug)]
pub struct Console {
    /// The CPU.
    pub cpu: Cpu,
    /// Everything else.
    pub bus: Bus,
    settings: Settings,
}

impl Console {
    /// Turns the console on with a game's file and our BIOS.
    ///
    /// # Errors
    /// The file is no cartridge of this console.
    pub fn load(file: &[u8], settings: &Settings) -> Result<Self, Error> {
        Ok(Self::with_bios(Cartridge::load(file)?, Box::new(*BIOS), settings))
    }

    /// Turns the console on with a cartridge and a BIOS: ours, or for developers a dump of their
    /// own console's, which only a developer's program loads (`docs/development.md`).
    #[must_use]
    pub fn with_bios(cartridge: Cartridge, bios: Box<[u8; 1024]>, settings: &Settings) -> Self {
        let vdc = vdc::Vdc::new(settings.video);
        let bus = Bus::new(bios, cartridge, vdc, settings.ram_fill);
        Self { cpu: Cpu::new(Model::I8048), bus, settings: *settings }
    }

    /// The settings it was turned on with.
    #[must_use]
    pub fn settings(&self) -> Settings {
        self.settings
    }

    /// The cartridge.
    #[must_use]
    pub fn cartridge(&self) -> &Cartridge {
        &self.bus.cartridge
    }

    /// The reset button, which is wired to the CPU's reset pin (Dan Boris, appendix A).
    pub fn reset(&mut self) {
        self.cpu.reset();
        self.bus.p1 = 0xFF;
        self.bus.p2 = 0xFF;
        self.bus.vdc.set_luminance(false);
    }

    /// Runs until the next picture is finished, at the start of V-blank, with what the player
    /// holds. The sound is what was made from now until then.
    pub fn run_frame(&mut self, input: Input) {
        self.bus.vdc.sound.clear();
        self.bus.input = input;
        let ticks = self.bus.ticks();
        let until = self.bus.vdc.next_frame_end().div_ceil(ticks);
        self.cpu.run(&mut self.bus, until);
        self.bus.vdc.run_to(self.cpu.cycles() * ticks);
        self.bus.vdc.take_frame();
    }

    /// For developers: [`Console::run_frame`] an instruction at a time, which tells `seen` before
    /// each one (and each interrupt) where the CPU is. It gives the same frame as `run_frame`.
    pub fn run_frame_stepped(&mut self, input: Input, seen: &mut dyn FnMut(&Cpu, &Bus)) {
        self.bus.vdc.sound.clear();
        self.bus.input = input;
        let ticks = self.bus.ticks();
        let until = self.bus.vdc.next_frame_end().div_ceil(ticks);
        while self.cpu.cycles() < until {
            seen(&self.cpu, &self.bus);
            self.cpu.step(&mut self.bus);
        }
        self.bus.vdc.run_to(self.cpu.cycles() * ticks);
        self.bus.vdc.take_frame();
    }

    /// For developers: starts a frame with what the player holds, and gives the CPU cycle at which
    /// it ends. [`Console::step`] then runs it, and [`Console::end_frame`] ends it; together they do
    /// what [`Console::run_frame`] does.
    pub fn begin_frame(&mut self, input: Input) -> u64 {
        self.bus.vdc.sound.clear();
        self.bus.input = input;
        self.bus.vdc.next_frame_end().div_ceil(self.bus.ticks())
    }

    /// For developers: one instruction, or an interrupt's entry. True when an interrupt was taken.
    pub fn step(&mut self) -> bool {
        self.cpu.step(&mut self.bus)
    }

    /// For developers: catches the chips up at the end of a frame.
    pub fn end_frame(&mut self) {
        self.bus.vdc.run_to(self.cpu.cycles() * self.bus.ticks());
        self.bus.vdc.take_frame();
    }

    /// For developers: puts another BIOS in the CPU's ROM.
    pub fn set_bios(&mut self, bios: &[u8; 1024]) {
        self.bus.set_bios(bios);
    }

    /// The picture, as colour numbers ([`palette`]), [`WIDTH`] by [`HEIGHT`].
    #[must_use]
    pub fn picture(&self) -> &[u8] {
        &self.bus.vdc.picture
    }

    /// The picture as red, green and blue bytes.
    #[must_use]
    pub fn picture_rgb(&self) -> Vec<u8> {
        self.picture().iter().flat_map(|&c| palette::RGB[usize::from(c & 15)]).collect()
    }

    /// The sound of the last frame, at [`Video::sound_hz`].
    #[must_use]
    pub fn sound(&self) -> &[i16] {
        &self.bus.vdc.sound.samples
    }

    /// Frames since power on.
    #[must_use]
    pub fn frames(&self) -> u64 {
        self.bus.vdc.frames
    }
}

impl Console {
    /// Frames in a second.
    #[must_use]
    pub fn frame_rate(&self) -> f64 {
        let (_, _, lines) = self.settings.video.timing();
        self.settings.video.line_hz() / lines as f64
    }

    /// The whole state.
    pub fn save_state(&mut self) -> Vec<u8> {
        let mut io = StateIo::save();
        self.state(&mut io);
        io.into_bytes()
    }

    /// Goes on from a state of the same game. One that cannot be used changes nothing.
    ///
    /// # Errors
    /// Why it cannot be used.
    pub fn load_state(&mut self, state: &[u8]) -> Result<(), String> {
        if forge_state::check(state)? != [*b"ODCO"] {
            return Err("this is not a state of this console".into());
        }
        let mut loaded = self.clone();
        let mut io = StateIo::load(state.to_vec());
        loaded.state(&mut io);
        if let Some(why) = io.failed() {
            return Err(why.to_owned());
        }
        *self = loaded;
        Ok(())
    }
}

impl Stateful for Console {
    /// One section, `ODCO`, with the CPU's and the rest's inside it.
    fn state(&mut self, io: &mut StateIo) {
        io.section(*b"ODCO", 1, |io, _| {
            self.cpu.state(io);
            self.bus.state(io);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_bios_fits_and_starts_the_cartridge() {
        let mut rom = vec![0u8; 2048];
        // At $400: MOV A,#$5A, then JMP $402 (a loop).
        rom[..4].copy_from_slice(&[0x23, 0x5A, 0x04, 0x02]);
        let mut console = Console::load(&rom, &Settings::default()).unwrap();
        console.run_frame(Input::default());
        assert_eq!(console.cpu.a, 0x5A);
    }

    #[test]
    fn a_frame_is_263_lines() {
        let rom = [0x04, 0x00].repeat(1024);
        let mut console = Console::load(&rom, &Settings::default()).unwrap();
        console.run_frame(Input::default());
        let first = console.cpu.cycles();
        console.run_frame(Input::default());
        let frame = console.cpu.cycles() - first;
        // 263 lines × 455 ticks / 20 ticks per CPU cycle = 5983.25 cycles.
        assert!((5982..=5985).contains(&frame), "{frame}");
        let expected_samples = (263 * vdc::SAMPLES_PER_LINE) as i64;
        assert!((console.sound().len() as i64 - expected_samples).abs() <= 3);
    }
}
