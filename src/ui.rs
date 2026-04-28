use windows_sys::{
    Win32::Foundation::*,
    Win32::Graphics::Gdi::*,
    Win32::System::LibraryLoader::*,
    Win32::UI::WindowsAndMessaging::*,
};

use crate::config::model::{ConfigModel, OptionGroup, OptionGroupType};
use crate::config::when_resolver::{match_when, SelectionValue, Selections};
use crate::save::{SaveData, SaveValue};
use crate::save::saver::SaveSaver;

use std::collections::HashMap;
use std::sync::atomic::{AtomicIsize, Ordering};

// Shared background brush — set once at startup, read in window_proc
static BG_BRUSH: AtomicIsize = AtomicIsize::new(0);
// Original GroupBox wndproc — stored once on first subclass
static ORIG_GROUPBOX_PROC: AtomicIsize = AtomicIsize::new(0);

// -------------------------
// Layout constants
// -------------------------
const WIN_W: i32 = 620;
const MARGIN: i32 = 12;
const CTRL_H: i32 = 23;        // combobox / button height
const TOOLBAR_H: i32 = 47;     // MARGIN + CTRL_H + MARGIN
const BTN_APPLY_W: i32 = 80;
const BTN_SAVE_W: i32 = 95;
const GROUP_TITLE_H: i32 = 22;
const ITEM_H: i32 = 24;
const GROUP_PAD_BOTTOM: i32 = 8;

const ID_BTN_SAVE: usize = 1;
const GROUP_GAP: i32 = 8;

// Toolbar positions (right-aligned)
const BTN_APPLY_X: i32 = WIN_W - MARGIN - BTN_APPLY_W;
const BTN_SAVE_X: i32 = BTN_APPLY_X - 5 - BTN_SAVE_W;
const COMBO_X: i32 = MARGIN;
const COMBO_W: i32 = BTN_SAVE_X - 5 - MARGIN;

fn to_wstring(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Enable or disable a Win32 control (replaces EnableWindow absent from windows-sys 0.61).
unsafe fn set_enabled(hwnd: HWND, enabled: bool) {
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let new_style = if enabled {
            style & !(WS_DISABLED as isize)
        } else {
            style | WS_DISABLED as isize
        };
        SetWindowLongPtrW(hwnd, GWL_STYLE, new_style);
        InvalidateRect(hwnd, std::ptr::null(), 1);
    }
}

// -------------------------
// App state (stored in GWLP_USERDATA)
// -------------------------
struct AppState {
    config: ConfigModel,
    /// group_name -> [(value, hwnd)]
    radio_hwnds: HashMap<String, Vec<(String, HWND)>>,
    /// group_name -> [(value, hwnd)]
    checkbox_hwnds: HashMap<String, Vec<(String, HWND)>>,
    save_path: &'static str,
    hwnd_save: HWND,
    hwnd_apply: HWND,
}

impl AppState {
    fn collect_selections(&self) -> Selections {
        let mut sel = Selections::new();
        unsafe {
            for (group_name, items) in &self.radio_hwnds {
                for (value, hwnd) in items {
                    if SendMessageW(*hwnd, BM_GETCHECK, 0, 0) == 1 {
                        sel.insert(group_name.clone(), SelectionValue::Single(value.clone()));
                        break;
                    }
                }
            }
            for group in &self.config.option_groups {
                if matches!(group.kind, OptionGroupType::CheckboxGroup) {
                    if let Some(items) = self.checkbox_hwnds.get(&group.name) {
                        let checked: Vec<String> = items
                            .iter()
                            .filter(|(_, h)| SendMessageW(*h, BM_GETCHECK, 0, 0) == 1)
                            .map(|(v, _)| v.clone())
                            .collect();
                        sel.insert(group.name.clone(), SelectionValue::Multiple(checked));
                    }
                }
            }
        }
        sel
    }

    fn is_complete(&self) -> bool {
        unsafe {
            for group in &self.config.option_groups {
                if matches!(group.kind, OptionGroupType::RadioGroup) {
                    if let Some(items) = self.radio_hwnds.get(&group.name) {
                        let is_enabled = |h: &HWND| {
                            GetWindowLongPtrW(*h, GWL_STYLE) & WS_DISABLED as isize == 0
                        };
                        let any_checked = items.iter().any(|(_, h)| {
                            is_enabled(h) && SendMessageW(*h, BM_GETCHECK, 0, 0) == 1
                        });
                        let all_disabled = items.iter().all(|(_, h)| !is_enabled(h));
                        if !any_checked && !all_disabled {
                            return false;
                        }
                    }
                }
            }
        }
        true
    }

