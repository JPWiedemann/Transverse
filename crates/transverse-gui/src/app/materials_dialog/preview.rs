//! The preview of a dielectric in the material dialog: er and tan d over log frequency, with the analysis
//! frequency marked, the values at the frequency under the pointer and the notes on its model.

use eframe::egui::{Color32, Ui};
use egui_plot::{GridMark, Line, LineStyle, Plot, PlotPoints, Points, VLine};
use transverse_core::units::format_g;
use transverse_lines::materials::{Material, curves, notes};

use crate::theme;

/// Height of each of the two plots [points].
const PLOT_HEIGHT: f32 = 92.0;

/// A decade as a frequency label: "1 MHz", "100 GHz", ...
fn decade_label(log_f: f64) -> String {
    if (log_f - log_f.round()).abs() > 1e-6 {
        return String::new();
    }
    freq_label(10f64.powf(log_f.round()))
}

/// A frequency in its unit, to three digits: "2.45 GHz", "150 MHz", ...
fn freq_label(f: f64) -> String {
    let (unit, k) = [("THz", 1e12), ("GHz", 1e9), ("MHz", 1e6), ("kHz", 1e3), ("Hz", 1.0)]
        .into_iter()
        .find(|(_, k)| f >= *k)
        .unwrap_or(("Hz", 1.0));
    let v: f64 = format!("{:.2e}", f / k).parse().unwrap_or(f / k);
    format!("{} {unit}", format_g(v))
}

/// A value of the curve `index` (0 er, 1 tan d) as the hover text shows it.
fn value_label(index: usize, v: f64) -> String {
    match index {
        0 => format!("er {}", format_g((v * 1e4).round() / 1e4)),
        _ => format!("tan d {}", format_g((v * 1e6).round() / 1e6)),
    }
}

/// One decade per grid line.
fn decades(input: egui_plot::GridInput) -> Vec<GridMark> {
    let (a, b) = input.bounds;
    (a.ceil() as i32..=b.floor() as i32).map(|k| GridMark { value: k as f64, step_size: 1.0 }).collect()
}

