//! odemu's standalone mode. The app is forge's: this says what the Odyssey² is, and joins its core
//! to it.
//!
//! It is a library so that Android, and a front end with several cores in it, can load it: the
//! desktop's `main` (`main.rs`) and Android's `android_main` both start forge-app with
//! [`EMULATOR`], and a front end takes the core as [`CORE`].
#![deny(unsafe_code)]

use std::path::Path;

use forge_app::files;
use forge_app::screen::Screen;
use forge_app::standalone::{
    Button, Console, Core, Emulator, Input, Opens, PLAYERS, Setting, Start, Values,
};
use odemu_core::input::stick;
use odemu_core::{
    Cartridge, Console as O2, HEIGHT, Input as Held, Settings, Video, WIDTH, palette,
};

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
    values: Values::Choice(&["Auto", "NTSC (Odyssey 2)", "PAL (Videopac)"]),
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
    load: |game, start| Ok(Box::new(Game::load(game, start, None)?)),
};

/// Best-effort TV standard from parenthesized or bracketed region tags in a file's name
/// (No-Intro, GoodTools, TOSEC). Returns `None` when no region tag is recognized.
///
/// Multi-region tags that include an NTSC market such as `(USA, Europe)` or `(UE)` pick NTSC, as
/// those cartridges were authored for 60 Hz; Brazil's Philips Odyssey used 60 Hz PAL-M (8244).
fn region_from_name(name: &str) -> Option<Video> {
    let mut saw_ntsc = false;
    let mut saw_pal = false;
    let mut rest = name;
    while let Some(open_at) = rest.find(['(', '[']) {
        let close = if rest.as_bytes()[open_at] == b'(' { ')' } else { ']' };
        let after = &rest[open_at + 1..];
        let Some(close_at) = after.find(close) else {
            break;
        };
        let group = &after[..close_at];
        for raw in group.split([',', ';', '+', '/']) {
            let token = raw.trim().to_ascii_lowercase();
            match token.as_str() {
                "usa" | "us" | "u" | "ue" | "us-eu" | "eu-us" | "canada" | "ca" | "brazil"
                | "br" | "japan" | "jp" | "j" | "ntsc" | "world" | "w" | "odyssey 2"
                | "odyssey2" => saw_ntsc = true,
                "europe" | "eur" | "eu" | "e" | "france" | "fr" | "f" | "germany" | "de" | "g"
                | "uk" | "united kingdom" | "netherlands" | "nl" | "italy" | "it" | "spain"
                | "es" | "sweden" | "se" | "australia" | "au" | "pal" | "videopac" | "g7000"
                | "g7400" => saw_pal = true,
                _ => {}
            }
        }
        rest = &after[close_at + 1..];
    }
    if saw_ntsc {
        Some(Video::Ntsc)
    } else if saw_pal {
        Some(Video::Pal)
    } else {
        None
    }
}

struct Game {
    console: O2,
    /// The console's keys that the host's keyboard holds.
    keys: u64,
    /// The game's file, which its id is made from.
    data: Vec<u8>,
    /// RGBA for each colour number.
    colours: [[u8; 4]; 16],
    /// The last frame's sound as interleaved stereo (left and right in turn), as forge-app asks.
    sound: Vec<i16>,
}

impl Game {
    /// Opens a game by its path so "Auto" can inspect filename region tags (the cartridges carry
    /// no header).
    fn open(path: &Path, start: &Start) -> Result<Box<dyn Console>, String> {
        let game = files::read_game(path, &["bin", "rom"])?;
        let name = path.file_name().and_then(|n| n.to_str());
        Ok(Box::new(Self::load(&game, start, name)?))
    }

    fn load(game: &[u8], start: &Start, name: Option<&str>) -> Result<Self, String> {
        let cartridge = Cartridge::load(game).map_err(|e| e.to_string())?;
        let video = match start.settings()[0] {
            1 => Video::Ntsc,
            2 => Video::Pal,
            _ => name
                .and_then(region_from_name)
                .unwrap_or_else(|| if cartridge.is_xrom() { Video::Pal } else { Video::Ntsc }),
        };
        let settings = Settings { video, ..Settings::default() };
        let console = O2::with_bios(cartridge, Box::new(*odemu_core::BIOS), &settings);
        let colours = palette::RGB.map(|[r, g, b]| [r, g, b, 0xFF]);
        Ok(Self { console, keys: 0, data: game.to_vec(), colours, sound: Vec::new() })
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
        self.sound.clear();
        self.sound.extend(self.console.sound().iter().flat_map(|&sample| [sample; 2]));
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
        &self.sound
    }

