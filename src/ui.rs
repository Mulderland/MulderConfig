extern crate native_windows_gui as nwg;
extern crate native_windows_derive as nwd;

use nwd::NwgUi;
use nwg::NativeUi;
use std::rc::Rc;
use std::cell::RefCell;
use std::collections::HashMap;

use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageW, GetSystemMetrics, GetClientRect, GetClassNameW, SystemParametersInfoW, NONCLIENTMETRICSW, SM_CXSCREEN, SM_CYSCREEN, LoadIconW, WM_SETICON, CreateWindowExW, WS_CHILD, WS_VISIBLE, LoadCursorW, SetCursor};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, IsWindowEnabled};
use windows_sys::Win32::UI::Controls::SetWindowTheme;
use windows_sys::Win32::Graphics::Gdi::{CreateSolidBrush, CreateFontIndirectW, SetTextColor, SetBkMode, FillRect};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use crate::{
    context::AppContext,
    config::model::{OptionGroupType, WhenGroup},
    config::when_resolver::{match_when, Selections, SelectionValue},
    save::{SaveValue, saver::SaveSaver},
};

// Layout constants (pixels)
const WINDOW_W: i32 = 420;
const MARGIN: i32 = 10;
const COMBO_H: i32 = 25;
const GROUP_TITLE_H: i32 = 22;
const ITEM_H: i32 = 22;
const GROUP_PADDING: i32 = 6;  // bottom padding inside frame
const GROUP_GAP: i32 = 5;      // gap between groups
const BTN_H: i32 = 35;
const FOOTER_LABEL_H: i32 = 12;
const FOOTER_LINK_H: i32  = 12;
const FOOTER_GAP: i32 = 4;

// Color scheme (Steam-like)
const COLOR_BG: u32      = 0x002E2825; // #25282E
const COLOR_BG_DARK: u32 = 0x002E2623; // #23262E
const COLOR_BG_LIGHT: u32 = 0x003F3530; // #30353F
const COLOR_TEXT_TITLES: u32 = 0x00DFDED1; // #D1DEDF  — group titles
const COLOR_TEXT_LABELS: u32 = 0x00EDECEC; // #ECECED  — radio/checkbox labels

const WM_ERASEBKGND: u32     = 0x0014;
const WM_CTLCOLORSTATIC: u32 = 0x0138;
const WM_SETFONT: u32        = 0x0030;
const WM_LBUTTONUP: u32      = 0x0202;
const WM_SETCURSOR: u32      = 0x0020;
const SS_ETCHEDHORZ: u32     = 0x0010;
const SPI_GETNONCLIENTMETRICS: u32 = 0x0029;

// --- Runtime data for dynamic controls ---

struct RadioItem {
    value: String,
    disabled_when: Option<Vec<WhenGroup>>,
    ctrl: nwg::RadioButton,
}

struct CheckItem {
    value: String,
    disabled_when: Option<Vec<WhenGroup>>,
    ctrl: nwg::CheckBox,
}

enum Group {
    Radios { name: String, items: Vec<RadioItem> },
    Checks { name: String, items: Vec<CheckItem> },
}

fn load_saved_state(selections: &HashMap<String, SaveValue>, groups: &[Group]) {
    for group in groups {
        match group {
            Group::Radios { name, items } => {
                for item in items {
                    item.ctrl.set_check_state(nwg::RadioButtonState::Unchecked);
                }
                if let Some(SaveValue::Single(val)) = selections.get(name) {
                    for item in items {
                        if item.value.eq_ignore_ascii_case(val) {
                            item.ctrl.set_check_state(nwg::RadioButtonState::Checked);
                            break;
                        }
                    }
                }
            }
            Group::Checks { name, items } => {
                let checked_vals: Vec<&str> = selections.get(name)
                    .and_then(|v| if let SaveValue::Multiple(list) = v {
                        Some(list.iter().map(|s| s.as_str()).collect())
                    } else {
                        None
                    })
                    .unwrap_or_default();
                for item in items {
                    let state = if checked_vals.iter().any(|v| v.eq_ignore_ascii_case(&item.value)) {
                        nwg::CheckBoxState::Checked
                    } else {
                        nwg::CheckBoxState::Unchecked
                    };
                    item.ctrl.set_check_state(state);
                }
            }
        }
    }
}

