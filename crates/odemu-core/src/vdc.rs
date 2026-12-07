//! The Intel 8244 (NTSC) and 8245 (PAL): the video display controller, which draws the grid,
//! the characters, the quads and the sprites, finds their collisions, and makes the sound.
//!
//! `docs/hw/vdc.md` says what each rule rests on. In short: the registers are Dan Boris's *Odyssey 2
//! Technical Specs* (v1.1); the geometry, the order of the planes, the characters' rows and the
//! collision register were measured with test programs of our own, run in MAME as a closed box
//! (`tools/probe`); the rest is marked as a guess where it is.
//!
//! The picture is drawn a line at a time, as the beam reaches it, so a register that a game writes
//! in the middle of the screen changes what is below it.

use forge_state::{StateIo, Stateful};

use crate::charset::CHARSET;
use crate::sound::Sound;

/// The picture's width: two dots for each step of an object's X.
pub const WIDTH: usize = 360;
/// The picture's height in lines, on NTSC and PAL.
pub const HEIGHT: usize = 243;

/// Where X = 0 is in the picture.
const X0: i32 = 10;

/// The television standard, which is the chip: 8244 or 8245.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Video {
    /// The 8244: 262 lines of 228 colour-carrier cycles.
    #[default]
    Ntsc,
    /// The 8245: 312 lines of 64 µs (guess: the PAL standard's line; no document read gives the
    /// chip's own count).
    Pal,
}

impl Video {
    /// CPU cycles in a full frame: 5964 on NTSC (measured in O2EM, 60.02 Hz at 357.95 kHz),
    /// 7869 on PAL (real 8245 crystal: 312 lines × 64 µs at 17.734475 MHz / 3 / 15 = 394.1 kHz,
    /// which also gives PAL games like Frogger the full 50 Hz frame budget).
    #[must_use]
    pub const fn frame_cycles(self) -> u64 {
        match self {
            Self::Ntsc => 5964,
            Self::Pal => 7869,
        }
    }

    /// CPU cycle within a frame at which V-blank begins (measured in O2EM: active display runs
    /// `clk` 0..5492, V-blank from 5492 to frame end, both NTSC and PAL).
    #[must_use]
    pub const fn vblank_cycle(self) -> u64 {
        match self {
            Self::Ntsc | Self::Pal => 5492,
        }
    }

    /// Ticks of the chip's clock in a machine cycle of the CPU, in a line, and lines in a frame.
    ///
    /// One tick is one CPU machine cycle (`frame_cycles` per frame). The second value is the
    /// horizontal scanline period in CPU cycles (21, as measured in O2EM for `$A5`, `$A1` bit 0
    /// and `T1`), and the third is the nominal sound-sample lines per frame (262 NTSC, 312 PAL).
    #[must_use]
    pub const fn timing(self) -> (u64, u64, u64) {
        match self {
            Self::Ntsc => (1, 21, 262),
            Self::Pal => (1, 21, 312),
        }
    }

    /// Machine cycles of the CPU in a second.
    #[must_use]
    pub fn cpu_hz(self) -> f64 {
        match self {
            Self::Ntsc => 3_579_545.0 * 1.5 / 15.0,
            Self::Pal => 17_734_475.0 / 3.0 / 15.0,
        }
    }

    /// Sound sample rate (lines per second: 262/frame on NTSC, 312/frame on PAL).
    #[must_use]
    pub fn line_hz(self) -> f64 {
        let lines = self.timing().2 as f64;
        self.cpu_hz() / self.frame_cycles() as f64 * lines
    }
}

/// CPU cycles per horizontal timing cycle (`$A5`, `$A1` bit 0, `T1`), measured in O2EM.
const HLINE_CYCLES: u64 = 21;
/// CPU cycles per vertical beam row (`$A4` and raster drawing), measured in O2EM.
const VLINE_CYCLES: u64 = 22;
/// Cycle within a 21-cycle line where `$A1` bit 0 drops from 1 to 0 (active -> H-blank),
/// measured in O2EM (`0..=13` => 1, `14..=20` => 0).
const HBLANK_STATUS_START: u64 = 14;
/// Cycle within a 21-cycle line where `T1` rises from 0 to 1, measured in O2EM
/// (`0..=16` => 0, `17..=20` => 1; falls at `20 -> 0`).
const T1_HIGH_START: u64 = 17;