    fn sound_rate(&self) -> f64 {
        self.console.settings().video.sound_hz()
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

/// The core as a front end takes it: a game is opened by its path so "Auto" can read filename
/// region tags.
pub static CORE: Core = Core { emulator: &EMULATOR, opens: Opens::Paths(Game::open) };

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
    forge_app::standalone::main_with_paths(&EMULATOR, Game::open)
}

/// Where Android starts the app (forge-app's NativeActivity). A front end with several cores in
/// one library has its own, and turns this one off (the `activity` feature).
#[cfg(all(target_os = "android", feature = "activity"))]
#[allow(unsafe_code, reason = "the activity finds the app by this name")]
#[unsafe(no_mangle)]
fn android_main(app: forge_app::standalone::AndroidApp) {
    forge_app::standalone::android_main_with_paths(&EMULATOR, Game::open, app);
}

#[cfg(test)]
mod tests {
    use forge_app::standalone::Start;
    use odemu_core::Video;

    use super::{Game, region_from_name};

    #[test]
    fn every_key_is_the_consoles() {
        for (host, name) in super::KEYS {
            assert!(super::key_bit(name) != 0, "{host} -> {name}");
        }
    }

    #[test]
    fn region_tags_detect_pal_and_ntsc() {
        for pal in [
            "Frogger (Europe).zip",
            "4 in 1 Row (Europe).zip",
            "4 en 1 Ligne (France).zip",
            "Quiz (Germany).bin",
            "Popeye (Europe) (Alt).zip",
            "Tutankham (Europe) (Proto).zip",
            "Game (E).rom",
            "Game [PAL].bin",
            "Game (Videopac).bin",
        ] {
            assert_eq!(region_from_name(pal), Some(Video::Pal), "{pal}");
        }
        for ntsc in [
            "Blockout + Breakdown (USA, Europe).zip",
            "K.C. Munchkin (USA).zip",
            "Super Cobra (Brazil) (En).zip",
            "Hockey (Canada).zip",
            "Game (U).bin",
            "Game (UE).bin",
            "Game [NTSC].bin",
        ] {
            assert_eq!(region_from_name(ntsc), Some(Video::Ntsc), "{ntsc}");
        }
        for unknown in ["game.bin", "game (En).bin", "game (Proto).zip", "game (Alt).rom"] {
            assert_eq!(region_from_name(unknown), None, "{unknown}");
        }
    }

    #[test]
    fn auto_region_falls_back_to_xrom_and_respects_manual_override() {
        let standard = vec![0u8; 2048];
        let mut xrom = vec![0u8; 4096];
        xrom[0x402] = 0x04;
        xrom[0x403] = 0x09;

        let auto = Start::for_tests(&[0]);
        let ntsc = Start::for_tests(&[1]);
        let pal = Start::for_tests(&[2]);

        assert_eq!(
            Game::load(&standard, &auto, Some("Frogger (Europe).zip"))
                .unwrap()
                .console
                .settings()
                .video,
            Video::Pal
        );
        assert_eq!(
            Game::load(&standard, &auto, Some("Blockout + Breakdown (USA, Europe).zip"))
                .unwrap()
                .console
                .settings()
                .video,
            Video::Ntsc
        );
        assert_eq!(
            Game::load(&xrom, &auto, Some("untagged.bin")).unwrap().console.settings().video,
            Video::Pal
        );
        assert_eq!(
            Game::load(&standard, &auto, Some("untagged.bin")).unwrap().console.settings().video,
            Video::Ntsc
        );
        // Explicit user overrides win over tags and hardware hints.
        assert_eq!(
            Game::load(&standard, &ntsc, Some("Frogger (Europe).zip"))
                .unwrap()
                .console
                .settings()
                .video,
            Video::Ntsc
        );
        assert_eq!(
            Game::load(&standard, &pal, Some("K.C. Munchkin (USA).zip"))
                .unwrap()
                .console
                .settings()
                .video,
            Video::Pal
        );
    }

    #[test]
    fn sound_is_interleaved_stereo_matching_sound_and_frame_rates() {
        use forge_app::standalone::{Console as _, Input, PLAYERS};

        let rom = [0x04, 0x00].repeat(1024);
        for setting in [1, 2] {
            let mut game = Game::load(&rom, &Start::for_tests(&[setting]), None).unwrap();
            let idle = [Input::default(); PLAYERS];
            game.step(&idle).unwrap();
            game.step(&idle).unwrap();
            let stereo = game.sound();
            assert_eq!(stereo.len(), 2 * game.console.sound().len());
            for pair in stereo.as_chunks::<2>().0 {
                assert_eq!(pair[0], pair[1]);
            }
            let expected_frames = (game.sound_rate() / game.frame_rate()).round() as i64;
            let got_frames = (stereo.len() / 2) as i64;
            assert!(
                (got_frames - expected_frames).abs() <= 1,
                "setting {setting}: got {got_frames} stereo frames, expected ~{expected_frames}"
            );
        }
    }
}
