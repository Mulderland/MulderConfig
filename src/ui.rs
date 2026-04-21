use windows_sys::{
    Win32::Foundation::*,
    Win32::Graphics::Gdi::*,
    Win32::System::LibraryLoader::*,
    Win32::UI::WindowsAndMessaging::*,
};

use crate::config::model::{ConfigModel, OptionGroup, OptionGroupType};

// -------------------------
// Layout constants
// -------------------------
const WIN_W: i32 = 620;
const MARGIN: i32 = 10;
const GROUP_TITLE_H: i32 = 22;
const ITEM_H: i32 = 24;
const GROUP_PAD_BOTTOM: i32 = 8;
const GROUP_GAP: i32 = 8;

fn to_wstring(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn item_count(group: &OptionGroup) -> usize {
    match &group.kind {
        OptionGroupType::RadioGroup => group.radios.as_ref().map_or(0, |v| v.len()),
        OptionGroupType::CheckboxGroup => group.checkboxes.as_ref().map_or(0, |v| v.len()),
    }
}

fn group_items(group: &OptionGroup) -> Vec<&str> {
    match &group.kind {
        OptionGroupType::RadioGroup => group
            .radios
            .as_ref()
            .map_or(vec![], |v| v.iter().map(|r| r.value.as_str()).collect()),
        OptionGroupType::CheckboxGroup => group
            .checkboxes
            .as_ref()
            .map_or(vec![], |v| v.iter().map(|c| c.value.as_str()).collect()),
    }
}

pub fn run(config: ConfigModel) {
    unsafe {
        let h_instance = GetModuleHandleW(std::ptr::null());

        // -------------------------
        // Register window class
        // -------------------------
        let class_name = to_wstring("MulderConfigWnd");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: h_instance,
            lpszClassName: class_name.as_ptr(),
            hbrBackground: (COLOR_WINDOW + 1) as HBRUSH,
            style: CS_HREDRAW | CS_VREDRAW,
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);

        // -------------------------
        // Compute client height
        // -------------------------
        let mut client_h = MARGIN;
        for group in &config.option_groups {
            let n = item_count(group) as i32;
            client_h += GROUP_TITLE_H + n * ITEM_H + GROUP_PAD_BOTTOM + GROUP_GAP;
        }
        client_h += MARGIN;

        // -------------------------
        // Adjust for window chrome
        // -------------------------
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut rect = RECT { left: 0, top: 0, right: WIN_W, bottom: client_h };
        AdjustWindowRect(&mut rect, style, 0);
        let win_w = rect.right - rect.left;
        let win_h = rect.bottom - rect.top;

        // -------------------------
        // Center on screen
        // -------------------------
        let x = (GetSystemMetrics(SM_CXSCREEN) - win_w) / 2;
        let y = ((GetSystemMetrics(SM_CYSCREEN) - win_h) / 2).max(0);

        // -------------------------
        // Create main window
        // -------------------------
        let title = to_wstring(&config.game.title);
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            style | WS_VISIBLE,
            x, y, win_w, win_h,
            std::ptr::null_mut(), std::ptr::null_mut(), h_instance, std::ptr::null(),
        );

        // -------------------------
        // Build controls
        // -------------------------
        let font = GetStockObject(DEFAULT_GUI_FONT) as usize;
        let btn_class = to_wstring("BUTTON");
        let panel_w = WIN_W - MARGIN * 2;
        let mut y_pos = MARGIN;

        for group in &config.option_groups {
            let items = group_items(group);
            let group_h = GROUP_TITLE_H + items.len() as i32 * ITEM_H + GROUP_PAD_BOTTOM;

            // GroupBox frame
            let group_label = to_wstring(&group.name);
            let hwnd_grp = CreateWindowExW(
                0,
                btn_class.as_ptr(),
                group_label.as_ptr(),
                WS_CHILD | WS_VISIBLE | BS_GROUPBOX as u32,
                MARGIN, y_pos, panel_w, group_h,
                hwnd, std::ptr::null_mut(), h_instance, std::ptr::null(),
            );
            SendMessageW(hwnd_grp, WM_SETFONT, font, 1);

            // Radio buttons or checkboxes
            let mut inner_y = GROUP_TITLE_H;
            for (i, value) in items.iter().enumerate() {
                let btn_style = match &group.kind {
                    OptionGroupType::RadioGroup => {
                        let mut s = WS_CHILD | WS_VISIBLE | BS_AUTORADIOBUTTON as u32;
                        if i == 0 { s |= WS_GROUP; }
                        s
                    }
                    OptionGroupType::CheckboxGroup => WS_CHILD | WS_VISIBLE | BS_AUTOCHECKBOX as u32,
                };

                let item_label = to_wstring(value);
                let hwnd_item = CreateWindowExW(
                    0,
                    btn_class.as_ptr(),
                    item_label.as_ptr(),
                    btn_style,
                    MARGIN + 5, inner_y, panel_w - MARGIN * 2 - 10, ITEM_H,
                    hwnd_grp, std::ptr::null_mut(), h_instance, std::ptr::null(),
                );
                SendMessageW(hwnd_item, WM_SETFONT, font, 1);
                inner_y += ITEM_H;
            }

            y_pos += group_h + GROUP_GAP;
        }

        // -------------------------
        // Message loop
        // -------------------------
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match msg {
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
