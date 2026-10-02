use crate::config::model::{ConfigModel, OptionGroupType};
use std::collections::HashSet;

pub struct ConfigValidator;

impl ConfigValidator {
    pub fn validate(config: &ConfigModel) -> Result<(), String> {
        // GAME
        if config.game.title.trim().is_empty() {
            return Err("Game title is empty".into());
        }

        if config.game.original_exe.trim().is_empty() {
            return Err("OriginalExe is empty".into());
        }

        // OPTION GROUPS
        let mut names = HashSet::new();

        for g in &config.option_groups {
            if g.name.trim().is_empty() {
                return Err("OptionGroup name is empty".into());
            }

            if !names.insert(g.name.to_lowercase()) {
                return Err("Duplicate OptionGroup name".into());
            }

            match g.kind {
                OptionGroupType::RadioGroup => {
                    let radios = g.radios.as_ref().ok_or("RadioGroup must have radios")?;

                    if radios.is_empty() {
                        return Err("RadioGroup cannot be empty".into());
                    }

                    if g.checkboxes.is_some() {
                        return Err("RadioGroup cannot have checkboxes".into());
                    }

                    let mut values: HashSet<String> = HashSet::new();
                    for r in radios {
                        if r.value.trim().is_empty() {
                            return Err("Radio value is empty".into());
                        }
                        if !values.insert(r.value.to_lowercase()) {
                            return Err(format!("Duplicate radio value '{}'", r.value));
                        }
                    }
                }

                OptionGroupType::CheckboxGroup => {
                    let checkboxes = g
                        .checkboxes
                        .as_ref()
                        .ok_or("CheckboxGroup must have checkboxes")?;

                    if checkboxes.is_empty() {
                        return Err("CheckboxGroup cannot be empty".into());
                    }

                    if g.radios.is_some() {
                        return Err("CheckboxGroup cannot have radios".into());
                    }

                    let mut values: HashSet<String> = HashSet::new();
                    for c in checkboxes {
                        if c.value.trim().is_empty() {
                            return Err("Checkbox value is empty".into());
                        }
                        if !values.insert(c.value.to_lowercase()) {
                            return Err(format!("Duplicate checkbox value '{}'", c.value));
                        }
                    }
                }
            }
        }

        // ACTIONS
        if config.actions.launch.is_empty() && config.actions.operations.is_empty() {
            return Err("At least one action is required".into());
        }

        for rule in &config.actions.launch {
            if let Some(exec) = &rule.exec {
                if exec.name.trim().is_empty() {
                    return Err("Exec name is empty".into());
                }
                if exec.work_dir.trim().is_empty() {
                    return Err("Exec workDir is empty".into());
                }
            }
        }

        for op in &config.actions.operations {
            let operation = op.operation.trim().to_lowercase();
            if operation.is_empty() {
                return Err("Operation name is empty".into());
            }
            match operation.as_str() {
                "rename" | "move" | "copy" => {
                    let src_ok = op
                        .source
                        .as_ref()
                        .map(|s| !s.trim().is_empty())
                        .unwrap_or(false);
                    let dst_ok = op
                        .target
                        .as_ref()
                        .map(|s| !s.trim().is_empty())
                        .unwrap_or(false);
                    if !src_ok || !dst_ok {
                        return Err(format!(
                            "Operation '{operation}' requires source and target"
                        ));
                    }
                }
                "delete" => {
                    if op
                        .source
                        .as_ref()
                        .map(|s| s.trim().is_empty())
                        .unwrap_or(true)
                    {
                        return Err("Operation 'delete' requires source".into());
                    }
                }
                "setreadonly" | "removereadonly" => {
                    if op.files.as_ref().map(|f| f.is_empty()).unwrap_or(true) {
                        return Err(format!("Operation '{operation}' requires files"));
                    }
                }
                "replaceline" | "removeline" => {
                    let has_files = !op.files.as_ref().map(|f| f.is_empty()).unwrap_or(true);
                    let has_opt = !op
                        .optional_files
                        .as_ref()
                        .map(|f| f.is_empty())
                        .unwrap_or(true);
                    if !has_files && !has_opt {
                        return Err(format!("Operation '{operation}' requires files"));
                    }
                    if op
                        .pattern
                        .as_ref()
                        .map(|p| p.trim().is_empty())
                        .unwrap_or(true)
                    {
                        return Err(format!("Operation '{operation}' requires pattern"));
                    }
                    if operation == "replaceline" && op.replacement.is_none() {
                        return Err("Operation 'replaceLine' requires replacement".into());
                    }
                }
                "replacetext" => {
                    let has_files = !op.files.as_ref().map(|f| f.is_empty()).unwrap_or(true);
                    let has_opt = !op
                        .optional_files
                        .as_ref()
                        .map(|f| f.is_empty())
                        .unwrap_or(true);
                    if !has_files && !has_opt {
                        return Err("Operation 'replaceText' requires files".into());
                    }
                    let has_search = op
                        .search
                        .as_ref()
                        .map(|s| !s.trim().is_empty())
                        .unwrap_or(false);
                    let has_pattern = op
                        .pattern
                        .as_ref()
                        .map(|s| !s.trim().is_empty())
                        .unwrap_or(false);
                    if !has_search && !has_pattern {
                        return Err("Operation 'replaceText' requires 'search' or 'pattern'".into());
                    }
                    if has_search && has_pattern {
                        return Err(
                            "Operation 'replaceText' cannot have both 'search' and 'pattern'"
                                .into(),
                        );
                    }
                    if op.replacement.is_none() {
                        return Err("Operation 'replaceText' requires replacement".into());
                    }
                }
                "patchbytes" => {
                    let has_files = !op.files.as_ref().map(|f| f.is_empty()).unwrap_or(true);
                    let has_opt = !op
                        .optional_files
                        .as_ref()
                        .map(|f| f.is_empty())
                        .unwrap_or(true);
                    if !has_files && !has_opt {
                        return Err("Operation 'patchBytes' requires files".into());
                    }
                    match op.patches.as_deref() {
                        None | Some([]) => {
                            return Err("Operation 'patchBytes' requires patches".into());
                        }
                        Some(patches) => {
                            for patch in patches {
                                if let Err(e) = crate::apply::file_ops::parse_patch(patch) {
                                    return Err(format!("Operation 'patchBytes': {e}"));
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::*;

    fn minimal_valid() -> ConfigModel {
        ConfigModel {
            game: Game {
                title: "Test".into(),
                original_exe: "Game.exe".into(),
            },
            addons: Some(vec![Addon {
                title: "default".into(),
                steam_id: 1,
            }]),
            option_groups: vec![OptionGroup {
                name: "Renderer".into(),
                kind: OptionGroupType::RadioGroup,
                radios: Some(vec![Radio {
                    value: "DX9".into(),
                    disabled_when: None,
                }]),
                checkboxes: None,
            }],
            actions: ActionRoot {
                launch: vec![LaunchAction {
                    when: None,
                    exec: Some(ExecSpec {
                        name: "Game.exe".into(),
                        work_dir: ".\\".into(),
                        wait: None,
                    }),
                    args: Some(vec!["-a".into()]),
                }],
                operations: vec![OperationAction {
                    when: None,
                    operation: "delete".into(),
                    source: Some("tmp.txt".into()),
                    target: None,
                    files: None,
                    optional_files: None,
                    pattern: None,
                    search: None,
                    replacement: None,
                    patches: None,
                }],
            },
        }
    }

    #[test]
    fn valid_for_minimal_valid_config() {
        assert!(ConfigValidator::validate(&minimal_valid()).is_ok());
    }

    #[test]
    fn valid_when_addon_list_missing() {
        let mut cfg = minimal_valid();
        cfg.addons = None;
        assert!(ConfigValidator::validate(&cfg).is_ok());
    }

    #[test]
    fn err_when_radio_group_has_no_radios() {
        let mut cfg = minimal_valid();
        cfg.option_groups[0].radios = Some(vec![]);
        assert!(ConfigValidator::validate(&cfg).is_err());
    }

    #[test]
    fn err_when_launch_exec_name_is_empty() {
        let mut cfg = minimal_valid();
        cfg.actions.launch[0].exec = Some(ExecSpec {
            name: "".into(),
            work_dir: ".\\".into(),
            wait: None,
        });
        assert!(ConfigValidator::validate(&cfg).is_err());
    }

    #[test]
    fn err_when_rename_missing_target() {
        let mut cfg = minimal_valid();
        cfg.actions.operations = vec![OperationAction {
            when: None,
            operation: "rename".into(),
            source: Some("a.dll".into()),
            target: None,
            files: None,
            optional_files: None,
            pattern: None,
            search: None,
            replacement: None,
            patches: None,
        }];
        assert!(ConfigValidator::validate(&cfg).is_err());
    }

    #[test]
    fn err_when_set_readonly_has_no_files() {
        let mut cfg = minimal_valid();
        cfg.actions.operations = vec![OperationAction {
            when: None,
            operation: "setReadOnly".into(),
            source: None,
            target: None,
            files: Some(vec![]),
            optional_files: None,
            pattern: None,
            search: None,
            replacement: None,
            patches: None,
        }];
        assert!(ConfigValidator::validate(&cfg).is_err());
    }

    #[test]
    fn err_when_radio_has_empty_value() {
        let mut cfg = minimal_valid();
        cfg.option_groups[0].radios = Some(vec![
            Radio {
                value: "DX9".into(),
                disabled_when: None,
            },
            Radio {
                value: "".into(),
                disabled_when: None,
            },
        ]);
        assert!(ConfigValidator::validate(&cfg).is_err());
    }

    #[test]
    fn err_when_radio_has_duplicate_value() {
        let mut cfg = minimal_valid();
        cfg.option_groups[0].radios = Some(vec![
            Radio {
                value: "DX9".into(),
                disabled_when: None,
            },
            Radio {
                value: "DX9".into(),
                disabled_when: None,
            },
        ]);
        assert!(ConfigValidator::validate(&cfg).is_err());
    }

    #[test]
    fn err_when_radio_has_duplicate_value_case_insensitive() {
        let mut cfg = minimal_valid();
        cfg.option_groups[0].radios = Some(vec![
            Radio {
                value: "dx9".into(),
                disabled_when: None,
            },
            Radio {
                value: "DX9".into(),
                disabled_when: None,
            },
        ]);
        assert!(ConfigValidator::validate(&cfg).is_err());
    }

    #[test]
    fn err_when_checkbox_has_empty_value() {
        let mut cfg = minimal_valid();
        cfg.option_groups[0].kind = OptionGroupType::CheckboxGroup;
        cfg.option_groups[0].radios = None;
        cfg.option_groups[0].checkboxes = Some(vec![
            Checkbox {
                value: "MSAA".into(),
                disabled_when: None,
            },
            Checkbox {
                value: "".into(),
                disabled_when: None,
            },
        ]);
        assert!(ConfigValidator::validate(&cfg).is_err());
    }

    #[test]
    fn err_when_checkbox_has_duplicate_value() {
        let mut cfg = minimal_valid();
        cfg.option_groups[0].kind = OptionGroupType::CheckboxGroup;
        cfg.option_groups[0].radios = None;
        cfg.option_groups[0].checkboxes = Some(vec![
            Checkbox {
                value: "MSAA".into(),
                disabled_when: None,
            },
            Checkbox {
                value: "MSAA".into(),
                disabled_when: None,
            },
        ]);
        assert!(ConfigValidator::validate(&cfg).is_err());
    }

    #[test]
    fn err_when_checkbox_has_duplicate_value_case_insensitive() {
        let mut cfg = minimal_valid();
        cfg.option_groups[0].kind = OptionGroupType::CheckboxGroup;
        cfg.option_groups[0].radios = None;
        cfg.option_groups[0].checkboxes = Some(vec![
            Checkbox {
                value: "msaa".into(),
                disabled_when: None,
            },
            Checkbox {
                value: "MSAA".into(),
                disabled_when: None,
            },
        ]);
        assert!(ConfigValidator::validate(&cfg).is_err());
    }

    #[test]
    fn valid_when_set_readonly_has_files() {
        let mut cfg = minimal_valid();
        cfg.actions.operations = vec![OperationAction {
            when: None,
            operation: "setReadOnly".into(),
            source: None,
            target: None,
            files: Some(vec!["Fallout.ini".into()]),
            optional_files: None,
            pattern: None,
            search: None,
            replacement: None,
            patches: None,
        }];
        assert!(ConfigValidator::validate(&cfg).is_ok());
    }

    #[test]
    fn valid_when_replace_text_has_empty_replacement() {
        // empty replacement is a valid "delete all occurrences of search text" use case
        let mut cfg = minimal_valid();
        cfg.actions.operations = vec![OperationAction {
            when: None,
            operation: "replaceText".into(),
            source: None,
            target: None,
            files: Some(vec!["Fallout.ini".into()]),
            optional_files: None,
            pattern: None,
            search: Some("OldText".into()),
            replacement: Some("".into()),
            patches: None,
        }];
        assert!(ConfigValidator::validate(&cfg).is_ok());
    }

    #[test]
    fn invalid_when_replace_text_has_both_search_and_pattern() {
        let mut cfg = minimal_valid();
        cfg.actions.operations = vec![OperationAction {
            when: None,
            operation: "replaceText".into(),
            source: None,
            target: None,
            files: Some(vec!["Fallout.ini".into()]),
            optional_files: None,
            pattern: Some(r#"Width="[^"]*""#.into()),
            search: Some("Width=\"800\"".into()),
            replacement: Some("Width=\"1280\"".into()),
            patches: None,
        }];
        assert!(ConfigValidator::validate(&cfg).is_err());
    }

    #[test]
    fn invalid_when_replace_text_has_neither_search_nor_pattern() {
        let mut cfg = minimal_valid();
        cfg.actions.operations = vec![OperationAction {
            when: None,
            operation: "replaceText".into(),
            source: None,
            target: None,
            files: Some(vec!["Fallout.ini".into()]),
            optional_files: None,
            pattern: None,
            search: None,
            replacement: Some("Width=\"1280\"".into()),
            patches: None,
        }];
        assert!(ConfigValidator::validate(&cfg).is_err());
    }

    #[test]
    fn valid_when_replace_text_has_only_optional_files() {
        let mut cfg = minimal_valid();
        cfg.actions.operations = vec![OperationAction {
            when: None,
            operation: "replaceText".into(),
            source: None,
            target: None,
            files: None,
            optional_files: Some(vec!["settings.cfg".into()]),
            pattern: Some(r#"Width="[^"]*""#.into()),
            search: None,
            replacement: Some("Width=\"1280\"".into()),
            patches: None,
        }];
        assert!(ConfigValidator::validate(&cfg).is_ok());
    }

    #[test]
    fn invalid_when_replace_text_has_no_files_and_no_optional_files() {
        let mut cfg = minimal_valid();
        cfg.actions.operations = vec![OperationAction {
            when: None,
            operation: "replaceText".into(),
            source: None,
            target: None,
            files: None,
            optional_files: None,
            pattern: Some(r#"Width="[^"]*""#.into()),
            search: None,
            replacement: Some("Width=\"1280\"".into()),
            patches: None,
        }];
        assert!(ConfigValidator::validate(&cfg).is_err());
    }

    #[test]
    fn valid_patch_bytes_with_hex_offset() {
        let mut cfg = minimal_valid();
        cfg.actions.operations = vec![OperationAction {
            when: None,
            operation: "patchBytes".into(),
            source: None,
            target: None,
            files: Some(vec!["Penumbra.exe".into()]),
            optional_files: None,
            pattern: None,
            search: None,
            replacement: None,
            patches: Some(vec![crate::config::model::BytePatch {
                offset: Some("0x82540".into()),
                search: None,
                expected_matches: None,
                bytes: "B4 42".into(),
            }]),
        }];
        assert!(ConfigValidator::validate(&cfg).is_ok());
    }

    #[test]
    fn invalid_patch_bytes_bad_offset() {
        let mut cfg = minimal_valid();
        cfg.actions.operations = vec![OperationAction {
            when: None,
            operation: "patchBytes".into(),
            source: None,
            target: None,
            files: Some(vec!["Penumbra.exe".into()]),
            optional_files: None,
            pattern: None,
            search: None,
            replacement: None,
            patches: Some(vec![crate::config::model::BytePatch {
                offset: Some("nope".into()),
                search: None,
                expected_matches: None,
                bytes: "B4 42".into(),
            }]),
        }];
        assert!(ConfigValidator::validate(&cfg).is_err());
    }

    #[test]
    fn valid_patch_bytes_with_search() {
        let mut cfg = minimal_valid();
        cfg.actions.operations = vec![OperationAction {
            when: None,
            operation: "patchBytes".into(),
            source: None,
            target: None,
            files: Some(vec!["Penumbra.exe".into()]),
            optional_files: None,
            pattern: None,
            search: None,
            replacement: None,
            patches: Some(vec![crate::config::model::BytePatch {
                offset: None,
                search: Some("AA BB ?? ?? CC".into()),
                expected_matches: Some(1),
                bytes: "11 22".into(),
            }]),
        }];
        assert!(ConfigValidator::validate(&cfg).is_ok());
    }

    #[test]
    fn invalid_patch_bytes_wildcard_bytes_length_mismatch() {
        let mut cfg = minimal_valid();
        cfg.actions.operations = vec![OperationAction {
            when: None,
            operation: "patchBytes".into(),
            source: None,
            target: None,
            files: Some(vec!["Penumbra.exe".into()]),
            optional_files: None,
            pattern: None,
            search: None,
            replacement: None,
            patches: Some(vec![crate::config::model::BytePatch {
                offset: None,
                search: Some("AA BB ?? ?? CC".into()),
                expected_matches: Some(1),
                bytes: "11".into(),
            }]),
        }];
        assert!(ConfigValidator::validate(&cfg).is_err());
    }

    #[test]
    fn invalid_patch_bytes_missing_offset_and_search() {
        let mut cfg = minimal_valid();
        cfg.actions.operations = vec![OperationAction {
            when: None,
            operation: "patchBytes".into(),
            source: None,
            target: None,
            files: Some(vec!["Penumbra.exe".into()]),
            optional_files: None,
            pattern: None,
            search: None,
            replacement: None,
            patches: Some(vec![crate::config::model::BytePatch {
                offset: None,
                search: None,
                expected_matches: None,
                bytes: "B4 42".into(),
            }]),
        }];
        assert!(ConfigValidator::validate(&cfg).is_err());
    }

    #[test]
    fn invalid_patch_bytes_search_without_expected_matches() {
        let mut cfg = minimal_valid();
        cfg.actions.operations = vec![OperationAction {
            when: None,
            operation: "patchBytes".into(),
            source: None,
            target: None,
            files: Some(vec!["Penumbra.exe".into()]),
            optional_files: None,
            pattern: None,
            search: None,
            replacement: None,
            patches: Some(vec![crate::config::model::BytePatch {
                offset: None,
                search: Some("AA BB ?? ?? CC".into()),
                expected_matches: None,
                bytes: "11 22".into(),
            }]),
        }];
        assert!(ConfigValidator::validate(&cfg).is_err());
    }

    #[test]
    fn invalid_patch_bytes_offset_with_expected_matches() {
        let mut cfg = minimal_valid();
        cfg.actions.operations = vec![OperationAction {
            when: None,
            operation: "patchBytes".into(),
            source: None,
            target: None,
            files: Some(vec!["Penumbra.exe".into()]),
            optional_files: None,
            pattern: None,
            search: None,
            replacement: None,
            patches: Some(vec![crate::config::model::BytePatch {
                offset: Some("0x82540".into()),
                search: None,
                expected_matches: Some(1),
                bytes: "B4 42".into(),
            }]),
        }];
        assert!(ConfigValidator::validate(&cfg).is_err());
    }

    #[test]
    fn invalid_patch_bytes_no_patches() {
        let mut cfg = minimal_valid();
        cfg.actions.operations = vec![OperationAction {
            when: None,
            operation: "patchBytes".into(),
            source: None,
            target: None,
            files: Some(vec!["Penumbra.exe".into()]),
            optional_files: None,
            pattern: None,
            search: None,
            replacement: None,
            patches: None,
        }];
        assert!(ConfigValidator::validate(&cfg).is_err());
    }
}