    fn save_to_disk(&self) {
        let sel = self.collect_selections();
        let mut game_save: HashMap<String, SaveValue> = HashMap::new();
        for (group_name, val) in sel {
            let save_val = match val {
                SelectionValue::Single(s) => SaveValue::Single(s),
                SelectionValue::Multiple(v) => SaveValue::Multiple(v),
            };
            game_save.insert(group_name, save_val);
        }
        let mut data = SaveData::new();
        data.insert(self.config.game.title.clone(), game_save);
        if let Err(e) = SaveSaver::save(self.save_path, &data) {
            crate::error::fatal(&format!("Failed to save:\n{e}"));
        }
    }

    unsafe fn apply_when_constraints(&self) {
        unsafe {
        let sel = self.collect_selections();
        for group in &self.config.option_groups {
            match &group.kind {
                OptionGroupType::RadioGroup => {
                    if let (Some(radios), Some(hwnds)) =
                        (&group.radios, self.radio_hwnds.get(&group.name))
                    {
                        for (radio, (_, hwnd)) in radios.iter().zip(hwnds.iter()) {
                            if let Some(when) = &radio.disabled_when {
                                let disabled = match_when(when, &sel);
                                set_enabled(*hwnd, !disabled);
                                if disabled {
                                    SendMessageW(*hwnd, BM_SETCHECK, 0, 0);
                                }
                            }
                        }
                    }
                }
                OptionGroupType::CheckboxGroup => {
                    if let (Some(checkboxes), Some(hwnds)) =
                        (&group.checkboxes, self.checkbox_hwnds.get(&group.name))
                    {
                        for (checkbox, (_, hwnd)) in checkboxes.iter().zip(hwnds.iter()) {
                            if let Some(when) = &checkbox.disabled_when {
                                let disabled = match_when(when, &sel);
                                set_enabled(*hwnd, !disabled);
                                if disabled {
                                    SendMessageW(*hwnd, BM_SETCHECK, 0, 0);
                                }
                            }
                        }
                    }
                }
            }
        }
        } // unsafe
        unsafe { set_enabled(self.hwnd_save, self.is_complete()); }
        unsafe { set_enabled(self.hwnd_apply, self.is_complete()); }
    }
}

fn item_count(group: &OptionGroup) -> usize {
    match &group.kind {
        OptionGroupType::RadioGroup => group.radios.as_ref().map_or(0, |v| v.len()),
        OptionGroupType::CheckboxGroup => group.checkboxes.as_ref().map_or(0, |v| v.len()),
    }
}

