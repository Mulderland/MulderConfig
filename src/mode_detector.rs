use std::env;

#[derive(Debug, PartialEq)]
pub enum Mode {
    Config,
    Apply,
    Launch,
}

/// If process = originalExe (case insensitive): LAUNCH by default, CONFIG if -MulderConfig flag is present.
/// Else (MulderConfig.exe, or any rename of it): CONFIG by default, APPLY if -apply flag is present.
pub fn detect_mode(original_exe: &str) -> Mode {
    let args: Vec<String> = env::args().collect();

    let exe_name = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_default();

    resolve_mode(original_exe, &exe_name, &args)
}

/// Pure logic, separated from environment access for testability.
fn resolve_mode(original_exe: &str, exe_name: &str, args: &[String]) -> Mode {
    let original_exe_filename = std::path::Path::new(original_exe)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    let is_original_exe = exe_name.eq_ignore_ascii_case(&original_exe_filename);

    if is_original_exe {
        // Running as the game exe (Steam launch after replacement).
        // -MulderConfig flag lets the user open the config UI from here.
        if args.iter().any(|a| a.eq_ignore_ascii_case("-MulderConfig")) {
            Mode::Config
        } else {
            Mode::Launch
        }
    } else {
        // Running as MulderConfig.exe (or any rename of it).
        // -apply flag triggers headless apply.
        if args.iter().any(|a| a.eq_ignore_ascii_case("-apply")) {
            Mode::Apply
        } else {
            Mode::Config
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &[&str]) -> Vec<String> {
        s.iter().map(|s| s.to_string()).collect()
    }

    // --- Running as originalExe ---

    #[test]
    fn launch_when_exe_matches_original_exe() {
        assert_eq!(
            resolve_mode("Game.exe", "Game.exe", &args(&[])),
            Mode::Launch
        );
    }

    #[test]
    fn launch_is_case_insensitive() {
        assert_eq!(
            resolve_mode("game.exe", "GAME.EXE", &args(&[])),
            Mode::Launch
        );
        assert_eq!(
            resolve_mode("GAME.EXE", "game.exe", &args(&[])),
            Mode::Launch
        );
    }

    #[test]
    fn launch_works_with_path_in_original_exe() {
        // original_exe may include a subdirectory: only the filename is compared
        assert_eq!(
            resolve_mode("rebirth\\Biohazard.exe", "Biohazard.exe", &args(&[])),
            Mode::Launch
        );
    }

    #[test]
    fn mulderconfig_flag_on_original_exe_forces_config() {
        assert_eq!(
            resolve_mode("Game.exe", "Game.exe", &args(&["-MulderConfig"])),
            Mode::Config
        );
    }

    #[test]
    fn mulderconfig_flag_is_case_insensitive() {
        assert_eq!(
            resolve_mode("Game.exe", "Game.exe", &args(&["-mulderconfig"])),
            Mode::Config
        );
        assert_eq!(
            resolve_mode("Game.exe", "Game.exe", &args(&["-MULDERCONFIG"])),
            Mode::Config
        );
    }

    #[test]
    fn apply_flag_ignored_on_original_exe() {
        // -apply only makes sense on MulderConfig.exe, not on the game exe
        assert_eq!(
            resolve_mode("Game.exe", "Game.exe", &args(&["-apply"])),
            Mode::Launch
        );
    }

    // --- Running as MulderConfig.exe (or renamed) ---

    #[test]
    fn config_when_exe_does_not_match_original() {
        assert_eq!(
            resolve_mode("Game.exe", "MulderConfig.exe", &args(&[])),
            Mode::Config
        );
    }

    #[test]
    fn apply_flag_on_mulderconfig_exe_gives_apply() {
        assert_eq!(
            resolve_mode("Game.exe", "MulderConfig.exe", &args(&["-apply"])),
            Mode::Apply
        );
    }

    #[test]
    fn apply_flag_is_case_insensitive() {
        assert_eq!(
            resolve_mode("Game.exe", "MulderConfig.exe", &args(&["-Apply"])),
            Mode::Apply
        );
        assert_eq!(
            resolve_mode("Game.exe", "MulderConfig.exe", &args(&["-APPLY"])),
            Mode::Apply
        );
    }

    #[test]
    fn mulderconfig_flag_ignored_on_mulderconfig_exe() {
        // -MulderConfig only makes sense on the game exe, so ignored here (config anyway)
        assert_eq!(
            resolve_mode("Game.exe", "MulderConfig.exe", &args(&["-MulderConfig"])),
            Mode::Config
        );
    }
}
