use crate::config::model::Addon;

/// Extracts the numeric Steam ID from a `-addon <id>` flag in the given args.
/// Returns `None` if the flag is absent or the value is not a valid u32.
pub fn parse_addon_arg(args: &[String]) -> Option<u32> {
    args.windows(2)
        .find(|w| w[0] == "-addon")
        .and_then(|w| w[1].parse::<u32>().ok())
}

/// Looks up the addon title for the given Steam ID.
/// Returns `Ok(title)` if found, `Err(message)` if the ID is unknown.
pub fn resolve_addon(addons: &[Addon], steam_id: u32) -> Result<String, String> {
    addons
        .iter()
        .find(|a| a.steam_id == steam_id)
        .map(|a| a.title.clone())
        .ok_or_else(|| {
            format!("Unknown addon Steam ID {steam_id}, launching with base game configuration.")
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::Addon;

    fn addon(steam_id: u32, title: &str) -> Addon {
        Addon {
            steam_id,
            title: title.into(),
        }
    }

    #[test]
    fn resolve_addon_returns_title_when_found() {
        let addons = vec![addon(272270, "Duke Caribbean")];
        assert_eq!(resolve_addon(&addons, 272270), Ok("Duke Caribbean".into()));
    }

    #[test]
    fn resolve_addon_returns_err_when_unknown() {
        let addons = vec![addon(272270, "Duke Caribbean")];
        assert!(resolve_addon(&addons, 99999).is_err());
    }

    #[test]
    fn parse_addon_arg_returns_none_when_absent() {
        let args = vec!["MulderConfig.exe".into()];
        assert_eq!(parse_addon_arg(&args), None);
    }

    #[test]
    fn parse_addon_arg_returns_steam_id() {
        let args = vec!["MulderConfig.exe".into(), "-addon".into(), "272270".into()];
        assert_eq!(parse_addon_arg(&args), Some(272270));
    }

    #[test]
    fn parse_addon_arg_returns_none_for_non_numeric_value() {
        let args = vec!["MulderConfig.exe".into(), "-addon".into(), "abc".into()];
        assert_eq!(parse_addon_arg(&args), None);
    }
}
