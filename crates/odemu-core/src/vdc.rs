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
    /// Ticks of the chip's clock in a machine cycle of the CPU, in a line, and lines in a frame.
    ///
    /// NTSC: a tick is half a cycle of the colour carrier (7.16 MHz). The CPU's crystal is 1.5 times
    /// the carrier and a machine cycle is 15 of its periods, so 20 ticks. A line is 228 carrier
    /// cycles, 456 ticks.
    ///
    /// PAL: a tick is one period of the 17.73 MHz crystal (4 times the carrier). The CPU's clock is a
    /// third of it and a machine cycle 15 of those, 45 ticks; a line of 64 µs is 1135 ticks.
    #[must_use]
    pub const fn timing(self) -> (u64, u64, u64) {
        match self {
            Self::Ntsc => (20, 456, 262),
            Self::Pal => (45, 1135, 312),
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

    /// Lines in a second, which is also the sound's rate: one sample a line.
    #[must_use]
    pub fn line_hz(self) -> f64 {
        let (cpu, line, _) = self.timing();
        self.cpu_hz() * cpu as f64 / line as f64
    }
}

/// The first line of V-blank: the picture is lines 0 to 242.
const VBLANK_LINE: u64 = HEIGHT as u64;
/// H-blank, in 456ths of a line: it begins at 288 and lasts 200, into the next line (measured in
/// MAME, `tools/probe`: status). The status register's bit 0 and `T1` are high in it.
const HBLANK: (u64, u64) = (288, 200);
/// The lines that have an H-blank: 242 of them (MAME counts 242 falls of `T1` in a frame), the
/// last one beginning in line `HBLANK_LINES.end - 1`. None is seen in V-blank (measured: Atlantis's
/// first read of the status; `tools/probe`: t1fine, t1start).
const HBLANK_LINES: std::ops::Range<u64> = HB_FIRST..HB_FIRST + 242;
const HB_FIRST: u64 = HBF;
const HBF: u64 = 3;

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
    /// What collided with the objects that $A2 chose, since it was read.
    collided: u8,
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
            collided: 0,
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

    fn line_ticks(&self) -> u64 {
        self.video.timing().1
    }

    fn frame_lines(&self) -> u64 {
        self.video.timing().2
    }

    /// The tick within the current line.
    fn dot(&self) -> u64 {
        self.now % self.line_ticks()
    }

    /// Runs the chip to tick `to`: each line that ends on the way is drawn, and V-blank begins.
    pub fn run_to(&mut self, to: u64) {
        let line_ticks = self.line_ticks();
        while self.now < to {
            let line_end = (self.now / line_ticks + 1) * line_ticks;
            let hblank = self.now / line_ticks * line_ticks + HBLANK.0 * line_ticks / 456;
            if self.now < hblank && to >= hblank && self.regs[0xA0] & control::HBLANK_IRQ != 0 {
                self.hblank_flag = true;
            }
            let vblank = self.vblank_at();
            if self.now < vblank && vblank <= to.min(line_end) {
                self.vblank_flag = true;
                self.frame_done = true;
                self.frames += 1;
            }
            if to < line_end {
                self.now = to;
                self.draw_to(self.beam_x(self.dot()));
                break;
            }
            self.now = line_end;
            self.draw_to(WIDTH);
            self.end_line();
        }
    }

    /// The tick of the next V-blank at or after now: a little before line [`VBLANK_LINE`] begins.
    fn vblank_at(&self) -> u64 {
        let frame = self.line_ticks() * self.frame_lines();
        let start = self.now - self.now % frame;
        let at = start + VBLANK_LINE * self.line_ticks();
        if at >= self.now { at } else { at + frame }
    }

    /// The row that the current line draws: line `y + 1` draws row `y` (measured: a write to $A3
    /// 27.6 lines after V-blank begins changes row 7, `tools/probe`: when).
    fn row(&self) -> Option<usize> {
        (1..=VBLANK_LINE).contains(&self.line).then(|| self.line as usize - 1)
    }

    /// The dot of the row that the beam is at, `dot` ticks into the line: the row is drawn from
    /// 4 456ths of the line on (measured, as for [`Vdc::row`]).
    fn beam_x(&self, dot: u64) -> usize {
        ((dot * 456 / self.line_ticks()).saturating_sub(4) as usize).min(WIDTH)
    }

    /// Draws the current row up to dot `x`.
    fn draw_to(&mut self, x: usize) {
        if x > self.drawn {
            if let Some(y) = self.row() {
                self.draw_span(y, self.drawn, x);
            }
            self.drawn = x;
        }
    }

    fn end_line(&mut self) {
        self.drawn = 0;
        self.sound.line();
        self.line += 1;
        if self.line == self.frame_lines() {
            self.line = 0;
        }
    }

    /// Whether a frame ended since the last call.
    pub fn take_frame(&mut self) -> bool {
        std::mem::take(&mut self.frame_done)
    }

    /// The tick at which the next frame ends: where line [`VBLANK_LINE`] begins.
    #[must_use]
    pub fn next_frame_end(&self) -> u64 {
        let at = self.vblank_at();
        if at > self.now { at } else { at + self.line_ticks() * self.frame_lines() }
    }

    /// The `/INT` line: true while it is low.
    #[must_use]
    pub fn int(&self) -> bool {
        self.vblank_flag
            || self.hblank_flag
            || (self.regs[0xA0] & control::SOUND_IRQ != 0 && self.sound.needs_service())
    }

    /// `T1`, which is high while the beam draws and low in H-blank (guess, from the status
    /// register's bit 0 in Dan Boris's document).
    #[must_use]
    pub fn t1(&self, at: u64) -> bool {
        self.in_hblank(at)
    }

    /// Whether tick `at` is in an H-blank.
    fn in_hblank(&self, at: u64) -> bool {
        let line_ticks = self.line_ticks();
        let begin = HBLANK.0 * line_ticks / 456;
        let length = HBLANK.1 * line_ticks / 456;
        // The H-blank that began last, at or before `at`.
        let line = (at + line_ticks - begin) / line_ticks;
        let Some(line) = line.checked_sub(1) else { return false };
        HBLANK_LINES.contains(&(line % self.frame_lines()))
            && at < line * line_ticks + begin + length
    }

    /// How many times `T1` fell after tick `from` and at or before tick `to`.
    #[must_use]
    pub fn t1_falls(&self, from: u64, to: u64) -> u32 {
        let line_ticks = self.line_ticks();
        let end = (HBLANK.0 + HBLANK.1) * line_ticks / 456;
        // H-blank `l` ends at l * line_ticks + end.
        let mut n = 0;
        let mut l = (from + line_ticks).saturating_sub(end) / line_ticks;
        while l * line_ticks + end <= to {
            if l * line_ticks + end > from && HBLANK_LINES.contains(&(l % self.frame_lines())) {
                n += 1;
            }
            l += 1;
        }
        n
    }

    /// The beam's position as $A4 (Y) and $A5 (X) give it (guess: the line, and the X of an object
    /// at the dot).
    fn beam(&self) -> (u8, u8) {
        let x = (self.dot() * 456 / self.line_ticks()) as i64 / 2 - i64::from(X0 / 2);
        (self.line as u8, x.clamp(0, 255) as u8)
    }

    /// A read of register `address`.
    pub fn read(&mut self, address: u8) -> u8 {
        match address {
            0xA1 => {
                // Bit 0 is 1 in H-blank and bit 1 is 1 while the position is latched: the other way
                // round from Dan Boris's 4.7, as measured in MAME (`tools/probe`, status).
                let status = u8::from(self.in_hblank(self.now))
                    | (u8::from(self.regs[0xA0] & control::LATCH != 0) << 1)
                    | (u8::from(
                        self.regs[0xA0] & control::SOUND_IRQ != 0 && self.sound.needs_service(),
                    ) << 2)
                    | (u8::from(self.vblank_flag) << 3);
                self.sound.status_read();
                self.vblank_flag = false;
                self.hblank_flag = false;
                status
            }
            0xA2 => std::mem::take(&mut self.collided),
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
            // The objects cannot be written while they are shown (Dan Boris, 4.0 and 4.6).
            0x00..=0x9F if control & control::FOREGROUND != 0 => return,
            0xC0..=0xFF if control & control::GRID != 0 => return,
            // Bit 1 going from 1 to 0 keeps where the beam is.
            0xA0 => {
                if value & control::LATCH == 0 && control & control::LATCH != 0 {
                    self.latched = self.beam();
                }
            }
            0xA2 => self.collided = 0,
            // A quad's Y and X are one register each, shared by its four characters: the last
            // write to any of them places the quad (measured in MAME, `tools/probe`: qorder).
            0x40..=0x7F if address & 2 == 0 => {
                let quad = (address & 0xF0) | (address & 3);
                for k in 0..4 {
                    self.regs[usize::from(quad + 4 * k)] = value;
                }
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
        // Collisions: each object that shares a dot with one that $A2 chose (measured: not the
        // chosen one itself, unless another chosen one is there).
        let chosen = regs[0xA2];
        if chosen != 0 {
            for &o in &objects[x0..x1] {
                let mut hit = o & chosen;
                while hit != 0 {
                    let bit = hit & hit.wrapping_neg();
                    self.collided |= o & !bit;
                    hit &= !bit;
                }
            }
        }
        self.picture[y * WIDTH + x0..y * WIDTH + x1].copy_from_slice(&colour[x0..x1]);
    }
}

impl Stateful for Vdc {
    fn state(&mut self, io: &mut StateIo) {
        io.section(*b"8244", 1, |io, _| {
            io.bytes(&mut self.regs);
            io.bytes(&mut self.picture);
            self.now.state(io);
            self.line.state(io);
            self.vblank_flag.state(io);
            self.hblank_flag.state(io);
            self.collided.state(io);
            self.latched.state(io);
            self.frame_done.state(io);
            self.frames.state(io);
            self.drawn.state(io);
            self.sound.state(io);
        });
    }
}
