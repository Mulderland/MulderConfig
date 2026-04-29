use std::path::{Path, PathBuf};

use crate::config::model::ConfigModel;
use crate::config::when_resolver::{match_when, Selections};

use super::exe_replacer;

pub fn launch(config: &ConfigModel, selected: &Selections) -> Result<(), String> {
    let mut exe = exe_replacer::get_default_launch_exe(config);
    let mut work_dir = exe_dir();
    let mut wait = false;
    let mut args: Vec<String> = Vec::new();

    for rule in &config.actions.launch {
        if let Some(when) = &rule.when {
            if !match_when(when, selected) {
                continue;
            }
        }
        // Last match wins for exec
        if let Some(exec) = &rule.exec {
            exe = resolve_path(&exec.name);
            work_dir = resolve_path(&exec.work_dir);
            wait = exec.wait.unwrap_or(false);
        }
        // Cumulative args
        if let Some(rule_args) = &rule.args {
            for a in rule_args {
                if !a.is_empty() {
                    args.push(a.clone());
                }
            }
        }
    }

    if !exe.exists() {
        return Err(format!("Executable not found: {}", exe.display()));
    }

    let mut child = std::process::Command::new(&exe)
        .current_dir(&work_dir)
        .args(&args)
        .spawn()
        .map_err(|e| format!("Failed to launch '{}': {e}", exe.display()))?;

    if wait {
        child.wait().map_err(|e| format!("Process wait failed: {e}"))?;
    }

    Ok(())
}

fn resolve_path(path: &str) -> PathBuf {
    let p = Path::new(path);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        exe_dir().join(p)
    }
}

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}
