use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigModel {
    pub game: Game,
    pub addons: Option<Vec<Addon>>,
    pub option_groups: Vec<OptionGroup>,
    pub actions: ActionRoot,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub title: String,
    pub original_exe: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Addon {
    pub title: String,
    pub steam_id: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum OptionGroupType {
    RadioGroup,
    CheckboxGroup,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionGroup {
    pub name: String,

    #[serde(alias = "type")]
    pub kind: OptionGroupType,

    pub radios: Option<Vec<Radio>>,
    pub checkboxes: Option<Vec<Checkbox>>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Radio {
    pub value: String,
    pub disabled_when: Option<Vec<WhenGroup>>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Checkbox {
    pub value: String,
    pub disabled_when: Option<Vec<WhenGroup>>,
}

pub type WhenGroup = IndexMap<String, String>;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionRoot {
    #[serde(default)]
    pub launch: Vec<LaunchAction>,
    #[serde(default)]
    pub operations: Vec<OperationAction>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchAction {
    pub when: Option<Vec<WhenGroup>>,
    pub exec: Option<ExecSpec>,
    pub args: Option<Vec<String>>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecSpec {
    pub name: String,
    pub work_dir: String,
    pub wait: Option<bool>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationAction {
    pub when: Option<Vec<WhenGroup>>,
    pub operation: String,
    pub source: Option<String>,
    pub target: Option<String>,
    pub files: Option<Vec<String>>,
    pub optional_files: Option<Vec<String>>,
    pub pattern: Option<String>,
    pub search: Option<String>,
    pub replacement: Option<String>,
    pub patches: Option<Vec<BytePatch>>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BytePatch {
    pub offset: Option<String>,
    pub search: Option<String>,
    pub expected_matches: Option<u32>,
    pub bytes: String,
}
