//! The odemu compatibility lab: forge's lab of stepped consoles, with what it needs to know of the
//! Magnavox Odyssey² and Philips Videopac G7000. See `README.md`.
#![forbid(unsafe_code)]

use std::path::Path;
use std::process::ExitCode;

use forge_app::files;
use forge_sweep::serde_json::json;
use forge_sweep::{Buttons, Lab, Machine, NotStarted, Notes, Picture};
use odemu_core::input::{key, stick};
use odemu_core::{Cartridge, Console as O2, HEIGHT, Input, Settings, Video, WIDTH};

/// The ends of the names of games' files.
const GAMES: &[&str] = &["bin", "rom"];

static LAB: Lab = Lab {
    emulator: "odemu",
    system: "odyssey2",
    commit: env!("LAB_COMMIT"),
    games: include_str!("../games.tsv"),
    kinds: GAMES,
    identify,
    start,
};

/// Best-effort TV standard from parenthesized or bracketed region tags in a file's name, matching
/// the standalone app's `Auto` setting.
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
        for raw in after[..close_at].split([',', ';', '+', '/']) {
            match raw.trim().to_ascii_lowercase().as_str() {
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

fn identify(path: &Path) -> Result<String, String> {
    Ok(odemu_core::lab::identify(&files::read_game(path, GAMES)?))
}

fn start(path: &Path) -> Result<Box<dyn Machine>, NotStarted> {
    let game = files::read_game(path, GAMES).map_err(|_| NotStarted::File)?;
    let cartridge = Cartridge::load(&game).map_err(|e| NotStarted::Game(e.to_string()))?;
    let name = path.file_name().and_then(|n| n.to_str());
    let video = name
        .and_then(region_from_name)
        .unwrap_or_else(|| if cartridge.is_xrom() { Video::Pal } else { Video::Ntsc });
    let settings = Settings { video, ..Settings::default() };
    let console = O2::with_bios(cartridge, Box::new(*odemu_core::BIOS), &settings);
    Ok(Box::new(Console { console }))
}

struct Console {
    console: O2,
}

/// Maps the lab's buttons onto the Odyssey²'s controls: Start presses key `1` (which starts
/// almost every cartridge from `SELECT GAME`), Yes presses joystick Fire, No presses `Enter`
/// (which starts games with a `PRESS ENTER` screen), and directions drive both sticks (matching
/// the standalone app when player 2 holds nothing).
fn held(buttons: Buttons) -> Input {
    let Buttons { start, yes, no, right, left, up, down } = buttons;
    let pad = [
        (up, stick::UP),
        (down, stick::DOWN),
        (left, stick::LEFT),
        (right, stick::RIGHT),
        (yes, stick::FIRE),
    ]
    .into_iter()
    .fold(0u8, |all, (on, bit)| if on { all | bit } else { all });
    let mut keys = 0u64;
    if start {
        keys |= key("1").unwrap_or(0);
    }
    if no {
        keys |= key("enter").unwrap_or(0);
    }
    Input { joysticks: [pad, pad], keys }
}

impl Machine for Console {
    fn rate(&self) -> f64 {
        self.console.frame_rate()
    }

    fn run_frame(&mut self, buttons: Buttons) -> Result<(), String> {
        self.console.run_frame(held(buttons));
        Ok(())
    }

    fn picture(&self) -> Picture {
        Picture { width: WIDTH, height: HEIGHT, rgb: self.console.picture_rgb() }
    }

    fn save_state(&mut self) -> Vec<u8> {
        self.console.save_state()
    }

    fn load_state(&mut self, state: &[u8]) -> Result<(), String> {
        self.console.load_state(state)
    }

    fn notes(&self) -> Option<Notes> {
        let cartridge = self.console.cartridge();
        let what = json!({
            "video": format!("{:?}", self.console.settings().video),
            "xrom": cartridge.is_xrom(),
        });
        Some(Notes { look: false, what })
    }
}

fn main() -> ExitCode {
    forge_sweep::main(&LAB)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_of_games_is_as_it_should_be() {
        forge_sweep::games::check(LAB.games).unwrap();
    }

    #[test]
    fn each_button_is_its_own() {
        let press = |change: fn(&mut Buttons)| {
            let mut buttons = Buttons::default();
            change(&mut buttons);
            held(buttons)
        };
        let all = [
            press(|b| b.start = true),
            press(|b| b.yes = true),
            press(|b| b.no = true),
            press(|b| b.right = true),
            press(|b| b.left = true),
            press(|b| b.up = true),
            press(|b| b.down = true),
        ];
        let mut seen_sticks = 0u8;
        let mut seen_keys = 0u64;
        for input in all {
            assert_eq!(input.joysticks[0].count_ones() + input.keys.count_ones(), 1);
            assert_eq!(seen_sticks & input.joysticks[0], 0);
            assert_eq!(seen_keys & input.keys, 0);
            seen_sticks |= input.joysticks[0];
            seen_keys |= input.keys;
        }
        assert_eq!(seen_sticks.count_ones() + seen_keys.count_ones(), 7);
        assert_eq!(held(Buttons::default()), Input::default());
    }

    fn folder(test: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("odemu-lab-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// A minimal 2 KB cartridge: `JMP $400` in a loop.
    fn minimal_rom() -> Vec<u8> {
        [0x04, 0x00].repeat(1024)
    }

    #[test]
    fn a_game_is_known_by_its_data_and_auto_selects_region() {
        let folder = folder("known");
        let ntsc = folder.join("Test (USA, Europe).bin");
        let pal = folder.join("Test (Europe).bin");
        let rom = minimal_rom();
        std::fs::write(&ntsc, &rom).unwrap();
        std::fs::write(&pal, &rom).unwrap();
        assert_eq!(identify(&ntsc), Ok(odemu_core::lab::identify(&rom)));
        assert_eq!(identify(&ntsc), identify(&pal));
        let c_ntsc = start(&ntsc).unwrap_or_else(|_| panic!("ntsc failed"));
        let c_pal = start(&pal).unwrap_or_else(|_| panic!("pal failed"));
        assert!((59.0..61.0).contains(&c_ntsc.rate()));
        assert!((49.0..51.0).contains(&c_pal.rate()));
        assert!(start(&folder.join("none.bin")).is_err());
        let bad = folder.join("empty.bin");
        std::fs::write(&bad, []).unwrap();
        assert!(matches!(start(&bad), Err(NotStarted::Game(_))));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_game_runs_and_goes_on_the_same_from_its_state() {
        let folder = folder("runs");
        let game = folder.join("made.bin");
        std::fs::write(&game, minimal_rom()).unwrap();
        let mut console = start(&game).unwrap_or_else(|_| panic!("it does not start"));
        console.run_frame(Buttons { start: true, ..Buttons::default() }).unwrap();
        let picture = console.picture();
        assert_eq!(picture.rgb.len(), picture.width * picture.height * 3);
        let state = console.save_state();
        console.run_frame(Buttons::default()).unwrap();
        let after = console.save_state();
        assert!(after != state);
        console.load_state(&state).unwrap();
        assert!(console.save_state() == state);
        console.run_frame(Buttons::default()).unwrap();
        assert!(console.save_state() == after);
        assert!(console.load_state(&state[..4]).is_err());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_game_of_our_own_does_the_same_each_time_and_from_its_state() {
        let folder = folder("steady");
        let game = folder.join("made.bin");
        std::fs::write(&game, minimal_rom()).unwrap();
        let start = || start(&game).map_err(|why| format!("{why:?}"));
        let found = forge_sweep::steady(&start, 4).unwrap();
        assert!(found.is_steady(), "{found}");
        let _ = std::fs::remove_dir_all(folder);
    }
}
