//! odemu as a dual-export core library: exports both emuforge's native zero-overhead C ABI
//! (`emuforge_*`) and the libretro ABI (`retro_*`) over `odemu::CORE`.

fn identify(path: &std::path::Path) -> Result<forge_c::Identity, String> {
    let bytes = forge_c::forge_app::files::read_game(path, odemu::CORE.emulator.files)?;
    Ok(forge_c::Identity {
        id: forge_c::forge_app::files::game_id(&bytes),
        ..forge_c::Identity::default()
    })
}

const ASSETS: forge_c::Assets = forge_c::Assets {
    system_id: "odyssey2",
    system_name: "Odyssey 2 / Videopac",
    controller_svg: Some(include_str!("../../../assets/controller/odemu-controller.svg")),
    controller_layout: Some(include_str!("../../../assets/controller/odemu-layout.toml")),
    icon_png: Some(include_bytes!("../../../packaging/linux/odemu.png")),
    license: "MPL-2.0",
    repository: "emuforge/odemu",
    identify: Some(identify),
};

forge_libretro::export!(odemu::CORE);
forge_c::export!(odemu::CORE, ASSETS);
