//! The editor of the material dialog: an own material's draft, or a built-in material read-only.

use eframe::egui::{self, RichText, TextEdit, Ui};
use transverse_core::units::format_g;
use transverse_gui::material_draft::duplicate;
use transverse_lines::materials::{self, Material, MaterialClass, Properties};

use super::preview::preview_ui;
use super::{Action, LABEL_WIDTH, MaterialsDialog, dielectric};

impl MaterialsDialog {
    pub(super) fn editor_ui(&mut self, ui: &mut Ui, own: &[Material]) -> Option<Action> {
        let error = self.error.clone();
        let f_hz = self.f_hz;
        let Self { draft, paste, .. } = self;
        let Some(draft) = draft else {
            match self.selected.as_deref().and_then(materials::find) {
                Some(m) => return self.builtin_ui(ui, m, own),
                None => {
                    ui.weak("Pick a material on the left, or make a new one.");
                    return None;
                }
            }
        };
        let field_error = |ui: &mut Ui, field: &str| {
            if let Some(e) = error.as_ref().filter(|e| e.field == field) {
                ui.horizontal(|ui| {
                    ui.add_space(LABEL_WIDTH + 8.0);
                    ui.colored_label(ui.visuals().error_fg_color, &e.message);
                });
            }
        };
        let row = |ui: &mut Ui, label: &str, add: &mut dyn FnMut(&mut Ui)| {
            ui.horizontal(|ui| {
                ui.add_sized([LABEL_WIDTH, 22.0], egui::Label::new(label));
                add(ui);
            });
        };
        let kind = match draft.class {
            MaterialClass::Dielectric => "dielectric",
            MaterialClass::Conductor => "metal",
        };
        ui.label(
            RichText::new(if draft.is_new { format!("New {kind}") } else { format!("Own {kind}") }).strong(),
        );
        ui.add_space(4.0);
        row(ui, "Name", &mut |ui| {
            ui.add(TextEdit::singleline(&mut draft.name).desired_width(300.0));
        });
        field_error(ui, "name");
        match draft.class {
            MaterialClass::Dielectric => dielectric::fields(ui, draft, error.as_ref(), paste),
            MaterialClass::Conductor => {
                row(ui, "Conductivity", &mut |ui| {
                    ui.add(TextEdit::singleline(&mut draft.sigma).desired_width(110.0));
                    ui.weak("MS/m");
                });
                field_error(ui, "sigma");
                let hint = match draft.mu_model {
                    Some(model) if draft.mu.trim().is_empty() => {
                        format!("{}; a number replaces it", materials::permeability_text(&model))
                    }
                    _ => "relative, constant; empty: 1".to_string(),
                };
                row(ui, "Permeability", &mut |ui| {
                    ui.add(TextEdit::singleline(&mut draft.mu).hint_text("1").desired_width(110.0));
                    ui.weak(&hint);
                });
                field_error(ui, "mu");
            }
        }
        row(ui, "Notes", &mut |ui| {
            ui.add(TextEdit::multiline(&mut draft.notes).desired_rows(2).desired_width(300.0));
        });
        field_error(ui, "");
        if draft.class == MaterialClass::Dielectric {
            ui.add_space(6.0);
            preview_ui(ui, draft.preview().as_ref(), f_hz);
        }
        ui.add_space(8.0);
        let dirty = self.dirty(own);
        let mut action = None;
        ui.horizontal(|ui| {
            if ui.add_enabled(dirty, egui::Button::new("Save")).clicked()
                && let Some(d) = &self.draft
            {
                match d.to_material(own) {
                    Ok(m) => {
                        self.error = None;
                        action = Some(Action::Save(m, self.assign_to.take()));
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            let revertable = dirty && self.draft.as_ref().is_some_and(|d| !d.is_new);
            if ui.add_enabled(revertable, egui::Button::new("Revert")).clicked()
                && let Some(id) = self.selected.clone()
            {
                self.select(own, &id);
            }
        });
        action
    }

    /// A built-in material: read-only, with a button to make an editable copy.
    fn builtin_ui(&mut self, ui: &mut Ui, m: &Material, own: &[Material]) -> Option<Action> {
        ui.label(RichText::new(&m.name).strong());
        ui.weak("Built-in material (read-only)");
        ui.add_space(6.0);
        let line = |ui: &mut Ui, label: &str, value: String| {
            ui.horizontal(|ui| {
                ui.add_sized([LABEL_WIDTH, 20.0], egui::Label::new(label));
                ui.label(value);
            });
        };
        match &m.properties {
            Properties::Dielectric { er, tand, .. } => {
                let (er, tand) = (*er, *tand);
                line(ui, "er", format_g(er));
                line(ui, "tan d", format_g(tand));
                let at = m.freq_hz.map_or("any frequency".into(), |f| format!("{} GHz", format_g(f / 1e9)));
                line(ui, "Given at", at);
            }
            Properties::Conductor { sigma, mu } => {
                line(ui, "Conductivity", format!("{} MS/m", format_g(*sigma / 1e6)));
                line(ui, "Permeability", materials::permeability_text(mu));
            }
            _ => line(ui, "Model", m.summary()),
        }
        ui.horizontal_top(|ui| {
            ui.add_sized([LABEL_WIDTH, 20.0], egui::Label::new("Source"));
            ui.add(egui::Label::new(&m.source).wrap());
        });
        if m.class() == MaterialClass::Dielectric {
            ui.add_space(6.0);
            preview_ui(ui, Some(m), self.f_hz);
        }
        ui.add_space(8.0);
        if ui.button("Duplicate to edit").clicked() {
            self.draft = None;
            let id = m.id.clone();
            self.selected = None;
            self.draft = Some(duplicate(materials::find(&id)?, own));
        }
        None
    }
}
