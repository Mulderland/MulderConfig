use crate::config::model::{ConfigModel, OptionGroupType};
use crate::save::{SaveData, SaveValue};

pub struct SaveValidator;

impl SaveValidator {
    pub fn validate(save: &SaveData, config: &ConfigModel) -> Result<(), String> {
        let game_save = save
            .get(&config.game.title)
            .ok_or_else(|| format!("No save data found for game '{}'", config.game.title))?;

        for group in &config.option_groups {
            let saved = game_save
                .get(&group.name)
                .ok_or_else(|| format!("Missing save entry for option group '{}'", group.name))?;

            match group.kind {
                OptionGroupType::RadioGroup => {
                    let radios = group.radios.as_ref().unwrap();
                    match saved {
                        SaveValue::Single(val) => {
                            if !radios.iter().any(|r| r.value.eq_ignore_ascii_case(val)) {
                                return Err(format!(
                                    "Invalid radio value '{}' for group '{}'",
                                    val, group.name
                                ));
                            }
                        }
                        SaveValue::Multiple(_) => {
                            return Err(format!(
                                "Expected a single value for radio group '{}'",
                                group.name
                            ));
                        }
                    }
                }

                OptionGroupType::CheckboxGroup => {
                    let checkboxes = group.checkboxes.as_ref().unwrap();
                    match saved {
                        SaveValue::Multiple(vals) => {
                            for val in vals {
                                if !checkboxes.iter().any(|c| c.value.eq_ignore_ascii_case(val)) {
                                    return Err(format!(
                                        "Invalid checkbox value '{}' for group '{}'",
                                        val, group.name
                                    ));
                                }
                            }
                        }
                        SaveValue::Single(_) => {
                            return Err(format!(
                                "Expected multiple values for checkbox group '{}'",
                                group.name
                            ));
                        }
                    }
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::*;
    use crate::save::{GroupSelections, SaveValue};

    fn make_config(groups: Vec<OptionGroup>) -> ConfigModel {
        ConfigModel {
            game: Game {
                title: "Test".into(),
                original_exe: "Game.exe".into(),
            },
            addons: None,
            option_groups: groups,
            actions: ActionRoot {
                launch: vec![],
                operations: vec![],
            },
        }
    }

    fn make_save(entries: &[(&str, SaveValue)]) -> SaveData {
        let inner: GroupSelections = entries
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect();
        let mut outer = SaveData::new();
        outer.insert("Test".into(), inner);
        outer
    }

    #[test]
    fn valid_for_valid_radio_choice() {
        let config = make_config(vec![OptionGroup {
            name: "Renderer".into(),
            kind: OptionGroupType::RadioGroup,
            radios: Some(vec![
                Radio {
                    value: "DX9".into(),
                    disabled_when: None,
                },
                Radio {
                    value: "DX11".into(),
                    disabled_when: None,
                },
            ]),
            checkboxes: None,
        }]);
        let save = make_save(&[("Renderer", SaveValue::Single("DX9".into()))]);
        assert!(SaveValidator::validate(&save, &config).is_ok());
    }

    #[test]
    fn err_when_group_does_not_exist_in_save() {
        // NOTE: The C# validator iterates save entries and fails when a key is not in config.
        // The Rust validator iterates config groups and fails when a group is missing from save.
        // Both return an error, but for symmetric reasons.
        let config = make_config(vec![OptionGroup {
            name: "Renderer".into(),
            kind: OptionGroupType::RadioGroup,
            radios: Some(vec![Radio {
                value: "DX9".into(),
                disabled_when: None,
            }]),
            checkboxes: None,
        }]);
        let save = make_save(&[("OldGroup", SaveValue::Single("Whatever".into()))]);
        assert!(SaveValidator::validate(&save, &config).is_err());
    }

    #[test]
    fn err_when_radio_value_does_not_exist() {
        let config = make_config(vec![OptionGroup {
            name: "Renderer".into(),
            kind: OptionGroupType::RadioGroup,
            radios: Some(vec![Radio {
                value: "DX9".into(),
                disabled_when: None,
            }]),
            checkboxes: None,
        }]);
        let save = make_save(&[("Renderer", SaveValue::Single("DX12".into()))]);
        assert!(SaveValidator::validate(&save, &config).is_err());
    }

    #[test]
    fn valid_for_valid_checkbox_choices() {
        let config = make_config(vec![OptionGroup {
            name: "Mods".into(),
            kind: OptionGroupType::CheckboxGroup,
            radios: None,
            checkboxes: Some(vec![
                Checkbox {
                    value: "A".into(),
                    disabled_when: None,
                },
                Checkbox {
                    value: "B".into(),
                    disabled_when: None,
                },
                Checkbox {
                    value: "C".into(),
                    disabled_when: None,
                },
            ]),
        }]);
        let save = make_save(&[("Mods", SaveValue::Multiple(vec!["A".into(), "C".into()]))]);
        assert!(SaveValidator::validate(&save, &config).is_ok());
    }

    #[test]
    fn err_when_checkbox_value_does_not_exist() {
        let config = make_config(vec![OptionGroup {
            name: "Mods".into(),
            kind: OptionGroupType::CheckboxGroup,
            radios: None,
            checkboxes: Some(vec![Checkbox {
                value: "A".into(),
                disabled_when: None,
            }]),
        }]);
        let save = make_save(&[("Mods", SaveValue::Multiple(vec!["A".into(), "B".into()]))]);
        assert!(SaveValidator::validate(&save, &config).is_err());
    }

    #[test]
    fn valid_when_radio_value_differs_only_in_case() {
        let config = make_config(vec![OptionGroup {
            name: "Renderer".into(),
            kind: OptionGroupType::RadioGroup,
            radios: Some(vec![
                Radio {
                    value: "DX9".into(),
                    disabled_when: None,
                },
                Radio {
                    value: "DX11".into(),
                    disabled_when: None,
                },
            ]),
            checkboxes: None,
        }]);
        let save = make_save(&[("Renderer", SaveValue::Single("dx9".into()))]);
        assert!(SaveValidator::validate(&save, &config).is_ok());
    }

    #[test]
    fn valid_when_checkbox_value_differs_only_in_case() {
        let config = make_config(vec![OptionGroup {
            name: "Mods".into(),
            kind: OptionGroupType::CheckboxGroup,
            radios: None,
            checkboxes: Some(vec![
                Checkbox {
                    value: "ModA".into(),
                    disabled_when: None,
                },
                Checkbox {
                    value: "ModB".into(),
                    disabled_when: None,
                },
            ]),
        }]);
        let save = make_save(&[(
            "Mods",
            SaveValue::Multiple(vec!["moda".into(), "MODB".into()]),
        )]);
        assert!(SaveValidator::validate(&save, &config).is_ok());
    }

    #[test]
    fn err_for_wrong_types() {
        let config = make_config(vec![
            OptionGroup {
                name: "Renderer".into(),
                kind: OptionGroupType::RadioGroup,
                radios: Some(vec![Radio {
                    value: "DX9".into(),
                    disabled_when: None,
                }]),
                checkboxes: None,
            },
            OptionGroup {
                name: "Mods".into(),
                kind: OptionGroupType::CheckboxGroup,
                radios: None,
                checkboxes: Some(vec![Checkbox {
                    value: "A".into(),
                    disabled_when: None,
                }]),
            },
        ]);

        // Multiple for radioGroup → error
        let save1 = make_save(&[("Renderer", SaveValue::Multiple(vec!["DX9".into()]))]);
        assert!(SaveValidator::validate(&save1, &config).is_err());

        // Single for checkboxGroup → error
        let save2 = make_save(&[("Mods", SaveValue::Single("A".into()))]);
        assert!(SaveValidator::validate(&save2, &config).is_err());
    }
}
