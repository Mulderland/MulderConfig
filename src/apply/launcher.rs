use std::path::{Path, PathBuf};

use crate::config::model::ConfigModel;
use crate::config::when_resolver::{Selections, match_when};

use super::exe_replacer;

pub struct ResolvedLaunch {
    pub exe: PathBuf,
    pub work_dir: PathBuf,
    pub wait: bool,
    pub args: Vec<String>,
}

fn resolve_launch(config: &ConfigModel, selected: &Selections) -> ResolvedLaunch {
    let mut exe = exe_replacer::get_default_launch_exe(config);
    let mut work_dir = exe_dir();
    let mut wait = false;
    let mut args: Vec<String> = Vec::new();

    for rule in &config.actions.launch {
        if let Some(when) = &rule.when
            && !match_when(when, selected)
        {
            continue;
        }
        // Last match wins for exec
        if let Some(exec) = &rule.exec {
            exe = resolve_path(&exec.name);
            work_dir = resolve_path(&exec.work_dir);
            wait = exec.wait.unwrap_or(false);
        }
        // Cumulative args — split on whitespace so "-addon 1" becomes ["-addon", "1"]
        if let Some(rule_args) = &rule.args {
            for a in rule_args {
                args.extend(a.split_whitespace().map(str::to_owned));
            }
        }
    }

    ResolvedLaunch {
        exe,
        work_dir,
        wait,
        args,
    }
}

pub fn launch(config: &ConfigModel, selected: &Selections) -> Result<(), String> {
    let resolved = resolve_launch(config, selected);

    if !resolved.exe.exists() {
        return Err(format!("Executable not found: {}", resolved.exe.display()));
    }

    let mut child = std::process::Command::new(&resolved.exe)
        .current_dir(&resolved.work_dir)
        .args(&resolved.args)
        .spawn()
        .map_err(|e| format!("Failed to launch '{}': {e}", resolved.exe.display()))?;

    if resolved.wait {
        child
            .wait()
            .map_err(|e| format!("Process wait failed: {e}"))?;
    }

    Ok(())
}

fn resolve_path(path: &str) -> PathBuf {
    let expanded = super::file_ops::expand_env_vars(path);
    let p = Path::new(&expanded);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        exe_dir().join(p)
    }
}

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::*;
    use crate::config::when_resolver::SelectionValue;

    fn parse_config(json: &str) -> ConfigModel {
        serde_json::from_str(json).expect("JSON parse failed")
    }

    fn sel(items: &[(&str, &str)]) -> Selections {
        items
            .iter()
            .map(|(k, v)| (k.to_string(), SelectionValue::Single(v.to_string())))
            .collect()
    }

    #[test]
    fn returns_default_exe_when_no_rule_matches() {
        let json = r#"
        {
          "game": { "title": "Test", "originalExe": "Game.exe" },
          "optionGroups": [],
          "actions": {
            "launch": [
              {
                "when": [ { "Renderer": "DX9" } ],
                "exec": { "name": "dx9.exe", "workDir": ".\\" },
                "args": ["-a"]
              }
            ],
            "operations": []
          }
        }"#;

        let config = parse_config(json);
        let selected = sel(&[("Renderer", "DX11")]);

        let resolved = resolve_launch(&config, &selected);

        assert_eq!(
            resolved.exe.file_name().unwrap(),
            "Game.exe",
            "Default exe should be Game.exe when no rule matches"
        );
        assert_eq!(resolved.work_dir, exe_dir());
        assert!(resolved.args.is_empty());
    }

    #[test]
    fn args_append_and_last_exec_wins() {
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

        let config = parse_config(json);
        let selected = sel(&[("Renderer", "DX9")]);

        let resolved = resolve_launch(&config, &selected);

        assert_eq!(
            resolved.exe.file_name().unwrap(),
            "dx9_alt.exe",
            "Last matching exec should win"
        );
        assert_eq!(resolved.work_dir, PathBuf::from("C:\\tmp"));
        assert_eq!(resolved.args, vec!["-nosetup", "-novsync", "-borderless"]);
    }

    #[test]
    fn rule_without_when_always_applies() {
        let json = r#"
        {
          "game": { "title": "Test", "originalExe": "Game.exe" },
          "optionGroups": [],
          "actions": {
            "launch": [
              {
                "exec": { "name": "always.exe", "workDir": ".\\" },
                "args": ["-always"]
              }
            ],
            "operations": []
          }
        }"#;

        let config = parse_config(json);
        let resolved = resolve_launch(&config, &sel(&[]));

        assert_eq!(resolved.exe.file_name().unwrap(), "always.exe");
        assert_eq!(resolved.args, vec!["-always"]);
    }

    #[test]
    fn wait_flag_propagated() {
        let json = r#"
        {
          "game": { "title": "Test", "originalExe": "Game.exe" },
          "optionGroups": [],
          "actions": {
            "launch": [
              {
                "exec": { "name": "game.exe", "workDir": ".\\", "wait": true }
              }
            ],
            "operations": []
          }
        }"#;

        let config = parse_config(json);
        let resolved = resolve_launch(&config, &sel(&[]));

        assert!(resolved.wait);
    }

    #[test]
    fn args_only_rule_does_not_change_exe() {
        let json = r#"
        {
          "game": { "title": "Test", "originalExe": "Game.exe" },
          "optionGroups": [],
          "actions": {
            "launch": [
              {
                "exec": { "name": "game.exe", "workDir": ".\\" }
              },
              {
                "when": [ { "Renderer": "DX9" } ],
                "args": ["-dx9"]
              }
            ],
            "operations": []
          }
        }"#;

        let config = parse_config(json);
        let resolved = resolve_launch(&config, &sel(&[("Renderer", "DX9")]));

        assert_eq!(resolved.exe.file_name().unwrap(), "game.exe");
        assert_eq!(resolved.args, vec!["-dx9"]);
    }

    #[test]
    fn resolve_path_expands_env_vars_in_exec_name() {
        // %SystemRoot% is always set on Windows (e.g. C:\Windows).
        let sys = std::env::var("SystemRoot").unwrap();
        let json = format!(
            r#"
        {{
          "game": {{ "title": "Test", "originalExe": "Game.exe" }},
          "optionGroups": [],
          "actions": {{
            "launch": [
              {{
                "exec": {{ "name": "%SystemRoot%\\System32\\notepad.exe", "workDir": ".\\" }}
              }}
            ],
            "operations": []
          }}
        }}
        "#
        );

        let config = parse_config(&json);
        let resolved = resolve_launch(&config, &sel(&[]));

        let expected = PathBuf::from(format!("{}\\System32\\notepad.exe", sys));
        assert_eq!(
            resolved.exe, expected,
            "%%SystemRoot%% in exec.name should be expanded"
        );
    }

    #[test]
    fn args_with_spaces_are_split_into_separate_args() {
        // Mirrors the C# behaviour: args are joined into a single string and
        // parsed by the Windows command-line parser, so "-addon 1" becomes
        // two distinct argv entries. In Rust we must split explicitly.
        let json = r#"
        {
          "game": { "title": "Test", "originalExe": "Game.exe" },
          "optionGroups": [],
          "actions": {
            "launch": [
              {
                "args": ["-addon 1", "-gamegrp duke3d.grp"]
              }
            ],
            "operations": []
          }
        }"#;

        let config = parse_config(json);
        let resolved = resolve_launch(&config, &sel(&[]));

        assert_eq!(resolved.args, vec!["-addon", "1", "-gamegrp", "duke3d.grp"]);
    }
}
