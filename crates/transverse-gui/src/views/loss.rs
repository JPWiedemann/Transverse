//! Loss-versus-frequency tab.

use std::collections::BTreeMap;

use eframe::egui::{self, Color32, vec2};
use egui_plot::{
    GridInput, GridMark, Line, LineStyle, Plot, PlotBounds, PlotPoints, VLine, uniform_grid_spacer,
};
use transverse_core::NP2DB;
use transverse_core::losses::{FreqResponse, sweep};
use transverse_core::units::{FREQ_UNITS, UnitSystem, factor, format_g, grid_steps_mm, parse_number};

use transverse_lines::model::DielectricInfo;

use super::legend::{self, LegendEntry};
use super::nav;
use crate::theme;

const POINTS: usize = 400;
const DEFAULT_FMAX_HZ: f64 = 20e9;
/// Extra room to the right when the set frequency is at or above f max, so its marker is not on the
/// edge of the plot.
const RANGE_MARGIN: f64 = 1.02;
/// Default lower end of a logarithmic axis [Hz] (DC has no place on it); the "f min" entry changes it.
pub const DEFAULT_LOG_FMIN_HZ: f64 = 1e6;
/// Two lines of values under the plot.
const READOUT_HEIGHT: f32 = 44.0;

/// What the loss tab shows.
#[derive(Clone, Copy)]
pub struct LossData<'a> {
    pub freq: &'a dyn FreqResponse,
    /// The impedance of the line whose losses are shown, with its name ("Z0", "Zodd, per trace").
    pub impedance: (&'a str, f64),
    /// Analysis frequency [Hz].
    pub f_hz: f64,
    /// The frequency currently typed in the parameter form [Hz], if it parses.
    pub form_f_hz: Option<f64>,
    pub units: UnitSystem,
    /// Counts results; the plot resets its bounds when it changes.
    pub generation: u64,
    /// How the dielectrics change with frequency.
    pub dielectrics: &'a DielectricInfo,
}

pub struct LossView {
    fmax_text: String,
    fmax_unit: String,
    /// View requested by a button, applied in the next plot pass.
    pending: Option<[f64; 4]>,
    /// Visible bounds as of the last frame.
    bounds: Option<[f64; 4]>,
    /// Logarithmic frequency axis, from the "f min" entry.
    log: bool,
    fmin_text: String,
    fmin_unit: String,
}

impl Default for LossView {
    fn default() -> Self {
        Self {
            fmax_text: "20".into(),
            fmax_unit: "GHz".into(),
            pending: None,
            bounds: None,
            log: false,
            fmin_text: "1".into(),
            fmin_unit: "MHz".into(),
        }
    }
}

/// (label, factor from the plotted dB/mm) of the left axis and of the right axis.
fn loss_axes(units: UnitSystem) -> (&'static str, f64, &'static str, f64) {
    match units {
        UnitSystem::Metric => ("Loss [dB/mm]", 1.0, "Loss [dB/in]", 25.4),
        UnitSystem::Imperial => ("Loss [dB/in]", 25.4, "Loss [dB/mm]", 1.0),
    }
}

/// Losses at `f_ghz` for the cursor readout, evaluated exactly: the unit system's unit first.
pub fn readout_text(freq: &dyn FreqResponse, f_ghz: f64, units: UnitSystem) -> String {
    let p = freq.at(f_ghz * 1e9);
    let (ac, ad) = (p.alpha_c * NP2DB / 1000.0, p.alpha_d * NP2DB / 1000.0);
    let af = p.alpha_c_finish * NP2DB / 1000.0;
    let (_, k1, _, k2) = loss_axes(units);
    let (u1, u2) = match units {
        UnitSystem::Metric => ("dB/mm", "dB/in"),
        UnitSystem::Imperial => ("dB/in", "dB/mm"),
    };
    let v = |name: &str, db_mm: f64| format!("{name}: {:.5} {u1} ({:.4} {u2})", db_mm * k1, db_mm * k2);
    let fin = if af > 0.0 { format!("      {}", v("of it on finished faces", af)) } else { String::new() };
    format!(
        "f = {} GHz      {}{fin}      {}      {}",
        format_g(f_ghz),
        v("Conductor", ac),
        v("Dielectric", ad),
        v("Total", ac + ad)
    )
}

