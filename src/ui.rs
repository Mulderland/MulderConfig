extern crate native_windows_derive as nwd;
extern crate native_windows_gui as nwg;

pub mod chrome;
pub mod controls;
pub mod error;
use controls::{
    CheckItem, Group, RadioItem, apply_constraints, collect_selections_for_save,
    is_config_complete, load_saved_state,
};

use nwd::NwgUi;
use nwg::ControlHandle;
use nwg::NativeUi;
use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;

use crate::{config::model::OptionGroupType, context::AppContext, save::saver::SaveSaver};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::UI::Controls::{SetScrollInfo, SetWindowTheme};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetScrollInfo, GetSystemMetrics, GetWindowRect, SB_CTL, SCROLLINFO, SIF_PAGE, SIF_POS,
    SIF_RANGE, SM_CXSCREEN, SM_CXVSCROLL, SM_CYSCREEN, SPI_GETWORKAREA, SWP_NOACTIVATE,
    SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SendMessageW, SetWindowPos, SystemParametersInfoW,
};

// Layout constants (pixels)
const WINDOW_W: i32 = 420;
const MARGIN: i32 = 10;
const COMBO_H: i32 = 25;
const GROUP_TITLE_H: i32 = 22;
const ITEM_H: i32 = 22;
const GROUP_PADDING: i32 = 6; // bottom padding inside frame
const GROUP_GAP: i32 = 5; // gap between groups
const BTN_H: i32 = 35;
const BTN_TOP_GAP: i32 = GROUP_GAP;
const MIN_VIEWPORT_H: i32 = 120;
const SCROLLBAR_GAP: i32 = 4;
const WHEEL_SCROLL_STEP: i32 = ITEM_H * 3;

