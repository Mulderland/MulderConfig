use std::os::windows::io::AsRawHandle;
use windows_sys::Win32::Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION};

use std::path::{Path, PathBuf};

use crate::config::model::ConfigModel;

pub struct ExePaths {
    pub original: PathBuf, // Game.exe (may be the hard link after replacement)
    pub backup: PathBuf,   // Game_o.exe
    pub launcher: PathBuf, // MulderConfig.exe
}

pub fn get_paths(config: &ConfigModel) -> ExePaths {
    let base = exe_dir();
    let original = base.join(&config.game.original_exe);
    let stem = Path::new(&config.game.original_exe)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let ext = Path::new(&config.game.original_exe)
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let backup = base.join(format!("{stem}_o{ext}"));
    let launcher = std::env::current_exe().unwrap();
    ExePaths { original, backup, launcher }
}

/// Returns true when Game.exe and MulderConfig.exe are the same file (hard link).
pub fn is_replaced(config: &ConfigModel) -> bool {
    let paths = get_paths(config);
    if !paths.original.exists() || !paths.launcher.exists() {
        return false;
    }
    same_file(&paths.original, &paths.launcher).unwrap_or(false)
}

fn same_file(a: &Path, b: &Path) -> std::io::Result<bool> {
    let fa = std::fs::File::open(a)?;
    let fb = std::fs::File::open(b)?;
    unsafe {
        let mut ia: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed();
        let mut ib: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed();
        if GetFileInformationByHandle(fa.as_raw_handle() as _, &mut ia) == 0
            || GetFileInformationByHandle(fb.as_raw_handle() as _, &mut ib) == 0
        {
            return Err(std::io::Error::last_os_error());
        }
        Ok(ia.dwVolumeSerialNumber == ib.dwVolumeSerialNumber
            && ia.nFileIndexHigh == ib.nFileIndexHigh
            && ia.nFileIndexLow == ib.nFileIndexLow)
    }
}

/// Replaces Game.exe with a hard link to MulderConfig.exe.
/// Original Game.exe is renamed to Game_o.exe.
pub fn replace(config: &ConfigModel) -> Result<(), String> {
    let paths = get_paths(config);
    if !paths.original.exists() {
        return Err(format!("Original exe not found: {}", paths.original.display()));
    }
    if !paths.launcher.exists() {
        return Err(format!("Launcher not found: {}", paths.launcher.display()));
    }
    // Step 1: rename original → backup
    // Remove stale backup first — fs::rename on Windows fails if destination exists.
    // This handles the case where Steam updated Game.exe after a previous apply.
    if paths.backup.exists() {
        std::fs::remove_file(&paths.backup)
            .map_err(|e| format!("Failed to remove stale backup '{}': {e}", paths.backup.display()))?;
    }
    std::fs::rename(&paths.original, &paths.backup)
        .map_err(|e| format!("Failed to rename '{}' to '{}': {e}",
            paths.original.display(), paths.backup.display()))?;
    // Step 2: hard link MulderConfig.exe → original slot
    std::fs::hard_link(&paths.launcher, &paths.original)
        .map_err(|e| {
            // Try to restore original on failure
            let _ = std::fs::rename(&paths.backup, &paths.original);
            format!("Failed to create hard link: {e}")
        })?;
    Ok(())
}

/// Returns the path of the actual game executable to launch.
/// After replacement: Game_o.exe; otherwise: Game.exe.
pub fn get_default_launch_exe(config: &ConfigModel) -> PathBuf {
    let paths = get_paths(config);
    if is_replaced(config) && paths.backup.exists() {
        paths.backup
    } else {
        paths.original
    }
}

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}
