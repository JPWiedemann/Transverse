//! The bar above everything: the line type and the preferences that apply to all tabs.

use eframe::egui::{self, Align, Layout};
use transverse_core::units::UnitSystem;
use transverse_gui::prefs::ThemeChoice;

use super::{App, egui_theme};

impl App {
    /// Global preferences: unit system (all tabs) and colour theme.
    pub(super) fn toolbar_ui(&mut self, ui: &mut egui::Ui) {
        let before = self.prefs;
        ui.heading("Transverse");
        ui.add_space(6.0);
        ui.weak(self.model.name());
        // laid out from the right: the theme comes first
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let detected = match ui.ctx().system_theme() {
                Some(egui::Theme::Dark) => "dark",
                Some(egui::Theme::Light) => "light",
                None => "not reported by the window system",
            };
            egui::ComboBox::from_id_salt("theme")
                .selected_text(self.prefs.theme.label())
                .width(88.0)
                .show_ui(ui, |ui| {
                    for t in ThemeChoice::ALL {
                        ui.selectable_value(&mut self.prefs.theme, t, t.label());
                    }
                })
                .response
                .on_hover_text(format!("System follows the desktop theme. Detected: {detected}."));
            ui.weak("Theme");
            ui.add_space(14.0);
            egui::ComboBox::from_id_salt("unit_system")
                .selected_text(self.prefs.units.label())
                .width(88.0)
                .show_ui(ui, |ui| {
                    for u in [UnitSystem::Metric, UnitSystem::Imperial] {
                        ui.selectable_value(&mut self.prefs.units, u, u.label());
                    }
                })
                .response
                .on_hover_text("Lengths, losses and field strengths in the results and plots");
            ui.weak("Units");
            ui.add_space(14.0);
            if ui.button("Materials…").on_hover_text("Own materials: make, edit, import and export").clicked()
            {
                let id = None;
                self.materials_dialog =
                    Some(super::materials_dialog::MaterialsDialog::open(&self.form.own_materials, id));
            }
        });
        if self.prefs != before {
            ui.ctx().set_theme(egui_theme(self.prefs.theme));
            self.save_settings();
        }
    }
}
