//! The Intel 8244 (NTSC) and 8245 (PAL): the video display controller, which draws the grid,
//! the characters, the quads and the sprites, finds their collisions, and makes the sound.
//!
//! `docs/hw/vdc.md` says what each rule rests on. In short: the registers are Dan Boris's *Odyssey 2
//! Technical Specs* (v1.1); the geometry, the order of the planes, the characters' rows, the timing,
//! the luminance bit and the collision register were measured with test programs of our own, run in
//! MAME as a closed box (`tools/probe`); the rest is marked as a guess where it is.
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

/// Audio samples emitted per scanline (~47.2 kHz NTSC, ~46.7 kHz PAL), giving sub-scanline
/// timing for bit-banged `$AA` toggles (such as Frogger's intro) and avoiding linear-upsampling
/// high-frequency roll-off at 48 kHz output.
pub const SAMPLES_PER_LINE: u64 = 3;

/// Where X = 0 is in the picture.
const X0: i32 = 10;

/// The television standard, which is the chip: 8244 or 8245.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Video {
    /// The 8244 (NTSC): 263 lines of 455 ticks (20 ticks per CPU machine cycle).
    #[default]
    Ntsc,
    /// The 8245 (PAL): 313 lines of 456 ticks (18 ticks per CPU machine cycle).
    Pal,
}

