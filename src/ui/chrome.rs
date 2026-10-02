use native_windows_gui as nwg;
use nwg::ControlHandle;
use windows_sys::Win32::Foundation::{RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontIndirectW, CreateSolidBrush, DeleteObject, FillRect, GetDC, GetTextExtentPoint32W,
    ReleaseDC, SelectObject, SetBkMode, SetTextColor,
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
const FOOTER_GAP: i32 = 8;
const KOFI_IMG_W: i32 = 127;
const KOFI_IMG_H: i32 = 32;

static KOFI_PNG: &[u8] = include_bytes!("../../kofi.png");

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
    let _theme_frames: Vec<_> = frames
        .iter()
        .enumerate()
        .map(|(i, frame)| {
            nwg::bind_raw_event_handler(frame, 0x10002 + i, move |hwnd, msg, w, l| match msg {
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
            })
            .ok()
        })
        .collect();
    std::mem::forget(_theme_frames);
}

// --- Footer ---

pub fn footer_section_height() -> i32 {
    6 + 8 + FOOTER_LABEL_H + FOOTER_GAP + KOFI_IMG_H
}

/// Measures the pixel width of `text` rendered with `font`, using the screen DC.
fn measure_text_width(font: isize, text: &str) -> i32 {
    let wide: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        let hdc = GetDC(std::ptr::null_mut());
        let old_font = SelectObject(hdc, font as *mut _);
        let mut size: SIZE = std::mem::zeroed();
        GetTextExtentPoint32W(hdc, wide.as_ptr(), wide.len() as i32, &mut size);
        SelectObject(hdc, old_font);
        ReleaseDC(std::ptr::null_mut(), hdc);
        size.cx
    }
}

/// Opens `url` in the default browser on click, and shows a hand cursor on hover.
fn bind_link_click(
    handle: &ControlHandle,
    handler_id: usize,
    url: &'static str,
) -> Result<nwg::RawEventHandler, nwg::NwgError> {
    nwg::bind_raw_event_handler(handle, handler_id, move |_, msg, _, _| match msg {
        WM_LBUTTONUP => {
            let wide_url: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
            let op: Vec<u16> = "open\0".encode_utf16().collect();
            unsafe {
                ShellExecuteW(
                    std::ptr::null_mut(),
                    op.as_ptr(),
                    wide_url.as_ptr(),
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
    })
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

    // First line split into three adjacent labels so only "Mulderland" renders as a link
    const SEG_BEFORE: &str = "MulderConfig is part of the ";
    const SEG_LINK: &str = "Mulderland";
    const SEG_AFTER: &str = " project";

    let w_before = measure_text_width(fonts.small, SEG_BEFORE);
    let w_link = measure_text_width(fonts.link, SEG_LINK);
    let w_after = measure_text_width(fonts.small, SEG_AFTER);
    let start_x = margin + (window_w - margin * 2 - (w_before + w_link + w_after)) / 2;

    let mut foot_text = nwg::Label::default();
    nwg::Label::builder()
        .text(SEG_BEFORE)
        .size((w_before, FOOTER_LABEL_H))
        .position((start_x, y_footer))
        .parent(window)
        .build(&mut foot_text)
        .expect("Failed to build footer label");
    if let nwg::ControlHandle::Hwnd(h) = foot_text.handle {
        unsafe {
            SendMessageW(h as _, WM_SETFONT, fonts.small as usize, 1);
        }
    }

    let mut foot_site_link = nwg::Label::default();
    nwg::Label::builder()
        .text(SEG_LINK)
        .size((w_link, FOOTER_LABEL_H))
        .position((start_x + w_before, y_footer))
        .parent(window)
        .build(&mut foot_site_link)
        .expect("Failed to build footer link");
    if let nwg::ControlHandle::Hwnd(h) = foot_site_link.handle {
        unsafe {
            SendMessageW(h as _, WM_SETFONT, fonts.link as usize, 1);
        }
    }

    let mut foot_after = nwg::Label::default();
    nwg::Label::builder()
        .text(SEG_AFTER)
        .size((w_after, FOOTER_LABEL_H))
        .position((start_x + w_before + w_link, y_footer))
        .parent(window)
        .build(&mut foot_after)
        .expect("Failed to build footer label");
    if let nwg::ControlHandle::Hwnd(h) = foot_after.handle {
        unsafe {
            SendMessageW(h as _, WM_SETFONT, fonts.small as usize, 1);
        }
    }

    let _foot_site_link_handler = bind_link_click(
        &foot_site_link.handle,
        0x10012,
        "https://www.mulderland.com/?utm_source=MulderConfig",
    );

    let mut kofi_bitmap = nwg::Bitmap::default();
    nwg::Bitmap::builder()
        .source_bin(Some(KOFI_PNG))
        .build(&mut kofi_bitmap)
        .expect("Failed to load kofi image");

    let mut foot_link = nwg::ImageFrame::default();
    nwg::ImageFrame::builder()
        .bitmap(Some(&kofi_bitmap))
        .size((KOFI_IMG_W, KOFI_IMG_H))
        .position((
            margin + (window_w - margin * 2 - KOFI_IMG_W) / 2,
            y_footer + FOOTER_LABEL_H + FOOTER_GAP,
        ))
        .parent(window)
        .build(&mut foot_link)
        .expect("Failed to build footer link");

    let _foot_link_handler =
        bind_link_click(&foot_link.handle, 0x10011, "https://ko-fi.com/mulderland");
    // Keep controls, handler and bitmap alive for the duration of the program
    std::mem::forget(_foot_link_handler);
    std::mem::forget(_foot_site_link_handler);
    std::mem::forget(foot_text);
    std::mem::forget(foot_site_link);
    std::mem::forget(foot_after);
    std::mem::forget(foot_link);
    std::mem::forget(kofi_bitmap);

    y_footer + FOOTER_LABEL_H + FOOTER_GAP + KOFI_IMG_H
}