fn is_config_complete(groups: &[Group]) -> bool {
    groups.iter().all(|g| match g {
        Group::Radios { items, .. } => items.iter().any(|i| i.ctrl.check_state() == nwg::RadioButtonState::Checked),
        Group::Checks { .. } => true,
    })
}

fn collect_selections_for_save(groups: &[Group]) -> HashMap<String, SaveValue> {
    let mut map = HashMap::new();
    for group in groups {
        match group {
            Group::Radios { name, items } => {
                if let Some(item) = items.iter().find(|i| i.ctrl.check_state() == nwg::RadioButtonState::Checked) {
                    map.insert(name.clone(), SaveValue::Single(item.value.clone()));
                }
            }
            Group::Checks { name, items } => {
                let checked: Vec<String> = items.iter()
                    .filter(|i| i.ctrl.check_state() == nwg::CheckBoxState::Checked)
                    .map(|i| i.value.clone())
                    .collect();
                map.insert(name.clone(), SaveValue::Multiple(checked));
            }
        }
    }
    map
}

fn apply_constraints(title: &str, groups: &[Group]) {
    // 1. Build current selections from control states
    let mut selections: Selections = Selections::new();
    selections.insert("Title".to_string(), SelectionValue::Single(title.to_string()));
    for group in groups {
        match group {
            Group::Radios { name, items } => {
                if let Some(item) = items.iter().find(|i| i.ctrl.check_state() == nwg::RadioButtonState::Checked) {
                    selections.insert(name.clone(), SelectionValue::Single(item.value.clone()));
                }
            }
            Group::Checks { name, items } => {
                let checked: Vec<String> = items.iter()
                    .filter(|i| i.ctrl.check_state() == nwg::CheckBoxState::Checked)
                    .map(|i| i.value.clone())
                    .collect();
                selections.insert(name.clone(), SelectionValue::Multiple(checked));
            }
        }
    }

    // 2. Apply disabled_when to each item
    for group in groups {
        match group {
            Group::Radios { items, .. } => {
                for item in items {
                    if let Some(when) = &item.disabled_when {
                        let should_disable = match_when(when, &selections);
                        item.ctrl.set_enabled(!should_disable);
                        if should_disable {
                            item.ctrl.set_check_state(nwg::RadioButtonState::Unchecked);
                        }
                    }
                }
            }
            Group::Checks { items, .. } => {
                for item in items {
                    if let Some(when) = &item.disabled_when {
                        let should_disable = match_when(when, &selections);
                        item.ctrl.set_enabled(!should_disable);
                        if should_disable {
                            item.ctrl.set_check_state(nwg::CheckBoxState::Unchecked);
                        }
                    }
                }
            }
        }
    }
}

#[derive(Default, NwgUi)]
pub struct MulderApp {
    #[nwg_control(size: (420, 100), position: (0, 0), title: "MulderConfig", flags: "WINDOW")]
    #[nwg_events(OnWindowClose: [MulderApp::on_close])]
    window: nwg::Window,

    #[nwg_control(size: (400, 25), position: (10, 10))]
    addon_combo: nwg::ComboBox<String>,

    #[nwg_control(text: "Save", size: (195, 35), position: (10, 45))]
    save_button: nwg::Button,

    #[nwg_control(text: "Apply", size: (195, 35), position: (215, 45))]
    apply_button: nwg::Button,
}

impl MulderApp {
    fn on_close(&self) {
        nwg::stop_thread_dispatch();
    }
}