/// The bits of the control register, $A0.
pub mod control {
    /// An interrupt at each H-blank.
    pub const HBLANK_IRQ: u8 = 0x01;
    /// $A4 and $A5 follow the beam while it is 1; when it goes to 0 they keep the position where
    /// the beam was (seen: Super Cobra sets it and waits for $A5 to move; Dan Boris, 4.6, has it
    /// the other way).
    pub const LATCH: u8 = 0x02;
    /// An interrupt when the sound's register has been shifted out.
    pub const SOUND_IRQ: u8 = 0x04;
    /// The grid. Its registers cannot be written while it is on.
    pub const GRID: u8 = 0x08;
    /// The characters, quads and sprites. Their registers cannot be written while they are on.
    pub const FOREGROUND: u8 = 0x20;
    /// A dot at each crossing of the grid's lines.
    pub const DOTS: u8 = 0x40;
    /// Each vertical segment that is on fills the box to its right.
    pub const FILL: u8 = 0x80;
}

/// The bits of the collision register, $A2: what each object is.
pub mod object {
    /// Sprites 0 to 3 are bits 0 to 3.
    pub const SPRITE0: u8 = 0x01;
    /// The vertical segments of the grid.
    pub const VERTICAL: u8 = 0x10;
    /// The horizontal segments and the dots.
    pub const HORIZONTAL: u8 = 0x20;
    /// The characters and quads.
    pub const CHARACTER: u8 = 0x80;
}

/// The chip.
#[derive(Clone, Debug)]
pub struct Vdc {
    video: Video,
    /// Its 256 bytes of registers, as last written.
    pub regs: [u8; 256],
    /// The picture as colour numbers ([`crate::palette`]), [`WIDTH`] by [`HEIGHT`].
    pub picture: Vec<u8>,
    /// The time, in ticks since power on, up to which the chip has run.
    now: u64,
    /// The line being drawn, counted from the start of the picture.
    line: u64,
    /// The V-blank flag of the status register, and the interrupt: set where V-blank begins, and
    /// cleared when the status register is read.
    vblank_flag: bool,
    /// The H-blank interrupt.
    hblank_flag: bool,
    /// For each object bit 0..8, the bitmask of other objects that have overlapped it since `$A2`
    /// was last read. Reading `$A2` collects the bits for all objects enabled in `regs[0xA2]` and
    /// clears the matrix (writing `$A2` sets the enable mask without clearing recorded hits, as
    /// measured in O2EM and needed by K.C. Munchkin).
    collided: [u8; 8],
    /// $A4 and $A5 as latched.
    latched: (u8, u8),
    /// A frame ended (V-blank began) since the last [`Vdc::take_frame`].
    frame_done: bool,
    /// The sound.
    pub sound: Sound,
    /// The frames since power on.
    pub frames: u64,
    /// How much of the current line's row has been drawn.
    drawn: usize,
}

impl Vdc {
    /// The chip at power on (guess: all registers 0).
    #[must_use]
    pub fn new(video: Video) -> Self {
        Self {
            video,
            regs: [0; 256],
            picture: vec![0; WIDTH * HEIGHT],
            now: 0,
            line: 0,
            vblank_flag: false,
            hblank_flag: false,
            collided: [0; 8],
            latched: (0, 0),
            frame_done: false,
            sound: Sound::default(),
            frames: 0,
            drawn: 0,
        }
    }

    /// Which chip it is.
    #[must_use]
    pub fn video(&self) -> Video {
        self.video
    }

    fn frame_cycles(&self) -> u64 {
        self.video.frame_cycles()
    }

    fn vblank_cycle(&self) -> u64 {
        self.video.vblank_cycle()
    }

    fn sound_lines(&self) -> u64 {
        self.video.timing().2
    }