/// Top of the y range that fits the total loss between `f0_ghz` and `f1_ghz`: 5 % above the maximum.
pub fn y_fit(freq: &dyn FreqResponse, f0_ghz: f64, f1_ghz: f64) -> f64 {
    let to_db_mm = NP2DB / 1000.0;
    let (lo, hi) = (f0_ghz.max(0.0), f1_ghz.max(f0_ghz.max(0.0)));
    let m = (0..=60)
        .map(|k| lo + (hi - lo) * k as f64 / 60.0)
        .filter(|f| *f > 0.0)
        .map(|f| {
            let p = freq.at(f * 1e9);
            (p.alpha_c + p.alpha_d) * to_db_mm
        })
        .fold(0.0, f64::max);
    if m > 0.0 { 1.05 * m } else { 1.0 }
}

/// The frequency axis: plot x from a frequency in GHz and back. A logarithmic axis plots `log10(f / GHz)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreqAxis {
    pub log: bool,
    /// Lower end of a logarithmic axis [Hz].
    pub fmin_hz: f64,
}

impl FreqAxis {
    /// A linear axis from 0.
    #[cfg(test)]
    pub const LINEAR: Self = Self { log: false, fmin_hz: DEFAULT_LOG_FMIN_HZ };

    pub fn x(self, f_ghz: f64) -> f64 {
        if self.log { f_ghz.max(self.fmin_hz / 1e9).log10() } else { f_ghz }
    }

    pub fn ghz(self, x: f64) -> f64 {
        if self.log { 10f64.powf(x) } else { x }
    }

    /// The lower end of the full range [GHz]: 0, or f min on a logarithmic axis.
    pub fn fmin_ghz(self) -> f64 {
        if self.log { self.fmin_hz / 1e9 } else { 0.0 }
    }

    /// The frequencies of the curves [Hz] up to `fmax_hz`: evenly spaced, or evenly in the logarithm from f min.
    pub fn sweep(self, fmax_hz: f64) -> Vec<f64> {
        if !self.log || fmax_hz <= self.fmin_hz {
            return sweep(fmax_hz, POINTS);
        }
        let (a, b) = (self.fmin_hz.ln(), fmax_hz.ln());
        (0..POINTS).map(|k| (a + (b - a) * k as f64 / (POINTS - 1) as f64).exp()).collect()
    }
}

/// The lower end of a logarithmic axis [Hz] from the "f min" entry (`None`: not a number): the entry if it lies
/// above 0 and below `fmax_hz`, else 1 MHz, or a thousandth of `fmax_hz` when that is 1 MHz or less.
pub fn log_fmin_hz(entry: Option<f64>, fmax_hz: f64) -> f64 {
    match entry {
        Some(v) if v > 0.0 && v < fmax_hz => v,
        _ if DEFAULT_LOG_FMIN_HZ < fmax_hz => DEFAULT_LOG_FMIN_HZ,
        _ => fmax_hz / 1e3,
    }
}

/// A frequency in the largest unit that keeps it at 1 or more, e.g. "1 kHz", "100 MHz", "2.5 GHz".
pub fn freq_label(hz: f64) -> String {
    let (u, k) = FREQ_UNITS.iter().rev().find(|(_, k)| hz >= *k * (1.0 - 1e-9)).unwrap_or(&FREQ_UNITS[0]);
    format!("{} {u}", format_g(hz / k))
}

/// Grid of a logarithmic axis: a strong line at every decade, weaker ones at 2..9 times it when few decades
/// are visible.
pub fn log_grid(input: GridInput) -> Vec<GridMark> {
    let (lo, hi) = input.bounds;
    let mut marks = Vec::new();
    for d in (lo.floor() as i32)..=(hi.ceil() as i32) {
        marks.push(GridMark { value: d as f64, step_size: 1.0 });
        if hi - lo < 6.0 {
            marks.extend((2..10).map(|k| GridMark { value: d as f64 + (k as f64).log10(), step_size: 0.1 }));
        }
    }
    marks.retain(|m| m.value >= lo && m.value <= hi);
    marks
}

