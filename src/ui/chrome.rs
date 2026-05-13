use native_windows_gui as nwg;
use nwg::ControlHandle;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontIndirectW, CreateSolidBrush, DeleteObject, FillRect, SetBkMode, SetTextColor,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetClassNameW, GetClientRect, LoadCursorW, LoadIconW, NONCLIENTMETRICSW,
    SendMessageW, SetCursor, SystemParametersInfoW, WM_SETICON, WS_CHILD, WS_VISIBLE,
};

// Color scheme (Steam-like)
pub const COLOR_BG: u32 = 0x002E2825; // #25282E
pub const COLOR_BG_DARK: u32 = 0x002E2623; // #23262E
pub const COLOR_BG_LIGHT: u32 = 0x003F3530; // #30353F
pub const COLOR_TEXT_TITLES: u32 = 0x00DFDED1; // #D1DEDF  — group titles
pub const COLOR_TEXT_LABELS: u32 = 0x00EDECEC; // #ECECED  — radio/checkbox labels

const WM_ERASEBKGND: u32 = 0x0014;
const WM_CTLCOLORSTATIC: u32 = 0x0138;
const WM_SETFONT: u32 = 0x0030;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_SETCURSOR: u32 = 0x0020;
const SS_ETCHEDHORZ: u32 = 0x0010;
const SPI_GETNONCLIENTMETRICS: u32 = 0x0029;

const FOOTER_LABEL_H: i32 = 12;
const FOOTER_LINK_H: i32 = 12;
const FOOTER_GAP: i32 = 4;

// --- Fonts ---

pub struct AppFonts {
    pub normal: isize,
    pub bold: isize,
    pub small: isize,
    pub link: isize,
}

impl Drop for AppFonts {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.normal as *mut _);
            DeleteObject(self.bold as *mut _);
            DeleteObject(self.small as *mut _);
            DeleteObject(self.link as *mut _);
        }
    }
}

pub fn create_fonts() -> AppFonts {
    unsafe {
        let mut ncm: NONCLIENTMETRICSW = std::mem::zeroed();
        ncm.cbSize = std::mem::size_of::<NONCLIENTMETRICSW>() as u32;
        SystemParametersInfoW(
            SPI_GETNONCLIENTMETRICS,
            ncm.cbSize,
            &mut ncm as *mut _ as *mut _,
            0,
        );
        let lf_normal = ncm.lfMessageFont;
        let mut lf_bold = lf_normal;
        lf_bold.lfWeight = 700;
        let mut lf_small = lf_normal;
        lf_small.lfHeight = lf_normal.lfHeight + 2; // less negative = smaller
        let mut lf_link = lf_small;
        lf_link.lfUnderline = 1;
        AppFonts {
            normal: CreateFontIndirectW(&lf_normal) as isize,
            bold: CreateFontIndirectW(&lf_bold) as isize,
            small: CreateFontIndirectW(&lf_small) as isize,
            link: CreateFontIndirectW(&lf_link) as isize,
        }
    }
}

// --- Icon ---

pub fn apply_icon(window: &nwg::Window) {
    if let nwg::ControlHandle::Hwnd(hwnd) = window.handle {
        #[allow(clippy::manual_dangling_ptr)]
        // 1 is a resource ID (MAKEINTRESOURCE), not a real pointer
        let hicon = unsafe { LoadIconW(GetModuleHandleW(std::ptr::null()), 1 as *const u16) };
        if !hicon.is_null() {
            unsafe {
                SendMessageW(hwnd as _, WM_SETICON, 1, hicon as _); // ICON_BIG
                SendMessageW(hwnd as _, WM_SETICON, 0, hicon as _); // ICON_SMALL
            }
        }
    }
}

// --- Theming ---

