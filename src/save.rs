pub mod loader;
pub mod saver;
pub mod validator;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub type SaveData = HashMap<String, HashMap<String, SaveValue>>;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum SaveValue {
    Single(String),
    Multiple(Vec<String>),
}