/// A row of the curves in dB/mm: GHz, conductor, dielectric, total, and the part of the conductor loss on faces
/// with a surface finish.
pub type CurveRow = (f64, f64, f64, f64, f64);

/// Curves in dB/mm over `fmax`, at the frequencies of the axis.
pub fn curves(freq: &dyn FreqResponse, fmax_hz: f64, axis: FreqAxis) -> Vec<CurveRow> {
    let to_db_mm = NP2DB / 1000.0;
    let fs = axis.sweep(fmax_hz);
    freq.sample(&fs)
        .iter()
        .zip(&fs)
        .map(|(p, f)| {
            let (c, d) = (p.alpha_c * to_db_mm, p.alpha_d * to_db_mm);
            (f / 1e9, c, d, c + d, p.alpha_c_finish * to_db_mm)
        })
        .collect()
}

impl LossView {
    /// The "f max" entry [Hz]; an invalid entry falls back to 20 GHz.
    pub fn fmax_hz(&self) -> f64 {
        let v =
            parse_number(&self.fmax_text).zip(factor(&FREQ_UNITS, &self.fmax_unit, None)).map(|(v, f)| v * f);
        v.filter(|v| *v > 0.0).unwrap_or(DEFAULT_FMAX_HZ)
    }

    /// Upper end of the plot: the entry, unless the set frequency (the analysis frequency and the
    /// frequency typed in the parameter form, `floor_hz`) is at or above it. Then the plot extends 2 %
    /// past that frequency, so its marker is never exactly on the edge.
    pub fn effective_fmax_hz(&self, floor_hz: f64) -> f64 {
        let entry = self.fmax_hz();
        if floor_hz.is_finite() && floor_hz > 0.0 && floor_hz >= entry {
            floor_hz * RANGE_MARGIN
        } else {
            entry
        }
    }

    /// The "f min" entry [Hz], if it is a number.
    fn fmin_entry(&self) -> Option<f64> {
        parse_number(&self.fmin_text).zip(factor(&FREQ_UNITS, &self.fmin_unit, None)).map(|(v, f)| v * f)
    }

    /// Whether the "f min" entry cannot be used with a plot up to `fmax_hz`.
    fn fmin_bad(&self, fmax_hz: f64) -> bool {
        self.fmin_entry().is_none_or(|v| v <= 0.0 || v >= fmax_hz)
    }

    /// The frequency axis of a plot up to `fmax_hz`.
    pub fn axis(&self, fmax_hz: f64) -> FreqAxis {
        FreqAxis { log: self.log, fmin_hz: log_fmin_hz(self.fmin_entry(), fmax_hz) }
    }

    /// View of the "Full range" button in plot coordinates: from 0 (f min on a logarithmic axis) to the end of the
    /// plot (including the extra margin).
    pub fn full_range_bounds(&self, freq: &dyn FreqResponse, floor_hz: f64) -> [f64; 4] {
        let fmax = self.effective_fmax_hz(floor_hz);
        let axis = self.axis(fmax);
        let (f0, f1) = (axis.fmin_ghz(), fmax / 1e9);
        [axis.x(f0), axis.x(f1), 0.0, y_fit(freq, f0, f1)]
    }

    /// View of the "Fit" button in plot coordinates: the visible frequency range, y scaled to the curves in it.
    /// Only the plotted frequencies count (f min or 0 to the end of the plot), never a zoomed-out view beyond
    /// them.
    pub fn fit_bounds(&self, freq: &dyn FreqResponse, floor_hz: f64) -> [f64; 4] {
        let fmax = self.effective_fmax_hz(floor_hz);
        let axis = self.axis(fmax);
        let (f_lo, f_hi) = (axis.fmin_ghz(), fmax / 1e9);
        let [x0, x1, ..] = self.bounds.unwrap_or([axis.x(f_lo), axis.x(f_hi), 0.0, 0.0]);
        let clamp = |x: f64| axis.ghz(x).clamp(f_lo, f_hi);
        [x0, x1, 0.0, y_fit(freq, clamp(x0), clamp(x1))]
    }

