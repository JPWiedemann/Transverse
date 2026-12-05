//! The fields of a dielectric in the material dialog: the model chooser and the entries of each model.

use eframe::egui::{self, TextEdit, Ui};
use transverse_core::units::{FREQ_UNITS, format_g};
use transverse_gui::material_draft::{Draft, DraftError, Model, WidebandEntry};

use super::LABEL_WIDTH;

/// The box that takes pasted table rows, while open, and what the last paste did.
#[derive(Default)]
pub(super) struct Paste {
    pub(super) open: Option<String>,
    pub(super) note: Option<String>,
}

fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_sized([LABEL_WIDTH, 22.0], egui::Label::new(label));
        add(ui);
    });
}

fn error_line(ui: &mut Ui, error: Option<&DraftError>, field: &str) {
    if let Some(e) = error.filter(|e| e.field == field) {
        ui.horizontal(|ui| {
            ui.add_space(LABEL_WIDTH + 8.0);
            ui.colored_label(ui.visuals().error_fg_color, &e.message);
        });
    }
}

fn unit_combo(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, unit: &mut String) {
    egui::ComboBox::from_id_salt(id).selected_text(unit.as_str()).width(64.0).show_ui(ui, |ui| {
        for (u, _) in FREQ_UNITS {
            ui.selectable_value(unit, u.to_string(), u);
        }
    });
}

fn number(ui: &mut Ui, text: &mut String) {
    ui.add(TextEdit::singleline(text).desired_width(110.0));
}

/// The fields of the dielectric `d`, with `error` the error of the last save.
pub(super) fn fields(ui: &mut Ui, d: &mut Draft, error: Option<&DraftError>, paste: &mut Paste) {
    row(ui, "Model", |ui| {
        egui::ComboBox::from_id_salt("draft_model").selected_text(d.model.label()).width(180.0).show_ui(
            ui,
            |ui| {
                for m in Model::ALL {
                    ui.selectable_value(&mut d.model, m, m.label());
                }
            },
        );
    });
    match d.model {
        Model::Constant => {
            row(ui, "er", |ui| number(ui, &mut d.er));
            error_line(ui, error, "er");
            row(ui, "tan d", |ui| number(ui, &mut d.tand));
            error_line(ui, error, "tand");
            hint(ui, "The same values at every frequency.");
        }
        Model::Wideband => wideband(ui, d, error),
        Model::Debye => debye(ui, d, error),
        Model::Table => table(ui, d, error, paste),
    }
}

fn hint(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(LABEL_WIDTH + 8.0);
        ui.weak(text);
    });
}

fn wideband(ui: &mut Ui, d: &mut Draft, error: Option<&DraftError>) {
    row(ui, "Entered as", |ui| {
        let mut entry = d.entry;
        ui.selectable_value(&mut entry, WidebandEntry::Point, "Dk/Df at one frequency");
        ui.selectable_value(&mut entry, WidebandEntry::Parameters, "Model parameters");
        d.set_entry(entry);
    });
    match d.entry {
        WidebandEntry::Point => {
            row(ui, "er", |ui| number(ui, &mut d.er));
            error_line(ui, error, "er");
            row(ui, "tan d", |ui| number(ui, &mut d.tand));
            error_line(ui, error, "tand");
            row(ui, "At", |ui| {
                number(ui, &mut d.freq);
                unit_combo(ui, "draft_freq_unit", &mut d.freq_unit);
            });
            error_line(ui, error, "freq");
            match d.derived() {
                Some(m) => hint(
                    ui,
                    &format!(
                        "eps_inf {}, delta_eps {}",
                        format_g(round(m.eps_inf)),
                        format_g(round(m.delta))
                    ),
                ),
                None => hint(ui, "Djordjevic-Sarkar: the slow change of a laminate, through this point."),
            }
        }
        WidebandEntry::Parameters => {
            row(ui, "eps_inf", |ui| number(ui, &mut d.eps_inf));
            error_line(ui, error, "eps_inf");
            row(ui, "delta_eps", |ui| number(ui, &mut d.delta));
            error_line(ui, error, "delta");
        }
    }
    egui::CollapsingHeader::new("Relaxation band").id_salt("draft_band").show(ui, |ui| {
        for (k, label) in ["From", "To"].into_iter().enumerate() {
            let (text, unit) = &mut d.band[k];
            row(ui, label, |ui| {
                number(ui, text);
                unit_combo(ui, ("draft_band_unit", k), unit);
            });
        }
        hint(ui, "The loss is spread evenly (in log f) over this band; 1 kHz to 1 THz is usual.");
    });
    error_line(ui, error, "band");
}

