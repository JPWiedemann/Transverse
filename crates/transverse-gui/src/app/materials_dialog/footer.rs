//! The bottom of the material dialog: import and export, Close.

use eframe::egui::{self, Ui};
use transverse_gui::material_draft::{MaterialFile, import};
use transverse_lines::materials::Material;

use super::{Action, MaterialsDialog, Next};

impl MaterialsDialog {
    pub(super) fn footer_ui(&mut self, ui: &mut Ui, own: &[Material]) -> Option<Action> {
        let mut action = None;
        ui.horizontal(|ui| {
            if ui.button("Import…").on_hover_text("Add the materials of an exported file").clicked() {
                action = self.import_file(own);
            }
            if ui
                .add_enabled(!own.is_empty(), egui::Button::new("Export…"))
                .on_hover_text("Write all own materials to a file")
                .clicked()
            {
                self.export_file(own);
            }
            if let Some((text, error)) = &self.message {
                if *error {
                    ui.colored_label(ui.visuals().error_fg_color, text);
                } else {
                    ui.weak(text);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Close").clicked() && self.confirm.is_none() {
                    action = action.take().or(self.go(own, Next::Close));
                }
            });
        });
        action
    }

    fn import_file(&mut self, own: &[Material]) -> Option<Action> {
        let path = rfd::FileDialog::new().add_filter("Materials", &["json"]).pick_file()?;
        let result = std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| import(&t, own));
        match result {
            Ok(r) => {
                let mut text = format!("Imported {} material(s).", r.added.len());
                if !r.renamed.is_empty() {
                    text += &format!(
                        " Renamed: {}.",
                        r.renamed.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>().join(", ")
                    );
                }
                if !r.skipped.is_empty() {
                    let skipped: Vec<String> = r.skipped.iter().map(|(n, e)| format!("{n} ({e})")).collect();
                    text += &format!(" Skipped: {}.", skipped.join(", "));
                }
                self.message = Some((text, !r.skipped.is_empty()));
                (!r.added.is_empty()).then_some(Action::Import(r.added))
            }
            Err(e) => {
                self.message = Some((format!("Import failed: {e}"), true));
                None
            }
        }
    }

    fn export_file(&mut self, own: &[Material]) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Materials", &["json"])
            .set_file_name("materials.json")
            .save_file()
        else {
            return;
        };
        let file = MaterialFile::new(own.to_vec());
        let result = serde_json::to_string_pretty(&file)
            .map_err(|e| e.to_string())
            .and_then(|t| std::fs::write(&path, t).map_err(|e| e.to_string()));
        self.message = Some(match result {
            Ok(()) => (format!("Exported {} material(s) to {}.", own.len(), path.display()), false),
            Err(e) => (format!("Export failed: {e}"), true),
        });
    }
}
