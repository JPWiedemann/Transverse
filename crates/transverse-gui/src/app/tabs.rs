//! The result tabs.

use eframe::egui;
use transverse_lines::model::Analysis;

use super::{App, TABS, Tab};
use crate::theme;
use crate::views::cross_section;
use crate::views::loss::LossData;
use crate::views::results;

/// The mode of a pair, for the mode selector.
fn mode_label(name: &str) -> &'static str {
    if name == "even" { "Even (common)" } else { "Odd (differential)" }
}

impl App {
    /// The mode to show of the current result.
    fn shown_mode_index(&self) -> usize {
        let modes = self.result.as_ref().map_or(0, |a| a.modes.len());
        if self.shown_mode < modes { self.shown_mode } else { 0 }
    }

    /// The choice between the modes of a pair, for the tabs that show one at a time.
    fn mode_selector(&mut self, ui: &mut egui::Ui) {
        if let Some(a) = self.result.as_ref().filter(|a| a.modes.len() > 1) {
            ui.horizontal(|ui| {
                ui.label("Shown mode");
                for (k, m) in a.modes.iter().enumerate() {
                    ui.selectable_value(&mut self.shown_mode, k, mode_label(&m.name));
                }
            });
        }
    }

    pub(super) fn tab_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 22.0;
            for (t, name) in TABS {
                if theme::tab(ui, self.tab == t, name).clicked() {
                    self.tab = t;
                }
            }
        });
        ui.add_space(2.0);
        ui.separator();
        match self.tab {
            Tab::Results => match &self.result {
                Some(a) => results::show(ui, a, self.prefs.units),
                None => {
                    ui.label("No result yet. Press Analyze or Synthesize.");
                }
            },
            Tab::Field => match &mut self.result {
                Some(Analysis { field: Some(f), accuracy, .. }) => {
                    self.field_view.ui(ui, f, accuracy.as_ref(), self.prefs.units)
                }
                _ => {
                    ui.label("No result yet. Press Analyze or Synthesize.");
                }
            },
            Tab::CrossSection => match self.model.schematic(&self.form.control_set(&*self.model)) {
                Some(sch) => cross_section::show(ui, &sch),
                None => {
                    ui.label("This line type has no sketch.");
                }
            },
            Tab::ReturnCurrent => {
                self.mode_selector(ui);
                let k = self.shown_mode_index();
                match self.result.as_ref().and_then(|a| a.modes.get(k)?.split.as_ref()) {
                    // each mode keeps its own zoom only until the other one is shown
                    Some(split) => {
                        let shown = self.generation * 2 + k as u64;
                        self.return_view.ui(ui, split, shown, self.prefs.units)
                    }
                    None => {
                        ui.label("No result yet. Press Analyze or Synthesize.");
                    }
                }
            }
            Tab::Loss => {
                self.mode_selector(ui);
                let k = self.shown_mode_index();
                let live_f = self.form_frequency();
                match self
                    .result
                    .as_ref()
                    .and_then(|a| Some((a.modes.get(k)?, a.freq.get(k)?, &a.dielectrics)))
                {
                    Some((mode, freq, dielectrics)) => {
                        let name = match mode.name.as_str() {
                            "odd" => "Zodd (per trace)",
                            "even" => "Zeven (per trace)",
                            _ => "Z0",
                        };
                        let data = LossData {
                            freq: &**freq,
                            impedance: (name, mode.z0),
                            f_hz: mode.f_hz,
                            form_f_hz: live_f,
                            units: self.prefs.units,
                            generation: self.generation * 2 + k as u64,
                            dielectrics,
                        };
                        self.loss_view.ui(ui, &data)
                    }
                    None => {
                        ui.label("No result yet. Press Analyze or Synthesize.");
                    }
                }
            }
        }
    }
}
