extern crate native_windows_gui as nwg;
extern crate native_windows_derive as nwd;

use nwd::NwgUi;
use nwg::NativeUi;
use std::rc::Rc;
use std::cell::RefCell;
use std::collections::HashMap;

use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageW, GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN, LoadIconW, WM_SETICON};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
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

    let win_h = y + BTN_H + MARGIN;
    app.window.set_size(WINDOW_W as u32, win_h as u32);

    // Center on screen
    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    app.window.set_position((screen_w - WINDOW_W) / 2, ((screen_h - win_h) / 2).max(0));
    app.window.set_visible(true);

    nwg::dispatch_thread_events();
}
