use windows_sys::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_ICONERROR, MB_ICONWARNING, MB_OK, MB_YESNO, MessageBoxW,
};

pub fn warn(msg: &str) {
    let title: Vec<u16> = "MulderConfig\0".encode_utf16().collect();
    let text: Vec<u16> = format!("{msg}\0").encode_utf16().collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONWARNING,
        );
    }
}

pub fn fatal(msg: &str) -> ! {
    let title: Vec<u16> = "MulderConfig\0".encode_utf16().collect();
    let text: Vec<u16> = format!("{msg}\0").encode_utf16().collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
    std::process::exit(1);
}

/// Shows a warning with "Yes" = delete save / "No" = cancel (exit).
/// Returns true if the user chose to delete the save.
pub fn ask_delete_save(msg: &str) -> bool {
    let title: Vec<u16> = "MulderConfig\0".encode_utf16().collect();
    let text: Vec<u16> = format!("{msg}\0").encode_utf16().collect();
    let result = unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_YESNO | MB_ICONWARNING,
        )
    };
    result == IDYES
}