    /// Cycle within the current frame (`0..frame_cycles`).
    fn frame_clk(&self, at: u64) -> u64 {
        at % self.frame_cycles()
    }

    /// Whether cycle `at` is inside V-blank (`clk >= vblank_cycle`), measured in O2EM.
    fn in_vblank(&self, at: u64) -> bool {
        self.frame_clk(at) >= self.vblank_cycle()
    }

    /// Status `$A1` bit 0 at cycle `at`: 1 for `0..14` of each 21-cycle active line, 0 in
    /// `14..21` and during V-blank (measured in O2EM).
    fn status_h(&self, at: u64) -> bool {
        !self.in_vblank(at) && (self.frame_clk(at) % HLINE_CYCLES) < HBLANK_STATUS_START
    }

    /// Runs the chip to cycle `to`: draws active scanlines, steps sound, and raises interrupts.
    pub fn run_to(&mut self, to: u64) {
        if to <= self.now {
            return;
        }
        let frame_cycles = self.frame_cycles();
        let vblank_cycle = self.vblank_cycle();
        let sound_lines = self.sound_lines();
        while self.now < to {
            let f_start = self.now - self.now % frame_cycles;
            let f_end = f_start + frame_cycles;
            let c = self.now - f_start;

            // Next interesting event within this frame (at most f_end).
            let next_vline = f_start + (c / VLINE_CYCLES + 1) * VLINE_CYCLES;
            let next_vblank = if c < vblank_cycle { f_start + vblank_cycle } else { f_end };
            let next_hblank_irq = if c < vblank_cycle {
                let hc = c % HLINE_CYCLES;
                let offset = if hc < HBLANK_STATUS_START {
                    HBLANK_STATUS_START - hc
                } else {
                    HLINE_CYCLES - hc + HBLANK_STATUS_START
                };
                (self.now + offset).min(f_start + vblank_cycle)
            } else {
                f_end
            };
            let cur_sline = (self.now * sound_lines) / frame_cycles;
            let next_sline = ((cur_sline + 1) * frame_cycles).div_ceil(sound_lines);

            let step_to =
                to.min(f_end).min(next_vline).min(next_vblank).min(next_hblank_irq).min(next_sline);

            let old_sline = (self.now * sound_lines) / frame_cycles;
            let new_sline = (step_to * sound_lines) / frame_cycles;
            let old_c = c;
            let new_c = step_to - f_start;

            // Draw span on current video row if in active display (rows 0..HEIGHT).
            let row = (old_c / VLINE_CYCLES) as usize;
            if row < HEIGHT {
                let row_end_c = (row as u64 + 1) * VLINE_CYCLES;
                let target_x = if new_c >= row_end_c {
                    WIDTH
                } else {
                    ((new_c - row as u64 * VLINE_CYCLES) * WIDTH as u64 / VLINE_CYCLES) as usize
                };
                if target_x > self.drawn {
                    self.draw_span(row, self.drawn, target_x);
                    self.drawn = target_x;
                }
                if new_c >= row_end_c {
                    self.drawn = 0;
                    self.line = (row as u64 + 1) % self.sound_lines();
                }
            }

            if old_c < vblank_cycle && new_c >= vblank_cycle {
                self.vblank_flag = true;
                self.frame_done = true;
                self.frames += 1;
            }
            if step_to == f_end {
                self.vblank_flag = false;
                self.line = 0;
                self.drawn = 0;
            }
            if old_c < vblank_cycle
                && new_c <= vblank_cycle
                && new_c < frame_cycles
                && self.regs[0xA0] & control::HBLANK_IRQ != 0
                && new_c % HLINE_CYCLES == HBLANK_STATUS_START
                && (old_c / HLINE_CYCLES != new_c / HLINE_CYCLES
                    || old_c % HLINE_CYCLES < HBLANK_STATUS_START)
            {
                self.hblank_flag = true;
            }
            for _ in old_sline..new_sline {
                self.sound.line();
            }

            self.now = step_to;
        }
    }

    /// The cycle of the next V-blank at or after now.
    fn vblank_at(&self) -> u64 {
        let frame = self.frame_cycles();
        let start = self.now - self.now % frame;
        let at = start + self.vblank_cycle();
        if at >= self.now { at } else { at + frame }
    }

