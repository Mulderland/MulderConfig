#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod addon_detector;
mod config;
mod error;
mod mode_detector;
mod save;
mod ui;

use config::loader::ConfigLoader;
use error::{ask_delete_save, fatal};
use mode_detector::{detect_mode, Mode};
use save::loader::SaveLoader;
use save::validator::SaveValidator;

const SAVE_PATH: &str = "MulderConfig.save.json";

fn main() {

    let config = ConfigLoader::load("MulderConfig.json")
        .unwrap_or_else(|e| fatal(&format!("Failed to load config:\n{e}")));

    let save = if std::path::Path::new(SAVE_PATH).exists() {
        let data = SaveLoader::load(SAVE_PATH)
            .unwrap_or_else(|e| fatal(&format!("Failed to load save file:\n{e}")));
        match SaveValidator::validate(&data, &config) {
            Ok(()) => Some(data),
            Err(e) => {
                let msg = format!(
                    "Save file is invalid:\n{e}\n\nDelete the save file and continue?\n(Choosing No will close the application)"
                );
                if ask_delete_save(&msg) {
                    std::fs::remove_file(SAVE_PATH)
                        .unwrap_or_else(|e| fatal(&format!("Failed to delete save file:\n{e}")));
                    None
                } else {
                    std::process::exit(0);
                }
            }
        }
    } else {
        None
    };

    let mode = detect_mode();

    match mode {
        Mode::Config => { ui::run(config, save, SAVE_PATH); }
        Mode::Apply => { println!("Applying conf for Game: {}", config.game.title); }
        Mode::Launch => { println!("Launch Game: {}", config.game.title); }
    }
}