pub fn apply_theme(window: &nwg::Window, dark_panels: &[ControlHandle], frames: &[ControlHandle]) {
    let brush_dark = unsafe { CreateSolidBrush(COLOR_BG_DARK) } as isize;
    let brush_bg = unsafe { CreateSolidBrush(COLOR_BG) } as isize;
    let brush_light = unsafe { CreateSolidBrush(COLOR_BG_LIGHT) } as isize;

    // Window background + static labels
    let _theme_win =
        nwg::bind_raw_event_handler(&window.handle, 0x10001, move |hwnd, msg, w, _| {
            if msg == WM_ERASEBKGND {
                let hdc = w as *mut std::ffi::c_void;
                let mut rect: RECT = unsafe { std::mem::zeroed() };
                unsafe {
                    GetClientRect(hwnd as usize as *mut std::ffi::c_void, &mut rect);
                }
                unsafe {
                    FillRect(hdc, &rect, brush_dark as usize as *mut std::ffi::c_void);
                }
                return Some(1);
            }
            if msg == WM_CTLCOLORSTATIC {
                let hdc = w as *mut std::ffi::c_void;
                unsafe {
                    SetTextColor(hdc, COLOR_TEXT_TITLES);
                    SetBkMode(hdc, 1);
                }
                return Some(brush_bg);
            }
            None
        })
        .ok();
    let _ = _theme_win; // RawEventHandler has no Drop — handler stays registered at OS level

    let _theme_panels: Vec<_> = dark_panels
        .iter()
        .enumerate()
        .map(|(i, handle)| {
            nwg::bind_raw_event_handler(handle, 0x10020 + i, move |hwnd, msg, w, _| match msg {
                WM_ERASEBKGND => {
                    let hdc = w as *mut std::ffi::c_void;
                    let mut rect: RECT = unsafe { std::mem::zeroed() };
                    unsafe {
                        GetClientRect(hwnd as usize as *mut std::ffi::c_void, &mut rect);
                        FillRect(hdc, &rect, brush_dark as usize as *mut std::ffi::c_void);
                    }
                    Some(1)
                }
                WM_CTLCOLORSTATIC => {
                    let hdc = w as *mut std::ffi::c_void;
                    unsafe {
                        SetTextColor(hdc, COLOR_TEXT_TITLES);
                        SetBkMode(hdc, 1);
                    }
                    Some(brush_dark)
                }
                _ => None,
            })
            .ok()
        })
        .collect();
    std::mem::forget(_theme_panels);

    // Frame backgrounds + radio/checkbox colors
    let _theme_frames: Vec<_> =
        frames
            .iter()
            .enumerate()
            .map(|(i, frame)| {
                nwg::bind_raw_event_handler(frame, 0x10002 + i, move |hwnd, msg, w, l| {
                    match msg {
                        WM_ERASEBKGND => {
                            let hdc = w as *mut std::ffi::c_void;
                            let mut rect: RECT = unsafe { std::mem::zeroed() };
                            unsafe {
                                GetClientRect(hwnd as usize as *mut std::ffi::c_void, &mut rect);
                            }
                            unsafe {
                                FillRect(hdc, &rect, brush_light as usize as *mut std::ffi::c_void);
                            }
                            Some(1)
                        }
                        WM_CTLCOLORSTATIC => {
                            let hdc = w as *mut std::ffi::c_void;
                            let ctrl_hwnd = l as usize as *mut std::ffi::c_void;
                            let is_enabled = unsafe { IsWindowEnabled(ctrl_hwnd) } != 0;
                            unsafe {
                                SetBkMode(hdc, 1);
                            }
                            if is_enabled {
                                let mut class: [u16; 16] = [0; 16];
                                let n = unsafe { GetClassNameW(ctrl_hwnd, class.as_mut_ptr(), 16) };
                                let is_button = n > 0 && class[0] == b'B' as u16;
                                let color = if is_button {
                                    COLOR_TEXT_LABELS
                                } else {
                                    COLOR_TEXT_TITLES
                                };
                                unsafe {
                                    SetTextColor(hdc, color);
                                }
                            }
                            Some(brush_light)
                        }
                        _ => None,
                    }
                })
                .ok()
            })
            .collect();
    std::mem::forget(_theme_frames);
}

