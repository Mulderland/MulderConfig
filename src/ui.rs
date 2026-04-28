extern crate native_windows_gui as nwg;
extern crate native_windows_derive as nwd;

use nwd::NwgUi;
use nwg::NativeUi;

use crate::{
    config::model::{ConfigModel, OptionGroupType},
    save::SaveData,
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

#[derive(Default, NwgUi)]
pub struct MulderApp {
    #[nwg_control(size: (420, 100), position: (300, 300), title: "MulderConfig", flags: "WINDOW|VISIBLE")]
    #[nwg_events(OnWindowClose: [MulderApp::on_close])]
    window: nwg::Window,

    #[nwg_control(size: (400, 25), position: (10, 10))]
    addon_combo: nwg::ComboBox<String>,

    #[nwg_control(text: "Save", size: (195, 35), position: (10, 45))]
    #[nwg_events(OnButtonClick: [MulderApp::on_save])]
    save_button: nwg::Button,

    #[nwg_control(text: "Apply", size: (195, 35), position: (215, 45))]
    #[nwg_events(OnButtonClick: [MulderApp::on_apply])]
    apply_button: nwg::Button,
}

impl MulderApp {
    fn on_close(&self) {
        nwg::stop_thread_dispatch();
    }
    fn on_save(&self) {
        // TODO
    }
    fn on_apply(&self) {
        // TODO
    }
}

pub fn run(config: ConfigModel, _save: Option<SaveData>, _save_path: &'static str) {
    nwg::init().expect("Failed to init Native Windows GUI");

    let app = MulderApp::build_ui(Default::default()).expect("Failed to build UI");
    app.window.set_text(&config.game.title);

    // --- Addon combo ---
    let has_addons = config.addons.as_ref().map_or(false, |a| !a.is_empty());
    let mut y: i32 = MARGIN;

    if has_addons {
        if let Some(addons) = &config.addons {
            for addon in addons {
                app.addon_combo.push(addon.title.clone());
            }
            app.addon_combo.set_selection(Some(0));
        }
        y += COMBO_H + MARGIN;
    } else {
        app.addon_combo.set_visible(false);
    }

    // --- Option groups (built dynamically; kept alive until dispatch ends) ---
    // Each group = a bordered Frame + a Label title inside + radio/checkbox items inside.
    // Parenting items to the Frame gives independent radio-button groups automatically.
    let mut frames: Vec<nwg::Frame> = Vec::new();
    let mut group_titles: Vec<nwg::Label> = Vec::new();
    let mut all_radios: Vec<Vec<nwg::RadioButton>> = Vec::new();
    let mut all_checkboxes: Vec<Vec<nwg::CheckBox>> = Vec::new();

    let inner_w = WINDOW_W - MARGIN * 2 - 8; // usable width inside the frame

    for group_def in &config.option_groups {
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
                let mut row: Vec<nwg::RadioButton> = Vec::new();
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
                    row.push(radio);
                }
                all_radios.push(row);
                all_checkboxes.push(Vec::new());
            }
            OptionGroupType::CheckboxGroup => {
                let mut row: Vec<nwg::CheckBox> = Vec::new();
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
                    row.push(cb);
                }
                all_checkboxes.push(row);
                all_radios.push(Vec::new());
            }
        }

        y += frame_h + GROUP_GAP;
        group_titles.push(title);
        frames.push(frame);
    }

    // --- Save / Apply buttons at the bottom ---
    let btn_w = (WINDOW_W - MARGIN * 3) / 2;
    app.save_button.set_position(MARGIN, y);
    app.save_button.set_size(btn_w as u32, BTN_H as u32);
    app.apply_button.set_position(MARGIN * 2 + btn_w, y);
    app.apply_button.set_size(btn_w as u32, BTN_H as u32);

    app.window.set_size(WINDOW_W as u32, (y + BTN_H + MARGIN) as u32);

    nwg::dispatch_thread_events();
}
