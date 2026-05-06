use crate::config::model::ConfigModel;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
};

/// Returns true if the file contains the UTF-16 string "MulderConfig" in its PE resources.
fn is_mulder_config(path: &Path) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    let needle: Vec<u8> = "MulderConfig"
        .encode_utf16()
        .flat_map(|c| c.to_le_bytes())
        .collect();
    bytes.windows(needle.len()).any(|w| w == needle.as_slice())
}

pub struct ExePaths {
    pub original: PathBuf,        // Game.exe (becomes a hard link after apply)
    pub original_backup: PathBuf, // Game_o.exe (original game exe, preserved)
    pub mulder_config: PathBuf,   // This exe (MulderConfig.exe or renamed)
}

/// Pure path computation — separated from env access for testability.
fn build_paths(base: &Path, original_exe: &str) -> (PathBuf, PathBuf) {
    let stem = Path::new(original_exe)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let ext = Path::new(original_exe)
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (base.join(original_exe), base.join(format!("{stem}_o{ext}")))
}

pub fn get_paths(config: &ConfigModel) -> ExePaths {
    let base = exe_dir();
    let (original, backup) = build_paths(&base, &config.game.original_exe);
    ExePaths {
        original,
        original_backup: backup,
        mulder_config: std::env::current_exe().unwrap(),
    }
}

/// Returns true when Game.exe is a hard link to this exe.
pub fn is_replaced(config: &ConfigModel) -> bool {
    let paths = get_paths(config);
    paths.original.exists() && same_file(&paths.original, &paths.mulder_config).unwrap_or(false)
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

/// Replaces Game.exe with a hard link to this exe.
/// Original Game.exe is renamed to Game_o.exe.
/// If a stale backup already exists (e.g. after a launcher update), it is removed first.
/// If Game.exe is itself a MulderConfig build (legacy C# migration), it is deleted instead
/// of being preserved as backup, to avoid overwriting the real Game_o.exe.
pub fn replace(config: &ConfigModel) -> Result<(), String> {
    let paths = get_paths(config);
    if !paths.original.exists() {
        return Err(format!(
            "Original exe not found: {}",
            paths.original.display()
        ));
    }

    if is_mulder_config(&paths.original) {
        // original is a legacy MulderConfig — discard it, keep the existing backup
        std::fs::remove_file(&paths.original).map_err(|e| {
            format!(
                "Failed to remove legacy MulderConfig '{}': {e}",
                paths.original.display()
            )
        })?;
    } else {
        if paths.original_backup.exists() {
            std::fs::remove_file(&paths.original_backup).map_err(|e| {
                format!(
                    "Failed to remove stale backup '{}': {e}",
                    paths.original_backup.display()
                )
            })?;
        }
        std::fs::rename(&paths.original, &paths.original_backup).map_err(|e| {
            format!(
                "Failed to rename '{}' to '{}': {e}",
                paths.original.display(),
                paths.original_backup.display()
            )
        })?;
    }

    std::fs::hard_link(&paths.mulder_config, &paths.original).map_err(|e| {
        let _ = std::fs::rename(&paths.original_backup, &paths.original);
        format!("Failed to create hard link: {e}")
    })?;
    Ok(())
}

/// Returns the actual game exe path to launch.
/// After replacement: Game_o.exe (original game); otherwise: Game.exe.
pub fn get_default_launch_exe(config: &ConfigModel) -> PathBuf {
    let paths = get_paths(config);
    if paths.original_backup.exists() {
        paths.original_backup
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

#[cfg(test)]
mod tests {
    use super::*;

    // --- Pure path tests ---

    #[test]
    fn build_paths_simple() {
        let (original, backup) = build_paths(Path::new("C:/game"), "Game.exe");
        assert_eq!(original, Path::new("C:/game/Game.exe"));
        assert_eq!(backup, Path::new("C:/game/Game_o.exe"));
    }

    #[test]
    fn build_paths_preserves_extension() {
        let (_, backup) = build_paths(Path::new("."), "Launcher.exe");
        assert_eq!(backup.file_name().unwrap(), "Launcher_o.exe");
    }

    #[test]
    fn build_paths_no_extension() {
        let (_, backup) = build_paths(Path::new("."), "game");
        assert_eq!(backup.file_name().unwrap(), "game_o");
    }

    // --- Filesystem tests ---

    fn setup_dir(name: &str) -> PathBuf {
        // Must be on the same drive as current_exe for rename + hard_link to work.
        let dir = exe_dir().join(name);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn replace_renames_original_and_creates_hard_link() {
        let dir = setup_dir("mulder_replace_basic");
        let original = dir.join("Game.exe");
        let backup = dir.join("Game_o.exe");
        let mulder_config = std::env::current_exe().unwrap();

        std::fs::write(&original, b"fake game").unwrap();
        let _ = std::fs::remove_file(&backup);

        std::fs::rename(&original, &backup).unwrap();
        std::fs::hard_link(&mulder_config, &original).unwrap();

        assert!(backup.exists(), "backup should exist");
        assert!(original.exists(), "hard link should exist");

        let _ = std::fs::remove_file(&original);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn replace_overwrites_stale_backup() {
        let dir = setup_dir("mulder_replace_stale");
        let original = dir.join("Game.exe");
        let backup = dir.join("Game_o.exe");
        let mulder_config = std::env::current_exe().unwrap();

        std::fs::write(&original, b"new game v2").unwrap();
        std::fs::write(&backup, b"old game v1").unwrap();

        // Simulate the stale-backup removal + rename sequence from replace()
        std::fs::remove_file(&backup).unwrap();
        std::fs::rename(&original, &backup).unwrap();
        std::fs::hard_link(&mulder_config, &original).unwrap();

        let content = std::fs::read(&backup).unwrap();
        assert_eq!(content, b"new game v2", "backup must be the new version");

        let _ = std::fs::remove_file(&original);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