// --- Footer ---

pub fn footer_section_height() -> i32 {
    6 + 8 + FOOTER_LABEL_H + FOOTER_GAP + FOOTER_LINK_H
}

/// Builds the separator + footer labels below the buttons.
/// `y_after_btns` = y + BTN_H (top of the footer zone).
/// Returns `content_bottom` — add MARGIN to get `win_h`.
pub fn build_footer(
    window: &nwg::Window,
    y_after_btns: i32,
    window_w: i32,
    margin: i32,
    fonts: &AppFonts,
) -> i32 {
    let y_sep = y_after_btns + 6;
    let y_footer = y_sep + 8;

    // Horizontal separator line
    let sep_class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    let win_hwnd = match window.handle {
        nwg::ControlHandle::Hwnd(h) => h as *mut std::ffi::c_void,
        _ => std::ptr::null_mut(),
    };
    unsafe {
        CreateWindowExW(
            0,
            sep_class.as_ptr(),
            std::ptr::null(),
            WS_CHILD | WS_VISIBLE | SS_ETCHEDHORZ,
            margin,
            y_sep,
            window_w - margin * 2 + 2,
            2,
            win_hwnd,
            std::ptr::null_mut(),
            GetModuleHandleW(std::ptr::null()),
            std::ptr::null(),
        );
    }

    let mut foot_text = nwg::Label::default();
    nwg::Label::builder()
        .text("MulderConfig is part of the Mulderland project")
        .size((window_w - margin * 2, FOOTER_LABEL_H))
        .position((margin, y_footer))
        .h_align(nwg::HTextAlign::Center)
        .parent(window)
        .build(&mut foot_text)
        .expect("Failed to build footer label");
    if let nwg::ControlHandle::Hwnd(h) = foot_text.handle {
        unsafe {
            SendMessageW(h as _, WM_SETFONT, fonts.small as usize, 1);
        }
    }

    let mut foot_link = nwg::Label::default();
    nwg::Label::builder()
        .text("www.mulderland.com")
        .size((window_w - margin * 2, FOOTER_LINK_H))
        .position((margin, y_footer + FOOTER_LABEL_H + FOOTER_GAP))
        .h_align(nwg::HTextAlign::Center)
        .parent(window)
        .build(&mut foot_link)
        .expect("Failed to build footer link");
    if let nwg::ControlHandle::Hwnd(h) = foot_link.handle {
        unsafe {
            SendMessageW(h as _, WM_SETFONT, fonts.link as usize, 1);
        }
    }

    let _foot_link_handler =
        nwg::bind_raw_event_handler(&foot_link.handle, 0x10011, move |_, msg, _, _| match msg {
            WM_LBUTTONUP => {
                let url: Vec<u16> = "https://www.mulderland.com?utm_source=MulderConfig\0"
                    .encode_utf16()
                    .collect();
                let op: Vec<u16> = "open\0".encode_utf16().collect();
                unsafe {
                    ShellExecuteW(
                        std::ptr::null_mut(),
                        op.as_ptr(),
                        url.as_ptr(),
                        std::ptr::null(),
                        std::ptr::null(),
                        1,
                    );
                }
                None
            }
            WM_SETCURSOR => {
                let hcur = unsafe { LoadCursorW(std::ptr::null_mut(), 32649 as *const u16) };
                unsafe {
                    SetCursor(hcur);
                }
                Some(1)
            }
            _ => None,
        });
    // Keep controls and handler alive for the duration of the program
    std::mem::forget(_foot_link_handler);
    std::mem::forget(foot_text);
    std::mem::forget(foot_link);

    y_footer + FOOTER_LABEL_H + FOOTER_GAP + FOOTER_LINK_H
}
