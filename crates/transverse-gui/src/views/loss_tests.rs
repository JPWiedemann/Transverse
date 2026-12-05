use super::*;
use transverse_core::losses::LossModel;
use transverse_core::surface::Permeability;

#[test]
fn curves_cover_the_sweep_and_add_up() {
    let m = LossModel {
        z0: 50.0,
        eeff: 3.5,
        g_over_omega: 1e-12,
        dzdn: 1e6,
        sigma: 5.8e7,
        rq_mm: 0.0,
        mu: Permeability::ONE,
        finish: None,
    };
    let c = curves(&m, 10e9, FreqAxis::LINEAR);
    assert_eq!(c.len(), POINTS);
    assert!((c[0].0 - 10.0 / POINTS as f64).abs() < 1e-12 && (c[POINTS - 1].0 - 10.0).abs() < 1e-12);
    assert!(c.iter().all(|r| (r.3 - r.1 - r.2).abs() < 1e-15));
    // conductor loss ~ sqrt(f), dielectric loss ~ f
    let (a, b) = (c[99], c[399]); // 2.5 GHz and 10 GHz
    assert!((b.1 / a.1 - 2.0).abs() < 1e-9 && (b.2 / a.2 - 4.0).abs() < 1e-9);
}

#[test]
fn a_finish_adds_its_curve_and_readout() {
    use transverse_core::losses::FinishLoss;
    use transverse_core::surface::{Layer, LayerStack, Metal};
    let gold = Layer { metal: Metal::new(4.1e7, Permeability::ONE), thickness: 1e-6 };
    let finish = Some(FinishLoss { dzdn: 4e5, stack: LayerStack::new(&[gold]).unwrap() });
    let m = LossModel {
        z0: 50.0,
        eeff: 3.5,
        g_over_omega: 1e-12,
        dzdn: 1e6,
        sigma: 5.8e7,
        rq_mm: 0.0,
        mu: Permeability::ONE,
        finish,
    };
    let c = curves(&m, 10e9, FreqAxis::LINEAR);
    assert!(c.iter().all(|r| r.4 > 0.0 && r.4 < r.1));
    assert!(readout_text(&m, 5.0, UnitSystem::Metric).contains("of it on finished faces"));
    let bare = LossModel { finish: None, ..m };
    assert!(curves(&bare, 10e9, FreqAxis::LINEAR).iter().all(|r| r.4 == 0.0));
    assert!(!readout_text(&bare, 5.0, UnitSystem::Metric).contains("finished"));
}

#[test]
fn readout_leads_with_the_unit_of_the_selected_system() {
    let m = LossModel {
        z0: 50.0,
        eeff: 3.5,
        g_over_omega: 1e-12,
        dzdn: 1e6,
        sigma: 5.8e7,
        rq_mm: 0.0,
        mu: Permeability::ONE,
        finish: None,
    };
    let metric = readout_text(&m, 2.0, UnitSystem::Metric);
    let imperial = readout_text(&m, 2.0, UnitSystem::Imperial);
    assert!(metric.starts_with("f = 2 GHz") && metric.contains("Total: "), "{metric}");
    let p = m.at(2e9);
    let total_mm = (p.alpha_c + p.alpha_d) * NP2DB / 1000.0;
    assert!(
        metric.contains(&format!("Total: {:.5} dB/mm ({:.4} dB/in)", total_mm, total_mm * 25.4)),
        "{metric}"
    );
    assert!(
        imperial.contains(&format!("Total: {:.5} dB/in ({:.4} dB/mm)", total_mm * 25.4, total_mm)),
        "{imperial}"
    );
    assert_eq!(loss_axes(UnitSystem::Imperial).0, "Loss [dB/in]");
    assert_eq!(loss_axes(UnitSystem::Metric).2, "Loss [dB/in]");
}

#[test]
fn the_plot_reports_its_bounds_so_fit_can_use_them() {
    use eframe::egui::{Pos2, Rect, vec2};
    let ctx = egui::Context::default();
    let m = LossModel {
        z0: 50.0,
        eeff: 3.5,
        g_over_omega: 1e-12,
        dzdn: 1e6,
        sigma: 5.8e7,
        rq_mm: 0.0,
        mu: Permeability::ONE,
        finish: None,
    };
    let mut view = LossView::default();
    for _ in 0..2 {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 600.0))),
            ..Default::default()
        };
        let _ = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                view.ui(
                    ui,
                    &LossData {
                        dielectrics: &transverse_lines::model::DielectricInfo::default(),
                        freq: &m,
                        impedance: ("Z0", 50.0),
                        f_hz: 1e9,
                        form_f_hz: None,
                        units: UnitSystem::Metric,
                        generation: 0,
                    },
                )
            });
        });
    }
    let b = view.bounds.expect("bounds are stored after drawing");
    assert!(b[0] <= 0.0 + 1e-9 && b[1] >= 20.0 - 1e-9, "the default range 0..20 GHz is visible: {b:?}");
    assert!(b[3] > b[2]);
}

