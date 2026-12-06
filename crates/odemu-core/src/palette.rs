//! The 16 colours: three bits of red, green and blue, and a fourth that makes them brighter
//! (Dan Boris, appendix B, names them). The values are our own choice: each colour that is on is
//! $AA, and the brighter bit adds $55, so dark white is light grey and bright black dark grey.
//!
//! A colour number here is `bright << 3 | red << 2 | green << 1 | blue`.

/// The colours as red, green and blue, by number.
pub const RGB: [[u8; 3]; 16] = {
    let mut rgb = [[0; 3]; 16];
    let mut i = 0;
    while i < 16 {
        let bright = if i & 8 != 0 { 0x55 } else { 0 };
        let r = if i & 4 != 0 { 0xAA + bright } else { bright };
        let g = if i & 2 != 0 { 0xAA + bright } else { bright };
        let b = if i & 1 != 0 { 0xAA + bright } else { bright };
        rgb[i] = [r as u8, g as u8, b as u8];
        i += 1;
    }
    rgb
};

/// A sprite's or a character's colour (0 to 7): bit 0 is red, 1 green, 2 blue, always bright
/// (Dan Boris, appendix B: 1 red, 2 green, 4 blue, 7 white; measured in MAME).
#[must_use]
pub const fn object(c: u8) -> u8 {
    8 | ((c & 1) << 2) | (c & 2) | ((c >> 2) & 1)
}

/// The background's colour (0 to 7) in $A3: bit 0 is blue, 1 green, 2 red, never bright
/// (Dan Boris, appendix B: 1 dark blue, 2 dark green, 4 red).
#[must_use]
pub const fn background(c: u8) -> u8 {
    c & 7
}

/// The grid's colour (0 to 7) in $A3, in the background's order, bright when $A3's bit 6 is.
#[must_use]
pub const fn grid(c: u8, bright: bool) -> u8 {
    (c & 7) | if bright { 8 } else { 0 }
}
