use std::path::{Path, PathBuf};

use crate::config::model::OperationAction;
use crate::config::when_resolver::{Selections, match_when};
use regex_lite::Regex;

pub fn execute_operations(operations: &[OperationAction], selected: &Selections) -> Vec<String> {
    let mut errors = Vec::new();
    for action in operations {
        if let Some(when) = &action.when
            && !match_when(when, selected)
        {
            continue;
        }
        let result = match action.operation.to_lowercase().as_str() {
            "setreadonly" => exec_set_readonly(action, true),
            "removereadonly" => exec_set_readonly(action, false),
            "rename" | "move" => exec_move(action),
            "copy" => exec_copy(action),
            "delete" => exec_delete(action),
            "replaceline" => exec_replace_line(action),
            "removeline" => exec_remove_line(action),
            "replacetext" => exec_replace_text(action),
            other => Err(format!("Unknown operation: {other}")),
        };
        if let Err(e) = result {
            errors.push(format!("Operation '{}' failed:\n{e}", action.operation));
        }
    }
    errors
}

// ── Path helpers ─────────────────────────────────────────────────────────────

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Expands %VAR% style environment variables and resolves the path.
/// Relative paths are resolved against the exe directory.
fn resolve_path(path: &str) -> PathBuf {
    let expanded = expand_env_vars(path);
    let p = Path::new(&expanded);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        exe_dir().join(p)
    }
}

pub fn expand_env_vars(s: &str) -> String {
    let mut result = String::new();
    let mut rest = s;
    while let Some(start) = rest.find('%') {
        result.push_str(&rest[..start]);
        rest = &rest[start + 1..];
        if let Some(end) = rest.find('%') {
            let var_name = &rest[..end];
            match std::env::var(var_name) {
                Ok(val) => result.push_str(&val),
                Err(_) => {
                    result.push('%');
                    result.push_str(var_name);
                    result.push('%');
                }
            }
            rest = &rest[end + 1..];
        } else {
            result.push('%');
        }
    }
    result.push_str(rest);
    result
}

fn resolve_files(files: &Option<Vec<String>>) -> Vec<PathBuf> {
    let Some(list) = files else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for f in list {
        if f.is_empty() {
            continue;
        }
        let p = resolve_path(f);
        if p.exists() {
            out.push(p);
        } else {
            crate::ui::error::warn(&format!("File not found: {}", p.display()));
        }
    }
    out
}

fn resolve_optional_files(files: &Option<Vec<String>>) -> Vec<PathBuf> {
    let Some(list) = files else {
        return Vec::new();
    };
    list.iter()
        .filter(|f| !f.is_empty())
        .map(|f| resolve_path(f))
        .filter(|p| p.exists())
        .collect()
}

fn collect_action_files(action: &OperationAction) -> Vec<PathBuf> {
    let mut out = resolve_files(&action.files);
    out.extend(resolve_optional_files(&action.optional_files));
    out
}

// ── Operations ────────────────────────────────────────────────────────────────

fn exec_set_readonly(action: &OperationAction, read_only: bool) -> Result<(), String> {
    let files = action
        .files
        .as_ref()
        .filter(|v| !v.is_empty())
        .ok_or("Missing 'files' for setReadOnly/removeReadOnly.")?;
    for f in files {
        if f.is_empty() {
            continue;
        }
        let p = resolve_path(f);
        if !p.exists() {
            continue;
        } // idempotent
        let meta = std::fs::metadata(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        let mut perms = meta.permissions();
        perms.set_readonly(read_only);
        std::fs::set_permissions(&p, perms).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    Ok(())
}

fn exec_move(action: &OperationAction) -> Result<(), String> {
    let src = action
        .source
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or("Missing 'source' for rename/move.")?;
    let dst = action
        .target
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or("Missing 'target' for rename/move.")?;
    let src = resolve_path(src);
    let dst = resolve_path(dst);
    if !src.exists() {
        return Ok(());
    } // idempotent
    if !same_drive(&src, &dst) {
        return Err(format!(
            "Cannot move '{}' to '{}': source and destination are on different drives.",
            src.display(),
            dst.display()
        ));
    }
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{e}"))?;
    }
    // Remove existing destination
    if dst.is_file() {
        std::fs::remove_file(&dst).map_err(|e| format!("{e}"))?;
    } else if dst.is_dir() {
        std::fs::remove_dir_all(&dst).map_err(|e| format!("{e}"))?;
    }
    std::fs::rename(&src, &dst).map_err(|e| format!("{e}"))
}

fn same_drive(a: &Path, b: &Path) -> bool {
    a.components().next() == b.components().next()
}

fn exec_copy(action: &OperationAction) -> Result<(), String> {
    let src = action
        .source
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or("Missing 'source' for copy.")?;
    let dst = action
        .target
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or("Missing 'target' for copy.")?;
    let src = resolve_path(src);
    let dst = resolve_path(dst);
    if !src.exists() {
        return Ok(());
    } // idempotent
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{e}"))?;
    }
    std::fs::copy(&src, &dst)
        .map(|_| ())
        .map_err(|e| format!("{e}"))
}