#[test]
fn fit_follows_the_curves_in_the_visible_range() {
    let m = LossModel {
        z0: 50.0,
        eeff: 3.5,
        g_over_omega: 1e-12,
        dzdn: 1e6,
        sigma: 5.8e7,
        rq_mm: 0.0,
        mu: Permeability::ONE,
        finish: None,
    };
    let total = |f_ghz: f64| {
        let p = m.at(f_ghz * 1e9);
        (p.alpha_c + p.alpha_d) * NP2DB / 1000.0
    };
    // the loss grows with frequency: the top is 5 % above the value at the right edge
    assert!((y_fit(&m, 0.0, 10.0) - 1.05 * total(10.0)).abs() < 1e-12);
    assert!((y_fit(&m, 2.0, 4.0) - 1.05 * total(4.0)).abs() < 1e-12);
    // a range left of zero or an empty one gives a sane value
    assert!(y_fit(&m, -5.0, -1.0) > 0.0 && y_fit(&m, 3.0, 3.0) > 0.0);
}

#[test]
fn fmax_entry_is_parsed_with_its_unit_and_falls_back_when_invalid() {
    let mut v = LossView::default();
    assert_eq!(v.fmax_hz(), 20e9);
    v.fmax_text = "500".into();
    v.fmax_unit = "MHz".into();
    assert_eq!(v.fmax_hz(), 500e6);
    v.fmax_text = "5,5".into();
    v.fmax_unit = "GHz".into();
    assert_eq!(v.fmax_hz(), 5.5e9);
    for bad in ["", "abc", "-3", "0"] {
        v.fmax_text = bad.into();
        assert_eq!(v.fmax_hz(), 20e9, "{bad:?}");
    }
    // settings round trip, garbage units ignored
    v.fmax_text = "8".into();
    let mut ui = BTreeMap::new();
    v.save(&mut ui);
    let mut w = LossView::default();
    w.load(&ui);
    assert_eq!(w.fmax_hz(), 8e9);
    ui.insert("fmax_unit".into(), "parsec".into());
    w.load(&ui);
    assert_eq!(w.fmax_unit, "GHz");
}

#[test]
fn plot_range_leaves_room_to_the_right_of_the_set_frequency() {
    let v = LossView { fmax_text: "5".into(), ..Default::default() };
    // set frequency below the entry: the entry wins and no margin is added
    assert_eq!(v.effective_fmax_hz(2e9), 5e9);
    assert_eq!(v.effective_fmax_hz(4.9e9), 5e9);
    // set frequency above the entry: 2 % beyond it
    assert!((v.effective_fmax_hz(12e9) - 12.24e9).abs() < 1.0);
    // exactly at the entry the marker would sit on the edge, so it gets the margin as well
    assert!((v.effective_fmax_hz(5e9) - 5.1e9).abs() < 1.0);
    // the set frequency is always inside the plot
    for f in [1e9, 5e9, 5.01e9, 12e9, 1e12] {
        assert!(v.effective_fmax_hz(f) >= f);
    }
    // nonsense floors do not break the range
    assert_eq!(v.effective_fmax_hz(f64::NAN), 5e9);
    assert_eq!(v.effective_fmax_hz(-1.0), 5e9);
    assert_eq!(v.effective_fmax_hz(0.0), 5e9);
}

#[test]
fn full_range_includes_the_extra_margin() {
    let m = LossModel {
        z0: 50.0,
        eeff: 3.5,
        g_over_omega: 1e-12,
        dzdn: 1e6,
        sigma: 5.8e7,
        rq_mm: 0.0,
        mu: Permeability::ONE,
        finish: None,
    };
    let v = LossView { fmax_text: "5".into(), ..Default::default() };
    // set frequency 12 GHz > f max 5 GHz: the range runs to 12.24 GHz
    let b = v.full_range_bounds(&m, 12e9);
    assert_eq!((b[0], b[2]), (0.0, 0.0));
    assert!((b[1] - 12.24).abs() < 1e-9, "{b:?}");
    assert!((b[3] - y_fit(&m, 0.0, 12.24)).abs() < 1e-15 && b[3] > 0.0);
    // set frequency below f max: exactly f max
    assert_eq!(v.full_range_bounds(&m, 1e9)[1], 5.0);
}

