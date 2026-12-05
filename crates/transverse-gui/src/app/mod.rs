//! Main window: parameter form on the left, result tabs on the right.

mod form_panel;
mod material_picker;
mod materials_dialog;

use materials_dialog::Action;
mod tabs;
mod toolbar;

use std::path::PathBuf;
use std::sync::Arc;

use std::collections::BTreeSet;

use crate::theme;
use crate::views::field::FieldView;
use crate::views::loss::LossView;
use crate::views::return_current::ReturnView;
use eframe::egui;
use transverse_core::units::parse_number;
use transverse_gui::form::FormState;
use transverse_gui::prefs::{Prefs, ThemeChoice};
use transverse_gui::settings::{self, LineSettings, Settings};
use transverse_gui::targets::TargetValues;
use transverse_gui::worker::{Job, Msg, Worker};
use transverse_lines::model::{Analysis, LineModel, ParamKind};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    CrossSection,
    Results,
    Field,
    ReturnCurrent,
    Loss,
}

/// Key of the folded form groups in the settings' `ui` map.
const COLLAPSED_KEY: &str = "collapsed_groups";

fn egui_theme(t: ThemeChoice) -> egui::ThemePreference {
    match t {
        ThemeChoice::System => egui::ThemePreference::System,
        ThemeChoice::Light => egui::ThemePreference::Light,
        ThemeChoice::Dark => egui::ThemePreference::Dark,
    }
}

const TABS: [(Tab, &str); 5] = [
    (Tab::CrossSection, "Cross-section"),
    (Tab::Results, "Results"),
    (Tab::Field, "Field"),
    (Tab::ReturnCurrent, "Return current"),
    (Tab::Loss, "Loss vs f"),
];

pub struct App {
    model: Arc<dyn LineModel>,
    form: FormState,
    synth_target: usize,
    /// The mode shown in the return-current and loss tabs (of a pair).
    shown_mode: usize,
    /// The synthesis target values, one per quantity.
    targets: TargetValues,
    /// Electrical length to reach in degrees; empty keeps the line length.
    phase_target: String,
    settings: Settings,
    settings_path: PathBuf,
    worker: Option<Worker>,
    status: String,
    result: Option<Analysis>,
    field_view: FieldView,
    loss_view: LossView,
    /// Unit system and theme, applied to all tabs.
    prefs: Prefs,
    return_view: ReturnView,
    /// Counts results; plots reset their bounds when a new one arrives.
    generation: u64,
    tab: Tab,
    /// Groups of the form that are folded away.
    collapsed: BTreeSet<String>,
    /// The material field whose list is open, and the text typed into its search box.
    material_search: Option<(&'static str, String)>,
    /// The material dialog, while open.
    materials_dialog: Option<materials_dialog::MaterialsDialog>,
    error: Option<String>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings_path = settings::default_path();
        let (settings, note) = settings::load(&settings_path);
        Self::with_settings(&cc.egui_ctx, settings, settings_path, note)
    }

    fn with_settings(
        ctx: &egui::Context,
        settings: Settings,
        settings_path: PathBuf,
        note: Option<String>,
    ) -> Self {
        let model = transverse_lines::find_model(&settings.line_type)
            .unwrap_or_else(|| transverse_lines::registry().remove(0));
        let mut form = FormState::new(&*model);
        form.own_materials = settings.materials.clone();
        let prefs = Prefs::load(&settings.ui);
        theme::apply(ctx);
        let collapsed = settings
            .ui
            .get(COLLAPSED_KEY)
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        ctx.set_theme(egui_theme(prefs.theme));
        let mut field_view = FieldView::default();
        field_view.load(&settings.ui);
        let mut loss_view = LossView::default();
        loss_view.load(&settings.ui);
        let mut synth_target = 0;
        let mut targets = TargetValues::default();
        let mut phase_target = String::new();
        if let Some(ls) = settings.lines.get(model.id()) {
            form.load_saved(&*model, &ls.fields);
            if let Some(id) = ls.extra.get("synth_target").and_then(|v| v.as_str()) {
                synth_target = model.synth_targets().iter().position(|t| t.id == id).unwrap_or(0);
            }
            targets = TargetValues::load(&ls.extra, model.synth_targets().get(synth_target));
            if let Some(p) = ls.extra.get("phase_target").and_then(|v| v.as_str()) {
                phase_target = p.to_string();
            }
        }
        Self {
            model,
            form,
            synth_target,
            shown_mode: 0,
            targets,
            phase_target,
            settings,
            settings_path,
            worker: None,
            status: note.unwrap_or_else(|| "Ready".into()),
            result: None,
            field_view,
            loss_view,
            prefs,
            return_view: ReturnView::default(),
            generation: 0,
            tab: Tab::CrossSection,
            collapsed,
            material_search: None,
            materials_dialog: None,
            error: None,
        }
    }

