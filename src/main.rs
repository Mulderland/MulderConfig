#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod addon_detector;
mod apply;
mod config;
mod context;
mod mode_detector;
mod save;
mod ui;

use addon_detector::{parse_addon_arg, resolve_addon};
use config::loader::ConfigLoader;
use context::AppContext;
use ui::error::{ask_delete_save, fatal};
use mode_detector::{detect_mode, Mode};
use save::loader::SaveLoader;
use save::validator::SaveValidator;

const SAVE_PATH: &str = "MulderConfig.save.json";

fn main() {

    let config = ConfigLoader::load("MulderConfig.json")
        .unwrap_or_else(|e| fatal(&format!("Failed to load config:\n{e}")));

    let save_data = if std::path::Path::new(SAVE_PATH).exists() {
        let data = SaveLoader::load(SAVE_PATH)
            .unwrap_or_else(|e| fatal(&format!("Failed to load save file:\n{e}")));
        match SaveValidator::validate(&data, &config) {
            Ok(()) => data,
            Err(e) => {
                let msg = format!(
                    "Save file is invalid:\n{e}\n\nDelete the save file and continue?\n(Choosing No will close the application)"
                );
                if ask_delete_save(&msg) {
                    std::fs::remove_file(SAVE_PATH)
                        .unwrap_or_else(|e| fatal(&format!("Failed to delete save file:\n{e}")));
                    Default::default()
                } else {
                    std::process::exit(0);
                }
            }
        }
    } else {
        Default::default()
    };

    let args: Vec<String> = std::env::args().collect();
    let active_title = match parse_addon_arg(&args) {
        None => config.game.title.clone(),
        Some(steam_id) => {
            match resolve_addon(config.addons.as_deref().unwrap_or(&[]), steam_id) {
                Ok(title) => title,
                Err(msg) => {
                    ui::error::warn(&msg);
                    config.game.title.clone()
                }
            }
        }
    };

    let ctx = AppContext::new(config, save_data, SAVE_PATH.to_string(), active_title);

    let mode = detect_mode(&ctx.config.game.original_exe);

    match mode {
        Mode::Config => { ui::run(ctx); }
        Mode::Apply => {
            let errors = apply::apply(&ctx);
            if !errors.is_empty() {
                for e in &errors {
                    eprintln!("Error: {e}");
                }
                std::process::exit(1);
            }
        }
        Mode::Launch => { apply::launch(&ctx); }
    }
}
