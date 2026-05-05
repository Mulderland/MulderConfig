use crate::config::model::ConfigModel;
use crate::save::{GroupSelections, SaveData};

pub struct AppContext {
    pub config: ConfigModel,
    pub save_data: SaveData,
    pub save_path: String,
    pub active_title: String,
    pub selections: GroupSelections,
}

impl AppContext {
    pub fn new(
        config: ConfigModel,
        save_data: SaveData,
        save_path: String,
        active_title: String,
    ) -> Self {
        let selections = save_data.get(&active_title).cloned().unwrap_or_default();
        AppContext {
            config,
            save_data,
            save_path,
            active_title,
            selections,
        }
    }

    /// Switch the active addon/game and resolve the matching saved selections.
    pub fn switch_addon(&mut self, title: String) {
        self.selections = self.save_data.get(&title).cloned().unwrap_or_default();
        self.active_title = title;
    }

    /// Persist the current UI selections into save_data under active_title.
    pub fn save_selections(&mut self, selections: GroupSelections) {
        self.selections = selections.clone();
        self.save_data.insert(self.active_title.clone(), selections);
    }
}
