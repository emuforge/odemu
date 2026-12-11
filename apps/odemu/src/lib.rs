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
#[cfg(feature = "overscan")]
use forge_extra_overscan::{OverscanPreset, STANDARD_CHOICES, crop_rgba};
#[cfg(feature = "phosphor")]
use forge_extra_phosphor::{PhosphorFilter, PhosphorMode};
#[cfg(feature = "keypad")]
use forge_keypad::{
    KEY_CLEAR, KEY_ENTER, KEY_RESET, KEY_SPACE, KeypadConfig, KeypadOverlay, ODYSSEY2_KEYBOARD,
    OPACITY_CHOICES, Opacity,
};
use odemu_core::input::stick;
use odemu_core::{
    Cartridge, Console as O2, HEIGHT, Input as Held, Settings, Video, WIDTH, palette,
};

const fn button(name: &'static str, pad: &'static str) -> Button {
    Button { name, pad }
}

const fn setting(
    name: &'static str,
    label: &'static str,
    values: Values,
    default: i32,
    at_reset: bool,
) -> Setting {
    Setting {
        name,
        label,
        values,
        default,
        at_reset,
        on_controls: false,
        excludes: "",
        per_game: false,
    }
}

/// The joystick and its button, the keys that games ask for most on a gamepad (1 to 4 for game
/// select), and `keyboard` (`l2`) to hold open the on-screen virtual membrane keyboard.
static BUTTONS: [Button; 10] = [
    button("up", "up"),
    button("down", "down"),
    button("left", "left"),
    button("right", "right"),
    button("fire", "south"),
    button("1", "start"),
    button("2", "select"),
    button("3", "west"),
    button("4", "north"),
    button("keyboard", "l2"),
];

/// The joystick's bits for the first five buttons.
const STICK: [u8; 5] = [stick::UP, stick::DOWN, stick::LEFT, stick::RIGHT, stick::FIRE];

#[cfg(feature = "keypad")]
const KEYPAD_TRIGGER_BIT: u32 = 9;
#[cfg(feature = "keypad")]
const KEYPAD_CONFIRM_BIT: u32 = 4;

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

/// Maps a [`ODYSSEY2_KEYBOARD`] cell code to its `odemu_core::Input::keys` bitmask.
#[cfg(feature = "keypad")]
fn odyssey_overlay_key_bit(code: u16) -> u64 {
    match code {
        KEY_CLEAR => key_bit("clear"),
        KEY_ENTER => key_bit("enter"),
        KEY_SPACE => key_bit("space"),
        c if c == u16::from(b'Y') => key_bit("yes"),
        c if c == u16::from(b'N') => key_bit("no"),
        c if (u16::from(b'0')..=u16::from(b'9')).contains(&c)
            || (u16::from(b'A')..=u16::from(b'Z')).contains(&c) =>
        {
            let buf = [c as u8];
            std::str::from_utf8(&buf).ok().map_or(0, key_bit)
        }
        _ => 0,
    }
}

static SETTINGS: &[Setting] = &[
    setting(
        "region",
        "Region",
        Values::Choice(&["Auto", "NTSC (Odyssey 2)", "PAL (Videopac)"]),
        0,
        true,
    ),
    setting("swap_controllers", "Swap Controllers (P1 <-> P2)", Values::Toggle, 0, false),
    #[cfg(feature = "phosphor")]
    setting(
        "frame_mix",
        "Frame Mix (Flicker Reduction)",
        Values::Choice(PhosphorMode::CHOICES),
        0,
        false,
    ),
    #[cfg(feature = "overscan")]
    setting("overscan", "Overscan Crop", Values::Choice(STANDARD_CHOICES), 0, false),
    #[cfg(feature = "keypad")]
    setting("keypad_opacity", "Keyboard Opacity", Values::Choice(&OPACITY_CHOICES), 1, false),
];

/// Looks up the initial value of a named setting from `Start`, falling back to its default.
fn setting_value(start: &Start, name: &str) -> i32 {
    SETTINGS
        .iter()
        .position(|s| s.name == name)
        .and_then(|idx| start.settings().get(idx).copied())
        .unwrap_or_else(|| SETTINGS.iter().find(|s| s.name == name).map_or(0, |s| s.default))
}