    /// The frequency currently typed in the parameter form [Hz], if it parses.
    fn form_frequency(&self) -> Option<f64> {
        let spec = self.model.params().iter().find(|p| matches!(p.kind, ParamKind::Frequency { .. }))?;
        self.form.to_params(&*self.model).ok()?.num(spec.key).ok()
    }

    fn busy(&self) -> bool {
        self.worker.is_some()
    }

    fn save_settings(&mut self) {
        self.settings.materials = self.form.own_materials.clone();
        let mut ls = LineSettings { fields: self.form.to_saved(), ..Default::default() };
        let target = self.model.synth_targets()[self.synth_target].id;
        ls.extra.insert("synth_target".into(), target.into());
        self.targets.save(&mut ls.extra);
        ls.extra.insert("phase_target".into(), self.phase_target.clone().into());
        self.field_view.save(&mut self.settings.ui);
        self.prefs.save(&mut self.settings.ui);
        let collapsed = self.collapsed.iter().cloned().collect::<Vec<_>>();
        self.settings.ui.insert(COLLAPSED_KEY.into(), collapsed.into());
        self.loss_view.save(&mut self.settings.ui);
        self.settings.line_type = self.model.id().to_string();
        self.settings.lines.insert(self.model.id().to_string(), ls);
        if let Err(e) = settings::save(&self.settings_path, &self.settings) {
            self.status = format!("Could not save settings: {e}");
        }
    }

    fn start(&mut self, ctx: &egui::Context, synth: bool) {
        let params = match self.form.to_params(&*self.model) {
            Ok(p) => p,
            Err(e) => {
                self.error = Some(e.to_string());
                return;
            }
        };
        let job = if synth {
            let shown = self.shown_target(&self.form.control_set(&*self.model));
            let quantity = self.model.synth_targets()[shown].quantity;
            let Some(z0) = parse_number(self.targets.text(quantity)).filter(|z| *z > 0.0) else {
                self.error = Some(format!("Target {quantity}: enter a positive number"));
                return;
            };
            // the phase is optional: the line length follows from it (and eps_eff) after the Z0 synthesis
            let phase_deg = if self.phase_target.trim().is_empty() {
                None
            } else {
                let Some(ph) = parse_number(&self.phase_target).filter(|v| *v > 0.0) else {
                    self.error =
                        Some("Target phase: enter a positive number of degrees or leave it empty".into());
                    return;
                };
                Some(ph)
            };
            let target = self.shown_target(&self.form.control_set(&*self.model));
            let target = &self.model.synth_targets()[target];
            let second = match target.second {
                Some(name) => {
                    let Some(z) = parse_number(self.targets.text(name)).filter(|z| *z > 0.0) else {
                        self.error = Some(format!("Target {name}: enter a positive number"));
                        return;
                    };
                    Some(z)
                }
                None => None,
            };
            let target_id = target.id.to_string();
            Job::Synthesize { params, target_id, z0, second, phase_deg }
        } else {
            Job::Analyze { params }
        };
        self.save_settings();
        let ctx = ctx.clone();
        self.worker = Some(Worker::start(self.model.clone(), job, move || ctx.request_repaint()));
        self.status = "Starting ...".into();
    }

