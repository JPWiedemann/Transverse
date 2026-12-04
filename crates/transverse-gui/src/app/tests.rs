//! Tests of the window.

use super::*;
use eframe::egui::{Pos2, Rect, Shape, vec2};
use transverse_gui::form::{FieldState, unit_options};
use transverse_lines::model::ParamValue;

fn texts(shape: &Shape, out: &mut Vec<String>) {
    match shape {
        Shape::Text(t) => out.push(t.galley.text().to_string()),
        Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
        _ => {}
    }
}

/// The texts the synthesis panel draws.
fn synthesis_texts(app: &mut App, ctx: &egui::Context) -> Vec<String> {
    let mut out = Vec::new();
    // a new row of a grid is laid out invisibly in its first frame
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(420.0, 700.0))),
            ..Default::default()
        };
        let frame = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.synthesis_ui(ui));
        });
        out.clear();
        frame.shapes.iter().for_each(|s| texts(&s.shape, &mut out));
    }
    out
}

/// The width of the side panel in each of a few frames.
fn side_widths(app: &mut App, ctx: &egui::Context) -> Vec<f32> {
    (0..8)
        .map(|_| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 780.0))),
                ..Default::default()
            };
            let mut width = 0.0;
            let _ = ctx.run_ui(input, |ui| {
                let panel = side_panel_frame(theme::of(ui));
                width = panel.show(ui, |ui| app.side_panel(ui)).response.rect.width();
            });
            width
        })
        .collect()
}

/// A row that is wider than the panel makes it grow from frame to frame: with every unit in every field, and
/// with every choice of the first list that has one, the width stays what it was.
#[test]
fn the_side_panel_keeps_its_width() {
    let ctx = egui::Context::default();
    let mut app = App::with_settings(&ctx, Settings::default(), PathBuf::new(), None);
    let model = app.model.clone();
    let first = side_widths(&mut app, &ctx)[7];
    assert!((first - SIDE_WIDTH).abs() < 20.0, "{first}");
    for signals in [0.0, 1.0] {
        let mut set = model.defaults();
        set.set("signals", ParamValue::Num(signals));
        set.set("etch", ParamValue::Num(1.0));
        set.set("mesh_mode", ParamValue::Num(1.0));
        app.form.set_params(&*model, &set);
        let most = model.params().iter().map(|s| unit_options(s).len()).max().unwrap();
        for k in 0..most {
            for spec in model.params() {
                if let Some(unit) = unit_options(spec).get(k) {
                    app.form.change_unit(&*model, spec.key, unit);
                }
            }
            let widths = side_widths(&mut app, &ctx);
            assert!(widths.iter().all(|w| (w - first).abs() < 0.5), "unit {k}: {widths:?}");
        }
    }
    // the longest material names (custom gap material shown)
    app.form.fields.insert("gap_mode", FieldState::Choice(2));
    let longest = |class| {
        transverse_lines::materials::of_class(class).max_by_key(|m| m.name.len()).map(|m| m.id).unwrap()
    };
    use transverse_lines::materials::MaterialClass::{Conductor, Dielectric};
    for (key, class) in
        [("mat1", Dielectric), ("mat2", Dielectric), ("mat_gap", Dielectric), ("mat_cond", Conductor)]
    {
        app.form.pick_material(&*model, key, longest(class));
    }
    // and a long frequency named next to the values of the dielectrics
    app.form.fields.insert("f", FieldState::Quantity { text: "2450.12345".into(), unit: "MHz".into() });
    let widths = side_widths(&mut app, &ctx);
    assert!(widths.iter().all(|w| (w - first).abs() < 0.5), "materials: {widths:?}");
}

#[test]
fn the_second_target_is_shown_for_width_and_gap_of_a_pair() {
    let ctx = egui::Context::default();
    let mut app = App::with_settings(&ctx, Settings::default(), PathBuf::new(), None);
    let mut set = app.model.defaults();
    set.set("signals", ParamValue::Num(1.0));
    let model = app.model.clone();
    app.form.set_params(&*model, &set);
    let before = synthesis_texts(&mut app, &ctx);
    assert!(before.iter().any(|t| t == "Target Zdiff"), "{before:?}");
    assert!(!before.iter().any(|t| t == "Target Zcomm"), "{before:?}");
    app.synth_target = model.synth_targets().iter().position(|t| t.id == "pair_wd").unwrap();
    let after = synthesis_texts(&mut app, &ctx);
    for want in ["Target Zdiff", "Target Zcomm", "30", "w and d (Zdiff + Zcomm)"] {
        assert!(after.iter().any(|t| t == want), "{want}: {after:?}");
    }
    // each quantity has its own box: what was typed for Zdiff does not show up as Z0
    *app.targets.text("Zdiff") = "93".into();
    *app.targets.text("Z0") = "47".into();
    let shown = synthesis_texts(&mut app, &ctx);
    assert!(shown.iter().any(|t| t == "93") && !shown.iter().any(|t| t == "47"), "{shown:?}");
    let mut single = app.model.defaults();
    single.set("signals", ParamValue::Num(0.0));
    app.form.set_params(&*model, &single);
    let shown = synthesis_texts(&mut app, &ctx);
    assert!(shown.iter().any(|t| t == "47") && !shown.iter().any(|t| t == "93"), "{shown:?}");
    app.form.set_params(&*model, &set);
    app.synth_target = model.synth_targets().iter().position(|t| t.id == "pair_wd").unwrap();
    let after = synthesis_texts(&mut app, &ctx);
    assert!(after.iter().any(|t| t == "93"), "{after:?}");
    // the choice comes before the targets it decides about
    let row = |text: &str| after.iter().position(|t| t == text).unwrap();
    assert!(row("Vary") < row("Target Zdiff") && row("Target Zdiff") < row("Target Zcomm"), "{after:?}");
}
