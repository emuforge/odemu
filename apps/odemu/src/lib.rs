//! odemu's standalone mode. The app is forge's: this says what the Odyssey² is, and joins its core
//! to it.
//!
//! It is a library so that Android, and a front end with several cores in it, can load it: the
//! desktop's `main` (`main.rs`) and Android's `android_main` both start forge-app with
//! [`EMULATOR`], and a front end takes the core as [`CORE`].
#![deny(unsafe_code)]

use forge_app::screen::Screen;
use forge_app::standalone::{
    Button, Console, Core, Emulator, Input, Opens, PLAYERS, Setting, Start, Values,
};
use odemu_core::input::stick;
use odemu_core::{Console as O2, HEIGHT, Input as Held, Settings, Video, WIDTH, palette};

const fn button(name: &'static str, pad: &'static str) -> Button {
    Button { name, pad }
}

/// The joystick and its button, and the keys that games ask for most on a gamepad: 1 to 4 (game
/// select), on start, select and the other face buttons.
static BUTTONS: [Button; 9] = [
    button("up", "up"),
    button("down", "down"),
    button("left", "left"),
    button("right", "right"),
    button("fire", "south"),
    button("1", "start"),
    button("2", "select"),
    button("3", "west"),
    button("4", "north"),
];

/// The joystick's bits for the first five buttons.
const STICK: [u8; 5] = [stick::UP, stick::DOWN, stick::LEFT, stick::RIGHT, stick::FIRE];

/// The keyboard: each key of the console's, on the host's key of the same name.
const KEYS: [(&str, &str); 52] = [
    ("Digit0", "0"),
    ("Digit1", "1"),
    ("Digit2", "2"),
    ("Digit3", "3"),
    ("Digit4", "4"),
    ("Digit5", "5"),
    ("Digit6", "6"),
    ("Digit7", "7"),
    ("Digit8", "8"),
    ("Digit9", "9"),
    ("KeyA", "A"),
    ("KeyB", "B"),
    ("KeyC", "C"),
    ("KeyD", "D"),
    ("KeyE", "E"),
    ("KeyF", "F"),
    ("KeyG", "G"),
    ("KeyH", "H"),
    ("KeyI", "I"),
    ("KeyJ", "J"),
    ("KeyK", "K"),
    ("KeyL", "L"),
    ("KeyM", "M"),
    ("KeyN", "no"),
    ("KeyO", "O"),
    ("KeyP", "P"),
    ("KeyQ", "Q"),
    ("KeyR", "R"),
    ("KeyS", "S"),
    ("KeyT", "T"),
    ("KeyU", "U"),
    ("KeyV", "V"),
    ("KeyW", "W"),
    ("KeyX", "X"),
    ("KeyY", "yes"),
    ("KeyZ", "Z"),
    ("Space", "space"),
    ("Period", "."),
    ("Slash", "?"),
    ("Minus", "-"),
    ("Equal", "="),
    ("Enter", "enter"),
    ("Backspace", "clear"),
    ("NumpadAdd", "+"),
    ("NumpadSubtract", "-"),
    ("NumpadMultiply", "*"),
    ("NumpadDivide", "/"),
    ("NumpadEnter", "enter"),
    ("Numpad0", "0"),
    ("Numpad1", "1"),
    ("Numpad2", "2"),
    ("Numpad3", "3"),
];

/// The host's side of [`KEYS`], as forge-app asks for it.
static HOST_KEYS: [&str; KEYS.len()] = {
    let mut names = [""; KEYS.len()];
    let mut at = 0;
    while at < names.len() {
        names[at] = KEYS[at].0;
        at += 1;
    }
    names
};

/// The console's key for a name in its matrix.
fn key_bit(name: &str) -> u64 {
    odemu_core::input::key(name).unwrap_or(0)
}

static SETTINGS: [Setting; 1] = [Setting {
    name: "region",
    label: "Region",
    values: Values::Choice(&["NTSC (Odyssey²)", "PAL (Videopac)"]),
    default: 0,
    at_reset: true,
    on_controls: false,
    excludes: "",
}];

/// What forge-app runs.
pub static EMULATOR: Emulator = Emulator {
    name: "odemu",
    version: env!("CARGO_PKG_VERSION"),
    commit: option_env!("EMUFORGE_BUILD_COMMIT"),
    files: &["bin", "rom", "zip"],
    buttons: &BUTTONS,
    own_screen: false,
    settings: &SETTINGS,
    help: "\
Joystick: a gamepad's D-pad or left stick and bottom button, or the arrows and the app's fire key
Keyboard: the console's keys on the same keys (letters, digits, space, Enter, Backspace for clear)
Game select: a number key, or the gamepad's start (1), select (2), left (3), top (4)",
    load: |game, start| Ok(Box::new(Game::load(game, start)?)),
};

struct Game {
    console: O2,
    /// The console's keys that the host's keyboard holds.
    keys: u64,
    /// The game's file, which its id is made from.
    data: Vec<u8>,
    /// RGBA for each colour number.
    colours: [[u8; 4]; 16],
}

