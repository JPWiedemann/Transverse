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
        transverse_lines::materials::of_class(class)
            .max_by_key(|m| m.name.len())
            .map(|m| m.id.clone())
            .unwrap()
    };
    use transverse_lines::materials::MaterialClass::{Conductor, Dielectric};
    for (key, class) in
        [("mat1", Dielectric), ("mat2", Dielectric), ("mat_gap", Dielectric), ("mat_cond", Conductor)]
    {
        app.form.pick_material(&*model, key, &longest(class));
    }
    // the solder mask material on an outer layer
    app.form.fields.insert("upper", FieldState::Flag(false));
    app.form.fields.insert("mask", FieldState::Flag(true));
    app.form.pick_material(&*model, "mat_mask", &longest(Dielectric));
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

/// The material dialog draws its list and editor, and an own material saved in it reaches the form and the
/// settings.
#[test]
fn the_material_dialog_draws_and_saves_into_the_form() {
    use transverse_lines::materials::{MaterialClass, Properties};
    let ctx = egui::Context::default();
    let path = std::env::temp_dir().join(format!("transverse-dialog-{}.json", std::process::id()));
    let mut app = App::with_settings(&ctx, Settings::default(), path.clone(), None);
    let props = Properties::dielectric(3.4, 0.004);
    app.materials_dialog = Some(materials_dialog::MaterialsDialog::new_material(
        &[],
        MaterialClass::Dielectric,
        Some(props.clone()),
        Some("mat2"),
    ));
    let mut drawn = Vec::new();
    // where the heading is drawn, frame by frame: the dialog must not grow or move
    let mut heading_y = Vec::new();
    for _ in 0..12 {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 780.0))),
            ..Default::default()
        };
        let frame = ctx.run_ui(input, |ui| app.materials_dialog_ui(ui.ctx()));
        drawn.clear();
        frame.shapes.iter().for_each(|s| texts(&s.shape, &mut drawn));
        let y = frame.shapes.iter().find_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.text() == "Materials" => Some(t.pos.y),
            _ => None,
        });
        heading_y.push(y.unwrap_or(f32::NAN));
    }
    for t in
        ["Materials", "Dielectrics", "Metals", "New dielectric", "AGC TLY-5built-in", "Airbuilt-in", "Save"]
    {
        assert!(drawn.iter().any(|d| d == t), "{t} not drawn: {drawn:?}");
    }
    assert!(!drawn.iter().any(|d| d.starts_with("Copper")), "metals on the dielectric tab: {drawn:?}");
    assert!(drawn.iter().any(|d| d == "3.4"), "the typed er: {drawn:?}");
    assert!(heading_y[4..].iter().all(|y| (y - heading_y[4]).abs() < 0.5), "the dialog moves: {heading_y:?}");
    assert!(heading_y[11] > 0.0, "the dialog left the window: {heading_y:?}");
    // the same with a built-in material shown (its source wraps)
    let editing = app.materials_dialog.replace(materials_dialog::MaterialsDialog::open(&[], Some("ro4350b")));
    let mut y = Vec::new();
    for _ in 0..12 {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 780.0))),
            ..Default::default()
        };
        let frame = ctx.run_ui(input, |ui| app.materials_dialog_ui(ui.ctx()));
        y.push(frame.shapes.iter().find_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.text() == "Materials" => Some(t.pos.y),
            _ => None,
        }));
    }
    assert!(y[4..].iter().all(|v| v.is_some() && *v == y[4]), "the dialog moves: {y:?}");
    // a metal opens on the metal tab, which lists only metals
    app.materials_dialog = Some(materials_dialog::MaterialsDialog::open(&[], Some("gold")));
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 780.0))),
            ..Default::default()
        };
        let frame = ctx.run_ui(input, |ui| app.materials_dialog_ui(ui.ctx()));
        drawn.clear();
        frame.shapes.iter().for_each(|s| texts(&s.shape, &mut drawn));
    }
    assert!(
        drawn.iter().any(|d| d == "Copperbuilt-in") && drawn.iter().any(|d| d == "New metal"),
        "{drawn:?}"
    );
    assert!(!drawn.iter().any(|d| d.starts_with("Rogers")), "dielectrics on the metal tab: {drawn:?}");
    // the question to delete is a modal of its own: the dialog under it stays as it is
    let own = transverse_lines::materials::Material {
        id: "user:9".into(),
        name: "Old prepreg".into(),
        properties: Properties::dielectric(3.4, 0.004),
        freq_hz: None,
        source: String::new(),
    };
    app.form.set_own_materials(&*app.model.clone(), vec![own.clone()]);
    app.materials_dialog = Some(materials_dialog::MaterialsDialog::open(&[own], Some("user:9")));
    let heading = |app: &mut App, drawn: &mut Vec<String>| {
        let mut y = None;
        for _ in 0..4 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 780.0))),
                ..Default::default()
            };
            let frame = ctx.run_ui(input, |ui| app.materials_dialog_ui(ui.ctx()));
            drawn.clear();
            frame.shapes.iter().for_each(|s| texts(&s.shape, drawn));
            y = frame.shapes.iter().find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == "Materials" => Some(t.pos.y),
                _ => None,
            });
        }
        y
    };
    let before = heading(&mut app, &mut drawn);
    app.materials_dialog.as_mut().unwrap().ask_delete("user:9".into());
    let after = heading(&mut app, &mut drawn);
    assert!(drawn.iter().any(|d| d == "Delete material?"), "{drawn:?}");
    assert!(drawn.iter().any(|d| d.starts_with("Delete 'Old prepreg'? This cannot be undone.")), "{drawn:?}");
    // in use: named with the group, as several groups have a field "Material"
    let model = app.model.clone();
    app.form.pick_material(&*model, "mat2", "user:9");
    heading(&mut app, &mut drawn);
    assert!(drawn.iter().any(|d| d.contains("It is used by Material (lower half).")), "{drawn:?}");
    assert_eq!(before, after, "the dialog moved");
    app.form.set_own_materials(&*app.model.clone(), Vec::new());
    app.materials_dialog = editing;
    // a save as the dialog hands it over: a name is required
    let mut draft = transverse_gui::material_draft::Draft::new(
        "user:1".into(),
        MaterialClass::Dielectric,
        Some(props.clone()),
    );
    assert_eq!(draft.to_material(&[]).unwrap_err().field, "name");
    draft.name = "House prepreg".into();
    let own = draft.to_material(&[]).unwrap();
    app.form.set_own_materials(&*app.model.clone(), vec![own]);
    let model = app.model.clone();
    app.form.pick_material(&*model, "mat2", "user:1");
    app.save_settings();
    let (saved, _) = settings::load(&path);
    assert_eq!(saved.materials[0].name, "House prepreg");
    assert_eq!(app.form.material_label("user:1"), "House prepreg");
    std::fs::remove_file(&path).ok();
}

