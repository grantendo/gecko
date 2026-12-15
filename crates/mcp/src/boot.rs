use std::path::Path;
use std::sync::{Arc, Mutex};

use backend_wgpu::GxRenderer;
use gecko::HostInput;
use gecko::gamecube::GameCube;
use gecko::wii::Wii;
use image::Dol;

use crate::sink::{Introspection, McpSink};
use crate::state::Backend;

/// Imports a host folder into an in-memory FAT SD card, or returns an empty slot. `GECKO_SDHC=1` makes it a
/// high-capacity card (as `tinyapp --sdhc`), for folders that hold more than a standard card's 1 GiB.
fn open_sd_card(folder: Option<&Path>) -> gecko::sdcard::SdCard {
    let high_capacity = std::env::var_os("GECKO_SDHC").is_some_and(|value| value != "0");
    match folder {
        Some(path) => gecko::sdcard::SdCard::from_folder(path, high_capacity)
            .unwrap_or_else(|err| panic!("failed to create SD card from {}: {err}", path.display())),
        None => gecko::sdcard::SdCard::default(),
    }
}

pub struct BootResult {
    pub backend: Backend,
    pub game_name: String,
    pub game_code: String,
}

fn make_sink(
    gx: Arc<Mutex<GxRenderer>>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    introspect: Arc<Mutex<Introspection>>,
) -> Box<McpSink> {
    Box::new(McpSink {
        gx,
        device,
        queue,
        introspect,
        scratch: Vec::new(),
    })
}

fn finalize_wii(mut emu: Wii, dsp_rom: Option<&[u8]>, coef_rom: Option<&[u8]>, sink: Box<McpSink>) -> Wii {
    if let Some(rom) = dsp_rom {
        emu.dsp.load_irom(rom);
    }
    if let Some(rom) = coef_rom {
        emu.dsp.load_coef(rom);
    }
    emu.render_sink = sink;
    emu.apply_host_input(&HostInput::wii_neutral());
    emu
}

fn finalize_gc(mut emu: GameCube, dsp_rom: Option<&[u8]>, coef_rom: Option<&[u8]>, sink: Box<McpSink>) -> GameCube {
    if let Some(rom) = dsp_rom {
        emu.dsp.load_irom(rom);
    }
    if let Some(rom) = coef_rom {
        emu.dsp.load_coef(rom);
    }
    emu.render_sink = sink;
    emu.apply_host_input(&HostInput::gc_connected());
    emu
}

pub fn boot(
    disc_bytes: Vec<u8>,
    ipl: Option<&[u8]>,
    dsp_rom: Option<&[u8]>,
    coef_rom: Option<&[u8]>,
    gx: Arc<Mutex<GxRenderer>>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    introspect: Arc<Mutex<Introspection>>,
    starlet_lle: Option<&gecko::ConsoleFiles>,
    sd_card_dir: Option<&Path>,
) -> BootResult {
    let dvd = image::load_dvd(disc_bytes);

    let game_name = String::from_utf8_lossy(&dvd.header().game_name)
        .trim_end_matches('\0')
        .to_owned();
    let game_code = String::from_utf8_lossy(&dvd.header().game_code)
        .trim_end_matches('\0')
        .to_owned();

    let sink = make_sink(gx, device, queue, introspect);

    let backend = if dvd.header().is_wii() {
        Backend::Wii(finalize_wii(
            Wii::apploader_hle(dvd)
                .starlet_lle(starlet_lle.cloned())
                .sd_card(open_sd_card(sd_card_dir))
                .build(),
            dsp_rom,
            coef_rom,
            sink,
        ))
    } else {
        let emu = match ipl {
            Some(ipl) => {
                let mut emu = GameCube::with_ipl(ipl, true);
                emu.insert_dvd(dvd);
                emu
            }
            None => GameCube::with_ipl_hle(dvd),
        };
        Backend::Gc(finalize_gc(emu, dsp_rom, coef_rom, sink))
    };

    BootResult {
        backend,
        game_name,
        game_code,
    }
}

/// Boots the Wii System Menu from the NAND through the real boot chain (Starlet LLE).
pub fn boot_system_menu(
    dsp_rom: Option<&[u8]>,
    coef_rom: Option<&[u8]>,
    gx: Arc<Mutex<GxRenderer>>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    introspect: Arc<Mutex<Introspection>>,
    files: &gecko::ConsoleFiles,
    sd_card_dir: Option<&Path>,
) -> BootResult {
    let sink = make_sink(gx, device, queue, introspect);
    let emu = Wii::boot_system_menu(files, open_sd_card(sd_card_dir));
    BootResult {
        backend: Backend::Wii(finalize_wii(emu, dsp_rom, coef_rom, sink)),
        game_name: String::new(),
        game_code: String::new(),
    }
}

pub fn boot_dol(
    dol_bytes: Vec<u8>,
    wii: bool,
    dsp_rom: Option<&[u8]>,
    coef_rom: Option<&[u8]>,
    gx: Arc<Mutex<GxRenderer>>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    introspect: Arc<Mutex<Introspection>>,
    starlet_lle: Option<&gecko::ConsoleFiles>,
    sd_card_dir: Option<&Path>,
    disc_bytes: Option<Vec<u8>>,
) -> BootResult {
    let dol = Dol::parse(dol_bytes);
    let sink = make_sink(gx, device, queue, introspect);

    let backend = if wii {
        let mut emu = Wii::with_image_and_starlet_lle(&dol, starlet_lle, open_sd_card(sd_card_dir));
        // A disc in the drive while the homebrew runs, such as RiftWii's Disc Channel.
        if let Some(bytes) = disc_bytes {
            emu.insert_dvd(image::load_dvd(bytes));
        }
        Backend::Wii(finalize_wii(
            emu,
            dsp_rom,
            coef_rom,
            sink,
        ))
    } else {
        Backend::Gc(finalize_gc(GameCube::with_image(&dol), dsp_rom, coef_rom, sink))
    };

    BootResult {
        backend,
        game_name: String::new(),
        game_code: String::new(),
    }
}
