pub mod exe_replacer;
pub mod file_ops;
pub mod launcher;

use crate::config::when_resolver::{SelectionValue, Selections};
use crate::context::AppContext;
use crate::save::SaveValue;

/// Converts the save-format selections (+ injects "Title") into WhenResolver selections.
fn to_selections(ctx: &AppContext) -> Selections {
    let mut sel = Selections::new();
    sel.insert(
        "Title".to_string(),
        SelectionValue::Single(ctx.active_title.clone()),
    );
    for (k, v) in &ctx.selections {
        let sv = match v {
            SaveValue::Single(s) => SelectionValue::Single(s.clone()),
            SaveValue::Multiple(v) => SelectionValue::Multiple(v.clone()),
        };
        sel.insert(k.clone(), sv);
    }
    sel
}

/// Runs file operations and (if needed) replaces the exe.
/// Returns a list of error messages (empty = success).
/// Called by both the Apply button and the `-apply` CLI argument.
pub fn apply(ctx: &AppContext) -> Vec<String> {
    let selected = to_selections(ctx);
    let mut errors = file_ops::execute_operations(&ctx.config.actions.operations, &selected);
    if !ctx.config.actions.launch.is_empty()
        && !exe_replacer::is_replaced(&ctx.config)
        && let Err(e) = exe_replacer::replace(&ctx.config)
    {
        errors.push(e);
    }
    errors
}

/// Resolves launch rules and starts the game process.
/// Called by `Mode::Launch` (when Steam launches the replaced exe).
pub fn launch(ctx: &AppContext) {
    let selected = to_selections(ctx);
    if let Err(e) = launcher::launch(&ctx.config, &selected) {
        crate::ui::error::warn(&e);
    }
}