const WM_SETFONT: u32 = 0x0030;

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

    let fonts = chrome::create_fonts();

    let app = MulderApp::build_ui(Default::default()).expect("Failed to build UI");
    app.window.set_text(&ctx.config.game.title);
    chrome::apply_icon(&app.window);

    let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };

    // --- Addon combo ---
    let has_addons = ctx.config.addons.as_ref().is_some_and(|a| !a.is_empty());
    let mut y: i32 = MARGIN;

    let mut addon_titles: Vec<String> = vec![ctx.config.game.title.clone()];
    if let Some(addons) = &ctx.config.addons {
        addon_titles.extend(addons.iter().map(|a| a.title.clone()));
    }

    if has_addons {
        for title in &addon_titles {
            app.addon_combo.push(title.clone());
        }
        let initial_idx = ctx
            .config
            .addons
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .position(|a| a.title == ctx.active_title)
            .map(|i| i + 1)
            .unwrap_or(0);
        app.addon_combo.set_selection(Some(initial_idx));
        y += COMBO_H + MARGIN;
    } else {
        app.addon_combo.set_visible(false);
    }

    // --- Option groups ---
    let groups_top = y;
    let measured_groups_h = measure_option_groups_height(&ctx.config.option_groups);
    let footer_h = chrome::footer_section_height();
    let max_win_h = (screen_h * 9 / 10).max(400);
    let natural_win_h = groups_top + measured_groups_h + BTN_TOP_GAP + BTN_H + footer_h + MARGIN;
    let needs_scroll = natural_win_h > max_win_h;
    let visible_groups_h = if needs_scroll {
        (max_win_h - groups_top - BTN_TOP_GAP - BTN_H - footer_h - MARGIN).max(MIN_VIEWPORT_H)
    } else {
        measured_groups_h
    };
    let scrollbar_w = unsafe { GetSystemMetrics(SM_CXVSCROLL) }.max(12);
    let viewport_w = WINDOW_W
        - MARGIN * 2
        - if needs_scroll {
            scrollbar_w + SCROLLBAR_GAP
        } else {
            0
        };

    let mut scroll_viewport = nwg::Frame::default();
    nwg::Frame::builder()
        .size((viewport_w, visible_groups_h.max(1)))
        .position((MARGIN, groups_top))
        .flags(nwg::FrameFlags::VISIBLE)
        .parent(&app.window)
        .build(&mut scroll_viewport)
        .expect("Failed to build scroll viewport");

    let mut scroll_content = nwg::Frame::default();
    nwg::Frame::builder()
        .size((viewport_w, measured_groups_h.max(visible_groups_h).max(1)))
        .position((0, 0))
        .flags(nwg::FrameFlags::VISIBLE)
        .parent(&scroll_viewport)
        .build(&mut scroll_content)
        .expect("Failed to build scroll content");

    let (groups_vec, frames, _group_titles, y) = build_option_groups(
        &ctx.config.option_groups,
        &scroll_content,
        0,
        0,
        viewport_w,
        &fonts,
    );
    debug_assert_eq!(y, measured_groups_h);
    let groups: Rc<RefCell<Vec<Group>>> = Rc::new(RefCell::new(groups_vec));

    let scroll_bar = if needs_scroll {
        let mut control = nwg::ScrollBar::default();
        nwg::ScrollBar::builder()
            .size((scrollbar_w, visible_groups_h.max(1)))
            .position((MARGIN + viewport_w + SCROLLBAR_GAP, groups_top))
            .flags(nwg::ScrollBarFlags::VISIBLE | nwg::ScrollBarFlags::VERTICAL)
            .pos(Some(0))
            .parent(&app.window)
            .build(&mut control)
            .expect("Failed to build vertical scrollbar");
        configure_scrollbar(&control, measured_groups_h, visible_groups_h);
        Some(Rc::new(control))
    } else {
        None
    };

    // --- Bind event handlers ---
    // WM_COMMAND (BN_CLICKED) goes from each radio/checkbox to its direct parent (the Frame).
    // So we subclass each Frame, not the individual controls.
    let frame_handles: Vec<nwg::ControlHandle> = frames.iter().map(|f| f.handle).collect();
    let frame_parent_handle = scroll_content.handle;
    let window_handle = app.window.handle;
    let content_hwnd = match scroll_content.handle {
        nwg::ControlHandle::Hwnd(h) => h as *mut c_void,
        _ => std::ptr::null_mut(),
    };

    // Wrap AppContext in Rc<RefCell> for shared mutation across closures
    let ctx_rc: Rc<RefCell<AppContext>> = Rc::new(RefCell::new(ctx));

    let save_hwnd: isize = match app.save_button.handle {
        nwg::ControlHandle::Hwnd(h) => h as isize,
        _ => 0,
    };
    let apply_hwnd: isize = match app.apply_button.handle {
        nwg::ControlHandle::Hwnd(h) => h as isize,
        _ => 0,
    };
    let btn_handles = Rc::new((save_hwnd, apply_hwnd));

    // Frame handlers: radio/checkbox clicks (BN_CLICKED goes to direct parent = Frame)
    let _handlers: Vec<nwg::EventHandler> = frame_handles
        .iter()
        .map(|handle| {
            let gc = Rc::clone(&groups);
            let cx = Rc::clone(&ctx_rc);
            let bh = Rc::clone(&btn_handles);
            nwg::bind_event_handler(handle, &frame_parent_handle, move |evt, _, _| {
                if evt == nwg::Event::OnButtonClick {
                    apply_constraints(&cx.borrow().active_title, &gc.borrow());
                    let ok = i32::from(is_config_complete(&gc.borrow()));
                    unsafe {
                        EnableWindow(bh.0 as _, ok);
                        EnableWindow(bh.1 as _, ok);
                    }
                }
            })
        })
        .collect();

    let save_handle = app.save_button.handle;
    let apply_handle = app.apply_button.handle;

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
        let _window_handler = nwg::bind_event_handler(
            &window_handle,
            &window_handle,
            move |evt, _evt_data, handle| {
                if evt == nwg::Event::OnComboxBoxSelection {
                    let idx = unsafe { SendMessageW(combo_hwnd, CB_GETCURSEL, 0, 0) } as usize;
                    if idx < at.len() {
                        cx.borrow_mut().switch_addon(at[idx].clone());
                    }
                    load_saved_state(&cx.borrow().selections, &gc.borrow());
                    apply_constraints(&cx.borrow().active_title, &gc.borrow());
                    let ok = i32::from(is_config_complete(&gc.borrow()));
                    unsafe {
                        EnableWindow(bh.0 as _, ok);
                        EnableWindow(bh.1 as _, ok);
                    }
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
                if evt == nwg::Event::OnButtonClick && handle == apply_handle {
                    // Collect current UI state before applying (no disk write)
                    let selections = collect_selections_for_save(&gc.borrow());
                    cx.borrow_mut().save_selections(selections);
                    let errors = crate::apply::apply(&cx.borrow());
                    if errors.is_empty() {
                        nwg::simple_message("Applied", "Configuration applied successfully.");
                    } else {
                        for e in &errors {
                            crate::ui::error::warn(e);
                        }
                    }
                }
            },
        );
        std::mem::forget(_window_handler);
    }

    let _wheel_handler = scroll_bar.as_ref().map(|scroll_bar| {
        let scroll_bar = Rc::clone(scroll_bar);
        let viewport_handle = scroll_viewport.handle;

        nwg::full_bind_event_handler(&viewport_handle, move |evt, evt_data, _| {
            if evt == nwg::Event::OnMouseWheel {
                let delta = match evt_data {
                    nwg::EventData::OnMouseWheel(delta) => delta,
                    _ => 0,
                };
                let notches = if delta == 0 {
                    0
                } else {
                    (delta.abs() / 120).max(1) * delta.signum()
                };
                let next_offset = scroll_bar.pos() as i32 - notches * WHEEL_SCROLL_STEP;
                set_scroll_offset(&scroll_bar, content_hwnd, next_offset);
            }
        })
    });

    let _scroll_handler = scroll_bar.as_ref().map(|scroll_bar| {
        let scroll_bar = Rc::clone(scroll_bar);
        let scroll_handle = scroll_bar.handle;

        nwg::bind_event_handler(&scroll_handle, &window_handle, move |evt, _, handle| {
            if evt == nwg::Event::OnVerticalScroll && handle == scroll_handle {
                set_scroll_offset(&scroll_bar, content_hwnd, scroll_bar.pos() as i32);
            }
        })
    });

    let dark_panel_handles = [scroll_viewport.handle, scroll_content.handle];
    chrome::apply_theme(&app.window, &dark_panel_handles, &frame_handles);

    // Apply constraints and set initial button state
    load_saved_state(&ctx_rc.borrow().selections, &groups.borrow());
    apply_constraints(&ctx_rc.borrow().active_title, &groups.borrow());
    let ok = i32::from(is_config_complete(&groups.borrow()));
    unsafe {
        EnableWindow(save_hwnd as _, ok);
        EnableWindow(apply_hwnd as _, ok);
    }

    // --- Save / Apply buttons at the bottom ---
    let btn_w = (WINDOW_W - MARGIN * 3) / 2;
    let button_y = groups_top + visible_groups_h + BTN_TOP_GAP;
    app.save_button.set_position(MARGIN, button_y);
    app.save_button.set_size(btn_w as u32, BTN_H as u32);
    app.apply_button.set_position(MARGIN * 2 + btn_w, button_y);
    app.apply_button.set_size(btn_w as u32, BTN_H as u32);

    let content_bottom =
        chrome::build_footer(&app.window, button_y + BTN_H, WINDOW_W, MARGIN, &fonts);
    let win_h = content_bottom + MARGIN;
    app.window.set_size(WINDOW_W as u32, win_h as u32);

    // Center in the work area so the taskbar position is accounted for.
    let mut work_area: RECT = unsafe { std::mem::zeroed() };
    let has_work_area =
        unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work_area as *mut _ as *mut _, 0) }
            != 0;

    let (area_left, area_top, area_w, area_h) = if has_work_area {
        (
            work_area.left,
            work_area.top,
            work_area.right - work_area.left,
            work_area.bottom - work_area.top,
        )
    } else {
        (0, 0, unsafe { GetSystemMetrics(SM_CXSCREEN) }, unsafe {
            GetSystemMetrics(SM_CYSCREEN)
        })
    };

    if let nwg::ControlHandle::Hwnd(hwnd) = app.window.handle {
        let mut window_rect: RECT = unsafe { std::mem::zeroed() };
        let has_window_rect = unsafe { GetWindowRect(hwnd as _, &mut window_rect) } != 0;

        let (window_w, window_h) = if has_window_rect {
            (
                window_rect.right - window_rect.left,
                window_rect.bottom - window_rect.top,
            )
        } else {
            (WINDOW_W, win_h)
        };

        let centered_x = area_left + ((area_w - window_w) / 2).max(0);
        let centered_y = area_top + ((area_h - window_h) / 2).max(0);

        unsafe {
            SetWindowPos(
                hwnd as _,
                std::ptr::null_mut(),
                centered_x,
                centered_y,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOOWNERZORDER | SWP_NOZORDER,
            );
        }
    }
    app.window.set_visible(true);

    nwg::dispatch_thread_events();
}