/// What forge-app runs.
pub static EMULATOR: Emulator = Emulator {
    name: "odemu",
    version: env!("CARGO_PKG_VERSION"),
    commit: option_env!("EMUFORGE_BUILD_COMMIT"),
    files: &["bin", "rom"],
    buttons: &BUTTONS,
    own_screen: false,
    settings: SETTINGS,
    help: "\
Joystick: a gamepad's D-pad or left stick and bottom button, or the arrows and the app's fire key
Keyboard: the console's keys on the same keys (letters, digits, space, Enter, Backspace for clear)
On-screen keyboard: hold L2 (left trigger), move with D-pad/left stick, press south (Fire)
Game select: a number key, or the gamepad's start (1), select (2), left (3), top (4)",
    load: |game, start| Ok(Box::new(Game::load(game, start, start.game_name())?)),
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
    /// Live controller swap (`true` routes P1 to stick 1 and P2 to stick 0).
    swap_controllers: bool,
    /// The game's file, which its id is made from.
    data: Vec<u8>,
    /// RGBA for each colour number.
    colours: [[u8; 4]; 16],
    /// The last frame's sound as interleaved stereo (left and right in turn), as forge-app asks.
    sound: Vec<i16>,
    #[cfg(feature = "phosphor")]
    frame_mix_mode: PhosphorMode,
    #[cfg(feature = "phosphor")]
    phosphor: PhosphorFilter,
    #[cfg(feature = "overscan")]
    overscan: OverscanPreset,
    #[cfg(feature = "overscan")]
    crop_rgba: Vec<u8>,
    #[cfg(feature = "keypad")]
    keypad_ui: KeypadOverlay,
    #[cfg(feature = "keypad")]
    keypad_opacity: Opacity,
    #[cfg(feature = "keypad")]
    prev_reset_key: bool,
    #[cfg(any(feature = "phosphor", feature = "overscan", feature = "keypad"))]
    frame_rgba: Vec<u8>,
}

