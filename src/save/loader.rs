use std::fs;

use crate::save::SaveData;

pub struct SaveLoader;

impl SaveLoader {
    pub fn load(path: &str) -> Result<SaveData, String> {
        let content = fs::read_to_string(path)
            .map_err(|e| format!("Failed to read save file: {e}"))?;

        let save: SaveData = serde_json::from_str(&content)
            .map_err(|e| format!("Invalid save JSON: {e}"))?;

        Ok(save)
    }
}