/// Draw the preview of `m` (nothing for a metal), with `f_hz` the analysis frequency.
pub(super) fn preview_ui(ui: &mut Ui, m: Option<&Material>, f_hz: Option<f64>) {
    let Some(c) = m.and_then(curves) else {
        ui.weak("Preview: enter valid values to see the curves.");
        return;
    };
    let [er_colour, tand_colour, _] = theme::of(ui).series;
    let grid = theme::plot_grid(ui);
    let x: Vec<f64> = c.f.iter().map(|f| f.log10()).collect();
    let (lo, hi) = (x[0], x[x.len() - 1]);
    let plot =
        |ui: &mut Ui, name: &'static str, index: usize, values: &[f64], colour: Color32, last: bool| {
            let (min, max) =
                values.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
            // a flat curve gets a little room
            let pad = ((max - min) * 0.1).max(max.abs() * 0.01).max(1e-6);
            let points = PlotPoints::from(x.iter().zip(values).map(|(x, v)| [*x, *v]).collect::<Vec<_>>());
            Plot::new(("material_preview", name))
                .height(PLOT_HEIGHT)
                .allow_drag(false)
                .allow_zoom(false)
                .allow_scroll(false)
                .allow_boxed_zoom(false)
                .allow_double_click_reset(false)
                .show_x(false)
                .show_y(false)
                .y_axis_label(name)
                .y_axis_min_width(44.0)
                .y_axis_formatter(|mark, _| format_g(mark.value))
                .x_grid_spacer(decades)
                .x_axis_formatter(move |mark, _| if last { decade_label(mark.value) } else { String::new() })
                .default_x_bounds(lo, hi)
                .include_y(min - pad)
                .include_y(max + pad)
                .grid_color(grid)
                .show(ui, |pui| {
                    pui.line(Line::new(name, points).color(colour).width(theme::CURVE_WIDTH));
                    if let Some(f) = f_hz.filter(|f| *f > 0.0) {
                        pui.add(
                            VLine::new("", f.log10())
                                .color(Color32::GRAY)
                                .width(0.9)
                                .style(LineStyle::dashed_loose()),
                        );
                    }
                    // the frequency under the pointer, marked on the curve
                    let hovered = pui.response().hovered();
                    let x = pui.pointer_coordinate().filter(|_| hovered)?.x.clamp(lo, hi);
                    if let Some(v) = m.and_then(|m| m.values_at(Some(10f64.powf(x))).get(index).copied()) {
                        pui.add(VLine::new("", x).color(Color32::GRAY).width(0.6));
                        pui.add(Points::new("", vec![[x, v]]).radius(3.0).color(colour));
                    }
                    Some(x)
                })
                .inner
        };
    // the hovered frequency of the last frame: the plots are drawn below its line
    let hover_id = ui.scope_id().with("material_preview_hover");
    let hovered: Option<f64> = ui.data(|d| d.get_temp(hover_id)).flatten();
    let at = f_hz.and_then(|f| m.map(|m| (f, m.values_at(Some(f)))));
    match at {
        Some((f, v)) if v.len() == 2 => ui.label(format!(
            "At the analysis frequency ({} GHz): {}, {}",
            format_g(f / 1e9),
            value_label(0, v[0]),
            value_label(1, v[1])
        )),
        _ => ui.label("Preview"),
    };
    // a line of its own, always there, so the plots do not move when the pointer enters them
    match hovered.and_then(|x| m.map(|m| (10f64.powf(x), m.values_at(Some(10f64.powf(x)))))) {
        Some((f, v)) if v.len() == 2 => ui.label(format!(
            "At the hovered frequency ({}): {}, {}",
            freq_label(f),
            value_label(0, v[0]),
            value_label(1, v[1])
        )),
        _ => ui.weak("Point at a plot to read off its values."),
    };
    let over_er = plot(ui, "er", 0, &c.er, er_colour, false);
    let over_tand = plot(ui, "tan d", 1, &c.tand, tand_colour, true);
    let now = over_er.or(over_tand);
    if now != hovered {
        ui.data_mut(|d| d.insert_temp(hover_id, now));
        ui.ctx().request_repaint();
    }
    if let Some(m) = m {
        for note in notes(m, f_hz) {
            ui.colored_label(theme::of(ui).warn, note);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn decades_are_labelled_in_their_unit() {
        assert_eq!(super::decade_label(6.0), "1 MHz");
        assert_eq!(super::decade_label(11.0), "100 GHz");
        assert_eq!(super::decade_label(12.0), "1 THz");
        assert_eq!(super::decade_label(6.5), "");
        assert_eq!(super::freq_label(2.4567e9), "2.46 GHz");
        assert_eq!(super::freq_label(150e6), "150 MHz");
    }

    /// The texts of a frame, nested shapes included.
    fn texts(shape: &eframe::egui::Shape, out: &mut Vec<String>) {
        match shape {
            eframe::egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            eframe::egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }

    #[test]
    fn the_pointer_over_a_plot_reads_off_its_value() {
        use eframe::egui::{self, Event, Pos2, RawInput, Rect, vec2};
        let m = transverse_lines::materials::find("ro4350b").expect("a library laminate");
        let ctx = egui::Context::default();
        let mut drawn = Vec::new();
        for k in 0..4 {
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0))),
                ..Default::default()
            };
            // well inside the er plot, below the heading line
            if k > 0 {
                input.events.push(Event::PointerMoved(Pos2::new(300.0, 70.0)));
            }
            let frame = ctx.run_ui(input, |ui| super::preview_ui(ui, Some(m), Some(1e9)));
            drawn.clear();
            frame.shapes.iter().for_each(|s| texts(&s.shape, &mut drawn));
        }
        assert!(
            drawn.iter().any(|t| t.starts_with("At the hovered frequency (") && t.contains("): er ")),
            "no read-off among the texts: {drawn:?}"
        );
    }
}