impl Video {
    /// Ticks of the chip's clock in a machine cycle of the CPU, in a line, and lines in a frame.
    ///
    /// NTSC (8244): 20 ticks per CPU cycle, 455 ticks per line (227.5 colour-carrier cycles),
    /// 263 lines per frame (measured in MAME).
    ///
    /// PAL (8245): 18 ticks per CPU cycle, 456 ticks per line, 313 lines per frame (measured in
    /// MAME).
    #[must_use]
    pub const fn timing(self) -> (u64, u64, u64) {
        match self {
            Self::Ntsc => (20, 455, 263),
            Self::Pal => (18, 456, 313),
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

    /// Lines in a second.
    #[must_use]
    pub fn line_hz(self) -> f64 {
        let (cpu, line, _) = self.timing();
        self.cpu_hz() * cpu as f64 / line as f64
    }

    /// Audio sample rate in Hz ([`SAMPLES_PER_LINE`] samples per scanline).
    #[must_use]
    pub fn sound_hz(self) -> f64 {
        self.line_hz() * SAMPLES_PER_LINE as f64
    }

    /// The active lines that have an H-blank (`T1` falls): 242 on NTSC, 243 on PAL (measured in
    /// MAME).
    const fn hblank_lines(self) -> std::ops::Range<u64> {
        match self {
            Self::Ntsc => HB_FIRST..HB_FIRST + 242,
            Self::Pal => HB_FIRST..HB_FIRST + 243,
        }
    }
}

/// The first line of V-blank: the picture is lines 0 to 242.
const VBLANK_LINE: u64 = HEIGHT as u64;
/// H-blank, in 456ths of a line: it begins at 288 and lasts 200, into the next line (measured in
/// MAME, `tools/probe`: status). The status register's bit 0 and `T1` are high in it.
const HBLANK: (u64, u64) = (288, 200);
/// First line with an H-blank (measured in MAME).
const HB_FIRST: u64 = 3;

/// The bits of the control register, $A0.
pub mod control {
    /// Horizontal interrupt enable bit in Dan Boris's spec. Closed-box probes in MAME (8244/8245)
    /// confirm that setting bit 0 (`$A0 = $01` or `$2B`) does not assert `/INT` on H-blank;
    /// games such as Blockout! set bit 0 while polling `$A4`/`$A5` with interrupts enabled.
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

/// Tick offsets within a scanline where audio samples are emitted (`SAMPLES_PER_LINE == 3`).
const SAMPLE_OFFSETS_NTSC: [u64; 3] = [152, 304, 455];
/// PAL scanline sample offsets (`line_ticks == 456`).
const SAMPLE_OFFSETS_PAL: [u64; 3] = [152, 304, 456];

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
    /// The tick where the current scanline started (`now - now % line_ticks`).
    line_start: u64,
    /// The first V-blank tick strictly greater than `now`.
    next_vblank_tick: u64,
    /// Audio sample slot within the current scanline (`0..3`).
    sample_slot: u8,
    /// The line being drawn, counted from the start of the picture.
    line: u64,
    /// The V-blank flag of the status register, and the interrupt: set where V-blank begins, and
    /// cleared when the status register is read.
    vblank_flag: bool,
    /// What collided with the objects that `$A2` chose, since `$A2` was last read. Writing `$A2`
    /// changes which objects are watched without clearing recorded hits (measured in MAME).
    collided: u8,
    /// $A4 and $A5 as latched.
    latched: (u8, u8),
    /// Whether port 1's active-low luminance pin (bit 7 == 0) forces the bright bit on for the
    /// background and grid (measured in MAME; used by Killer Bees).
    luminance: bool,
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
        let line_ticks = video.timing().1;
        Self {
            video,
            regs: [0; 256],
            picture: vec![0; WIDTH * HEIGHT],
            now: 0,
            line_start: 0,
            next_vblank_tick: VBLANK_LINE * line_ticks,
            sample_slot: 0,
            line: 0,
            vblank_flag: false,
            collided: 0,
            latched: (0, 0),
            luminance: false,
            frame_done: false,
            sound: Sound::default(),
            frames: 0,
            drawn: 0,
        }
    }

    /// Recomputes incremental timing caches from `self.now` after loading a savestate.
    fn sync_timing(&mut self) {
        let (_, line_ticks, frame_lines) = self.video.timing();
        let frame_ticks = line_ticks * frame_lines;
        let dot = self.now % line_ticks;
        self.line_start = self.now - dot;
        self.sample_slot = ((dot * SAMPLES_PER_LINE) / line_ticks) as u8;
        let frame_start = self.now - self.now % frame_ticks;
        let vb = frame_start + VBLANK_LINE * line_ticks;
        self.next_vblank_tick = if vb > self.now { vb } else { vb + frame_ticks };
    }

    /// Which chip it is.
    #[must_use]
    pub fn video(&self) -> Video {
        self.video
    }

    /// Whether the external luminance boost (port 1 bit 7 low) is active.
    #[must_use]
    pub fn luminance(&self) -> bool {
        self.luminance
    }

    /// Sets the external luminance boost (port 1 bit 7 low).
    pub fn set_luminance(&mut self, on: bool) {
        if self.luminance != on {
            self.flush_line();
            self.luminance = on;
        }
    }

    fn line_ticks(&self) -> u64 {
        self.video.timing().1
    }

    fn frame_lines(&self) -> u64 {
        self.video.timing().2
    }

    const fn sample_offsets(&self) -> [u64; 3] {
        match self.video {
            Video::Ntsc => SAMPLE_OFFSETS_NTSC,
            Video::Pal => SAMPLE_OFFSETS_PAL,
        }
    }

    /// The tick within the current line.
    #[inline]
    fn dot(&self) -> u64 {
        self.now - self.line_start
    }

    /// Flushes any undrawn pixels on the current scanline up to the beam's current X position.
    #[inline]
    fn flush_line(&mut self) {
        self.draw_to(self.beam_x(self.dot()));
    }

    /// Advances timing, V-blank, completed scanlines, and audio samples up to tick `to` without
    /// rasterizing partial mid-line spans (which are flushed lazily on video/collision writes,
    /// luminance toggles, `$A2` collision reads, and [`Vdc::run_to`]).
    pub(crate) fn advance_to(&mut self, to: u64) {
        if self.now >= to {
            return;
        }
        let (_, line_ticks, frame_lines) = self.video.timing();
        let frame_ticks = line_ticks * frame_lines;
        let offsets = self.sample_offsets();
        while self.now < to {
            if self.sample_slot == 0 {
                let line_end = self.line_start + line_ticks;
                if to >= line_end {
                    self.sound.sample();
                    self.sound.sample();
                    self.now = line_end;
                    if line_end == self.next_vblank_tick {
                        self.vblank_flag = true;
                        self.frame_done = true;
                        self.frames += 1;
                        self.next_vblank_tick += frame_ticks;
                    }
                    self.draw_to(WIDTH);
                    self.end_line();
                    self.sound.sample();
                    self.line_start = line_end;
                    continue;
                }
            }
            let slot = usize::from(self.sample_slot);
            let next_event = self.line_start + offsets[slot];
            if to < next_event {
                self.now = to;
                break;
            }
            self.now = next_event;
            if slot < 2 {
                self.sample_slot += 1;
                self.sound.sample();
            } else {
                if self.now == self.next_vblank_tick {
                    self.vblank_flag = true;
                    self.frame_done = true;
                    self.frames += 1;
                    self.next_vblank_tick += frame_ticks;
                }
                self.draw_to(WIDTH);
                self.end_line();
                self.sound.sample();
                self.line_start = next_event;
                self.sample_slot = 0;
            }
        }
    }

    /// Runs the chip to tick `to`: each line that ends on the way is drawn, audio samples are
    /// emitted at [`SAMPLES_PER_LINE`] per line, V-blank begins, and the current scanline is
    /// flushed up to the beam's X position.
    pub fn run_to(&mut self, to: u64) {
        self.advance_to(to);
        self.flush_line();
    }

    /// The row that the current line draws: line `y + 1` draws row `y` (measured: a write to $A3
    /// 27.6 lines after V-blank begins changes row 7, `tools/probe`: when).
    fn row(&self) -> Option<usize> {
        (1..=VBLANK_LINE).contains(&self.line).then(|| self.line as usize - 1)
    }

    /// The dot of the row that the beam is at, `dot` ticks into the line: the row is drawn from
    /// 4 456ths of the line on (measured, as for [`Vdc::row`]).
    ///
    /// For `0 <= dot < line_ticks` (both 455 and 456), `dot * 456 / line_ticks == dot`.
    #[inline]
    fn beam_x(&self, dot: u64) -> usize {
        (dot.saturating_sub(4) as usize).min(WIDTH)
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
        self.sound.tick_line();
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
        self.next_vblank_tick
    }

    /// The `/INT` line: true while an interrupt is held low (level-sensitive, cleared by reading
    /// `$A1`, measured in MAME).
    #[must_use]
    pub fn int(&self) -> bool {
        self.vblank_flag
            || (self.regs[0xA0] & control::SOUND_IRQ != 0 && self.sound.needs_service())
    }

    /// Whether `/INT` is low at tick `tick` (at or after `self.now`), without advancing the chip.
    #[inline]
    #[must_use]
    pub fn int_at(&self, tick: u64) -> bool {
        if self.vblank_flag || tick >= self.next_vblank_tick {
            return true;
        }
        if self.regs[0xA0] & control::SOUND_IRQ != 0 {
            if self.sound.needs_service() {
                return true;
            }
            let lines = self.sound.lines_until_service();
            let at = self.line_start.saturating_add(lines.saturating_mul(self.line_ticks()));
            if tick >= at {
                return true;
            }
        }
        false
    }

    /// `T1`, high in H-blank and low while the beam draws (measured in MAME).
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
        self.video.hblank_lines().contains(&(line % self.frame_lines()))
            && at < line * line_ticks + begin + length
    }

