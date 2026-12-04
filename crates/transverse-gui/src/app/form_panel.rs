//! The side panel: presets and the parameter form in collapsible groups, and below it, always in view,
//! the synthesis targets and the action buttons.

use eframe::egui::{self, Align, Button, CollapsingHeader, Layout, Ui, vec2};
use transverse_core::units::parse_number;
use transverse_gui::form::{FieldState, unit_options};
use transverse_lines::model::{ParamKind, ParamSet, ParamSpec, Preset, is_visible};

use super::App;
use crate::theme;

/// Width of all entry boxes [points]: room for about 12 characters.
const ENTRY_WIDTH: f32 = 112.0;
/// Width of the column of units, the same for dropdowns and fixed units. It must hold the widest unit: a row
/// that is wider than the panel makes the panel grow with every frame.
const UNIT_WIDTH: f32 = 72.0;
const MIN_LABEL_WIDTH: f32 = 100.0;
/// Presets per row.
const PRESET_COLUMNS: usize = 3;

/// The widths of the three columns, the same in every group of the panel.
#[derive(Clone, Copy)]
struct Columns {
    label: f32,
}

impl Columns {
    fn of(ui: &Ui) -> Self {
        let gaps = 2.0 * ui.spacing().item_spacing.x;
        Self { label: (ui.available_width() - ENTRY_WIDTH - UNIT_WIDTH - gaps).max(MIN_LABEL_WIDTH) }
    }

    /// Width of a control that spans the entry and the unit column.
    fn wide(ui: &Ui) -> f32 {
        ENTRY_WIDTH + ui.spacing().item_spacing.x + UNIT_WIDTH
    }
}

/// A cell of fixed width in a row.
fn cell(ui: &mut Ui, width: f32, content: impl FnOnce(&mut Ui)) {
    let size = vec2(width, ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        ui.set_width(width);
        content(ui);
    });
}

fn label_cell(ui: &mut Ui, columns: Columns, text: &str) {
    cell(ui, columns.label, |ui| {
        ui.add(egui::Label::new(text).wrap());
    });
}

/// An entry box with its content centred in the height of the row (red text while it is not a number).
fn entry_box(ui: &mut Ui, text: &mut String, bad: bool, hint: &'static str) {
    let danger = theme::of(ui).danger;
    let edit = egui::TextEdit::singleline(text)
        .text_color_opt(bad.then_some(danger))
        .hint_text(hint)
        .align(egui::Align2::LEFT_CENTER);
    ui.add_sized([ENTRY_WIDTH, ui.spacing().interact_size.y], edit);
}

fn entry(ui: &mut Ui, text: &mut String) {
    let bad = parse_number(text).is_none();
    entry_box(ui, text, bad, "");
}

/// Like [`entry`], but an empty text is fine; `hint` says what that means.
fn entry_optional(ui: &mut Ui, text: &mut String, hint: &'static str) {
    let bad = !text.trim().is_empty() && parse_number(text).is_none();
    entry_box(ui, text, bad, hint);
}

/// The presets as one set of equal buttons.
fn preset_buttons<'a>(ui: &mut Ui, presets: &'a [Preset]) -> Option<&'a Preset> {
    let mut chosen = None;
    theme::card(ui).inner_margin(4).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        let columns = PRESET_COLUMNS as f32;
        let width = (ui.available_width() - (columns - 1.0) * 4.0) / columns;
        for row in presets.chunks(PRESET_COLUMNS) {
            ui.horizontal(|ui| {
                for p in row {
                    let size = vec2(width, ui.spacing().interact_size.y);
                    let button = Button::new(egui::RichText::new(p.label).size(12.0)).truncate();
                    if ui.add_sized(size, button).on_hover_text(p.label).clicked() {
                        chosen = Some(p);
                    }
                }
            });
        }
    });
    chosen
}

