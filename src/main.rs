mod config;

use config::loader::ConfigLoader;

fn main() {
    let config = ConfigLoader::load("MulderConfig.json").expect("Failed to load config");

    println!("Game: {}", config.game.title);
}