#[test]
fn a_logarithmic_axis_runs_from_f_min() {
    let log = FreqAxis { log: true, fmin_hz: 1e6 };
    let fs = log.sweep(20e9);
    assert_eq!(fs.len(), POINTS);
    assert!((fs[0] / 1e6 - 1.0).abs() < 1e-12 && (fs[POINTS - 1] / 20e9 - 1.0).abs() < 1e-12);
    // evenly spaced in the logarithm
    let r = fs[1] / fs[0];
    assert!(fs.windows(2).all(|w| (w[1] / w[0] / r - 1.0).abs() < 1e-9));
    // plot x and back; nothing below f min
    assert_eq!(log.x(1.0), 0.0);
    assert!((log.ghz(log.x(2.5)) - 2.5).abs() < 1e-12);
    assert_eq!(log.x(0.0), -3.0);
    let lin = FreqAxis::LINEAR;
    assert_eq!((lin.x(2.5), lin.ghz(2.5), lin.fmin_ghz()), (2.5, 2.5, 0.0));
    assert_eq!([freq_label(1e3), freq_label(1e8), freq_label(2.5e9)], ["1 kHz", "100 MHz", "2.5 GHz"]);
}

#[test]
fn f_min_defaults_to_one_megahertz_and_stays_below_f_max() {
    assert_eq!(log_fmin_hz(None, 20e9), 1e6);
    assert_eq!(log_fmin_hz(Some(1e3), 20e9), 1e3);
    // not above 0, or not below f max: the default
    for bad in [0.0, -5.0, 20e9, 30e9] {
        assert_eq!(log_fmin_hz(Some(bad), 20e9), 1e6, "{bad}");
    }
    // a plot that ends at or below 1 MHz starts three decades lower
    assert_eq!(log_fmin_hz(None, 1e6), 1e3);
    // the view: 1 MHz by default, the entry with its unit, the full range from it
    let m = model();
    let mut v = LossView { log: true, ..LossView::default() };
    assert_eq!(v.axis(20e9).fmin_hz, 1e6);
    let b = v.full_range_bounds(&m, 1e9);
    assert_eq!(b[0], -3.0);
    assert!((b[1] - 20f64.log10()).abs() < 1e-12);
    (v.fmin_text, v.fmin_unit) = ("10".into(), "kHz".into());
    assert_eq!(v.axis(20e9).fmin_hz, 1e4);
    assert!(!v.fmin_bad(20e9) && v.fmin_bad(5e3));
    v.fmin_text = "abc".into();
    assert!(v.fmin_bad(20e9));
    assert_eq!(v.axis(20e9).fmin_hz, 1e6);
}

#[test]
fn the_log_grid_marks_decades_and_their_multiples() {
    let marks = |lo: f64, hi: f64| log_grid(GridInput { bounds: (lo, hi), base_step_size: 0.1 });
    let few = marks(-1.0, 1.0);
    assert!(few.iter().any(|m| m.value == 0.0 && m.step_size == 1.0));
    assert!(few.iter().any(|m| (m.value - 2f64.log10()).abs() < 1e-12 && m.step_size == 0.1));
    assert!(few.iter().all(|m| (-1.0..=1.0).contains(&m.value)));
    // many decades: only the decades
    assert!(marks(-6.0, 1.3).iter().all(|m| m.step_size == 1.0));
}

#[test]
fn the_log_setting_is_kept() {
    let mut ui = std::collections::BTreeMap::new();
    LossView { log: true, fmin_text: "50".into(), fmin_unit: "kHz".into(), ..LossView::default() }
        .save(&mut ui);
    let mut v = LossView::default();
    v.load(&ui);
    assert!(v.log);
    assert_eq!((v.fmin_text.as_str(), v.fmin_unit.as_str()), ("50", "kHz"));
}

fn model() -> LossModel {
    LossModel {
        z0: 50.0,
        eeff: 3.5,
        g_over_omega: 1e-12,
        dzdn: 1e6,
        sigma: 5.8e7,
        rq_mm: 0.0,
        mu: Permeability::ONE,
        finish: None,
    }
}

#[test]
fn fit_uses_only_the_plotted_frequencies() {
    let m = model();
    let top = |f0: f64, f1: f64| y_fit(&m, f0, f1);
    // zoomed out beyond f max (20 GHz) on both axes: y fits the curves up to f max, not the view's right edge
    let lin = LossView { bounds: Some([-10.0, 60.0, 0.0, 1.0]), ..LossView::default() };
    let b = lin.fit_bounds(&m, 1e9);
    assert_eq!((b[0], b[1]), (-10.0, 60.0));
    assert!((b[3] - top(0.0, 20.0)).abs() < 1e-15 && b[3] < top(0.0, 60.0));
    let log = LossView { log: true, bounds: Some([-5.0, 3.0, 0.0, 1.0]), ..LossView::default() };
    let b = log.fit_bounds(&m, 1e9);
    assert_eq!((b[0], b[1]), (-5.0, 3.0));
    assert!((b[3] - top(1e-3, 20.0)).abs() < 1e-15);
    // zoomed in: the visible part
    let inside = LossView { log: true, bounds: Some([-1.0, 0.5, 0.0, 1.0]), ..LossView::default() };
    assert!((inside.fit_bounds(&m, 1e9)[3] - top(0.1, 10f64.powf(0.5))).abs() < 1e-15);
}