/// The dialog lists own and built-in materials together, by name (best match first while searching); only the
/// built-in ones are tagged.
#[test]
fn the_material_dialog_sorts_own_and_built_in_materials_together() {
    use transverse_lines::materials::{Material, MaterialClass, Properties};
    let own = |id: &str, name: &str| Material {
        id: id.into(),
        name: name.into(),
        properties: Properties::dielectric(3.4, 0.004),
        freq_hz: None,
        source: String::new(),
    };
    let list = [own("user:1", "Zeta core"), own("user:2", "house prepreg")];
    let names = |q: &str| -> Vec<String> {
        transverse_lines::materials::search_sorted(&list, MaterialClass::Dielectric, q)
            .iter()
            .map(|m| m.name.clone())
            .collect()
    };
    let all = names("");
    let house = all.iter().position(|n| n == "house prepreg").unwrap();
    assert_eq!(all.first().map(String::as_str), Some("AGC fastRise FR-27-0040-43F (prepreg)"));
    assert_eq!(all.last().map(String::as_str), Some("Zeta core"));
    assert!(all[house - 1].as_str() < "house" && all[house + 1].to_lowercase().as_str() > "house", "{all:?}");
    // equal matches keep the order by name, own and built-in mixed
    let prepregs = names("prepreg");
    assert!(prepregs.iter().any(|n| n == "house prepreg") && prepregs.iter().any(|n| n.contains("RO4450F")));
    assert!(prepregs.windows(2).all(|p| p[0].to_lowercase() <= p[1].to_lowercase()), "{prepregs:?}");
}

/// Every dielectric model has its editor and a preview, and none of them moves the dialog.
#[test]
fn the_material_dialog_edits_every_dielectric_model() {
    use transverse_core::dielectric::{MultiDebye, Pole, Table, TableRow};
    use transverse_lines::materials::{MaterialClass, Properties};
    let ctx = egui::Context::default();
    let path = std::env::temp_dir().join(format!("transverse-models-{}.json", std::process::id()));
    let mut app = App::with_settings(&ctx, Settings::default(), path, None);
    let row = |f: f64, er: f64, tand: f64| TableRow { f, er, tand };
    let models = [
        (Properties::dielectric(3.4, 0.004), vec!["Constant", "The same values at every frequency."]),
        (
            Properties::Debye(MultiDebye { eps_inf: 3.2, poles: vec![Pole { delta: 0.4, f: 2e8 }] }),
            vec!["Multi-pole Debye", "+ Pole", "Pole frequency", "MHz", "200"],
        ),
        (
            Properties::Table(Table::new(vec![row(1e9, 3.6, 0.01), row(1e10, 3.5, 0.012)])),
            vec!["Table", "Dk (er)", "Paste rows…", "3.6", "0.012"],
        ),
    ];
    for (props, expect) in models {
        app.materials_dialog = Some(materials_dialog::MaterialsDialog::new_material(
            &[],
            MaterialClass::Dielectric,
            Some(props),
            None,
        ));
        let mut drawn = Vec::new();
        let mut y = Vec::new();
        for _ in 0..8 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 780.0))),
                ..Default::default()
            };
            let frame = ctx.run_ui(input, |ui| app.materials_dialog_ui(ui.ctx()));
            drawn.clear();
            frame.shapes.iter().for_each(|s| texts(&s.shape, &mut drawn));
            y.push(frame.shapes.iter().find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == "Materials" => Some(t.pos.y),
                _ => None,
            }));
        }
        for t in expect.iter().chain(&["tan d"]) {
            assert!(drawn.iter().any(|d| d == t), "{t} not drawn: {drawn:?}");
        }
        // the preview at the analysis frequency of the form (1 GHz)
        assert!(drawn.iter().any(|d| d.starts_with("At the analysis frequency (1 GHz)")), "{drawn:?}");
        assert!(y[3..].iter().all(|v| v.is_some() && *v == y[3]), "the dialog moves: {y:?}");
    }
}