impl Game {
    fn load(game: &[u8], start: &Start, name: Option<&str>) -> Result<Self, String> {
        let cartridge = Cartridge::load(game).map_err(|e| e.to_string())?;
        let video = match setting_value(start, "region") {
            1 => Video::Ntsc,
            2 => Video::Pal,
            _ => name
                .and_then(region_from_name)
                .unwrap_or_else(|| if cartridge.is_xrom() { Video::Pal } else { Video::Ntsc }),
        };
        let settings = Settings { video, ..Settings::default() };
        let console = O2::with_bios(cartridge, Box::new(*odemu_core::BIOS), &settings);
        let colours = palette::RGB.map(|[r, g, b]| [r, g, b, 0xFF]);
        Ok(Self {
            console,
            keys: 0,
            swap_controllers: setting_value(start, "swap_controllers") != 0,
            data: game.to_vec(),
            colours,
            sound: Vec::new(),
            #[cfg(feature = "phosphor")]
            frame_mix_mode: PhosphorMode::from_index(setting_value(start, "frame_mix") as usize),
            #[cfg(feature = "phosphor")]
            phosphor: PhosphorFilter::new(),
            #[cfg(feature = "overscan")]
            overscan: OverscanPreset::from_standard_index(setting_value(start, "overscan") as usize),
            #[cfg(feature = "overscan")]
            crop_rgba: Vec::new(),
            #[cfg(feature = "keypad")]
            keypad_ui: KeypadOverlay::new(KeypadConfig::with_buttons(
                KEYPAD_TRIGGER_BIT,
                KEYPAD_CONFIRM_BIT,
            )),
            #[cfg(feature = "keypad")]
            keypad_opacity: Opacity::from_index(setting_value(start, "keypad_opacity") as usize),
            #[cfg(feature = "keypad")]
            prev_reset_key: false,
            #[cfg(any(feature = "phosphor", feature = "overscan", feature = "keypad"))]
            frame_rgba: Vec::new(),
        })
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

    fn has_post_processing(&self) -> bool {
        #[cfg(feature = "phosphor")]
        if !self.frame_mix_mode.is_off() {
            return true;
        }
        #[cfg(feature = "overscan")]
        if !self.overscan.is_off() {
            return true;
        }
        #[cfg(feature = "keypad")]
        if self.keypad_ui.is_active() {
            return true;
        }
        false
    }

    fn reset_filters(&mut self) {
        #[cfg(feature = "phosphor")]
        self.phosphor.reset();
        #[cfg(feature = "keypad")]
        {
            self.keypad_ui.reset();
            self.prev_reset_key = false;
        }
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

    /// Player 1's stick is stick 0, and stick 1 too while player 2 holds nothing (when not
    /// swapped): games read one or the other for one player (`docs/status.md`). When
    /// `swap_controllers` is enabled, Player 1 drives stick 1 and Player 2 drives stick 0.
    fn step(&mut self, input: &[Input; PLAYERS]) -> Result<(), String> {
        #[cfg(feature = "keypad")]
        let (p1_captured, overlay_keys) = {
            let (active, code) = self.keypad_ui.update(
                input[0].buttons,
                input[0].axes[0],
                input[0].axes[1],
                &ODYSSEY2_KEYBOARD,
            );
            let reset_now = code == Some(KEY_RESET);
            if reset_now && !self.prev_reset_key {
                self.console.reset();
            }
            self.prev_reset_key = reset_now;
            let keys = match code {
                Some(c) if c != KEY_RESET => odyssey_overlay_key_bit(c),
                _ => 0,
            };
            (active, keys)
        };
        #[cfg(not(feature = "keypad"))]
        let (p1_captured, overlay_keys) = (false, 0u64);

        let (one, one_keys) = if p1_captured { (0, 0) } else { Self::held(input[0].buttons) };
        let (two, two_keys) = Self::held(input[1].buttons);
        let joysticks = if self.swap_controllers {
            [two, one]
        } else {
            let second = if two == 0 { one } else { two };
            [one, second]
        };
        let held = Held { joysticks, keys: self.keys | one_keys | two_keys | overlay_keys };
        self.console.run_frame(held);
        self.sound.clear();
        self.sound.extend(self.console.sound().iter().flat_map(|&sample| [sample; 2]));
        Ok(())
    }

    /// The console's reset button.
    fn reset(&mut self) -> bool {
        self.console.reset();
        self.reset_filters();
        true
    }

    fn present(&mut self, screen: &mut Screen<'_>) -> Result<(), String> {
        let picture = self.console.picture();
        if !self.has_post_processing() {
            // Strict zero-cost fast path: write each pixel directly into screen memory.
            let into = screen.pixels(WIDTH as u32, HEIGHT as u32);
            for (&colour, out) in picture.iter().zip(into.as_chunks_mut::<4>().0) {
                *out = self.colours[usize::from(colour & 0x0F)];
            }
            return Ok(());
        }

        #[cfg(any(feature = "phosphor", feature = "overscan", feature = "keypad"))]
        {
            let needed = WIDTH * HEIGHT * 4;
            if self.frame_rgba.len() != needed {
                self.frame_rgba.resize(needed, 0);
            }
            for (&colour, out) in picture.iter().zip(self.frame_rgba.as_chunks_mut::<4>().0) {
                *out = self.colours[usize::from(colour & 0x0F)];
            }

            #[cfg(feature = "phosphor")]
            if !self.frame_mix_mode.is_off() {
                self.phosphor.apply_mode_rgba(&mut self.frame_rgba, self.frame_mix_mode);
            }

            #[cfg(feature = "overscan")]
            let (out_w, out_h, use_crop) = {
                let crop = self.overscan.crop_for_dimensions(WIDTH, HEIGHT);
                if crop.is_empty() {
                    (WIDTH, HEIGHT, false)
                } else {
                    let (cw, ch) =
                        crop_rgba(&self.frame_rgba, WIDTH, HEIGHT, crop, &mut self.crop_rgba);
                    (cw, ch, true)
                }
            };
            #[cfg(not(feature = "overscan"))]
            let (out_w, out_h, use_crop) = (WIDTH, HEIGHT, false);

            #[cfg(feature = "overscan")]
            let target_buf: &mut [u8] =
                if use_crop { &mut self.crop_rgba } else { &mut self.frame_rgba };
            #[cfg(not(feature = "overscan"))]
            let target_buf: &mut [u8] = {
                let _ = use_crop;
                &mut self.frame_rgba
            };

            #[cfg(feature = "keypad")]
            if self.keypad_ui.is_active() {
                self.keypad_ui.draw_rgba_with_title(
                    target_buf,
                    out_w,
                    out_h,
                    &ODYSSEY2_KEYBOARD,
                    "O2 KEYBOARD",
                    true,
                    self.keypad_opacity,
                );
            }

            let into = screen.pixels(out_w as u32, out_h as u32);
            into.copy_from_slice(target_buf);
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

    fn set(&mut self, setting: usize, value: i32) {
        let Some(def) = SETTINGS.get(setting) else {
            return;
        };
        match def.name {
            "swap_controllers" => self.swap_controllers = value != 0,
            #[cfg(feature = "phosphor")]
            "frame_mix" => {
                self.frame_mix_mode = PhosphorMode::from_index(value as usize);
                if self.frame_mix_mode.is_off() {
                    self.phosphor.reset();
                }
            }
            #[cfg(feature = "overscan")]
            "overscan" => {
                self.overscan = OverscanPreset::from_standard_index(value as usize);
            }
            #[cfg(feature = "keypad")]
            "keypad_opacity" => {
                self.keypad_opacity = Opacity::from_index(value as usize);
            }
            _ => {}
        }
    }

    fn save_state(&mut self) -> Vec<u8> {
        self.console.save_state()
    }

    fn load_state(&mut self, state: &[u8]) -> Result<(), String> {
        self.console.load_state(state)?;
        self.reset_filters();
        Ok(())
    }

    fn battery(&self) -> Option<&[u8]> {
        None
    }

    fn system_ram(&mut self) -> Option<&mut [u8]> {
        Some(&mut self.console.bus.ram)
    }
}

/// The core as a front end takes it.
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
    use forge_app::screen::Screen;
    use forge_app::standalone::{Console as _, Input, PLAYERS, Start};
    use odemu_core::Video;
    use odemu_core::input::stick;

    use super::{Game, HEIGHT, SETTINGS, WIDTH, region_from_name};

    fn default_settings_vec() -> Vec<i32> {
        SETTINGS.iter().map(|s| s.default).collect()
    }

    fn setting_index(name: &str) -> usize {
        SETTINGS.iter().position(|s| s.name == name).expect("setting exists")
    }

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

    #[test]
    fn default_extras_are_off_and_zero_cost() {
        for name in ["swap_controllers", "frame_mix", "overscan"] {
            if let Some(s) = SETTINGS.iter().find(|s| s.name == name) {
                assert_eq!(s.default, 0, "{name} must default to 0 (Off)");
            }
        }

        let rom = [0x04, 0x00].repeat(1024);
        let defs = default_settings_vec();
        let mut game = Game::load(&rom, &Start::for_tests(&defs), None).unwrap();
        assert!(!game.has_post_processing());
        assert_eq!(game.system_ram().unwrap().len(), 128);

        let idle = [Input::default(); PLAYERS];
        game.step(&idle).unwrap();
        let (mut memory, mut scratch) = (Vec::new(), Vec::new());
        let mut screen = Screen::in_memory(&mut memory, &mut scratch);
        game.present(&mut screen).unwrap();
        assert_eq!(screen.pixels_put(), Some((WIDTH as u32, HEIGHT as u32)));

        #[cfg(any(feature = "phosphor", feature = "overscan", feature = "keypad"))]
        assert_eq!(game.frame_rgba.capacity(), 0);
        #[cfg(feature = "phosphor")]
        assert!(!game.phosphor.has_history());
    }

    #[test]
    fn swap_controllers_routes_p1_and_p2_live() {
        let rom = [0x04, 0x00].repeat(1024);
        let defs = default_settings_vec();
        let mut game = Game::load(&rom, &Start::for_tests(&defs), None).unwrap();

        let mut input = [Input::default(); PLAYERS];
        input[0].buttons = 1 << 0; // P1 Up
        input[1].buttons = 1 << 1; // P2 Down

        game.step(&input).unwrap();
        assert_eq!(game.console.bus.input.joysticks, [stick::UP, stick::DOWN]);

        game.set(setting_index("swap_controllers"), 1);
        game.step(&input).unwrap();
        assert_eq!(game.console.bus.input.joysticks, [stick::DOWN, stick::UP]);

        // Single-player with swap on drives stick 1 cleanly without bleeding into stick 0.
        input[1].buttons = 0;
        game.step(&input).unwrap();
        assert_eq!(game.console.bus.input.joysticks, [0, stick::UP]);
    }

    #[cfg(feature = "keypad")]
    #[test]
    fn odyssey2_virtual_keyboard_maps_every_cell_and_draws_when_held() {
        use forge_keypad::{KEY_RESET, ODYSSEY2_KEYBOARD};

        for cell in ODYSSEY2_KEYBOARD.cells {
            if cell.code == KEY_RESET {
                continue;
            }
            assert_ne!(
                super::odyssey_overlay_key_bit(cell.code),
                0,
                "unmapped Odyssey 2 key cell {}",
                cell.label
            );
        }

        let rom = [0x04, 0x00].repeat(1024);
        let defs = default_settings_vec();
        let mut game = Game::load(&rom, &Start::for_tests(&defs), None).unwrap();

        let l2 = 1u32 << super::KEYPAD_TRIGGER_BIT;
        let south = 1u32 << super::KEYPAD_CONFIRM_BIT;
        let mut input = [Input::default(); PLAYERS];
        // Hold L2 + Fire: opens virtual keyboard at cell (0, 0) = '1' without firing joystick.
        input[0].buttons = l2 | south;
        game.step(&input).unwrap();
        assert!(game.keypad_ui.is_active());
        assert_eq!(game.console.bus.input.joysticks, [0, 0]);
        assert_eq!(game.console.bus.input.keys, super::key_bit("1"));

        let (mut memory, mut scratch) = (Vec::new(), Vec::new());
        let mut screen = Screen::in_memory(&mut memory, &mut scratch);
        game.present(&mut screen).unwrap();
        assert!(memory.iter().any(|&b| b != 0));
    }
}
