use std::collections::HashMap;

use crate::config::model::WhenGroup;

/// Runtime selection value: single string (radio) or list of strings (checkboxes).
#[derive(Debug, Clone)]
pub enum SelectionValue {
    Single(String),
    Multiple(Vec<String>),
}

impl From<String> for SelectionValue {
    fn from(s: String) -> Self {
        SelectionValue::Single(s)
    }
}

impl From<Vec<String>> for SelectionValue {
    fn from(v: Vec<String>) -> Self {
        SelectionValue::Multiple(v)
    }
}

pub type Selections = HashMap<String, SelectionValue>;

#[derive(Debug, PartialEq)]
enum ConditionOperator {
    Equals,
    NotEquals,
    Contains,
    NotContains,
}

fn parse_key(raw_key: &str) -> (ConditionOperator, &str) {
    if let Some(s) = raw_key.strip_prefix("!*") {
        (ConditionOperator::NotContains, s)
    } else if let Some(s) = raw_key.strip_prefix('*') {
        (ConditionOperator::Contains, s)
    } else if let Some(s) = raw_key.strip_prefix('!') {
        (ConditionOperator::NotEquals, s)
    } else {
        (ConditionOperator::Equals, raw_key)
    }
}

fn contains_ignore_case(actual: &str, expected: &str) -> bool {
    actual.to_lowercase().contains(&expected.to_lowercase())
}