fn round(v: f64) -> f64 {
    (v * 1e4).round() / 1e4
}

fn debye(ui: &mut Ui, d: &mut Draft, error: Option<&DraftError>) {
    row(ui, "eps_inf", |ui| number(ui, &mut d.debye_inf));
    error_line(ui, error, "debye_inf");
    let mut remove = None;
    ui.horizontal(|ui| {
        ui.add_space(LABEL_WIDTH + 8.0);
        egui::Grid::new("draft_poles").num_columns(3).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label("Step delta_eps");
            ui.horizontal(|ui| {
                ui.label("Pole frequency");
                unit_combo(ui, "draft_pole_unit", &mut d.pole_unit);
            });
            ui.end_row();
            let many = d.poles.len() > 1;
            for (k, [delta, f]) in d.poles.iter_mut().enumerate() {
                number(ui, delta);
                number(ui, f);
                if ui.add_enabled(many, egui::Button::new("−")).on_hover_text("Remove the pole").clicked() {
                    remove = Some(k);
                }
                ui.end_row();
            }
        });
    });
    if let Some(k) = remove {
        d.poles.remove(k);
    }
    ui.horizontal(|ui| {
        ui.add_space(LABEL_WIDTH + 8.0);
        if ui.button("+ Pole").clicked() {
            let f = d.poles.last().map_or("1".to_string(), |p| p[1].clone());
            d.poles.push(["0.1".into(), f]);
        }
    });
    error_line(ui, error, "poles");
    hint(ui, "er = eps_inf + Σ delta_eps / (1 + j f / f_pole): causal by construction.");
}

fn table(ui: &mut Ui, d: &mut Draft, error: Option<&DraftError>, paste: &mut Paste) {
    let mut remove = None;
    egui::Grid::new("draft_rows").num_columns(4).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label("Frequency");
            unit_combo(ui, "draft_row_unit", &mut d.row_unit);
        });
        ui.label("Dk (er)");
        ui.label("Df (tan d)");
        ui.end_row();
        let many = d.rows.len() > 2;
        for (k, cells) in d.rows.iter_mut().enumerate() {
            for c in cells.iter_mut() {
                number(ui, c);
            }
            if ui.add_enabled(many, egui::Button::new("−")).on_hover_text("Remove the row").clicked() {
                remove = Some(k);
            }
            ui.end_row();
        }
    });
    if let Some(k) = remove {
        d.rows.remove(k);
    }
    ui.horizontal(|ui| {
        if ui.button("+ Row").clicked() {
            let last = d.rows.last().cloned().unwrap_or_default();
            d.rows.push(last);
        }
        if ui.button("Paste rows…").on_hover_text("Rows of frequency, Dk and Df from a spreadsheet").clicked()
        {
            paste.open = Some(String::new());
            paste.note = None;
        }
    });
    if let Some(text) = &mut paste.open {
        ui.weak(format!(
            "Paste rows of frequency ({}), Dk, Df: tabs, commas, semicolons or spaces between them.",
            d.row_unit
        ));
        ui.add(TextEdit::multiline(text).desired_rows(4).desired_width(f32::INFINITY).code_editor());
        let mut close = false;
        ui.horizontal(|ui| {
            if ui.button("Take rows").clicked() {
                paste.note = Some(d.paste_rows(text));
                close = true;
            }
            close |= ui.button("Cancel").clicked();
        });
        if close {
            paste.open = None;
        }
    }
    if let Some(note) = &paste.note {
        ui.weak(note);
    }
    error_line(ui, error, "rows");
    ui.weak("Values are interpolated in log f between rows; outside the table its end values hold.");
}
