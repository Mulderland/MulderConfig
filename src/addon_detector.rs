use std::env;
use crate::config::model::Addon;

/// Parses `-addon <steamId>` from the command-line arguments.
/// Returns the title of the first addon in `addons` whose `steam_id` matches,
/// or `None` if the flag is absent or no addon matches.
pub fn detect_addon(addons: &[Addon]) -> Option<String> {
    let args: Vec<String> = env::args().collect();

    let steam_id = args
        .windows(2)
        .find(|w| w[0] == "-addon")
        .and_then(|w| w[1].parse::<u32>().ok())?;

    addons
        .iter()
        .find(|a| a.steam_id == steam_id)
        .map(|a| a.title.clone())
}