    /// How many times `T1` fell after tick `from` and at or before tick `to`.
    #[must_use]
    pub fn t1_falls(&self, from: u64, to: u64) -> u32 {
        let line_ticks = self.line_ticks();
        let end = (HBLANK.0 + HBLANK.1) * line_ticks / 456;
        let hblank_lines = self.video.hblank_lines();
        // H-blank `l` ends at l * line_ticks + end.
        let mut n = 0;
        let mut l = (from + line_ticks).saturating_sub(end) / line_ticks;
        while l * line_ticks + end <= to {
            if l * line_ticks + end > from && hblank_lines.contains(&(l % self.frame_lines())) {
                n += 1;
            }
            l += 1;
        }
        n
    }

    /// The beam's position as `$A4` (Y) and `$A5` (X) give it: line number and half-dot X
    /// (measured in MAME: `$A4 = 0xF3` at V-blank, `$A5` wraps at 228 per line).
    fn beam(&self) -> (u8, u8) {
        let x = self.dot() as i64 / 2 - i64::from(X0 / 2);
        (self.line as u8, x.clamp(0, 255) as u8)
    }

    /// A read of register `address`.
    pub fn read(&mut self, address: u8) -> u8 {
        match address {
            0xA1 => {
                // Bit 0 is 1 in H-blank, bit 1 is 1 while $A4/$A5 follow the beam, bit 2 is sound
                // service when enabled, bit 3 is V-blank (cleared on read; measured in MAME).
                let status = u8::from(self.in_hblank(self.now))
                    | (u8::from(self.regs[0xA0] & control::LATCH != 0) << 1)
                    | (u8::from(
                        self.regs[0xA0] & control::SOUND_IRQ != 0 && self.sound.needs_service(),
                    ) << 2)
                    | (u8::from(self.vblank_flag) << 3);
                self.sound.status_read();
                self.vblank_flag = false;
                status
            }
            0xA2 => {
                self.flush_line();
                std::mem::take(&mut self.collided)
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
            // The objects cannot be written while they are shown (Dan Boris, 4.0 and 4.6;
            // measured in MAME).
            0x00..=0x9F if control & control::FOREGROUND != 0 => return,
            0xC0..=0xFF if control & control::GRID != 0 => return,
            // Single character Y masks bit 0 (measured in MAME: $10=$55 reads back $54).
            0x10..=0x3F if address & 3 == 0 => {
                self.regs[usize::from(address)] = value & 0xFE;
                return;
            }
            // Bit 1 going from 1 to 0 keeps where the beam is.
            0xA0 => {
                if value & control::LATCH == 0 && control & control::LATCH != 0 {
                    self.latched = self.beam();
                }
                if (value ^ control)
                    & (control::GRID | control::FOREGROUND | control::DOTS | control::FILL)
                    != 0
                {
                    self.flush_line();
                }
            }
            // Writing $A2 selects which objects are watched without clearing recorded collisions
            // (measured in MAME).
            0xA2 => {
                if self.regs[0xA2] != value {
                    self.flush_line();
                }
            }
            0xA3 => {
                if self.regs[0xA3] != value {
                    self.flush_line();
                }
            }
            // A quad's Y and X are one register each, shared by its four characters; Y masks bit 0
            // (measured in MAME).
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
        let control = self.regs[0xA0];
        if control & (control::GRID | control::DOTS | control::FOREGROUND) == 0 {
            let color = self.regs[0xA3];
            let lum = if self.luminance { 8 } else { 0 };
            let bg = crate::palette::background((color >> 3) & 7) | lum;
            self.picture[y * WIDTH + x0..y * WIDTH + x1].fill(bg);
            return;
        }
        if self.regs[0xA2] != 0 {
            self.draw_span_inner::<true>(y, x0, x1);
        } else {
            self.draw_span_inner::<false>(y, x0, x1);
        }
    }

    fn draw_span_inner<const COLLISIONS: bool>(&mut self, y: usize, x0: usize, x1: usize) {
        let regs = &self.regs;
        let control = regs[0xA0];
        let color = regs[0xA3];
        let lum = if self.luminance { 8 } else { 0 };
        let bg = crate::palette::background((color >> 3) & 7) | lum;
        let row_pic = &mut self.picture[y * WIDTH..y * WIDTH + WIDTH];
        row_pic[x0..x1].fill(bg);
        // Which objects are at each dot, for the collisions (elided when COLLISIONS is false).
        let mut objects = [0u8; WIDTH];
        let grid_colour = crate::palette::grid(color & 7, color & 0x40 != 0) | lum;
        let x0_i32 = x0 as i32;
        let x1_i32 = x1 as i32;
        let put =
            |x: i32, w: i32, c: u8, what: u8, row_pic: &mut [u8], objects: &mut [u8; WIDTH]| {
                let start = x.max(x0_i32);
                let end = (x + w).min(x1_i32);
                if start < end {
                    let s = start as usize;
                    let e = end as usize;
                    row_pic[s..e].fill(c);
                    if COLLISIONS {
                        for slot in &mut objects[s..e] {
                            *slot |= what;
                        }
                    }
                }
            };
        let yi = y as i32;
        // The grid: 10 vertical lines 32 dots apart, 4 wide, and 9 horizontal ones 24 lines
        // apart, 3 high, from (26, 24) (measured). Only rows 24..219 can intersect any segment.
        if control & (control::GRID | control::DOTS) != 0 && (24..219).contains(&yi) {
            let gy = (yi - 24) as usize;
            let row = gy / 24;
            let in_row = gy % 24;
            if control & control::GRID != 0 {
                if row < 8 {
                    let w = if control & control::FILL != 0 { 32 } else { 4 };
                    for i in 0..10 {
                        if regs[0xE0 + i] & (1 << row) != 0 {
                            put(
                                26 + 32 * i as i32,
                                w,
                                grid_colour,
                                object::VERTICAL,
                                row_pic,
                                &mut objects,
                            );
                        }
                    }
                }
                if in_row < 3 {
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
                                row_pic,
                                &mut objects,
                            );
                        }
                    }
                }
            }
            if control & control::DOTS != 0 && in_row < 3 {
                for i in 0..10 {
                    put(26 + 32 * i, 4, grid_colour, object::HORIZONTAL, row_pic, &mut objects);
                }
            }
        }
        if control & control::FOREGROUND != 0 {
            // Characters: 12 single ones at $10, then 4 quads of 4 at $40, which take their Y and X
            // from their last character, 16 steps of X apart (measured).
            let character =
                |base: usize, cy: u8, cx: i32, row_pic: &mut [u8], objects: &mut [u8; WIDTH]| {
                    let x_start = X0 + 2 * cx;
                    if x_start >= x1_i32 || x_start + 16 <= x0_i32 {
                        return;
                    }
                    let top = i32::from(cy & 0xFE);
                    if yi < top {
                        return;
                    }
                    let pointer = u16::from(regs[base + 2]) | (u16::from(regs[base + 3] & 1) << 8);
                    // The row of the set at a line is the pointer plus half the line; the character
                    // ends before a row whose low 3 bits are 7 (measured).
                    let start = (pointer + u16::from(cy & 0xFE) / 2) & 0x1FF;
                    let rows = 7 - (start & 7);
                    if (yi - top) / 2 >= i32::from(rows) {
                        return;
                    }
                    let at = (pointer + (y as u16) / 2) & 0x1FF;
                    let bits = CHARSET[usize::from(at)];
                    if bits == 0 {
                        return;
                    }
                    let c = crate::palette::object((regs[base + 3] >> 1) & 7);
                    for b in 0..8 {
                        if bits & (0x80 >> b) != 0 {
                            put(x_start + 2 * b, 2, c, object::CHARACTER, row_pic, objects);
                        }
                    }
                };
            for i in 0..12 {
                let base = 0x10 + 4 * i;
                character(base, regs[base], i32::from(regs[base + 1]), row_pic, &mut objects);
            }
            for q in 0..4 {
                let base = 0x40 + 16 * q;
                let qy = regs[base + 12];
                if yi < i32::from(qy & 0xFE) {
                    continue;
                }
                let qx = i32::from(regs[base + 13]);
                for k in 0..4 {
                    character(base + 4 * k, qy, qx + 16 * k as i32, row_pic, &mut objects);
                }
            }
            // Sprites, over the characters, sprite 0 over the others (guess for their order).
            for s in (0..4).rev() {
                let base = 4 * s;
                let (sy, sx, attr) =
                    (i32::from(regs[base]), i32::from(regs[base + 1]), regs[base + 2]);
                let dy = yi - sy;
                if dy < 0 {
                    continue;
                }
                let shift = if attr & 4 != 0 { 2 } else { 1 };
                let row = dy >> shift;
                if row >= 8 {
                    continue;
                }
                let bits = regs[0x80 + 8 * s + row as usize];
                if bits == 0 {
                    continue;
                }
                let size = 1i32 << shift;
                let mut x = X0 + 2 * sx;
                if attr & 1 != 0 || (attr & 2 != 0 && row & 1 == 0) {
                    x += 1;
                }
                if x >= x1_i32 || x + 8 * size <= x0_i32 {
                    continue;
                }
                let c = crate::palette::object((attr >> 3) & 7);
                for b in 0..8 {
                    if bits & (1 << b) != 0 {
                        put(x + size * b, size, c, object::SPRITE0 << s, row_pic, &mut objects);
                    }
                }
            }
        }
        // Collisions: for every object bit enabled in `$A2` that shares a dot with another object,
        // record the other overlapping object bits (measured in MAME).
        if COLLISIONS {
            let chosen = regs[0xA2];
            for &o in &objects[x0..x1] {
                let mut active = o & chosen;
                while active != 0 {
                    let i = active.trailing_zeros();
                    self.collided |= o & !(1 << i);
                    active &= active - 1;
                }
            }
        }
    }
}