fn option_group_item_count(group_def: &crate::config::model::OptionGroup) -> i32 {
    (match &group_def.kind {
        OptionGroupType::RadioGroup => group_def.radios.as_ref().map_or(0, |items| items.len()),
        OptionGroupType::CheckboxGroup => {
            group_def.checkboxes.as_ref().map_or(0, |items| items.len())
        }
    }) as i32
}

fn option_group_frame_height(group_def: &crate::config::model::OptionGroup) -> i32 {
    GROUP_TITLE_H + option_group_item_count(group_def) * ITEM_H + GROUP_PADDING
}

fn measure_option_groups_height(group_defs: &[crate::config::model::OptionGroup]) -> i32 {
    let content_h: i32 = group_defs.iter().map(option_group_frame_height).sum();
    let gap_h = GROUP_GAP * group_defs.len().saturating_sub(1) as i32;
    content_h + gap_h
}

fn scroll_bar_hwnd(scroll_bar: &nwg::ScrollBar) -> Option<*mut c_void> {
    match scroll_bar.handle {
        nwg::ControlHandle::Hwnd(h) => Some(h as *mut c_void),
        _ => None,
    }
}

fn get_scroll_bar_info(scroll_bar: &nwg::ScrollBar) -> Option<SCROLLINFO> {
    let hwnd = scroll_bar_hwnd(scroll_bar)?;
    let mut info: SCROLLINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SCROLLINFO>() as u32;
    info.fMask = SIF_RANGE | SIF_PAGE | SIF_POS;

    let ok = unsafe { GetScrollInfo(hwnd, SB_CTL, &mut info) };
    if ok == 0 { None } else { Some(info) }
}

