#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod mode_detector;
mod ui;

use config::loader::ConfigLoader;
use mode_detector::{detect_mode, Mode};

fn main() {

    let config = ConfigLoader::load("MulderConfig.json").expect("Failed to load config");
    let mode = detect_mode();

    match mode {
        Mode::Config => { ui::run(config); }
        Mode::Apply => { println!("Applying conf for Game: {}", config.game.title); }
        Mode::Launch => { println!("Launch Game: {}", config.game.title); }
    }
}
