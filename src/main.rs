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
use mode_detector::{Mode, detect_mode};
use save::loader::SaveLoader;
use save::validator::SaveValidator;
use ui::error::{ask_delete_save, fatal};

const CONFIG_FILE: &str = "MulderConfig.json";
const SAVE_FILE: &str = "MulderConfig.save.json";

fn exe_relative(filename: &str) -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(filename)))
        .unwrap_or_else(|| std::path::PathBuf::from(filename))
}

fn main() {
    let config_path = exe_relative(CONFIG_FILE);
    let save_path = exe_relative(SAVE_FILE);

    let config = ConfigLoader::load(&config_path.to_string_lossy())
        .unwrap_or_else(|e| fatal(&format!("Failed to load config:\n{e}")));

    let save_data = if save_path.exists() {
        let data = SaveLoader::load(&save_path.to_string_lossy())
            .unwrap_or_else(|e| fatal(&format!("Failed to load save file:\n{e}")));
        match SaveValidator::validate(&data, &config) {
            Ok(()) => data,
            Err(e) => {
                let msg = format!(
                    "Save file is invalid:\n{e}\n\nDelete the save file and continue?\n(Choosing No will close the application)"
                );
                if ask_delete_save(&msg) {
                    std::fs::remove_file(&save_path)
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
        Some(steam_id) => match resolve_addon(config.addons.as_deref().unwrap_or(&[]), steam_id) {
            Ok(title) => title,
            Err(msg) => {
                ui::error::warn(&msg);
                config.game.title.clone()
            }
        },
    };

    let ctx = AppContext::new(
        config,
        save_data,
        save_path.to_string_lossy().into_owned(),
        active_title,
    );

    let mode = detect_mode(&ctx.config.game.original_exe);

    match mode {
        Mode::Config => {
            ui::run(ctx);
        }
        Mode::Apply => {
            let errors = apply::apply(&ctx);
            if !errors.is_empty() {
                for e in &errors {
                    eprintln!("Error: {e}");
                }
                std::process::exit(1);
            }
        }
        Mode::Launch => {
            apply::launch(&ctx);
        }
    }
}
