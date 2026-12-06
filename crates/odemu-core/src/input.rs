//! The controls: two joysticks with one button, and the keyboard.

use forge_state::{StateIo, Stateful};

/// A joystick's bits, as [`Input::joysticks`] has them (1 = held).
pub mod stick {
    /// Up.
    pub const UP: u8 = 0x01;
    /// Right.
    pub const RIGHT: u8 = 0x02;
    /// Down.
    pub const DOWN: u8 = 0x04;
    /// Left.
    pub const LEFT: u8 = 0x08;
    /// The button.
    pub const FIRE: u8 = 0x10;
}

/// The keyboard's keys, by row and column of its matrix (Dan Boris, appendix A): key
/// `KEYS[row][column]`. `None` where the matrix has no key.
pub const KEYS: [[Option<&str>; 8]; 6] = [
    [Some("0"), Some("1"), Some("2"), Some("3"), Some("4"), Some("5"), Some("6"), Some("7")],
    [Some("8"), Some("9"), None, None, Some("space"), Some("?"), Some("L"), Some("P")],
    [Some("+"), Some("W"), Some("E"), Some("R"), Some("T"), Some("U"), Some("I"), Some("O")],
    [Some("Q"), Some("S"), Some("D"), Some("F"), Some("G"), Some("H"), Some("J"), Some("K")],
    [Some("A"), Some("Z"), Some("X"), Some("C"), Some("V"), Some("B"), Some("M"), Some(".")],
    [
        Some("-"),
        Some("*"),
        Some("/"),
        Some("="),
        Some("yes"),
        Some("no"),
        Some("clear"),
        Some("enter"),
    ],
];

/// The bit of [`Input::keys`] for a key, by its name in [`KEYS`].
#[must_use]
pub fn key(name: &str) -> Option<u64> {
    for (row, keys) in KEYS.iter().enumerate() {
        for (column, k) in keys.iter().enumerate() {
            if k.is_some_and(|k| k.eq_ignore_ascii_case(name)) {
                return Some(1 << (row * 8 + column));
            }
        }
    }
    None
}

/// What the player holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Input {
    /// The joysticks: 0 is the one that the console's program reads as stick 0 ([`stick`]).
    pub joysticks: [u8; 2],
    /// The keys: bit `row * 8 + column` of [`KEYS`].
    pub keys: u64,
}

impl Stateful for Input {
    fn state(&mut self, io: &mut StateIo) {
        self.joysticks.state(io);
        self.keys.state(io);
    }
}