    /// Whether a frame ended since the last call.
    pub fn take_frame(&mut self) -> bool {
        std::mem::take(&mut self.frame_done)
    }

    /// The cycle at which the next frame ends (where V-blank begins).
    #[must_use]
    pub fn next_frame_end(&self) -> u64 {
        let at = self.vblank_at();
        if at > self.now { at } else { at + self.frame_cycles() }
    }

    /// The `/INT` line: true while an interrupt is pending.
    #[must_use]
    pub fn int(&self) -> bool {
        self.vblank_flag || self.hblank_flag
    }

    /// Takes a pending external interrupt (edge-triggered: fires once per V-blank / H-blank,
    /// measured in O2EM).
    pub fn take_int(&mut self) -> bool {
        if self.vblank_flag || self.hblank_flag {
            self.vblank_flag = false;
            self.hblank_flag = false;
            true
        } else {
            false
        }
    }

    /// `T1` at cycle `at`: low (`false`) during `0..17` of each 21-cycle active line, high
    /// (`true`) during `17..21` and throughout V-blank (measured in O2EM).
    #[must_use]
    pub fn t1(&self, at: u64) -> bool {
        self.in_vblank(at) || (self.frame_clk(at) % HLINE_CYCLES) >= T1_HIGH_START
    }

    /// How many times `T1` fell (`true` -> `false`) after cycle `from` and at or before `to`.
    /// Falls occur at `frame_clk == 0, 21, 42, ... < vblank_cycle` (measured in O2EM).
    #[must_use]
    pub fn t1_falls(&self, from: u64, to: u64) -> u32 {
        if to <= from {
            return 0;
        }
        let frame_cycles = self.frame_cycles();
        let vblank_cycle = self.vblank_cycle();
        let mut n = 0u32;
        if to - from <= 8 {
            for t in (from + 1)..=to {
                let c = t % frame_cycles;
                if c < vblank_cycle && c.is_multiple_of(HLINE_CYCLES) {
                    n += 1;
                }
            }
            return n;
        }
        let mut f_start = (from / frame_cycles) * frame_cycles;
        while f_start <= to {
            let lo = (from + 1).max(f_start);
            let hi = to.min(f_start + vblank_cycle - 1);
            if lo <= hi {
                let a = (lo - f_start).div_ceil(HLINE_CYCLES);
                let b = (hi - f_start) / HLINE_CYCLES;
                if a <= b {
                    n += (b - a + 1) as u32;
                }
            }
            f_start += frame_cycles;
        }
        n
    }

    /// The beam's position as `$A4` (Y) and `$A5` (X) give it (measured in O2EM: `y = clk / 22`,
    /// returning `$FF` for `242..=255` and `y as u8` otherwise; `x = (clk % 21) * 12`).
    fn beam(&self) -> (u8, u8) {
        let c = self.frame_clk(self.now);
        let y = c / VLINE_CYCLES;
        let ay = if (242..=255).contains(&y) { 0xFF } else { y as u8 };
        let ax = ((c % HLINE_CYCLES) * 12) as u8;
        (ay, ax)
    }

    /// A read of register `address`.
    pub fn read(&mut self, address: u8) -> u8 {
        match address {
            0xA1 => {
                // Status bits measured in O2EM: bit 0 active horizontal scan, bit 1 beam follow
                // ($A0 bit 1), bit 3 V-blank (level-sensitive, not cleared on read).
                let status = u8::from(self.status_h(self.now))
                    | (u8::from(self.regs[0xA0] & control::LATCH != 0) << 1)
                    | (u8::from(self.in_vblank(self.now)) << 3);
                self.sound.status_read();
                status
            }
            0xA2 => {
                let chosen = self.regs[0xA2];
                let mut hit = 0u8;
                for (i, &c) in self.collided.iter().enumerate() {
                    if chosen & (1 << i) != 0 {
                        hit |= c;
                    }
                }
                self.collided = [0; 8];
                hit
            }
            0xA4 | 0xA5 => {
                let (y, x) =
                    if self.regs[0xA0] & control::LATCH != 0 { self.beam() } else { self.latched };
                if address == 0xA4 { y } else { x }
            }
            _ => self.regs[usize::from(address)],
        }
    }

