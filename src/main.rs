mod config;
mod mode_detector;

use config::loader::ConfigLoader;
use mode_detector::{detect_mode, Mode};

fn main() {

    let config = ConfigLoader::load("MulderConfig.json").expect("Failed to load config");
    let mode = detect_mode();

    match mode {
        Mode::Config => { println!("Open Config UI for Game: {}", config.game.title); }
        Mode::Apply => { println!("Applying conf for Game: {}", config.game.title); }
        Mode::Launch => { println!("Launch Game: {}", config.game.title); }
    }
}
