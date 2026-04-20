use std::env;

#[derive(Debug, PartialEq)]
pub enum Mode {
    Config,
    Apply,
    Launch,
}

pub fn detect_mode() -> Mode {
    let args: Vec<String> = env::args().collect();

    let exe_name = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().and_then(|n| n.to_str()).map(|s| s.to_string()))
        .unwrap_or_default();

    let is_mulderconfig_exe = exe_name.eq_ignore_ascii_case("MulderConfig.exe");
    if is_mulderconfig_exe {
        let has_apply_flag = args.iter().any(|a| a == "-apply");
        return if has_apply_flag {
            Mode::Apply
        } else {
            Mode::Config
        };
    }

    let has_config_flag = args.iter().any(|a| a == "-MulderConfig");
    return if has_config_flag {
        Mode::Config
    } else {
        Mode::Launch
    };
}
