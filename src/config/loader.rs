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