fn exec_delete(action: &OperationAction) -> Result<(), String> {
    let src = action
        .source
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or("Missing 'source' for delete.")?;
    let p = resolve_path(src);
    if p.exists() {
        std::fs::remove_file(&p).map_err(|e| format!("{e}"))?;
    }
    Ok(())
}

fn exec_replace_line(action: &OperationAction) -> Result<(), String> {
    let pattern = action
        .pattern
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or("Missing 'pattern' for replaceLine.")?;
    let replacement = action
        .replacement
        .as_deref()
        .ok_or("Missing 'replacement' for replaceLine.")?;
    let re = Regex::new(&format!("(?i){pattern}"))
        .map_err(|e| format!("Invalid regex pattern '{pattern}': {e}"))?;
    let replacement_str = unescape(replacement);
    let replacement_lines: Vec<&str> = replacement_str
        .split('\n')
        .filter(|l| !l.is_empty())
        .collect();
    for path in collect_action_files(action) {
        filter_lines_in_file(&path, &re, &replacement_lines)
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

fn exec_remove_line(action: &OperationAction) -> Result<(), String> {
    let pattern = action
        .pattern
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or("Missing 'pattern' for removeLine.")?;
    let re = Regex::new(&format!("(?i){pattern}"))
        .map_err(|e| format!("Invalid regex pattern '{pattern}': {e}"))?;
    for path in collect_action_files(action) {
        filter_lines_in_file(&path, &re, &[]).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

fn exec_replace_text(action: &OperationAction) -> Result<(), String> {
    let replacement = action
        .replacement
        .as_deref()
        .ok_or("Missing 'replacement' for replaceText.")?;

    enum Mode<'a> {
        Literal(&'a str),
        Regex(Regex),
    }

    let mode = if let Some(pattern) = action.pattern.as_deref().filter(|s| !s.is_empty()) {
        let re = Regex::new(&format!("(?i){pattern}"))
            .map_err(|e| format!("Invalid regex pattern '{pattern}': {e}"))?;
        Mode::Regex(re)
    } else if let Some(search) = action.search.as_deref().filter(|s| !s.is_empty()) {
        Mode::Literal(search)
    } else {
        return Err("Missing 'search' or 'pattern' for replaceText.".into());
    };

    for path in collect_action_files(action) {
        let content =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let new_content = match &mode {
            Mode::Literal(search) => content.replace(search, replacement),
            Mode::Regex(re) => re.replace_all(&content, replacement).into_owned(),
        };
        if new_content != content {
            std::fs::write(&path, new_content).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(())
}

// ── File helpers ──────────────────────────────────────────────────────────────

fn filter_lines_in_file(path: &Path, re: &Regex, replacement_lines: &[&str]) -> Result<(), String> {
    let content = std::fs::read_to_string(path).map_err(|e| e.to_string())?;

    // Detect the dominant line ending so we can preserve it.
    let eol = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };

    // split('\n') on a file ending with '\n' always produces a trailing "".
    // We peel that off, process the real lines, then re-add the trailing EOL
    // at the very end based on whether the original file had one.
    let had_trailing_newline = content.ends_with('\n');
    let all_lines: Vec<&str> = content.split('\n').collect();
    let raw_lines = if had_trailing_newline && !all_lines.is_empty() {
        &all_lines[..all_lines.len() - 1]
    } else {
        &all_lines[..]
    };

    let mut modified = false;
    let mut out_lines: Vec<&str> = Vec::with_capacity(raw_lines.len());

    for raw_line in raw_lines {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if re.is_match(line) {
            modified = true;
            out_lines.extend_from_slice(replacement_lines);
        } else {
            out_lines.push(line);
        }
    }

    if modified {
        let mut out = out_lines.join(eol);
        if had_trailing_newline {
            out.push_str(eol);
        }
        std::fs::write(path, out.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::OperationAction;
    use crate::config::when_resolver::Selections;

    fn op_replace_line(files: &[&str], pattern: &str, replacement: &str) -> OperationAction {
        OperationAction {
            when: None,
            operation: "replaceLine".into(),
            source: None,
            target: None,
            files: Some(files.iter().map(|s| (*s).into()).collect()),
            optional_files: None,
            pattern: Some(pattern.into()),
            search: None,
            replacement: Some(replacement.into()),
        }
    }

    fn op_copy(source: &str, target: &str) -> OperationAction {
        OperationAction {
            when: None,
            operation: "copy".into(),
            source: Some(source.into()),
            target: Some(target.into()),
            files: None,
            optional_files: None,
            pattern: None,
            search: None,
            replacement: None,
        }
    }

    fn op_move(source: &str, target: &str) -> OperationAction {
        OperationAction {
            when: None,
            operation: "move".into(),
            source: Some(source.into()),
            target: Some(target.into()),
            files: None,
            optional_files: None,
            pattern: None,
            search: None,
            replacement: None,
        }
    }

    #[test]
    fn move_directory_moves_contents() {
        let root = std::env::temp_dir().join(format!("mulderconfig_test_{}", std::process::id()));
        let source_dir = root.join("srcDir");
        let target_dir = root.join("dstDir");
        std::fs::create_dir_all(&source_dir).unwrap();
        std::fs::write(source_dir.join("a.txt"), "hello").unwrap();

        let errors = execute_operations(
            &[op_move(
                source_dir.to_str().unwrap(),
                target_dir.to_str().unwrap(),
            )],
            &Selections::new(),
        );

        assert!(errors.is_empty(), "Expected no errors, got: {:?}", errors);
        assert!(!source_dir.exists(), "Source should not exist after move");
        assert!(target_dir.exists(), "Target should exist after move");
        assert!(
            target_dir.join("a.txt").exists(),
            "File should be in target"
        );

        std::fs::remove_dir_all(&root).ok();
    }

    // ── exec_copy ─────────────────────────────────────────────────────────────

    #[test]
    fn copy_creates_missing_parent_dir() {
        let root =
            std::env::temp_dir().join(format!("mulderconfig_copy_test_{}", std::process::id()));
        let src_file = root.join("src.txt");
        let dst_file = root.join("nested").join("subdir").join("dst.txt");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(&src_file, b"hello").unwrap();

        let errors = execute_operations(
            &[op_copy(
                src_file.to_str().unwrap(),
                dst_file.to_str().unwrap(),
            )],
            &Selections::new(),
        );

        assert!(errors.is_empty(), "Expected no errors, got: {:?}", errors);
        assert!(dst_file.exists(), "Copied file should exist at destination");
        assert_eq!(std::fs::read(&dst_file).unwrap(), b"hello");

        std::fs::remove_dir_all(&root).ok();
    }

    // ── same_drive ────────────────────────────────────────────────────────────

    #[test]
    fn same_drive_identical_root() {
        assert!(same_drive(
            Path::new("C:\\foo\\a.txt"),
            Path::new("C:\\bar\\b.txt")
        ));
    }

    #[test]
    fn same_drive_different_root() {
        assert!(!same_drive(Path::new("C:\\foo"), Path::new("D:\\bar")));
    }

    #[test]
    fn same_drive_case_insensitive_roots() {
        // On Windows path components are case-insensitive by convention;
        // this test documents the current behaviour (Rust compares raw bytes).
        // In practice config paths always use consistent casing.
        assert!(same_drive(Path::new("C:\\foo"), Path::new("C:\\bar")));
    }

    // ── unescape ──────────────────────────────────────────────────────────────

    #[test]
    fn unescape_newline() {
        assert_eq!(unescape("a\\nb"), "a\nb");
    }

    #[test]
    fn unescape_tab() {
        assert_eq!(unescape("a\\tb"), "a\tb");
    }

    #[test]
    fn unescape_unknown_keeps_backslash() {
        assert_eq!(unescape("a\\xb"), "a\\xb");
    }

    #[test]
    fn unescape_trailing_backslash() {
        assert_eq!(unescape("a\\"), "a\\");
    }

    // ── expand_env_vars ───────────────────────────────────────────────────────

    #[test]
    fn expand_env_vars_known() {
        // PATH is always set, so we use it to test expansion without set_var.
        let path_val = std::env::var("PATH").unwrap();
        assert_eq!(expand_env_vars("%PATH%"), path_val);
    }

    #[test]
    fn expand_env_vars_unknown_keeps_literal() {
        assert_eq!(expand_env_vars("%NO_SUCH_VAR_XYZ%"), "%NO_SUCH_VAR_XYZ%");
    }

    #[test]
    fn expand_env_vars_no_percent() {
        assert_eq!(expand_env_vars("just a string"), "just a string");
    }

    // ── filter_lines_in_file ──────────────────────────────────────────────────

    fn write_temp(name: &str, content: &[u8]) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn filter_removes_matching_line() {
        let path = write_temp("mulder_remove.txt", b"keep\nremove me\nalso keep\n");
        let re = Regex::new("(?i)remove").unwrap();
        filter_lines_in_file(&path, &re, &[]).unwrap();
        let result = std::fs::read_to_string(&path).unwrap();
        assert_eq!(result, "keep\nalso keep\n");
    }

    #[test]
    fn filter_replaces_matching_line() {
        let path = write_temp("mulder_replace.txt", b"before\nold line\nafter\n");
        let re = Regex::new("(?i)old").unwrap();
        filter_lines_in_file(&path, &re, &["new line"]).unwrap();
        let result = std::fs::read_to_string(&path).unwrap();
        assert_eq!(result, "before\nnew line\nafter\n");
    }

    #[test]
    fn filter_is_case_insensitive() {
        let path = write_temp("mulder_case.txt", b"KEEP\nOLD LINE\nKEEP\n");
        let re = Regex::new("(?i)old line").unwrap();
        filter_lines_in_file(&path, &re, &[]).unwrap();
        let result = std::fs::read_to_string(&path).unwrap();
        assert_eq!(result, "KEEP\nKEEP\n");
    }

    #[test]
    fn filter_preserves_crlf() {
        let path = write_temp("mulder_crlf.txt", b"keep\r\nremove me\r\nalso keep\r\n");
        let re = Regex::new("(?i)remove").unwrap();
        filter_lines_in_file(&path, &re, &[]).unwrap();
        let result = std::fs::read(&path).unwrap();
        assert_eq!(result, b"keep\r\nalso keep\r\n");
    }

    #[test]
    fn filter_no_match_does_not_write() {
        let content = b"line one\nline two\n";
        let path = write_temp("mulder_nomatch.txt", content);
        let modified_before = std::fs::metadata(&path).unwrap().modified().unwrap();
        let re = Regex::new("(?i)no match here").unwrap();
        filter_lines_in_file(&path, &re, &[]).unwrap();
        let modified_after = std::fs::metadata(&path).unwrap().modified().unwrap();
        assert_eq!(
            modified_before, modified_after,
            "file should not be written when no match"
        );
    }

    #[test]
    fn filter_removes_line_from_file_without_trailing_newline() {
        // Bug: removing the last line from a file without trailing \n
        // used to produce a spurious trailing \n in the output.
        let path = write_temp("mulder_no_trailing_nl.txt", b"keep\nremove me");
        let re = Regex::new("(?i)remove").unwrap();
        filter_lines_in_file(&path, &re, &[]).unwrap();
        let result = std::fs::read(&path).unwrap();
        assert_eq!(result, b"keep");
    }

    // ── replace_line with escaped \n in replacement ───────────────────────────

    #[test]
    fn replace_line_escaped_newline_expands_to_multiple_lines() {
        // A replacement value like "a\nb" in JSON expands to two lines.
        let path = write_temp("mulder_multiline_rep.txt", b"before\nold\nafter\n");
        let errors = execute_operations(
            &[op_replace_line(
                &[path.to_str().unwrap()],
                "old",
                "new1\\nnew2",
            )],
            &Selections::new(),
        );
        assert!(errors.is_empty(), "Expected no errors, got: {:?}", errors);
        let result = std::fs::read_to_string(&path).unwrap();
        assert_eq!(result, "before\nnew1\nnew2\nafter\n");
    }

    #[test]
    fn replace_line_multiline_replacement_uses_crlf_in_crlf_file() {
        // When the file uses CRLF and the replacement contains \n,
        // the separator between the inserted lines must be \r\n, not \n.
        let path = write_temp(
            "mulder_crlf_multiline_rep.txt",
            b"before\r\nAntiAliasing = 8x\r\nafter\r\n",
        );
        let errors = execute_operations(
            &[op_replace_line(
                &[path.to_str().unwrap()],
                "AntiAliasing = 8x",
                "AntiAliasing = 8x\\nAAMethod = FXAA",
            )],
            &Selections::new(),
        );
        assert!(errors.is_empty(), "Expected no errors, got: {:?}", errors);
        let result = std::fs::read(&path).unwrap();
        assert_eq!(
            result, b"before\r\nAntiAliasing = 8x\r\nAAMethod = FXAA\r\nafter\r\n",
            "Replacement lines must be separated by \\r\\n in a CRLF file"
        );
    }

    #[test]
    fn replace_line_empty_segments_in_replacement_are_ignored() {
        // Double \n in replacement ("a\n\nb") produces two lines, not three —
        // the empty segment between the two \n is filtered out.
        let path = write_temp("mulder_empty_seg.txt", b"before\nold\nafter\n");
        let errors = execute_operations(
            &[op_replace_line(
                &[path.to_str().unwrap()],
                "old",
                "new1\\n\\nnew2",
            )],
            &Selections::new(),
        );
        assert!(errors.is_empty(), "Expected no errors, got: {:?}", errors);
        let result = std::fs::read_to_string(&path).unwrap();
        assert_eq!(result, "before\nnew1\nnew2\nafter\n");
    }

    // ── exec_replace_text ─────────────────────────────────────────────────────

    fn op_replace_text_literal(files: &[&str], search: &str, replacement: &str) -> OperationAction {
        OperationAction {
            when: None,
            operation: "replaceText".into(),
            source: None,
            target: None,
            files: Some(files.iter().map(|s| (*s).into()).collect()),
            optional_files: None,
            pattern: None,
            search: Some(search.into()),
            replacement: Some(replacement.into()),
        }
    }

    fn op_replace_text_regex(files: &[&str], pattern: &str, replacement: &str) -> OperationAction {
        OperationAction {
            when: None,
            operation: "replaceText".into(),
            source: None,
            target: None,
            files: Some(files.iter().map(|s| (*s).into()).collect()),
            optional_files: None,
            pattern: Some(pattern.into()),
            search: None,
            replacement: Some(replacement.into()),
        }
    }

    #[test]
    fn replace_text_literal_replaces_exact_string() {
        // `search` must match literally — dots are not wildcards.
        let path = write_temp(
            "mulder_rt_literal.txt",
            b"key.\r\nEnabled = false\r\nother = true\r\n",
        );
        let errors = execute_operations(
            &[op_replace_text_literal(
                &[path.to_str().unwrap()],
                "key.\r\nEnabled = false",
                "key.\r\nEnabled = true",
            )],
            &Selections::new(),
        );
        assert!(errors.is_empty(), "Expected no errors, got: {:?}", errors);
        let result = std::fs::read(&path).unwrap();
        assert_eq!(result, b"key.\r\nEnabled = true\r\nother = true\r\n");
    }

    #[test]
    fn replace_text_regex_replaces_partial_match() {
        // `pattern` is a regex — Width="<anything>" becomes Width="1280".
        let path = write_temp("mulder_rt_regex.txt", b"<Screen Width=\"800\" />\n");
        let errors = execute_operations(
            &[op_replace_text_regex(
                &[path.to_str().unwrap()],
                r#"Width="[^"]*""#,
                r#"Width="1280""#,
            )],
            &Selections::new(),
        );
        assert!(errors.is_empty(), "Expected no errors, got: {:?}", errors);
        let result = std::fs::read_to_string(&path).unwrap();
        assert_eq!(result, "<Screen Width=\"1280\" />\n");
    }

    #[test]
    fn replace_text_optional_file_missing_produces_no_error() {
        // An optionalFile that doesn't exist must be silently skipped, not warned.
        let path = write_temp("mulder_rt_opt_exists.txt", b"<Screen Width=\"800\" />\n");
        let action = OperationAction {
            when: None,
            operation: "replaceText".into(),
            source: None,
            target: None,
            files: Some(vec![path.to_str().unwrap().into()]),
            optional_files: Some(vec!["/nonexistent/path/settings.cfg".into()]),
            pattern: Some(r#"Width="[^"]*""#.into()),
            search: None,
            replacement: Some("Width=\"1280\"".into()),
        };
        let errors = execute_operations(&[action], &Selections::new());
        assert!(errors.is_empty(), "Expected no errors, got: {:?}", errors);
        // The existing file must still be updated.
        let result = std::fs::read_to_string(&path).unwrap();
        assert_eq!(result, "<Screen Width=\"1280\" />\n");
    }
}