impl App {
    /// The whole panel: the actions stay at the bottom, the form scrolls above them.
    pub(super) fn side_panel(&mut self, ui: &mut Ui) {
        let frame = egui::Frame::new().inner_margin(egui::Margin { right: 6, top: 6, bottom: 8, left: 0 });
        egui::Panel::bottom("actions").frame(frame).resizable(false).show(ui, |ui| {
            theme::card(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                self.synthesis_ui(ui);
                ui.add_space(4.0);
                self.buttons_ui(ui);
            });
        });
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // room for the scroll bar, so that it does not cover the cards
            egui::Frame::new().inner_margin(egui::Margin { right: 6, ..Default::default() }).show(ui, |ui| {
                self.form_ui(ui);
            });
        });
    }

    fn form_ui(&mut self, ui: &mut Ui) {
        let model = self.model.clone();
        let controls = self.form.control_set(&*model);
        let mut preset = None;
        let mut unit_change: Option<(&'static str, String)> = None;
        let mut pick: Option<(&'static str, String)> = None;
        let busy = self.busy();

        // only what the structure uses; a group without such a field is left out
        let mut groups: Vec<(&str, Vec<&ParamSpec>)> = Vec::new();
        for spec in model.params().iter().filter(|s| is_visible(s.visible_when, &controls)) {
            match groups.last_mut() {
                Some((g, v)) if *g == spec.group => v.push(spec),
                _ => groups.push((spec.group, vec![spec])),
            }
        }

        ui.add_enabled_ui(!busy, |ui| {
            if !model.presets().is_empty() {
                preset = preset_buttons(ui, model.presets());
            }
            for (group, specs) in groups {
                theme::card(ui).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let open = !self.collapsed.contains(group);
                    let header = CollapsingHeader::new(theme::heading(group))
                        .id_salt(("group", group))
                        .default_open(open)
                        .show_unindented(ui, |ui| {
                            let columns = Columns::of(ui);
                            for spec in specs {
                                ui.horizontal(|ui| {
                                    self.param_row(ui, columns, spec, &mut unit_change, &mut pick)
                                });
                            }
                        });
                    if header.header_response.clicked() && !self.collapsed.remove(group) {
                        self.collapsed.insert(group.to_string());
                    }
                });
            }
        });
        if let Some(p) = preset {
            self.form.apply_preset(p);
        }
        if let Some((key, unit)) = unit_change {
            self.form.change_unit(&*model, key, &unit);
        }
        if let Some((key, id)) = pick {
            self.form.pick_material(&*model, key, &id);
        }
        // the values of the picked dielectrics follow the frequency as it is typed
        self.form.refresh_materials(&*model);
    }

    fn param_row(
        &mut self,
        ui: &mut Ui,
        columns: Columns,
        spec: &'static ParamSpec,
        unit_change: &mut Option<(&'static str, String)>,
        pick: &mut Option<(&'static str, String)>,
    ) {
        if let ParamKind::Material { class, .. } = spec.kind {
            let Some(FieldState::Material(id)) = self.form.fields.get(spec.key) else { return };
            let id = id.clone();
            label_cell(ui, columns, spec.label);
            self.material_picker(ui, Columns::wide(ui), spec.key, class, &id, pick);
            return;
        }
        let options = unit_options(spec);
        let locked = self.form.locked(&*self.model, spec.key);
        // a dielectric's value at the typed frequency: the form says which
        let at =
            self.form.at_frequency(&*self.model, spec.key).then(|| self.form.frequency_text(&*self.model));
        let Some(state) = self.form.fields.get_mut(spec.key) else {
            return;
        };
        match state {
            FieldState::Quantity { text, unit } => {
                label_cell(ui, columns, spec.label);
                if locked {
                    ui.add_enabled_ui(false, |ui| entry(ui, text))
                        .response
                        .on_disabled_hover_text("Set by the material. Pick \"Custom\" to edit it.");
                } else {
                    entry(ui, text);
                }
                if let Some(at) = at {
                    let text = at.map_or(String::new(), |f| format!("@ {f}"));
                    cell(ui, UNIT_WIDTH, |ui| {
                        ui.add(egui::Label::new(egui::RichText::new(text).weak().size(11.5)).truncate())
                            .on_hover_text("The value of the material at the frequency of the analysis");
                    });
                } else if options.is_empty() {
                    ui.weak(&*unit);
                } else {
                    egui::ComboBox::from_id_salt((spec.key, "unit"))
                        .selected_text(&*unit)
                        .width(UNIT_WIDTH)
                        .truncate()
                        .show_ui(ui, |ui| {
                            for o in &options {
                                if ui.selectable_label(unit == o, *o).clicked() && unit != o {
                                    *unit_change = Some((spec.key, o.to_string()));
                                }
                            }
                        });
                }
            }
            FieldState::Flag(b) => {
                ui.checkbox(b, spec.label);
            }
            FieldState::Choice(i) => {
                let ParamKind::Choice(opts, _) = spec.kind else { return };
                label_cell(ui, columns, spec.label);
                egui::ComboBox::from_id_salt((spec.key, "choice"))
                    .selected_text(opts[(*i).min(opts.len() - 1)])
                    .width(Columns::wide(ui))
                    .truncate()
                    .show_ui(ui, |ui| {
                        for (k, o) in opts.iter().enumerate() {
                            ui.selectable_value(i, k, *o);
                        }
                    });
            }
            // drawn above, before the form is borrowed
            FieldState::Material(_) => {}
        }
    }

    /// The chosen synthesis target, or the first one the structure offers if it does not offer the chosen one.
    pub(super) fn shown_target(&self, controls: &ParamSet) -> usize {
        let targets = self.model.synth_targets();
        match targets.get(self.synth_target) {
            Some(t) if is_visible(t.visible_when, controls) => self.synth_target,
            _ => targets.iter().position(|t| is_visible(t.visible_when, controls)).unwrap_or(0),
        }
    }

    pub(super) fn synthesis_ui(&mut self, ui: &mut Ui) {
        let busy = self.busy();
        let targets = self.model.synth_targets();
        let controls = self.form.control_set(&*self.model);
        self.synth_target = self.shown_target(&controls);
        ui.add_enabled_ui(!busy, |ui| {
            ui.label(theme::heading("Synthesis"));
            let columns = Columns::of(ui);
            // first, because it decides which targets there are
            ui.horizontal(|ui| {
                label_cell(ui, columns, "Vary");
                egui::ComboBox::from_id_salt("synth_target")
                    .selected_text(targets[self.synth_target].label)
                    .width(Columns::wide(ui))
                    .truncate()
                    .show_ui(ui, |ui| {
                        for (k, t) in
                            targets.iter().enumerate().filter(|(_, t)| is_visible(t.visible_when, &controls))
                        {
                            ui.selectable_value(&mut self.synth_target, k, t.label);
                        }
                    });
            });
            // the combo box may just have changed it: draw the targets it has now
            let target = &targets[self.synth_target];
            for quantity in std::iter::once(target.quantity).chain(target.second) {
                ui.horizontal(|ui| {
                    label_cell(ui, columns, &format!("Target {quantity}"));
                    entry(ui, self.targets.text(quantity));
                    ui.weak("Ω");
                });
            }
            // optional: the line length is set from the phase, it does not change the search
            ui.horizontal(|ui| {
                label_cell(ui, columns, "Phase (optional)");
                entry_optional(ui, &mut self.phase_target, "keep length");
                ui.weak("°").on_hover_text("Sets the line length for this phase; empty keeps the length");
            });
        });
    }

    fn buttons_ui(&mut self, ui: &mut Ui) {
        let busy = self.busy();
        ui.horizontal(|ui| {
            let gaps = 2.0 * ui.spacing().item_spacing.x;
            let size = vec2((ui.available_width() - gaps) / 3.0, 32.0);
            if theme::primary_button(ui, "Analyze", !busy, size).clicked() {
                self.start(ui.ctx(), false);
            }
            if ui.add_enabled(!busy, Button::new("Synthesize").min_size(size)).clicked() {
                self.start(ui.ctx(), true);
            }
            if ui.add_enabled(busy, Button::new("Cancel").min_size(size)).clicked() {
                if let Some(w) = &self.worker {
                    w.cancel();
                }
                self.status = "Cancelling (after the current linear solve) ...".into();
            }
        });
    }
}