fn equals_ignore_case(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn is_null_or_empty_selection(value: Option<&SelectionValue>) -> bool {
    match value {
        None => true,
        Some(SelectionValue::Multiple(v)) => v.is_empty(),
        Some(_) => false,
    }
}

fn is_value_match(value: &SelectionValue, expected: &str, op: &ConditionOperator) -> bool {
    match value {
        SelectionValue::Multiple(list) => match op {
            ConditionOperator::Contains => list.iter().any(|v| contains_ignore_case(v, expected)),
            ConditionOperator::NotContains => {
                !list.iter().any(|v| contains_ignore_case(v, expected))
            }
            ConditionOperator::NotEquals => !list.iter().any(|v| equals_ignore_case(v, expected)),
            ConditionOperator::Equals => list.iter().any(|v| equals_ignore_case(v, expected)),
        },
        SelectionValue::Single(actual) => match op {
            ConditionOperator::Contains => contains_ignore_case(actual, expected),
            ConditionOperator::NotContains => !contains_ignore_case(actual, expected),
            ConditionOperator::NotEquals => !equals_ignore_case(actual, expected),
            ConditionOperator::Equals => equals_ignore_case(actual, expected),
        },
    }
}

fn is_group_match(group: &WhenGroup, selected: &Selections) -> bool {
    for (raw_key, expected) in group {
        let (op, key) = parse_key(raw_key);
        let selected_value = selected.get(key);

        // Special case: expected is "" with Equals => "nothing selected" (empty checkbox list)
        if op == ConditionOperator::Equals && expected.is_empty() {
            if is_null_or_empty_selection(selected_value) {
                continue;
            }
            return false;
        }

        // Missing key:
        // - NotEquals / NotContains => considered true
        // - Equals / Contains => cannot match
        match selected_value {
            None => {
                if op == ConditionOperator::NotEquals || op == ConditionOperator::NotContains {
                    continue;
                }
                return false;
            }
            Some(value) => {
                if !is_value_match(value, expected, &op) {
                    return false;
                }
            }
        }
    }

    true
}

/// Returns true if any WhenGroup matches the current selections (OR of ANDs).
/// An empty groups slice means "always apply".
pub fn match_when(groups: &[WhenGroup], selected: &Selections) -> bool {
    if groups.is_empty() {
        return true;
    }

    groups.iter().any(|group| is_group_match(group, selected))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sel(items: &[(&str, SelectionValue)]) -> Selections {
        items
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect()
    }

    fn single(s: &str) -> SelectionValue {
        SelectionValue::Single(s.to_string())
    }

    fn multi(items: &[&str]) -> SelectionValue {
        SelectionValue::Multiple(items.iter().map(|s| s.to_string()).collect())
    }

    fn when(groups: &[&[(&str, &str)]]) -> Vec<WhenGroup> {
        groups
            .iter()
            .map(|group| {
                group
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn empty_when_always_matches() {
        assert!(match_when(&[], &Selections::new()));
    }

    #[test]
    fn and_all_conditions_match_succeeds() {
        let groups = when(&[&[("Renderer", "DX9"), ("HDR", "Enabled")]]);
        let selected = sel(&[("Renderer", single("DX9")), ("HDR", single("Enabled"))]);
        assert!(match_when(&groups, &selected));
    }

    #[test]
    fn and_one_condition_miss_fails() {
        let groups = when(&[&[("Renderer", "DX9"), ("HDR", "Enabled")]]);
        let selected = sel(&[("Renderer", single("DX11")), ("HDR", single("Enabled"))]);
        assert!(!match_when(&groups, &selected));
    }

    #[test]
    fn and_no_condition_matches_fails() {
        let groups = when(&[&[("Renderer", "DX9"), ("HDR", "Enabled")]]);
        let selected = sel(&[("Renderer", single("DX11")), ("HDR", single("Disabled"))]);
        assert!(!match_when(&groups, &selected));
    }

    #[test]
    fn or_all_groups_match_succeeds() {
        let groups = when(&[&[("Resolution", "2560x1440")], &[("Renderer", "DXVK")]]);
        let selected = sel(&[
            ("Resolution", single("2560x1440")),
            ("Renderer", single("DXVK")),
        ]);
        assert!(match_when(&groups, &selected));
    }

    #[test]
    fn or_one_group_matches_succeeds() {
        let groups = when(&[&[("Resolution", "2560x1440")], &[("Renderer", "DXVK")]]);
        let selected = sel(&[("Renderer", single("DXVK"))]);
        assert!(match_when(&groups, &selected));
    }

    #[test]
    fn or_no_group_matches_fails() {
        let groups = when(&[&[("Resolution", "2560x1440")], &[("Renderer", "DXVK")]]);
        let selected = sel(&[
            ("Resolution", single("1920x1080")),
            ("Renderer", single("D3D9")),
        ]);
        assert!(!match_when(&groups, &selected));
    }

    #[test]
    fn or_of_and_groups_mixed_example_succeeds() {
        // (*Resolution contains "1920x" AND Renderer == "DXVK")  OR  (!FOV Modifier != "None")
        let groups = when(&[
            &[("*Resolution", "1920x"), ("Renderer", "DXVK")],
            &[("!FOV Modifier", "None")],
        ]);
        // First group fails (Renderer != DXVK), second succeeds => OR => true
        let selected = sel(&[
            ("Resolution", single("1920x1080")),
            ("Renderer", single("D3D9")),
            ("FOV Modifier", single("lower")),
        ]);
        assert!(match_when(&groups, &selected));
    }

    #[test]
    fn not_equals_succeeds() {
        let groups = when(&[&[("!Renderer", "DXVK")]]);
        let selected = sel(&[("Renderer", single("DX9"))]);
        assert!(match_when(&groups, &selected));
    }

    #[test]
    fn not_equals_fails() {
        let groups = when(&[&[("!Resolution", "1920x1080")]]);
        let selected = sel(&[("Resolution", single("1920x1080"))]);
        assert!(!match_when(&groups, &selected));
    }

    #[test]
    fn contains_succeeds() {
        let groups = when(&[&[("*Resolution", "1920x")]]);
        let selected = sel(&[("Resolution", single("1920x1080"))]);
        assert!(match_when(&groups, &selected));
    }

    #[test]
    fn contains_fails() {
        let groups = when(&[&[("*Resolution", "2560x")]]);
        let selected = sel(&[("Resolution", single("1920x1080"))]);
        assert!(!match_when(&groups, &selected));
    }

    #[test]
    fn not_contains_succeeds() {
        let groups = when(&[&[("!*Renderer", "DXVK")]]);
        let selected = sel(&[("Renderer", single("DX9"))]);
        assert!(match_when(&groups, &selected));
    }

    #[test]
    fn not_contains_fails() {
        let groups = when(&[&[("!*Renderer", "DXVK")]]);
        let selected = sel(&[("Renderer", single("Vulkan DXVK Wrapper"))]);
        assert!(!match_when(&groups, &selected));
    }

    #[test]
    fn empty_expected_matches_nothing_selected() {
        let groups = when(&[&[("Switchable Mods", "")]]);
        let selected = sel(&[("Switchable Mods", multi(&[]))]);
        assert!(match_when(&groups, &selected));
    }

    #[test]
    fn list_contains_succeeds() {
        let groups = when(&[&[("*Switchable Mods", "NV")]]);
        let selected = sel(&[("Switchable Mods", multi(&["NVHR", "DXVK"]))]);
        assert!(match_when(&groups, &selected));
    }

    #[test]
    fn list_not_contains_fails() {
        let groups = when(&[&[("!*Switchable Mods", "Vulkan")]]);
        let selected = sel(&[("Switchable Mods", multi(&["NVHR", "Vulkan DXVK Wrapper"]))]);
        assert!(!match_when(&groups, &selected));
    }

    #[test]
    fn missing_key_equals_fails() {
        let groups = when(&[&[("Renderer", "DXVK")]]);
        let selected = sel(&[("Resolution", single("1920x1080"))]);
        assert!(!match_when(&groups, &selected));
    }

    #[test]
    fn missing_key_contains_fails() {
        let groups = when(&[&[("*Renderer", "DX")]]);
        let selected = sel(&[("Resolution", single("1920x1080"))]);
        assert!(!match_when(&groups, &selected));
    }

    #[test]
    fn missing_key_not_equals_succeeds() {
        let groups = when(&[&[("!Renderer", "DXVK")]]);
        let selected = sel(&[("Resolution", single("1920x1080"))]);
        assert!(match_when(&groups, &selected));
    }

    #[test]
    fn missing_key_not_contains_succeeds() {
        let groups = when(&[&[("!*Renderer", "DXVK")]]);
        let selected = sel(&[("Resolution", single("1920x1080"))]);
        assert!(match_when(&groups, &selected));
    }

    #[test]
    fn case_insensitive_equals_and_contains_work() {
        let groups = when(&[&[("Renderer", "dxvk"), ("*Resolution", "1920X")]]);
        let selected = sel(&[
            ("Renderer", single("DXVK")),
            ("Resolution", single("1920x1080")),
        ]);
        assert!(match_when(&groups, &selected));
    }

    #[test]
    fn case_insensitive_not_equals_and_not_contains_work() {
        let groups = when(&[&[("!Renderer", "dxvk"), ("!*Resolution", "(21/9)")]]);
        let selected = sel(&[
            ("Renderer", single("DX9")),
            ("Resolution", single("1920x1080 (16/9)")),
        ]);
        assert!(match_when(&groups, &selected));
    }

    #[test]
    fn hitman_window_mode_not_disabled_when_ui_scaling_is_x1() {
        let groups = when(&[&[("!UI Scaling (Direct3D only)", "x1 (default)")]]);
        let selected = sel(&[("UI Scaling (Direct3D only)", single("x1 (default)"))]);
        assert!(!match_when(&groups, &selected));
    }

    #[test]
    fn hitman_window_mode_disabled_when_ui_scaling_key_is_missing() {
        let groups = when(&[&[("!UI Scaling (Direct3D only)", "x1 (default)")]]);
        let selected = sel(&[("Resolution", single("Desktop (automatic)"))]);
        assert!(match_when(&groups, &selected));
    }
}