impl Stateful for Vdc {
    fn state(&mut self, io: &mut StateIo) {
        io.section(*b"8244", 3, |io, version| {
            io.bytes(&mut self.regs);
            io.bytes(&mut self.picture);
            self.now.state(io);
            self.line.state(io);
            self.vblank_flag.state(io);
            if version < 3 {
                let mut old_hb = false;
                old_hb.state(io);
            }
            if version == 2 {
                let mut old_matrix = [0u8; 8];
                io.bytes(&mut old_matrix);
                self.collided = 0;
            } else {
                self.collided.state(io);
            }
            self.latched.state(io);
            if version >= 3 {
                self.luminance.state(io);
            } else {
                self.luminance = false;
            }
            self.frame_done.state(io);
            self.frames.state(io);
            self.drawn.state(io);
            self.sound.state(io);
        });
        self.sync_timing();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vblank_status_and_irq_clear_on_a1_read() {
        let mut vdc = Vdc::new(Video::Ntsc);
        let vb = VBLANK_LINE * vdc.line_ticks();
        vdc.run_to(vb - 1);
        assert!(!vdc.int());
        assert_eq!(vdc.read(0xA1) & 0x08, 0);
        vdc.run_to(vb);
        assert!(vdc.int());
        // Level-sensitive until $A1 is read.
        assert!(vdc.int());
        assert_ne!(vdc.read(0xA1) & 0x08, 0);
        assert!(!vdc.int());
        assert_eq!(vdc.read(0xA1) & 0x08, 0);
    }

    #[test]
    fn a0_bit0_does_not_raise_hblank_irq() {
        let mut vdc = Vdc::new(Video::Ntsc);
        vdc.write(0xA0, control::HBLANK_IRQ | control::LATCH | control::GRID | control::FOREGROUND);
        // Step across 50 active scanlines; no H-blank IRQ should fire.
        for line in 1..=50 {
            vdc.run_to(line * vdc.line_ticks());
            assert!(!vdc.int(), "unexpected H-blank IRQ at line {line}");
        }
    }

    #[test]
    fn t1_falls_count_matches_hardware() {
        let ntsc = Vdc::new(Video::Ntsc);
        assert_eq!(ntsc.t1_falls(0, 263 * 455), 242);
        let pal = Vdc::new(Video::Pal);
        assert_eq!(pal.t1_falls(0, 313 * 456), 243);
    }

    #[test]
    fn display_bits_block_object_and_grid_writes() {
        let mut vdc = Vdc::new(Video::Ntsc);
        vdc.write(0x10, 0x55);
        assert_eq!(vdc.read(0x10), 0x54); // char Y masks bit 0
        vdc.write(0x00, 0x55);
        assert_eq!(vdc.read(0x00), 0x55); // sprite Y does not mask bit 0
        vdc.write(0xA0, control::FOREGROUND | control::GRID);
        vdc.write(0x10, 0xAA);
        vdc.write(0xC0, 0x33);
        assert_eq!(vdc.read(0x10), 0x54);
        assert_eq!(vdc.read(0xC0), 0x00);
    }

    #[test]
    fn collision_register_keeps_hits_on_write_and_clears_on_read() {
        let mut vdc = Vdc::new(Video::Ntsc);
        vdc.write(0x00, 20);
        vdc.write(0x01, 20);
        vdc.write(0x02, 0x08);
        vdc.write(0x80, 0xFF);
        vdc.write(0x04, 20);
        vdc.write(0x05, 20);
        vdc.write(0x06, 0x08);
        vdc.write(0x88, 0xFF);
        vdc.write(0xA2, object::SPRITE0);
        vdc.write(0xA0, control::FOREGROUND);
        vdc.run_to(35 * vdc.line_ticks());
        // Writing $A2 to change the watch mask must NOT clear the recorded hit.
        vdc.write(0xA2, object::SPRITE0 << 1);
        assert_eq!(vdc.read(0xA2), object::SPRITE0 << 1);
        // Reading $A2 clears it.
        assert_eq!(vdc.read(0xA2), 0);
    }

    #[test]
    fn collision_with_both_sprites_selected_reports_both() {
        let mut vdc = Vdc::new(Video::Ntsc);
        vdc.write(0x00, 20);
        vdc.write(0x01, 20);
        vdc.write(0x02, 0x08);
        vdc.write(0x80, 0xFF);
        vdc.write(0x04, 20);
        vdc.write(0x05, 20);
        vdc.write(0x06, 0x08);
        vdc.write(0x88, 0xFF);
        vdc.write(0xA2, object::SPRITE0 | (object::SPRITE0 << 1));
        vdc.write(0xA0, control::FOREGROUND);
        vdc.run_to(35 * vdc.line_ticks());
        assert_eq!(vdc.read(0xA2), object::SPRITE0 | (object::SPRITE0 << 1));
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
    fn luminance_pin_brightens_background_and_grid() {
        let mut vdc = Vdc::new(Video::Ntsc);
        vdc.write(0xA3, 0x38); // background = 7 (white)
        vdc.run_to(2 * vdc.line_ticks());
        assert_eq!(vdc.picture[0], 7);
        vdc.set_luminance(true);
        vdc.run_to(3 * vdc.line_ticks());
        assert_eq!(vdc.picture[WIDTH], 15);
    }

    #[test]
    fn incremental_sample_slots_and_beam_x_match_division_formula() {
        for video in [Video::Ntsc, Video::Pal] {
            let vdc = Vdc::new(video);
            let line_ticks = vdc.line_ticks();
            let offsets = vdc.sample_offsets();
            for dot in 0..line_ticks {
                let slot = ((dot * SAMPLES_PER_LINE) / line_ticks) as usize;
                let expected_next = ((slot as u64 + 1) * line_ticks).div_ceil(SAMPLES_PER_LINE);
                assert_eq!(offsets[slot], expected_next, "{video:?} dot {dot}");
                let expected_bx = ((dot * 456 / line_ticks).saturating_sub(4) as usize).min(WIDTH);
                assert_eq!(vdc.beam_x(dot), expected_bx, "{video:?} beam_x dot {dot}");
            }
        }
    }

    #[test]
    fn int_at_agrees_with_stepping_for_vblank_and_sound_irq() {
        for video in [Video::Ntsc, Video::Pal] {
            let line_ticks = video.timing().1;
            let frame_ticks = line_ticks * video.timing().2;
            for sound_irq in [false, true] {
                for fast in [false, true] {
                    let mut vdc = Vdc::new(video);
                    vdc.write(0xA0, if sound_irq { control::SOUND_IRQ } else { 0 });
                    vdc.write(0xAA, if fast { crate::sound::bits::FAST } else { 0 });
                    // Advance to an arbitrary mid-line tick across several frames.
                    for start in
                        [0, 17, 152, 304, 454, VBLANK_LINE * line_ticks - 5, frame_ticks + 77]
                    {
                        vdc.run_to(start);
                        // Clear any latched flags so we test future prediction from `start`.
                        let _ = vdc.read(0xA1);
                        for delta in [
                            0,
                            1,
                            10,
                            line_ticks - 1,
                            line_ticks,
                            line_ticks * 4,
                            line_ticks * 96,
                            line_ticks * 243,
                            frame_ticks,
                        ] {
                            let target = vdc.now + delta;
                            let predicted = vdc.int_at(target);
                            let mut stepped = vdc.clone();
                            stepped.run_to(target);
                            assert_eq!(
                                predicted,
                                stepped.int(),
                                "{video:?} sound_irq={sound_irq} fast={fast} start={start} target={target}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn lazy_midline_splits_match_eager_dot_stepping_for_color_luminance_and_collisions() {
        let mut lazy = Vdc::new(Video::Ntsc);
        let mut eager = Vdc::new(Video::Ntsc);
        let line_ticks = lazy.line_ticks();

        // Populate grid, characters, quads, and overlapping sprites.
        for vdc in [&mut lazy, &mut eager] {
            vdc.write(0xC0, 0xFF);
            vdc.write(0xD0, 0x01);
            vdc.write(0xE0, 0xFF);
            vdc.write(0xE3, 0xFF);
            vdc.write(0x10, 24);
            vdc.write(0x11, 40);
            vdc.write(0x12, 0x10);
            vdc.write(0x13, 0x0E);
            vdc.write(0x4C, 24);
            vdc.write(0x4D, 60);
            vdc.write(0x42, 0x18);
            vdc.write(0x43, 0x06);
            vdc.write(0x00, 24);
            vdc.write(0x01, 40);
            vdc.write(0x02, 0x0C); // double-size sprite overlapping char & grid
            vdc.write(0x80, 0xFF);
            vdc.write(0x04, 24);
            vdc.write(0x05, 42);
            vdc.write(0x06, 0x18);
            vdc.write(0x88, 0xFF);
            vdc.write(0xA3, 0x19);
            vdc.write(0xA2, object::SPRITE0);
            vdc.write(0xA0, control::GRID | control::DOTS | control::FOREGROUND);
        }

        // Advance through row 24 (line 25) with mid-line color, luminance, and $A2 changes.
        let line25 = 25 * line_ticks;
        let events: [(u64, u8); 5] = [
            (line25 + 60, 0),  // $A3 color write
            (line25 + 120, 1), // luminance toggle on
            (line25 + 180, 2), // $A2 collision read
            (line25 + 220, 3), // $A2 watch mask change
            (line25 + 280, 4), // $A0 turn off foreground
        ];

        for &(tick, kind) in &events {
            // Eager path steps one tick at a time via public run_to (flushing every tick).
            while eager.now < tick {
                eager.run_to(eager.now + 1);
            }
            // Lazy path jumps directly via advance_to.
            lazy.advance_to(tick);
            match kind {
                0 => {
                    eager.write(0xA3, 0x3A);
                    lazy.write(0xA3, 0x3A);
                }
                1 => {
                    eager.set_luminance(true);
                    lazy.set_luminance(true);
                }
                2 => {
                    assert_eq!(lazy.read(0xA2), eager.read(0xA2), "mid-line $A2 read");
                }
                3 => {
                    eager.write(0xA2, object::SPRITE0 << 1);
                    lazy.write(0xA2, object::SPRITE0 << 1);
                }
                _ => {
                    eager.write(0xA0, control::GRID);
                    lazy.write(0xA0, control::GRID);
                }
            }
        }

        let end = 27 * line_ticks + 73;
        while eager.now < end {
            eager.run_to(eager.now + 1);
        }
        lazy.run_to(end);

        assert_eq!(lazy.picture, eager.picture);
        assert_eq!(lazy.sound.samples, eager.sound.samples);
        assert_eq!(lazy.read(0xA2), eager.read(0xA2));
    }

    #[test]
    fn savestate_reload_restores_incremental_timing_caches() {
        let mut a = Vdc::new(Video::Pal);
        a.write(0xA0, control::SOUND_IRQ | control::GRID);
        a.write(0xA3, 0x29);
        a.run_to(240 * a.line_ticks() + 200);
        let mut save = StateIo::save();
        a.state(&mut save);
        let bytes = save.into_bytes();

        let mut b = Vdc::new(Video::Pal);
        let mut load = StateIo::load(bytes);
        b.state(&mut load);
        assert!(load.failed().is_none());
        a.sound.clear();
        b.sound.clear();

        let target = a.now + 350 * a.line_ticks() + 17;
        a.run_to(target);
        b.run_to(target);
        assert_eq!(a.picture, b.picture);
        assert_eq!(a.sound.samples, b.sound.samples);
        assert_eq!(a.frames, b.frames);
        assert_eq!(a.int(), b.int());
    }
}
