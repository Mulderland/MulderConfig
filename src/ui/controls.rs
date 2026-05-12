use crate::{
    config::model::WhenGroup,
    config::when_resolver::{SelectionValue, Selections, match_when},
    save::{GroupSelections, SaveValue},
};
use indexmap::IndexMap;
use native_windows_gui as nwg;

pub struct RadioItem {
    pub value: String,
    pub disabled_when: Option<Vec<WhenGroup>>,
    pub ctrl: nwg::RadioButton,
}

pub struct CheckItem {
    pub value: String,
    pub disabled_when: Option<Vec<WhenGroup>>,
    pub ctrl: nwg::CheckBox,
}

pub enum Group {
    Radios { name: String, items: Vec<RadioItem> },
    Checks { name: String, items: Vec<CheckItem> },
}

fn should_remove_radio_group_selection(should_disable: bool, was_checked: bool) -> bool {
    should_disable && was_checked
}

pub fn load_saved_state(selections: &GroupSelections, groups: &[Group]) {
    for group in groups {
        match group {
            Group::Radios { name, items } => {
                for item in items {
                    item.ctrl.set_check_state(nwg::RadioButtonState::Unchecked);
                }
                if let Some(SaveValue::Single(val)) = selections.get(name) {
                    for item in items {
                        if item.value.eq_ignore_ascii_case(val) {
                            item.ctrl.set_check_state(nwg::RadioButtonState::Checked);
                            break;
                        }
                    }
                }
            }
            Group::Checks { name, items } => {
                let checked_vals: Vec<&str> = selections
                    .get(name)
                    .and_then(|v| {
                        if let SaveValue::Multiple(list) = v {
                            Some(list.iter().map(|s| s.as_str()).collect())
                        } else {
                            None
                        }
                    })
                    .unwrap_or_default();
                for item in items {
                    let state = if checked_vals
                        .iter()
                        .any(|v| v.eq_ignore_ascii_case(&item.value))
                    {
                        nwg::CheckBoxState::Checked
                    } else {
                        nwg::CheckBoxState::Unchecked
                    };
                    item.ctrl.set_check_state(state);
                }
            }
        }
    }
}

pub fn is_config_complete(groups: &[Group]) -> bool {
    groups.iter().all(|g| match g {
        Group::Radios { items, .. } => items
            .iter()
            .any(|i| i.ctrl.check_state() == nwg::RadioButtonState::Checked),
        Group::Checks { .. } => true,
    })
}

pub fn collect_selections_for_save(groups: &[Group]) -> GroupSelections {
    let mut map = IndexMap::new();
    for group in groups {
        match group {
            Group::Radios { name, items } => {
                if let Some(item) = items
                    .iter()
                    .find(|i| i.ctrl.check_state() == nwg::RadioButtonState::Checked)
                {
                    map.insert(name.clone(), SaveValue::Single(item.value.clone()));
                }
            }
            Group::Checks { name, items } => {
                let checked: Vec<String> = items
                    .iter()
                    .filter(|i| i.ctrl.check_state() == nwg::CheckBoxState::Checked)
                    .map(|i| i.value.clone())
                    .collect();
                map.insert(name.clone(), SaveValue::Multiple(checked));
            }
        }
    }
    map
}

pub fn apply_constraints(title: &str, groups: &[Group]) {
    // 1. Build current selections from control states
    let mut selections: Selections = Selections::new();
    selections.insert(
        "Title".to_string(),
        SelectionValue::Single(title.to_string()),
    );
    for group in groups {
        match group {
            Group::Radios { name, items } => {
                if let Some(item) = items
                    .iter()
                    .find(|i| i.ctrl.check_state() == nwg::RadioButtonState::Checked)
                {
                    selections.insert(name.clone(), SelectionValue::Single(item.value.clone()));
                }
            }
            Group::Checks { name, items } => {
                let checked: Vec<String> = items
                    .iter()
                    .filter(|i| i.ctrl.check_state() == nwg::CheckBoxState::Checked)
                    .map(|i| i.value.clone())
                    .collect();
                selections.insert(name.clone(), SelectionValue::Multiple(checked));
            }
        }
    }

    // 2. Apply disabled_when to each item, updating selections in place
    // so cascading constraints (e.g. MSAA depends on dgVoodoo2) work correctly.
    for group in groups {
        match group {
            Group::Radios { name, items } => {
                for item in items {
                    if let Some(when) = &item.disabled_when {
                        let should_disable = match_when(when, &selections);
                        item.ctrl.set_enabled(!should_disable);
                        if should_disable {
                            let was_checked =
                                item.ctrl.check_state() == nwg::RadioButtonState::Checked;
                            item.ctrl.set_check_state(nwg::RadioButtonState::Unchecked);
                            // Remove from selections only if the disabled item was the selected value.
                            if should_remove_radio_group_selection(should_disable, was_checked) {
                                selections.remove(name);
                            }
                        }
                    }
                }
            }
            Group::Checks { name, items } => {
                for item in items {
                    if let Some(when) = &item.disabled_when {
                        let should_disable = match_when(when, &selections);
                        item.ctrl.set_enabled(!should_disable);
                        if should_disable {
                            item.ctrl.set_check_state(nwg::CheckBoxState::Unchecked);
                            // Remove this value from the Multiple list in selections
                            if let Some(SelectionValue::Multiple(list)) = selections.get_mut(name) {
                                list.retain(|v| !v.eq_ignore_ascii_case(&item.value));
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::should_remove_radio_group_selection;

    #[test]
    fn keeps_selection_when_disabled_radio_was_not_checked() {
        assert!(!should_remove_radio_group_selection(true, false));
    }

    #[test]
    fn removes_selection_when_disabled_radio_was_checked() {
        assert!(should_remove_radio_group_selection(true, true));
    }

    #[test]
    fn keeps_selection_when_radio_remains_enabled() {
        assert!(!should_remove_radio_group_selection(false, true));
        assert!(!should_remove_radio_group_selection(false, false));
    }
}