pub fn run(config: ConfigModel, save: Option<SaveData>, save_path: &'static str) {
    unsafe {
        let h_instance = GetModuleHandleW(std::ptr::null());

        // Register window class
        let class_name = to_wstring("MulderConfigWnd");
        // Color.FromArgb(35, 35, 45) — dark Steam blue
        let bg_color: u32 = 35 | (35 << 8) | (45 << 16);
        let bg_brush = CreateSolidBrush(bg_color);
        BG_BRUSH.store(bg_brush as usize as isize, Ordering::Relaxed);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: h_instance,
            lpszClassName: class_name.as_ptr(),
            hbrBackground: bg_brush,
            style: CS_HREDRAW | CS_VREDRAW,
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);

        // Compute client height
        let mut content_h = MARGIN;
        for group in &config.option_groups {
            let n = item_count(group) as i32;
            content_h += GROUP_TITLE_H + n * ITEM_H + GROUP_PAD_BOTTOM + GROUP_GAP;
        }
        content_h += MARGIN;
        let client_h = TOOLBAR_H + content_h;

        // Adjust for window chrome
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut rect = RECT { left: 0, top: 0, right: WIN_W, bottom: client_h };
        AdjustWindowRect(&mut rect, style, 0);
        let win_w = rect.right - rect.left;
        let win_h = rect.bottom - rect.top;

        // Center on screen
        let x = (GetSystemMetrics(SM_CXSCREEN) - win_w) / 2;
        let y = ((GetSystemMetrics(SM_CYSCREEN) - win_h) / 2).max(0);

        // Create main window
        let title = to_wstring(&config.game.title);
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            style | WS_VISIBLE,
            x, y, win_w, win_h,
            std::ptr::null_mut(), std::ptr::null_mut(), h_instance, std::ptr::null(),
        );

        let font = GetStockObject(DEFAULT_GUI_FONT) as usize;
        let btn_class = to_wstring("BUTTON");
        let combo_class = to_wstring("COMBOBOX");

        // -------------------------
        // Toolbar — ComboBox
        // -------------------------
        let hwnd_combo = CreateWindowExW(
            0,
            combo_class.as_ptr(),
            std::ptr::null(),
            WS_CHILD | WS_VISIBLE | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
            COMBO_X, MARGIN + 1, COMBO_W, 200,  // height 200 = taille du dropdown ouvert; +1 aligns visually with buttons
            hwnd, std::ptr::null_mut(), h_instance, std::ptr::null(),
        );
        SendMessageW(hwnd_combo, WM_SETFONT, font, 1);

        let game_title = to_wstring(&config.game.title);
        SendMessageW(hwnd_combo, CB_ADDSTRING, 0, game_title.as_ptr() as LPARAM);
        if let Some(addons) = &config.addons {
            for addon in addons {
                let addon_title = to_wstring(&addon.title);
                SendMessageW(hwnd_combo, CB_ADDSTRING, 0, addon_title.as_ptr() as LPARAM);
            }
        }
        SendMessageW(hwnd_combo, CB_SETCURSEL, 0, 0);

        // -------------------------
        // Toolbar — Save button
        // -------------------------
        let save_label = to_wstring("Save Config");
        let hwnd_save = CreateWindowExW(
            0,
            btn_class.as_ptr(),
            save_label.as_ptr(),
            WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
            BTN_SAVE_X, MARGIN, BTN_SAVE_W, CTRL_H,
            hwnd, ID_BTN_SAVE as _, h_instance, std::ptr::null(),
        );
        SendMessageW(hwnd_save, WM_SETFONT, font, 1);

        // -------------------------
        // Toolbar — Apply button
        // -------------------------
        let apply_label = to_wstring("Apply");
        let hwnd_apply = CreateWindowExW(
            0,
            btn_class.as_ptr(),
            apply_label.as_ptr(),
            WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
            BTN_APPLY_X, MARGIN, BTN_APPLY_W, CTRL_H,
            hwnd, std::ptr::null_mut(), h_instance, std::ptr::null(),
        );
        SendMessageW(hwnd_apply, WM_SETFONT, font, 1);

        // -------------------------
        // Groups content
        // -------------------------
        let panel_w = WIN_W - MARGIN * 2;
        let mut y_pos = TOOLBAR_H;
        let mut radio_hwnds: HashMap<String, Vec<(String, HWND)>> = HashMap::new();
        let mut checkbox_hwnds: HashMap<String, Vec<(String, HWND)>> = HashMap::new();

        for group in &config.option_groups {
            let group_h = GROUP_TITLE_H + item_count(group) as i32 * ITEM_H + GROUP_PAD_BOTTOM;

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

            // Subclass the GroupBox so it handles WM_CTLCOLORSTATIC for its children
            let orig = SetWindowLongPtrW(hwnd_grp, GWLP_WNDPROC, std::mem::transmute(groupbox_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT));
            if ORIG_GROUPBOX_PROC.load(Ordering::Relaxed) == 0 {
                ORIG_GROUPBOX_PROC.store(orig, Ordering::Relaxed);
            }

            let mut inner_y = GROUP_TITLE_H;
            match &group.kind {
                OptionGroupType::RadioGroup => {
                    if let Some(radios) = &group.radios {
                        let group_entries = radio_hwnds.entry(group.name.clone()).or_default();
                        for (i, radio) in radios.iter().enumerate() {
                            let mut s = WS_CHILD | WS_VISIBLE | BS_AUTORADIOBUTTON as u32;
                            if i == 0 { s |= WS_GROUP; }
                            let item_label = to_wstring(&radio.value);
                            let hwnd_item = CreateWindowExW(
                                0, btn_class.as_ptr(), item_label.as_ptr(), s,
                                MARGIN + 5, inner_y, panel_w - MARGIN * 2 - 10, ITEM_H,
                                hwnd_grp, std::ptr::null_mut(), h_instance, std::ptr::null(),
                            );
                            SendMessageW(hwnd_item, WM_SETFONT, font, 1);
                            group_entries.push((radio.value.clone(), hwnd_item));
                            inner_y += ITEM_H;
                        }
                    }
                }
                OptionGroupType::CheckboxGroup => {
                    if let Some(checkboxes) = &group.checkboxes {
                        let group_entries = checkbox_hwnds.entry(group.name.clone()).or_default();
                        for checkbox in checkboxes.iter() {
                            let item_label = to_wstring(&checkbox.value);
                            let hwnd_item = CreateWindowExW(
                                0, btn_class.as_ptr(), item_label.as_ptr(),
                                WS_CHILD | WS_VISIBLE | BS_AUTOCHECKBOX as u32,
                                MARGIN + 5, inner_y, panel_w - MARGIN * 2 - 10, ITEM_H,
                                hwnd_grp, std::ptr::null_mut(), h_instance, std::ptr::null(),
                            );
                            SendMessageW(hwnd_item, WM_SETFONT, font, 1);
                            group_entries.push((checkbox.value.clone(), hwnd_item));
                            inner_y += ITEM_H;
                        }
                    }
                }
            }

            y_pos += group_h + GROUP_GAP;
        }

        // Restore saved selections if a save file was loaded
        if let Some(ref save_data) = save {
            if let Some(game_save) = save_data.get(&config.game.title) {
                for (group_name, value) in game_save {
                    match value {
                        SaveValue::Single(val) => {
                            if let Some(items) = radio_hwnds.get(group_name) {
                                for (item_val, hwnd) in items {
                                    SendMessageW(*hwnd, BM_SETCHECK, (item_val == val) as usize, 0);
                                }
                            }
                        }
                        SaveValue::Multiple(vals) => {
                            if let Some(items) = checkbox_hwnds.get(group_name) {
                                for (item_val, hwnd) in items {
                                    SendMessageW(*hwnd, BM_SETCHECK, vals.contains(item_val) as usize, 0);
                                }
                            }
                        }
                    }
                }
            }
        }

        // Store app state on the window for use in window_proc
        let state = Box::new(AppState { config, radio_hwnds, checkbox_hwnds, save_path, hwnd_save, hwnd_apply });
        let state_ptr = Box::into_raw(state);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
        // Apply initial disabled_when constraints
        (*state_ptr).apply_when_constraints();

        // Message loop
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe extern "system" fn groupbox_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match msg {
            WM_CTLCOLORSTATIC => {
                let hdc = wparam as HDC;
                SetTextColor(hdc, 0x00FFFFFF);
                SetBkMode(hdc, TRANSPARENT as i32);
                BG_BRUSH.load(Ordering::Relaxed) as usize as *mut std::ffi::c_void as LRESULT
            }
            WM_COMMAND => {
                // Forward to the main window so apply_when_constraints is called
                let parent = GetParent(hwnd);
                SendMessageW(parent, WM_COMMAND, wparam, lparam);
                0
            }
            _ => {
                let orig = ORIG_GROUPBOX_PROC.load(Ordering::Relaxed);
                CallWindowProcW(std::mem::transmute(orig), hwnd, msg, wparam, lparam)
            }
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
            WM_COMMAND => {
                let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
                if !state_ptr.is_null() {
                    if wparam & 0xFFFF == ID_BTN_SAVE {
                        (*state_ptr).save_to_disk();
                    }
                    (*state_ptr).apply_when_constraints();
                }
                0
            }
            WM_DESTROY => {
                // Free AppState
                let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
                if !state_ptr.is_null() {
                    drop(Box::from_raw(state_ptr));
                }
                PostQuitMessage(0);
                0
            }
            // Paint GroupBox, RadioButton and Checkbox backgrounds to match the window
            WM_CTLCOLORSTATIC => {
                let hdc = wparam as HDC;
                SetTextColor(hdc, 0x00FFFFFF);  // white text
                SetBkMode(hdc, TRANSPARENT as i32);
                BG_BRUSH.load(Ordering::Relaxed) as usize as *mut std::ffi::c_void as LRESULT
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