    /// A write of register `address`.
    pub fn write(&mut self, address: u8, value: u8) {
        let control = self.regs[0xA0];
        match address {
            // Bit 1 going from 1 to 0 keeps where the beam is.
            0xA0 => {
                if value & control::LATCH == 0 && control & control::LATCH != 0 {
                    self.latched = self.beam();
                }
                if value & control::HBLANK_IRQ == 0 {
                    self.hblank_flag = false;
                }
            }
            0xA2 => {}
            // A quad's Y and X are one register each, shared by its four characters; Y masks bit 0
            // (measured in O2EM).
            0x40..=0x7F if address & 2 == 0 => {
                let v = if address & 1 == 0 { value & 0xFE } else { value };
                let quad = (address & 0xF0) | (address & 3);
                for k in 0..4 {
                    self.regs[usize::from(quad + 4 * k)] = v;
                }
                return;
            }
            0xA7..=0xAA => self.sound.write(address, value),
            _ => {}
        }
        self.regs[usize::from(address)] = value;
    }

    /// Draws dots `x0` to `x1` of the picture's row `y` with the registers as they are now.
    fn draw_span(&mut self, y: usize, x0: usize, x1: usize) {
        let regs = &self.regs;
        let control = regs[0xA0];
        let color = regs[0xA3];
        let mut colour = [crate::palette::background((color >> 3) & 7); WIDTH];
        // Which objects are at each dot, for the collisions.
        let mut objects = [0u8; WIDTH];
        let grid_colour = crate::palette::grid(color & 7, color & 0x40 != 0);
        let put = |x: i32,
                   w: i32,
                   c: u8,
                   what: u8,
                   colour: &mut [u8; WIDTH],
                   objects: &mut [u8; WIDTH]| {
            for x in x.max(0)..(x + w).min(WIDTH as i32) {
                colour[x as usize] = c;
                objects[x as usize] |= what;
            }
        };
        let yi = y as i32;
        // The grid: 10 vertical lines 32 dots apart, 4 wide, and 9 horizontal ones 24 lines
        // apart, 3 high, from (26, 24) (measured).
        if control & (control::GRID | control::DOTS) != 0 {
            let row = (yi - 24).div_euclid(24);
            let in_row = (yi - 24).rem_euclid(24);
            if control & control::GRID != 0 {
                if (0..8).contains(&row) {
                    for i in 0..10 {
                        if regs[0xE0 + i] & (1 << row) != 0 {
                            let x = 26 + 32 * i as i32;
                            if control & control::FILL != 0 {
                                // The box from the line up to the next line (measured).
                                put(
                                    x,
                                    32,
                                    grid_colour,
                                    object::VERTICAL,
                                    &mut colour,
                                    &mut objects,
                                );
                            } else {
                                put(x, 4, grid_colour, object::VERTICAL, &mut colour, &mut objects);
                            }
                        }
                    }
                }
                if (0..=8).contains(&row) && in_row < 3 {
                    for c in 0..9 {
                        let on = if row < 8 {
                            regs[0xC0 + c] & (1 << row) != 0
                        } else {
                            regs[0xD0 + c] & 1 != 0
                        };
                        if on {
                            put(
                                26 + 32 * c as i32,
                                36,
                                grid_colour,
                                object::HORIZONTAL,
                                &mut colour,
                                &mut objects,
                            );
                        }
                    }
                }
            }
            if control & control::DOTS != 0 && (0..=8).contains(&row) && in_row < 3 {
                for i in 0..10 {
                    put(26 + 32 * i, 4, grid_colour, object::HORIZONTAL, &mut colour, &mut objects);
                }
            }
        }
        if control & control::FOREGROUND != 0 {
            // Characters: 12 single ones at $10, then 4 quads of 4 at $40, which take their Y and X
            // from their last character, 16 steps of X apart (measured).
            let character = |base: usize,
                             cy: u8,
                             cx: i32,
                             colour: &mut [u8; WIDTH],
                             objects: &mut [u8; WIDTH]| {
                let top = i32::from(cy & 0xFE);
                if yi < top {
                    return;
                }
                let pointer = u16::from(regs[base + 2]) | (u16::from(regs[base + 3] & 1) << 8);
                // The row of the set at a line is the pointer plus half the line; the character
                // ends before a row whose low 3 bits are 7 (measured).
                let start = (pointer + u16::from(cy & 0xFE) / 2) & 0x1FF;
                let at = (pointer + (y as u16) / 2) & 0x1FF;
                let rows = 7 - (start & 7);
                if (yi - top) / 2 >= i32::from(rows) {
                    return;
                }
                let bits = CHARSET[usize::from(at)];
                let c = crate::palette::object((regs[base + 3] >> 1) & 7);
                for b in 0..8 {
                    if bits & (0x80 >> b) != 0 {
                        put(X0 + 2 * cx + 2 * b, 2, c, object::CHARACTER, colour, objects);
                    }
                }
            };
            for i in 0..12 {
                let base = 0x10 + 4 * i;
                character(base, regs[base], i32::from(regs[base + 1]), &mut colour, &mut objects);
            }
            for q in 0..4 {
                let base = 0x40 + 16 * q;
                let (qy, qx) = (regs[base + 12], i32::from(regs[base + 13]));
                for k in 0..4 {
                    character(base + 4 * k, qy, qx + 16 * k as i32, &mut colour, &mut objects);
                }
            }
            // Sprites, over the characters, sprite 0 over the others (guess for their order).
            for s in (0..4).rev() {
                let base = 4 * s;
                let (sy, sx, attr) =
                    (i32::from(regs[base]), i32::from(regs[base + 1]), regs[base + 2]);
                let size = if attr & 4 != 0 { 4 } else { 2 };
                let row = (yi - sy).div_euclid(size);
                if !(0..8).contains(&row) {
                    continue;
                }
                let bits = regs[0x80 + 8 * s + row as usize];
                let mut x = X0 + 2 * sx;
                if attr & 1 != 0 || (attr & 2 != 0 && row % 2 == 0) {
                    x += 1;
                }
                let c = crate::palette::object((attr >> 3) & 7);
                for b in 0..8 {
                    if bits & (1 << b) != 0 {
                        put(x + size * b, size, c, object::SPRITE0 << s, &mut colour, &mut objects);
                    }
                }
            }
        }
        // Collisions: record every pair of distinct object bits sharing a dot so that reading $A2
        // returns all objects that overlapped any object selected in $A2 (not the selected object
        // itself unless another selected object overlapped it).
        for &o in &objects[x0..x1] {
            if o & o.wrapping_sub(1) != 0 {
                let mut rem = o;
                while rem != 0 {
                    let i = rem.trailing_zeros() as usize;
                    self.collided[i] |= o & !(1 << i);
                    rem &= rem - 1;
                }
            }
        }
        self.picture[y * WIDTH + x0..y * WIDTH + x1].copy_from_slice(&colour[x0..x1]);
    }
}

