use std::fs;

use crate::config::model::ConfigModel;
use crate::config::validator::ConfigValidator;

pub struct ConfigLoader;

impl ConfigLoader {
    pub fn load(path: &str) -> Result<ConfigModel, String> {
        // Read file
        let content =
            fs::read_to_string(path).map_err(|e| format!("Failed to read config file: {e}"))?;

        // Parse JSON
        let config: ConfigModel =
            serde_json::from_str(&content).map_err(|e| format!("Invalid JSON: {e}"))?;

        // Validate
        ConfigValidator::validate(&config)?;

        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::when_resolver::{SelectionValue, Selections, match_when};

    fn parse(json: &str) -> ConfigModel {
        serde_json::from_str(json).expect("JSON parse failed")
    }

    fn sel(items: &[(&str, &str)]) -> Selections {
        items
            .iter()
            .map(|(k, v)| (k.to_string(), SelectionValue::Single(v.to_string())))
            .collect()
    }

    // === ConfigJsonTests ===

    #[test]
    fn partial_json_deserializes_launch_and_operations() {
        let json = r#"
        {
          "game": { "title": "Test Game", "originalExe": "Game.exe" },
          "optionGroups": [],
          "actions": {
            "launch": [
              {
                "when": [ { "Renderer": "DX9" } ],
                "exec": { "name": "dx9.exe", "workDir": ".\\" },
                "args": ["-a"]
              }
            ],
            "operations": [
              {
                "when": [ { "Renderer": "DX9" } ],
                "operation": "rename",
                "source": "a.dll",
                "target": "b.dll"
              },
              {
                "operation": "replaceLine",
                "files": ["FalloutPrefs.ini"],
                "pattern": "^iSize W=.*$",
                "replacement": "iSize W=1920"
              }
            ]
          }
        }"#;

        let config = parse(json);

        assert_eq!("Test Game", config.game.title);
        assert_eq!("Game.exe", config.game.original_exe);

        assert_eq!(1, config.actions.launch.len());
        let launch = &config.actions.launch[0];
        assert_eq!("dx9.exe", launch.exec.as_ref().unwrap().name);
        assert_eq!(r".\", launch.exec.as_ref().unwrap().work_dir);
        assert_eq!(vec!["-a"], *launch.args.as_ref().unwrap());

        assert_eq!(2, config.actions.operations.len());
        assert_eq!("rename", config.actions.operations[0].operation);
        assert_eq!(
            Some("a.dll".to_string()),
            config.actions.operations[0].source
        );
        assert_eq!(
            Some("b.dll".to_string()),
            config.actions.operations[0].target
        );
        assert_eq!("replaceLine", config.actions.operations[1].operation);
        assert_eq!(
            Some(vec!["FalloutPrefs.ini".to_string()]),
            config.actions.operations[1].files
        );
    }

    #[test]
    fn launch_rules_args_append_and_last_exec_wins() {
        let json = r#"
        {
          "game": { "title": "Test", "originalExe": "Game.exe" },
          "optionGroups": [],
          "actions": {
            "launch": [
              {
                "when": [ { "Renderer": "DX9" } ],
                "exec": { "name": "dx9.exe", "workDir": ".\\" },
                "args": ["-nosetup"]
              },
              {
                "when": [ { "Renderer": "DX9" } ],
                "exec": { "name": "dx9_alt.exe", "workDir": "C:\\tmp" },
                "args": ["-novsync", "-borderless"]
              }
            ],
            "operations": []
          }
        }"#;

        let config = parse(json);
        let selected = sel(&[("Renderer", "DX9")]);

        // Manually apply resolution logic (mirrors LaunchManager / ConfigJsonTests helper)
        let mut exe = config.game.original_exe.clone();
        let mut work_dir = String::from(".\\");
        let mut args: Vec<String> = Vec::new();
        for rule in &config.actions.launch {
            if let Some(when) = &rule.when {
                if !match_when(when, &selected) {
                    continue;
                }
            }
            if let Some(exec) = &rule.exec {
                exe = exec.name.clone();
                work_dir = exec.work_dir.clone();
            }
            if let Some(rule_args) = &rule.args {
                args.extend(rule_args.clone());
            }
        }

        assert_eq!("dx9_alt.exe", exe);
        assert_eq!("C:\\tmp", work_dir);
        assert_eq!(vec!["-nosetup", "-novsync", "-borderless"], args);
    }

    #[test]
    fn null_when_is_treated_as_always_apply() {
        let json = r#"
        {
          "game": { "title": "Test", "originalExe": "Game.exe" },
          "optionGroups": [],
          "actions": {
            "launch": [ { "args": ["-a"] } ],
            "operations": [ { "operation": "removeLine", "files": ["a.ini"], "pattern": "^x=.*$" } ]
          }
        }"#;

        let config = parse(json);
        let selected = sel(&[("Renderer", "Anything")]);

        // when: None in JSON → None in Rust → empty slice → always applies
        assert!(config.actions.launch[0].when.is_none());
        let empty: &[crate::config::model::WhenGroup] = &[];
        assert!(match_when(
            config.actions.launch[0].when.as_deref().unwrap_or(empty),
            &selected
        ));

        assert!(config.actions.operations[0].when.is_none());
        assert!(match_when(
            config.actions.operations[0]
                .when
                .as_deref()
                .unwrap_or(empty),
            &selected
        ));
    }

    #[test]
    fn missing_launch_section_defaults_to_empty_and_config_is_valid() {
        let json = r#"
        {
          "game": { "title": "Test", "originalExe": "Game.exe" },
          "addons": [ { "title": "default", "steamId": 1 } ],
          "optionGroups": [],
          "actions": {
            "operations": [ { "operation": "delete", "source": "tmp.txt" } ]
          }
        }"#;

        let config = parse(json);

        assert!(ConfigValidator::validate(&config).is_ok());
        assert!(config.actions.launch.is_empty());
        assert_eq!(1, config.actions.operations.len());
    }

    #[test]
    fn missing_operations_section_defaults_to_empty_and_config_is_valid() {
        let json = r#"
        {
          "game": { "title": "Test", "originalExe": "Game.exe" },
          "addons": [ { "title": "default", "steamId": 1 } ],
          "optionGroups": [],
          "actions": {
            "launch": [ { "args": ["-a"] } ]
          }
        }"#;

        let config = parse(json);

        assert!(ConfigValidator::validate(&config).is_ok());
        assert!(config.actions.operations.is_empty());
        assert_eq!(1, config.actions.launch.len());
    }
}
