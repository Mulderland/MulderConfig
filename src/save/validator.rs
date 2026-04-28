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
                            if !radios.iter().any(|r| &r.value == val) {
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
                                if !checkboxes.iter().any(|c| &c.value == val) {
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