    pub fn load(&mut self, ui: &BTreeMap<String, serde_json::Value>) {
        if let Some(t) = ui.get("fmax_text").and_then(|v| v.as_str()) {
            self.fmax_text = t.to_string();
        }
        if let Some(u) =
            ui.get("fmax_unit").and_then(|v| v.as_str()).filter(|u| FREQ_UNITS.iter().any(|f| f.0 == *u))
        {
            self.fmax_unit = u.to_string();
        }
        if let Some(log) = ui.get("loss_log").and_then(|v| v.as_bool()) {
            self.log = log;
        }
        if let Some(t) = ui.get("fmin_text").and_then(|v| v.as_str()) {
            self.fmin_text = t.to_string();
        }
        if let Some(u) =
            ui.get("fmin_unit").and_then(|v| v.as_str()).filter(|u| FREQ_UNITS.iter().any(|f| f.0 == *u))
        {
            self.fmin_unit = u.to_string();
        }
    }

    pub fn save(&self, ui: &mut BTreeMap<String, serde_json::Value>) {
        ui.insert("fmax_text".into(), self.fmax_text.clone().into());
        ui.insert("fmax_unit".into(), self.fmax_unit.clone().into());
        ui.insert("loss_log".into(), self.log.into());
        ui.insert("fmin_text".into(), self.fmin_text.clone().into());
        ui.insert("fmin_unit".into(), self.fmin_unit.clone().into());
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, data: &LossData<'_>) {
        let LossData { freq, impedance: (name, z), f_hz, form_f_hz, units, generation, dielectrics } = *data;
        let floor = f_hz.max(form_f_hz.unwrap_or(0.0));
        let fmax = self.effective_fmax_hz(floor);
        ui.horizontal(|ui| {
            ui.label("f max");
            let bad = parse_number(&self.fmax_text).is_none();
            ui.add_sized(
                [90.0, ui.spacing().interact_size.y],
                egui::TextEdit::singleline(&mut self.fmax_text)
                    .text_color_opt(bad.then_some(theme::of(ui).danger))
                    .align(egui::Align2::LEFT_CENTER),
            );
            egui::ComboBox::from_id_salt("fmax_unit").selected_text(&self.fmax_unit).width(48.0).show_ui(
                ui,
                |ui| {
                    for (u, _) in FREQ_UNITS {
                        ui.selectable_value(&mut self.fmax_unit, u.to_string(), u);
                    }
                },
            );
            if fmax > self.fmax_hz() {
                ui.weak(format!("plot extended past the set frequency ({} GHz)", format_g(floor / 1e9)));
            }
            if ui
                .button("Fit")
                .on_hover_text("keep the frequency range, scale y to the curves in it")
                .clicked()
            {
                self.pending = Some(self.fit_bounds(freq, floor));
            }
            let range = if self.log { "f min to f max" } else { "0 to f max" };
            if ui.button("Full range").on_hover_text(range).clicked() {
                self.pending = Some(self.full_range_bounds(freq, floor));
            }
            ui.checkbox(&mut self.log, "Log f").on_hover_text("logarithmic frequency axis, from f min");
            if self.log {
                // DC has no place on a logarithmic axis: it starts at f min (above 0, below f max)
                ui.label("f min");
                let bad = self.fmin_bad(fmax);
                ui.add_sized(
                    [70.0, ui.spacing().interact_size.y],
                    egui::TextEdit::singleline(&mut self.fmin_text)
                        .text_color_opt(bad.then_some(theme::of(ui).danger))
                        .align(egui::Align2::LEFT_CENTER),
                )
                .on_hover_text("lower end of the logarithmic axis: above 0 and below f max");
                egui::ComboBox::from_id_salt("fmin_unit").selected_text(&self.fmin_unit).width(48.0).show_ui(
                    ui,
                    |ui| {
                        for (u, _) in FREQ_UNITS {
                            ui.selectable_value(&mut self.fmin_unit, u.to_string(), u);
                        }
                    },
                );
            }
        });
        ui.label(format!("Loss vs frequency ({name} = {z:.2} Ohm; {})", dielectrics.caption()));
        if let Some(note) = dielectrics.range_note(fmax) {
            ui.colored_label(theme::of(ui).warn, note);
        }

        let axis = self.axis(fmax);
        let c = curves(freq, fmax, axis);
        let pending = self.pending.take();
        let finish = c.iter().any(|r| r.4 > 0.0);
        let series = |pick: fn(&CurveRow) -> f64| {
            PlotPoints::from(c.iter().map(|r| [axis.x(r.0), pick(r)]).collect::<Vec<_>>())
        };
        let total_colour = ui.visuals().text_color();
        let [conductor, dielectric, _] = theme::of(ui).series;
        let grid = theme::plot_grid(ui);
        // the primary (left) axis follows the unit system, the other one shows the second unit
        let (axis_label, k_axis, _, _) = loss_axes(units);
        let mut plot = Plot::new(("loss", generation, fmax.to_bits(), self.log, axis.fmin_hz.to_bits()))
            .height((ui.available_height() - READOUT_HEIGHT).max(160.0))
            .x_axis_label(if self.log { "Frequency" } else { "Frequency [GHz]" })
            // a single y axis in the unit of the unit system (the data is dB/mm)
            .y_axis_label(axis_label)
            .y_axis_formatter(move |mark, _| format_g(mark.value * k_axis))
            .y_grid_spacer(uniform_grid_spacer(move |g| grid_steps_mm(g.base_step_size, 1.0 / k_axis)))
            .default_x_bounds(axis.x(axis.fmin_ghz()), axis.x(fmax / 1e9))
            .include_y(0.0)
            .grid_color(grid);
        if self.log {
            // a line at every decade, labelled with its frequency in its own unit
            plot = plot.x_grid_spacer(log_grid).x_axis_formatter(|mark, _| {
                let decade = (mark.value - mark.value.round()).abs() < 1e-9;
                if decade { freq_label(10f64.powf(mark.value) * 1e9) } else { String::new() }
            });
        }
        let resp = nav::configure(plot).show(ui, |pui| {
            nav::wheel_zoom(pui);
            if let Some(v) = pending {
                pui.set_plot_bounds(PlotBounds::from_min_max([v[0], v[2]], [v[1], v[3]]));
            }
            let curve = |name: &str, points, colour| Line::new(name, points).color(colour);
            pui.line(curve("Conductor", series(|r| r.1), conductor).width(theme::CURVE_WIDTH));
            if finish {
                let dashed = curve("On finished faces", series(|r| r.4), conductor);
                pui.line(dashed.width(theme::CURVE_WIDTH).style(LineStyle::dashed_dense()));
            }
            pui.line(curve("Dielectric", series(|r| r.2), dielectric).width(theme::CURVE_WIDTH));
            pui.line(curve("Total", series(|r| r.3), total_colour).width(theme::SUM_WIDTH));
            pui.add(
                VLine::new("", axis.x(f_hz / 1e9))
                    .color(Color32::GRAY)
                    .width(0.9)
                    .style(LineStyle::dashed_loose()),
            );
        });
        let b = resp.transform.bounds();
        self.bounds = Some([b.min()[0], b.max()[0], b.min()[1], b.max()[1]]);
        let entry =
            |label: &str, color, width| LegendEntry { label: label.into(), color, dashed: false, width };
        let mut entries = vec![entry("Conductor", conductor, theme::CURVE_WIDTH)];
        if finish {
            entries.push(LegendEntry {
                dashed: true,
                ..entry("on finished faces", conductor, theme::CURVE_WIDTH)
            });
        }
        entries.extend([
            entry("Dielectric", dielectric, theme::CURVE_WIDTH),
            entry("Total", total_colour, theme::SUM_WIDTH),
        ]);
        // the losses rise to the right
        legend::draw(ui, *resp.transform.frame(), legend::Corner::Left, 0.0, &entries);

        // loss at the cursor frequency, evaluated exactly (not read off the sampled curves)
        let text = match nav::hover_x(&resp).map(|x| axis.ghz(x)).filter(|f| *f > 0.0) {
            Some(f) => readout_text(freq, f, units),
            None => "Move the cursor over the plot for the losses at that frequency.".to_string(),
        };
        ui.add_sized(vec2(ui.available_width(), READOUT_HEIGHT - 4.0), egui::Label::new(text).wrap());
    }
}

#[cfg(test)]
#[path = "loss_tests.rs"]
mod tests;
