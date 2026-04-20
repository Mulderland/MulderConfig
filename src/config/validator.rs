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
                }
            }
        }

        // ACTIONS
        if config.actions.launch.is_empty() && config.actions.operations.is_empty() {
            return Err("At least one action is required".into());
        }

        Ok(())
    }
}