    fn poll_worker(&mut self) {
        let Some(w) = &mut self.worker else { return };
        let msgs = w.poll();
        let el = w.elapsed().as_secs_f64();
        let mut finished = false;
        for m in msgs {
            match m {
                Msg::Progress(p) => self.status = format!("[{el:5.1} s]  {p}"),
                Msg::Cancelled => {
                    self.status = format!("Cancelled after {el:.1} s");
                    finished = true;
                }
                Msg::Error(e) => {
                    self.status = "Error".into();
                    self.error = Some(e);
                    finished = true;
                }
                Msg::Done(out) => {
                    if let Some(p) = &out.new_params {
                        self.form.set_params(&*self.model, p);
                    }
                    let nodes = out.analysis.accuracy.as_ref().map_or(0, |a| a.nodes);
                    let headline = match &out.analysis.pair {
                        Some(pair) => {
                            format!("Zdiff = {:.3} Ohm, Zcomm = {:.3} Ohm", pair.z_diff, pair.z_comm)
                        }
                        None => format!("Z0 = {:.3} Ohm", out.analysis.modes[0].z0),
                    };
                    self.status = format!("Done in {el:.1} s: {headline}, {nodes} nodes");
                    self.result = Some(out.analysis);
                    self.field_view.new_result();
                    self.generation += 1;
                    if self.tab == Tab::CrossSection {
                        self.tab = Tab::Results;
                    }
                    finished = true;
                }
            }
        }
        if finished {
            self.worker = None;
            self.save_settings();
        }
    }
}

/// Width of the side panel until it is dragged [points].
const SIDE_WIDTH: f32 = 430.0;

fn side_panel_frame(colors: &theme::Palette) -> egui::Panel {
    let margin = egui::Margin { left: 10, right: 4, top: 10, bottom: 0 };
    egui::Panel::left("form")
        .frame(egui::Frame::new().fill(colors.bg).inner_margin(margin))
        .resizable(true)
        .default_size(SIDE_WIDTH)
        .min_size(370.0)
}

impl eframe::App for App {
    /// What shows through between the panels.
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        theme::palette(visuals.dark_mode).bg.to_normalized_gamma_f32()
    }

    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.busy() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }

        let colors = theme::of(ui);
        let bar = egui::Frame::new().fill(colors.panel).inner_margin(egui::Margin::symmetric(14, 8));
        egui::Panel::top("toolbar").frame(bar).show(ui, |ui| {
            ui.horizontal(|ui| self.toolbar_ui(ui));
        });

        let status = bar.inner_margin(egui::Margin::symmetric(14, 5));
        egui::Panel::bottom("status").frame(status).show(ui, |ui| {
            ui.horizontal(|ui| {
                if self.busy() {
                    ui.spinner();
                }
                ui.weak(&self.status);
            });
        });

        side_panel_frame(colors).show(ui, |ui| self.side_panel(ui));

        let content = egui::Frame::new().fill(colors.bg).inner_margin(egui::Margin::symmetric(14, 8));
        egui::CentralPanel::default().frame(content).show(ui, |ui| self.tab_ui(ui));

        self.materials_dialog_ui(ui.ctx());

        if let Some(msg) = self.error.clone() {
            egui::Window::new("Error")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.label(msg);
                    if ui.button("OK").clicked() {
                        self.error = None;
                    }
                });
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(w) = &self.worker {
            w.cancel();
        }
        self.save_settings();
    }
}

impl App {
    /// Draw the material dialog, if open, and make the changes it asks for.
    fn materials_dialog_ui(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &mut self.materials_dialog else { return };
        let model = self.model.clone();
        let form = &self.form;
        let uses = |id: &str| {
            form.fields_using(&*model, id)
                .iter()
                .map(|s| format!("{} ({})", s.label, s.group.to_lowercase()))
                .collect()
        };
        let own = self.form.own_materials.clone();
        let f_hz = form.frequency(&*model);
        let Some(action) = dialog.show(ctx, &own, &uses, f_hz) else { return };
        let mut own = own;
        match action {
            Action::Save(m, assign_to) => {
                let id = m.id.clone();
                match own.iter_mut().find(|o| o.id == m.id) {
                    Some(o) => *o = m,
                    None => own.push(m),
                }
                self.form.set_own_materials(&*model, own);
                if let Some(key) = assign_to {
                    self.form.pick_material(&*model, key, &id);
                }
            }
            Action::Delete(id) => {
                own.retain(|m| m.id != id);
                self.form.set_own_materials(&*model, own);
            }
            Action::Import(added) => {
                own.extend(added);
                self.form.set_own_materials(&*model, own);
            }
            Action::Close => {
                self.materials_dialog = None;
                return;
            }
        }
        self.save_settings();
    }
}

#[cfg(test)]
mod tests;
