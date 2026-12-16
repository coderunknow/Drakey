//! The Drakey settings window: the method, the tone placement, the inline
//! policy and the output form, with a box to try them out.
//!
//! The file is `drakey.toml` in the working directory unless the path is
//! changed in the window. Nothing is written until Save is pressed.

use std::path::Path;

use drakey_config::Config;
use drakey_core::{Method, ToneStyle, UnicodeForm};
use drakey_session::InlineEdit;
use drakey_settings::{
    apply, preview_text, read_settings_file, write_atomically, Settings, MAX_TRIAL_BYTES,
};
use eframe::egui;

const DEFAULT_FILE: &str = "drakey.toml";

const METHODS: [Method; 4] = [
    Method::Telex,
    Method::SimpleTelex,
    Method::Vni,
    Method::Viqr,
];

fn main() -> eframe::Result {
    eframe::run_native(
        "Drakey settings",
        eframe::NativeOptions::default(),
        Box::new(|_| Ok(Box::new(SettingsWindow::open(DEFAULT_FILE)))),
    )
}

struct SettingsWindow {
    path: String,
    settings: Settings,
    /// The file as it was last read or written. The settings are applied to
    /// this text when Save is pressed, so the lines the window does not own
    /// come back unchanged.
    file_text: String,
    trial: String,
    message: String,
}

impl SettingsWindow {
    fn open(path: &str) -> Self {
        let mut window = SettingsWindow {
            path: path.to_string(),
            settings: Settings::default(),
            file_text: String::new(),
            trial: String::new(),
            message: String::new(),
        };
        window.load();
        window
    }

    fn load(&mut self) {
        match read_settings_file(Path::new(&self.path)) {
            Ok(text) => {
                // The text is kept even when it does not load, so that a save
                // compares with the file as it is and never overwrites it.
                match Config::parse(&text) {
                    Ok(config) => {
                        self.settings = Settings::from_config(&config);
                        self.message = format!("Loaded {}.", self.path);
                    }
                    Err(error) => self.message = format!("Not loaded: {error}"),
                }
                self.file_text = text;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                self.settings = Settings::default();
                self.file_text = String::new();
                self.message = format!("{} does not exist yet. Save creates it.", self.path);
            }
            Err(error) => self.message = format!("Cannot read {}: {error}", self.path),
        }
    }

    fn save(&mut self) {
        // A file changed since it was read holds someone else's edit: a save
        // would replace it, so the window refuses until the file is reloaded.
        let on_disk = match read_settings_file(Path::new(&self.path)) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => {
                self.message = format!("Not saved: cannot read {}: {error}", self.path);
                return;
            }
        };
        if on_disk != self.file_text {
            self.message = "Not saved: the file changed on disk. Reload it first.".to_string();
            return;
        }
        let text = match apply(&self.file_text, &self.settings) {
            Ok(text) => text,
            Err(reason) => {
                self.message = format!("Not saved: {reason}");
                return;
            }
        };
        match write_atomically(Path::new(&self.path), &text) {
            Ok(()) => {
                self.file_text = text;
                self.message = format!("Saved {}.", self.path);
            }
            Err(error) => self.message = format!("Not saved: {error}"),
        }
    }
}

impl eframe::App for SettingsWindow {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("Drakey settings");
            ui.horizontal(|ui| {
                ui.label("Settings file");
                ui.text_edit_singleline(&mut self.path);
                if ui.button("Reload").clicked() {
                    self.load();
                }
            });
            ui.separator();

            ui.horizontal(|ui| {
                egui::ComboBox::from_label("Method")
                    .selected_text(method_label(self.settings.method))
                    .show_ui(ui, |ui| {
                        for method in METHODS {
                            ui.selectable_value(
                                &mut self.settings.method,
                                method,
                                method_label(method),
                            );
                        }
                    });
            });

            ui.label("Tone placement");
            ui.radio_value(
                &mut self.settings.tone_style,
                ToneStyle::Old,
                "Old style (hòa)",
            );
            ui.radio_value(
                &mut self.settings.tone_style,
                ToneStyle::New,
                "New style (hoà)",
            );

            ui.label("Inline editing");
            ui.radio_value(
                &mut self.settings.inline_edit,
                InlineEdit::Auto,
                "Auto: inline when the application allows it",
            );
            ui.radio_value(
                &mut self.settings.inline_edit,
                InlineEdit::Always,
                "Always inline",
            );
            ui.radio_value(
                &mut self.settings.inline_edit,
                InlineEdit::Never,
                "Never inline: compose in a preedit window",
            );

            ui.label("Output form");
            ui.radio_value(
                &mut self.settings.unicode,
                UnicodeForm::Nfc,
                "Precomposed (NFC)",
            );
            ui.radio_value(
                &mut self.settings.unicode,
                UnicodeForm::Nfd,
                "Decomposed (NFD)",
            );

            ui.separator();
            ui.label("Try it: type keys below. The engine makes the text with these settings.");
            ui.text_edit_multiline(&mut self.trial);
            if let Some(preview) = preview_text(&self.settings, &self.trial) {
                ui.label(preview);
            } else {
                ui.label(format!(
                    "Preview paused above {MAX_TRIAL_BYTES} UTF-8 bytes; the input is kept."
                ));
            }

            ui.separator();
            if ui.button("Save").clicked() {
                self.save();
            }
            ui.label(self.message.as_str());
        });
    }
}

fn method_label(method: Method) -> &'static str {
    match method {
        Method::Telex => "Telex",
        Method::SimpleTelex => "Simple Telex",
        Method::Vni => "VNI",
        Method::Viqr => "VIQR",
    }
}