impl Stateful for Vdc {
    fn state(&mut self, io: &mut StateIo) {
        io.section(*b"8244", 2, |io, version| {
            io.bytes(&mut self.regs);
            io.bytes(&mut self.picture);
            self.now.state(io);
            self.line.state(io);
            self.vblank_flag.state(io);
            self.hblank_flag.state(io);
            if version >= 2 {
                io.bytes(&mut self.collided);
            } else {
                let mut old = 0u8;
                old.state(io);
                self.collided = [0; 8];
            }
            self.latched.state(io);
            self.frame_done.state(io);
            self.frames.state(io);
            self.drawn.state(io);
            self.sound.state(io);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vblank_status_bit_stays_set_across_repeated_reads_until_frame_end() {
        let mut vdc = Vdc::new(Video::Ntsc);
        vdc.run_to(5491);
        assert_eq!(vdc.read(0xA1) & 0x08, 0);
        vdc.run_to(5492);
        assert_ne!(vdc.read(0xA1) & 0x08, 0);
        // Must remain set on subsequent reads until frame wrap.
        assert_ne!(vdc.read(0xA1) & 0x08, 0);
        vdc.run_to(5963);
        assert_ne!(vdc.read(0xA1) & 0x08, 0);
        vdc.run_to(5964);
        assert_eq!(vdc.read(0xA1) & 0x08, 0);
    }

    #[test]
    fn vblank_interrupt_fires_once_per_frame() {
        let mut vdc = Vdc::new(Video::Ntsc);
        vdc.run_to(5491);
        assert!(!vdc.take_int());
        vdc.run_to(5492);
        assert!(vdc.take_int());
        // Edge-triggered: second check in the same V-blank returns false.
        assert!(!vdc.take_int());
        vdc.run_to(5964 + 5492);
        assert!(vdc.take_int());
    }

    #[test]
    fn horizontal_t1_and_beam_registers_follow_21_cycle_scanline() {
        let mut vdc = Vdc::new(Video::Ntsc);
        // Active line cycle 0..14: status bit 0 = 1, T1 = 0.
        vdc.run_to(13);
        assert_ne!(vdc.read(0xA1) & 0x01, 0);
        assert!(!vdc.t1(13));
        // Cycle 14..17: status bit 0 = 0, T1 = 0.
        vdc.run_to(14);
        assert_eq!(vdc.read(0xA1) & 0x01, 0);
        assert!(!vdc.t1(14));
        // Cycle 17..21: T1 = 1; falls at cycle 21.
        assert!(vdc.t1(17));
        assert!(vdc.t1(20));
        assert!(!vdc.t1(21));
        assert_eq!(vdc.t1_falls(0, 21), 1);
        assert_eq!(vdc.t1_falls(0, 42), 2);
        // Live beam $A5 = (clk % 21) * 12, $A4 = clk / 22 (0xFF for 242..=255) with LATCH enabled.
        vdc.write(0xA0, control::LATCH);
        vdc.run_to(21 * 5 + 3);
        assert_eq!(vdc.read(0xA5), 36);
        assert_eq!(vdc.read(0xA4), (21 * 5 + 3) as u8 / 22);
        vdc.run_to(242 * 22);
        assert_eq!(vdc.read(0xA4), 0xFF);
    }

    #[test]
    fn collision_register_is_not_cleared_on_write_and_clears_on_read() {
        let mut vdc = Vdc::new(Video::Ntsc);
        // Enable foreground and place sprite 0 and sprite 1 overlapping at (20, 20).
        vdc.write(0xA0, control::FOREGROUND);
        vdc.write(0x00, 20);
        vdc.write(0x01, 20);
        vdc.write(0x02, 0x08);
        vdc.write(0x80, 0xFF);
        vdc.write(0x04, 20);
        vdc.write(0x05, 20);
        vdc.write(0x06, 0x08);
        vdc.write(0x88, 0xFF);
        // Render through line 30.
        vdc.run_to(35 * VLINE_CYCLES);
        // Writing $A2 to select sprite 0 must NOT clear the recorded hit.
        vdc.write(0xA2, object::SPRITE0);
        assert_eq!(vdc.read(0xA2), object::SPRITE0 << 1);
        // Reading $A2 clears the recorded hits.
        assert_eq!(vdc.read(0xA2), 0);
    }

    #[test]
    fn quad_y_masks_bit_zero_across_all_four_characters() {
        let mut vdc = Vdc::new(Video::Ntsc);
        vdc.write(0x40, 0x55);
        for offset in [0x40, 0x44, 0x48, 0x4C] {
            assert_eq!(vdc.read(offset), 0x54);
        }
    }

    #[test]
    fn pal_frame_has_7869_cpu_cycles() {
        assert_eq!(Video::Ntsc.frame_cycles(), 5964);
        assert_eq!(Video::Pal.frame_cycles(), 7869);
        assert_eq!(Video::Ntsc.vblank_cycle(), 5492);
        assert_eq!(Video::Pal.vblank_cycle(), 5492);
    }
}