impl Game {
    fn load(game: &[u8], start: &Start) -> Result<Self, String> {
        let video = if start.settings()[0] == 1 { Video::Pal } else { Video::Ntsc };
        let settings = Settings { video, ..Settings::default() };
        let console = O2::load(game, &settings).map_err(|e| e.to_string())?;
        let colours = palette::RGB.map(|[r, g, b]| [r, g, b, 0xFF]);
        Ok(Self { console, keys: 0, data: game.to_vec(), colours })
    }

    /// What a player's buttons hold: the stick, and keys.
    fn held(buttons: u32) -> (u8, u64) {
        let stick = STICK
            .iter()
            .enumerate()
            .fold(0, |all, (at, bit)| if buttons & 1 << at != 0 { all | bit } else { all });
        let keys = ["1", "2", "3", "4"].iter().enumerate().fold(0, |all, (at, name)| {
            if buttons & 1 << (5 + at) != 0 { all | key_bit(name) } else { all }
        });
        (stick, keys)
    }
}

impl Console for Game {
    fn data(&self) -> Vec<u8> {
        self.data.clone()
    }

    fn about(&self) -> (&'static str, String) {
        let region = match self.console.settings().video {
            Video::Ntsc => "NTSC",
            Video::Pal => "PAL",
        };
        ("Region", region.into())
    }

    fn keys(&self) -> &'static [&'static str] {
        &HOST_KEYS
    }

    fn set_keys(&mut self, held: u128) {
        self.keys = (0..KEYS.len())
            .filter(|&at| held >> at & 1 != 0)
            .fold(0, |all, at| all | key_bit(KEYS[at].1));
    }

    /// Player 1's stick is stick 0, and stick 1 too while player 2 holds nothing: games read one
    /// or the other for one player (`docs/status.md`).
    fn step(&mut self, input: &[Input; PLAYERS]) -> Result<(), String> {
        let (one, one_keys) = Self::held(input[0].buttons);
        let (two, two_keys) = Self::held(input[1].buttons);
        let second = if two == 0 { one } else { two };
        let held = Held { joysticks: [one, second], keys: self.keys | one_keys | two_keys };
        self.console.run_frame(held);
        Ok(())
    }

    /// The console's reset button.
    fn reset(&mut self) -> bool {
        self.console.reset();
        true
    }

    fn present(&mut self, screen: &mut Screen<'_>) -> Result<(), String> {
        let picture = self.console.picture();
        let into = screen.pixels(WIDTH as u32, HEIGHT as u32);
        for (&colour, out) in picture.iter().zip(into.as_chunks_mut().0) {
            *out = self.colours[usize::from(colour & 0x0F)];
        }
        Ok(())
    }

    fn square(&self) -> f64 {
        // A dot is half a step of X wide, and a line high (guess: about square on a television).
        WIDTH as f64 / HEIGHT as f64
    }

    fn sound(&self) -> &[i16] {
        self.console.sound()
    }

    fn sound_rate(&self) -> f64 {
        self.console.settings().video.line_hz()
    }

    fn frame_rate(&self) -> f64 {
        self.console.frame_rate()
    }

    fn set(&mut self, _setting: usize, _value: i32) {}

    fn save_state(&mut self) -> Vec<u8> {
        self.console.save_state()
    }

    fn load_state(&mut self, state: &[u8]) -> Result<(), String> {
        self.console.load_state(state)
    }

    fn battery(&self) -> Option<&[u8]> {
        None
    }
}

/// The core as a front end takes it: a game is a file that is read whole.
pub static CORE: Core = Core { emulator: &EMULATOR, opens: Opens::Files };

/// What the desktop knows the app by: its id, its icon and its desktop entry (forge-app's
/// `desktop`). A front end can show the icon too.
pub const DESKTOP: forge_app::desktop::App = forge_app::desktop::App {
    id: "odemu",
    icon: Some(include_bytes!("../../../packaging/linux/odemu.png")),
    entry: Some(include_str!("../../../packaging/linux/odemu.desktop")),
};

/// Does all that the desktop app does.
#[cfg(not(target_os = "android"))]
pub fn main() -> std::process::ExitCode {
    forge_app::desktop::set(DESKTOP);
    forge_app::standalone::main(&EMULATOR)
}

/// Where Android starts the app (forge-app's NativeActivity). A front end with several cores in
/// one library has its own, and turns this one off (the `activity` feature).
#[cfg(all(target_os = "android", feature = "activity"))]
#[allow(unsafe_code, reason = "the activity finds the app by this name")]
#[unsafe(no_mangle)]
fn android_main(app: forge_app::standalone::AndroidApp) {
    forge_app::standalone::android_main(&EMULATOR, app);
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_key_is_the_consoles() {
        for (host, name) in super::KEYS {
            assert!(super::key_bit(name) != 0, "{host} -> {name}");
        }
    }
}