fn configure_scrollbar(scroll_bar: &nwg::ScrollBar, content_height: i32, page_height: i32) {
    let Some(hwnd) = scroll_bar_hwnd(scroll_bar) else {
        return;
    };

    let mut info: SCROLLINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SCROLLINFO>() as u32;
    info.fMask = SIF_RANGE | SIF_PAGE | SIF_POS;
    info.nMin = 0;
    info.nMax = content_height.saturating_sub(1).max(0);
    info.nPage = page_height.max(1) as u32;
    info.nPos = 0;

    unsafe {
        SetScrollInfo(hwnd, SB_CTL, &info, 1);
    }
}

fn set_scroll_bar_pos(scroll_bar: &nwg::ScrollBar, position: i32) {
    let Some(hwnd) = scroll_bar_hwnd(scroll_bar) else {
        return;
    };
    let Some(mut info) = get_scroll_bar_info(scroll_bar) else {
        scroll_bar.set_pos(position.max(0) as usize);
        return;
    };

    info.fMask = SIF_POS;
    info.nPos = position;

    unsafe {
        SetScrollInfo(hwnd, SB_CTL, &info, 1);
    }
}

fn scroll_bar_max_offset(scroll_bar: &nwg::ScrollBar) -> i32 {
    get_scroll_bar_info(scroll_bar)
        .map(|info| {
            let page = (info.nPage as i32).max(1);
            info.nMax.saturating_sub(page - 1).max(info.nMin)
        })
        .unwrap_or(0)
}

fn set_scroll_offset(scroll_bar: &nwg::ScrollBar, content_hwnd: *mut c_void, offset: i32) {
    let clamped = offset.clamp(0, scroll_bar_max_offset(scroll_bar));
    set_scroll_bar_pos(scroll_bar, clamped);

    unsafe {
        SetWindowPos(
            content_hwnd,
            std::ptr::null_mut(),
            0,
            -clamped,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER,
        );
    }
}

fn build_option_groups<C: Into<ControlHandle> + Clone>(
    group_defs: &[crate::config::model::OptionGroup],
    parent: C,
    x: i32,
    y_start: i32,
    frame_w: i32,
    fonts: &chrome::AppFonts,
) -> (Vec<Group>, Vec<nwg::Frame>, Vec<nwg::Label>, i32) {
    let mut groups: Vec<Group> = Vec::new();
    let mut frames: Vec<nwg::Frame> = Vec::new();
    let mut group_titles: Vec<nwg::Label> = Vec::new();
    let mut y = y_start;
    let inner_w = frame_w - 8;

    for (index, group_def) in group_defs.iter().enumerate() {
        let frame_h = option_group_frame_height(group_def);

        let mut frame = nwg::Frame::default();
        nwg::Frame::builder()
            .size((frame_w, frame_h))
            .position((x, y))
            .flags(nwg::FrameFlags::VISIBLE | nwg::FrameFlags::BORDER)
            .parent(parent.clone())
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
            unsafe {
                SendMessageW(h as _, WM_SETFONT, fonts.bold as usize, 1);
            }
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
                        unsafe {
                            SetWindowTheme(h as _, empty.as_ptr(), empty.as_ptr());
                        }
                        unsafe {
                            SendMessageW(h as _, WM_SETFONT, fonts.normal as usize, 1);
                        }
                    }
                    item_y += ITEM_H;
                    items.push(RadioItem {
                        value: def.value.clone(),
                        disabled_when: def.disabled_when.clone(),
                        ctrl: radio,
                    });
                }
                groups.push(Group::Radios {
                    name: group_def.name.clone(),
                    items,
                });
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
                        unsafe {
                            SetWindowTheme(h as _, empty.as_ptr(), empty.as_ptr());
                        }
                        unsafe {
                            SendMessageW(h as _, WM_SETFONT, fonts.normal as usize, 1);
                        }
                    }
                    item_y += ITEM_H;
                    items.push(CheckItem {
                        value: def.value.clone(),
                        disabled_when: def.disabled_when.clone(),
                        ctrl: cb,
                    });
                }
                groups.push(Group::Checks {
                    name: group_def.name.clone(),
                    items,
                });
            }
        }

        y += frame_h;
        if index + 1 < group_defs.len() {
            y += GROUP_GAP;
        }
        group_titles.push(title);
        frames.push(frame);
    }

    (groups, frames, group_titles, y)
}
