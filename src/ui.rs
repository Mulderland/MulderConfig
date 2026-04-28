extern crate native_windows_gui as nwg;
extern crate native_windows_derive as nwd;

use nwd::NwgUi;
use nwg::NativeUi;

use crate::{config::model::ConfigModel, save::SaveData};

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

pub fn run(config: ConfigModel, save: Option<SaveData>, save_path: &'static str) {
    nwg::init().expect("Failed to init Native Windows GUI");

    let app = MulderApp::build_ui(Default::default()).expect("Failed to build UI");

    app.window.set_text(&config.game.title);

    match &config.addons {
        Some(addons) if !addons.is_empty() => {
            for addon in addons {
                app.addon_combo.push(addon.title.clone());
            }
            app.addon_combo.set_selection(Some(0));
        }
        _ => {
            // No addons: hide the combo and shrink the window
            app.addon_combo.set_visible(false);
            let (w, _) = app.window.size();
            app.window.set_size(w, 65);
            app.save_button.set_position(10, 10);
            app.apply_button.set_position(215, 10);
        }
    }

    nwg::dispatch_thread_events();
}
