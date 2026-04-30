pub mod loader;
pub mod saver;
pub mod validator;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Outer map: game title → group selections.
/// Inner map: group name → selected value(s).
/// IndexMap preserves insertion order so the saved JSON mirrors config/UI order.
pub type GroupSelections = IndexMap<String, SaveValue>;
pub type SaveData = HashMap<String, GroupSelections>;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum SaveValue {
    Single(String),
    Multiple(Vec<String>),
}