pub fn run(ctx: AppContext) {
    nwg::init().expect("Failed to init Native Windows GUI");

    // Build normal + bold + small + link system fonts (Segoe UI from NCM metrics)
    let (hfont_normal, hfont_bold, hfont_small, hfont_link) = unsafe {
        let mut ncm: NONCLIENTMETRICSW = std::mem::zeroed();
        ncm.cbSize = std::mem::size_of::<NONCLIENTMETRICSW>() as u32;
        SystemParametersInfoW(SPI_GETNONCLIENTMETRICS, ncm.cbSize, &mut ncm as *mut _ as *mut _, 0);
        let lf_normal = ncm.lfMessageFont;
        let mut lf_bold = lf_normal;
        lf_bold.lfWeight = 700;
        let mut lf_small = lf_normal;
        lf_small.lfHeight = lf_normal.lfHeight + 2; // less negative = smaller (lfHeight is negative)
        let mut lf_link = lf_small;
        lf_link.lfUnderline = 1;
        (CreateFontIndirectW(&lf_normal), CreateFontIndirectW(&lf_bold), CreateFontIndirectW(&lf_small), CreateFontIndirectW(&lf_link))
    };

    let app = MulderApp::build_ui(Default::default()).expect("Failed to build UI");
    app.window.set_text(&ctx.config.game.title);

    // Apply embedded app icon (resource ID 1, set by build.rs/winres) to the window
    if let nwg::ControlHandle::Hwnd(hwnd) = app.window.handle {
        let hicon = unsafe { LoadIconW(GetModuleHandleW(std::ptr::null()), 1 as *const u16) };
        if !hicon.is_null() {
            unsafe {
                SendMessageW(hwnd as _, WM_SETICON, 1, hicon as _); // ICON_BIG
                SendMessageW(hwnd as _, WM_SETICON, 0, hicon as _); // ICON_SMALL
            }
        }
    }

    // --- Addon combo ---
    let has_addons = ctx.config.addons.as_ref().map_or(false, |a| !a.is_empty());
    let mut y: i32 = MARGIN;

    let mut addon_titles: Vec<String> = vec![ctx.config.game.title.clone()];
    if let Some(addons) = &ctx.config.addons {
        addon_titles.extend(addons.iter().map(|a| a.title.clone()));
    }

    if has_addons {
        for title in &addon_titles {
            app.addon_combo.push(title.clone());
        }
        let initial_idx = ctx.config.addons.as_deref().unwrap_or(&[])
            .iter().position(|a| a.title == ctx.active_title)
            .map(|i| i + 1)
            .unwrap_or(0);
        app.addon_combo.set_selection(Some(initial_idx));
        y += COMBO_H + MARGIN;
    } else {
        app.addon_combo.set_visible(false);
    }

    // --- Option groups ---
    // Controls are stored inside an Rc<RefCell<>> so the event handler closures
    // (which must be 'static) can hold a shared reference to them.
    let groups: Rc<RefCell<Vec<Group>>> = Rc::new(RefCell::new(Vec::new()));

    // Non-item controls kept alive separately (frames + labels have no event logic)
    let mut frames: Vec<nwg::Frame> = Vec::new();
    let mut group_titles: Vec<nwg::Label> = Vec::new();

    let inner_w = WINDOW_W - MARGIN * 2 - 8;

    for group_def in &ctx.config.option_groups {
        let item_count = match &group_def.kind {
            OptionGroupType::RadioGroup => group_def.radios.as_ref().map_or(0, |v| v.len()),
            OptionGroupType::CheckboxGroup => group_def.checkboxes.as_ref().map_or(0, |v| v.len()),
        } as i32;

        let frame_h = GROUP_TITLE_H + item_count * ITEM_H + GROUP_PADDING;

        let mut frame = nwg::Frame::default();
        nwg::Frame::builder()
            .size((WINDOW_W - MARGIN * 2, frame_h))
            .position((MARGIN, y))
            .flags(nwg::FrameFlags::VISIBLE | nwg::FrameFlags::BORDER)
            .parent(&app.window)
            .build(&mut frame)
            .expect("Failed to build Frame");

        let mut title = nwg::Label::default();
        nwg::Label::builder()
            .text(&group_def.name)
            .size((inner_w, 18))
            .position((4, 2))
            .parent(&frame)
            .build(&mut title)
            .expect("Failed to build group title");
        if let nwg::ControlHandle::Hwnd(h) = title.handle {
            unsafe { SendMessageW(h as _, WM_SETFONT, hfont_bold as usize, 1); }
        }

        let mut item_y = GROUP_TITLE_H;

        match &group_def.kind {
            OptionGroupType::RadioGroup => {
                let mut items: Vec<RadioItem> = Vec::new();
                for def in group_def.radios.as_deref().unwrap_or(&[]) {
                    let mut radio = nwg::RadioButton::default();
                    nwg::RadioButton::builder()
                        .text(&def.value)
                        .size((inner_w, 20))
                        .position((5, item_y))
                        .parent(&frame)
                        .build(&mut radio)
                        .expect("Failed to build RadioButton");
                    if let nwg::ControlHandle::Hwnd(h) = radio.handle {
                        let empty: [u16; 1] = [0];
                        unsafe { SetWindowTheme(h as _, empty.as_ptr(), empty.as_ptr()); }
                        unsafe { SendMessageW(h as _, WM_SETFONT, hfont_normal as usize, 1); }
                    }
                    item_y += ITEM_H;
                    items.push(RadioItem {
                        value: def.value.clone(),
                        disabled_when: def.disabled_when.clone(),
                        ctrl: radio,
                    });
                }
                groups.borrow_mut().push(Group::Radios { name: group_def.name.clone(), items });
            }
            OptionGroupType::CheckboxGroup => {
                let mut items: Vec<CheckItem> = Vec::new();
                for def in group_def.checkboxes.as_deref().unwrap_or(&[]) {
                    let mut cb = nwg::CheckBox::default();
                    nwg::CheckBox::builder()
                        .text(&def.value)
                        .size((inner_w, 20))
                        .position((5, item_y))
                        .parent(&frame)
                        .build(&mut cb)
                        .expect("Failed to build CheckBox");
                    if let nwg::ControlHandle::Hwnd(h) = cb.handle {
                        let empty: [u16; 1] = [0];
                        unsafe { SetWindowTheme(h as _, empty.as_ptr(), empty.as_ptr()); }
                        unsafe { SendMessageW(h as _, WM_SETFONT, hfont_normal as usize, 1); }
                    }
                    item_y += ITEM_H;
                    items.push(CheckItem {
                        value: def.value.clone(),
                        disabled_when: def.disabled_when.clone(),
                        ctrl: cb,
                    });
                }
                groups.borrow_mut().push(Group::Checks { name: group_def.name.clone(), items });
            }
        }

        y += frame_h + GROUP_GAP;
        group_titles.push(title);
        frames.push(frame);
    }

    // --- Bind event handlers ---
    // WM_COMMAND (BN_CLICKED) goes from each radio/checkbox to its direct parent (the Frame).
    // So we subclass each Frame, not the individual controls.
    let frame_handles: Vec<nwg::ControlHandle> = frames.iter().map(|f| f.handle.clone()).collect();
    let window_handle = app.window.handle.clone();

    // Wrap AppContext in Rc<RefCell> for shared mutation across closures
    let ctx_rc: Rc<RefCell<AppContext>> = Rc::new(RefCell::new(ctx));

    let save_hwnd: isize = match app.save_button.handle { nwg::ControlHandle::Hwnd(h) => h as isize, _ => 0 };
    let apply_hwnd: isize = match app.apply_button.handle { nwg::ControlHandle::Hwnd(h) => h as isize, _ => 0 };
    let btn_handles = Rc::new((save_hwnd, apply_hwnd));

    // Frame handlers: radio/checkbox clicks (BN_CLICKED goes to direct parent = Frame)
    let _handlers: Vec<nwg::EventHandler> = frame_handles
        .iter()
        .map(|handle| {
            let gc = Rc::clone(&groups);
            let cx = Rc::clone(&ctx_rc);
            let bh = Rc::clone(&btn_handles);
            nwg::bind_event_handler(handle, &window_handle, move |evt, _, _| {
                if evt == nwg::Event::OnButtonClick {
                    apply_constraints(&cx.borrow().active_title, &gc.borrow());
                    let ok = i32::from(is_config_complete(&gc.borrow()));
                    unsafe { EnableWindow(bh.0 as _, ok); EnableWindow(bh.1 as _, ok); }
                }
            })
        })
        .collect();

    let save_handle = app.save_button.handle.clone();

    // Window-level handler: combo selection + save button click
    const CB_GETCURSEL: u32 = 0x0147;
    let combo_hwnd: *mut std::ffi::c_void = match app.addon_combo.handle {
        nwg::ControlHandle::Hwnd(h) => h as *mut std::ffi::c_void,
        _ => std::ptr::null_mut(),
    };
    let addon_titles = Rc::new(addon_titles);
    {
        let gc = Rc::clone(&groups);
        let cx = Rc::clone(&ctx_rc);
        let bh = Rc::clone(&btn_handles);
        let at = Rc::clone(&addon_titles);
        let _window_handler = nwg::bind_event_handler(&window_handle, &window_handle, move |evt, _, handle| {
            if evt == nwg::Event::OnComboxBoxSelection {
                let idx = unsafe { SendMessageW(combo_hwnd, CB_GETCURSEL, 0, 0) } as usize;
                if idx < at.len() {
                    cx.borrow_mut().switch_addon(at[idx].clone());
                }
                load_saved_state(&cx.borrow().selections, &gc.borrow());
                apply_constraints(&cx.borrow().active_title, &gc.borrow());
                let ok = i32::from(is_config_complete(&gc.borrow()));
                unsafe { EnableWindow(bh.0 as _, ok); EnableWindow(bh.1 as _, ok); }
            }
            if evt == nwg::Event::OnButtonClick && handle == save_handle {
                let selections = collect_selections_for_save(&gc.borrow());
                cx.borrow_mut().save_selections(selections);
                let ctx = cx.borrow();
                if let Err(e) = SaveSaver::save(&ctx.save_path, &ctx.save_data) {
                    nwg::simple_message("Save error", &e);
                } else {
                    nwg::simple_message("Saved", "Configuration saved successfully.");
                }
            }
        });
        std::mem::forget(_window_handler);
    }

    // --- Theming (Steam-like colors) ---
    let brush_dark  = unsafe { CreateSolidBrush(COLOR_BG_DARK)  } as isize;
    let brush_bg    = unsafe { CreateSolidBrush(COLOR_BG)        } as isize;
    let brush_light = unsafe { CreateSolidBrush(COLOR_BG_LIGHT) } as isize;

    // Window background
    let _theme_win = nwg::bind_raw_event_handler(&app.window.handle, 0x10001, move |hwnd, msg, w, _| {
        if msg == WM_ERASEBKGND {
            let hdc = w as *mut std::ffi::c_void;
            let mut rect: RECT = unsafe { std::mem::zeroed() };
            unsafe { GetClientRect(hwnd as usize as *mut std::ffi::c_void, &mut rect); }
            unsafe { FillRect(hdc, &rect, brush_dark as usize as *mut std::ffi::c_void); }
            return Some(1);
        }
        if msg == WM_CTLCOLORSTATIC {
            let hdc = w as *mut std::ffi::c_void;
            unsafe { SetTextColor(hdc, COLOR_TEXT_TITLES); SetBkMode(hdc, 1); }
            return Some(brush_bg);
        }
        None
    }).ok();
    std::mem::forget(_theme_win);

    // Frame backgrounds + labels/radios/checkboxes colors
    let _theme_frames: Vec<_> = frames.iter().enumerate().map(|(i, frame)| {
        nwg::bind_raw_event_handler(&frame.handle, 0x10002 + i, move |hwnd, msg, w, l| {
            match msg {
                WM_ERASEBKGND => {
                    let hdc = w as *mut std::ffi::c_void;
                    let mut rect: RECT = unsafe { std::mem::zeroed() };
                    unsafe { GetClientRect(hwnd as usize as *mut std::ffi::c_void, &mut rect); }
                    unsafe { FillRect(hdc, &rect, brush_light as usize as *mut std::ffi::c_void); }
                    Some(1)
                }
                WM_CTLCOLORSTATIC => {
                    let hdc = w as *mut std::ffi::c_void;
                    let ctrl_hwnd = l as usize as *mut std::ffi::c_void;
                    let is_enabled = unsafe { IsWindowEnabled(ctrl_hwnd) } != 0;
                    unsafe { SetBkMode(hdc, 1); }
                    if is_enabled {
                        let mut class: [u16; 16] = [0; 16];
                        let n = unsafe { GetClassNameW(ctrl_hwnd, class.as_mut_ptr(), 16) };
                        let is_button = n > 0 && class[0] == b'B' as u16;
                        let color = if is_button { COLOR_TEXT_LABELS } else { COLOR_TEXT_TITLES };
                        unsafe { SetTextColor(hdc, color); }
                    }
                    Some(brush_light)
                }
                _ => None,
            }
        }).ok()
    }).collect();
    std::mem::forget(_theme_frames);

    // Apply constraints and set initial button state
    load_saved_state(&ctx_rc.borrow().selections, &groups.borrow());
    apply_constraints(&ctx_rc.borrow().active_title, &groups.borrow());
    let ok = i32::from(is_config_complete(&groups.borrow()));
    unsafe { EnableWindow(save_hwnd as _, ok); EnableWindow(apply_hwnd as _, ok); }

    // --- Save / Apply buttons at the bottom ---
    let btn_w = (WINDOW_W - MARGIN * 3) / 2;
    app.save_button.set_position(MARGIN, y);
    app.save_button.set_size(btn_w as u32, BTN_H as u32);
    app.apply_button.set_position(MARGIN * 2 + btn_w, y);
    app.apply_button.set_size(btn_w as u32, BTN_H as u32);

    let y_sep    = y + BTN_H + 6;
    let y_footer = y_sep + 8;

    // Horizontal separator line
    let sep_class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    let win_hwnd = match app.window.handle { nwg::ControlHandle::Hwnd(h) => h as *mut std::ffi::c_void, _ => std::ptr::null_mut() };
    unsafe {
        CreateWindowExW(0, sep_class.as_ptr(), std::ptr::null(), WS_CHILD | WS_VISIBLE | SS_ETCHEDHORZ,
            MARGIN, y_sep, WINDOW_W - MARGIN * 2, 2,
            win_hwnd, std::ptr::null_mut(), GetModuleHandleW(std::ptr::null()), std::ptr::null());
    }

    let mut foot_text = nwg::Label::default();
    nwg::Label::builder()
        .text("MulderConfig is part of the Mulderland project")
        .size((WINDOW_W - MARGIN * 2, FOOTER_LABEL_H))
        .position((MARGIN, y_footer))
        .h_align(nwg::HTextAlign::Center)
        .parent(&app.window)
        .build(&mut foot_text)
        .expect("Failed to build footer label");
    if let nwg::ControlHandle::Hwnd(h) = foot_text.handle {
        unsafe { SendMessageW(h as _, WM_SETFONT, hfont_small as usize, 1); }
    }

    let mut foot_link = nwg::Label::default();
    nwg::Label::builder()
        .text("www.mulderland.com")
        .size((WINDOW_W - MARGIN * 2, FOOTER_LINK_H))
        .position((MARGIN, y_footer + FOOTER_LABEL_H + FOOTER_GAP))
        .h_align(nwg::HTextAlign::Center)
        .parent(&app.window)
        .build(&mut foot_link)
        .expect("Failed to build footer link");
    if let nwg::ControlHandle::Hwnd(h) = foot_link.handle {
        unsafe { SendMessageW(h as _, WM_SETFONT, hfont_link as usize, 1); }
    }

    let _foot_link_handler = nwg::bind_raw_event_handler(&foot_link.handle, 0x10011, move |_, msg, _, _| {
        match msg {
            WM_LBUTTONUP => {
                let url: Vec<u16> = "https://www.mulderland.com?utm_source=MulderConfig\0".encode_utf16().collect();
                let op: Vec<u16> = "open\0".encode_utf16().collect();
                unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), url.as_ptr(), std::ptr::null(), std::ptr::null(), 1); }
                None
            }
            WM_SETCURSOR => {
                let hcur = unsafe { LoadCursorW(std::ptr::null_mut(), 32649 as *const u16) };
                unsafe { SetCursor(hcur); }
                Some(1)
            }
            _ => None,
        }
    });
    std::mem::forget(_foot_link_handler);

    let win_h = y_footer + FOOTER_LABEL_H + FOOTER_GAP + FOOTER_LINK_H + MARGIN;
    app.window.set_size(WINDOW_W as u32, win_h as u32);

    // Center on screen
    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    app.window.set_position((screen_w - WINDOW_W) / 2, ((screen_h - win_h) / 2).max(0));
    app.window.set_visible(true);

    nwg::dispatch_thread_events();
}
