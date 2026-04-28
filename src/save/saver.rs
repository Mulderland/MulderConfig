use std::fs;

use crate::save::SaveData;

pub struct SaveSaver;

impl SaveSaver {
    pub fn save(path: &str, data: &SaveData) -> Result<(), String> {
        let content = serde_json::to_string_pretty(data)
            .map_err(|e| format!("Failed to serialize save: {e}"))?;

        fs::write(path, &content)
            .map_err(|e| format!("Failed to write save file: {e}"))?;

        Ok(())
    }
}
