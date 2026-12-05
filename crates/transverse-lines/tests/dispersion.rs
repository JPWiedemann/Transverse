//! Dielectrics that change with frequency: the loss sweep solves the dielectric problem again at sampled
//! frequencies and interpolates. Checked against what is exact (one dielectric everywhere) and against direct
//! analyses at frequencies between the samples.

use transverse_core::C_LIGHT;
use transverse_core::Ctl;
use transverse_core::dielectric::{MultiDebye, Pole, Table, TableRow};
use transverse_core::losses::FreqResponse;
use transverse_lines::materials::{Material, Pick, Properties};
use transverse_lines::planar::{PlanarParams, full_analysis_fem};

fn own(properties: Properties) -> Pick {
    Pick::Inline(Box::new(Material {
        id: "user:1".into(),
        name: "Test dielectric".into(),
        properties,
        freq_hz: None,
        source: String::new(),
    }))
}

/// A strongly dispersive dielectric: eps' falls from 4.5 to 3.5 around 3 GHz.
fn debye() -> Properties {
    Properties::Debye(MultiDebye { eps_inf: 3.5, poles: vec![Pole { delta: 1.0, f: 3e9 }] })
}

fn eeff_of(freq: &dyn FreqResponse, f: f64) -> f64 {
    let beta = freq.at(f).beta;
    (beta * C_LIGHT / (2.0 * std::f64::consts::PI * f)).powi(2)
}

fn rel(a: f64, b: f64) -> f64 {
    (a / b - 1.0).abs()
}

/// Constant materials: no sweep, the loss model of the analysis is exact. A library laminate (Dk/Df at 10 GHz)
/// gets one.
#[test]
fn only_dispersive_dielectrics_are_swept() {
    let p = PlanarParams::default();
    assert!(p.dispersive_dielectrics().is_empty());
    let mut q = p.clone();
    q.materials.lower = Pick::Id("ro4350b".into());
    q.apply_materials().unwrap();
    assert_eq!(q.dispersive_dielectrics().len(), 1);
    // the upper half is the lower one: still one model
    q.upper_same = true;
    assert_eq!(q.dispersive_dielectrics().len(), 1);
}

/// A stripline in one dielectric: eps_eff(f) is er(f) of the material, and Z0 falls with its square root.
#[test]
fn in_one_dielectric_eps_eff_follows_the_material_exactly() {
    let mut p = PlanarParams { upper_same: true, f: 1e9, ..PlanarParams::default() };
    p.materials.lower = own(debye());
    p.apply_materials().unwrap();
    let a = full_analysis_fem(&p, &Ctl::new()).unwrap();
    let d = a.dispersion.as_ref().expect("a dispersive dielectric is swept");
    assert!(d[0].samples().len() > 8, "{}", d[0].samples().len());
    let m = MultiDebye { eps_inf: 3.5, poles: vec![Pole { delta: 1.0, f: 3e9 }] };
    let z_air = a.loss.z0 * a.loss.eeff.sqrt();
    // at the samples and between them
    for f in [1e7, 3e8, 1e9, 2e9, 3e9, 4.7e9, 1e10, 3.3e10, 2e11] {
        let (er, _) = m.at(f);
        let eeff = eeff_of(&d[0], f);
        assert!(rel(eeff, er) < 2e-3, "{f}: eps_eff {eeff} vs er {er}");
        assert!(rel(d[0].at(f).z0, z_air / er.sqrt()) < 2e-3, "{f}");
    }
    // the dielectric loss follows the loss peak of the pole
    assert!(d[0].at(3e9).alpha_d / 3e9 > 3.0 * d[0].at(1e11).alpha_d / 1e11);
}

/// Two dielectrics: between the samples the sweep agrees with an analysis made directly at that frequency.
#[test]
fn with_two_dielectrics_the_sweep_agrees_with_direct_analyses() {
    let mut p = PlanarParams { f: 1e9, ..PlanarParams::default() };
    p.materials.upper = own(debye());
    p.apply_materials().unwrap();
    let a = full_analysis_fem(&p, &Ctl::new()).unwrap();
    let d = &a.dispersion.as_ref().unwrap()[0];
    for f in [2.2e9, 7e9] {
        let direct = full_analysis_fem(&p.at_frequency(f).unwrap(), &Ctl::new()).unwrap();
        let (sweep, exact) = (d.at(f), direct.loss.at(f));
        // both within the target error of their meshes
        assert!(rel(sweep.z0, exact.z0) < 5e-3, "{f}: Z0 {} vs {}", sweep.z0, exact.z0);
        assert!(rel(sweep.beta, exact.beta) < 5e-3, "{f}");
        assert!(rel(sweep.alpha_d, exact.alpha_d) < 2e-2, "{f}: {} vs {}", sweep.alpha_d, exact.alpha_d);
    }
    // at the analysis frequency the sweep is the analysis
    assert_eq!(d.at(1e9).z0, a.loss.z0);
}

/// A table's rows are samples; frequencies outside it are reported.
#[test]
fn table_rows_are_sampled_and_leaving_the_table_is_noticed() {
    let row = |f: f64, er: f64, tand: f64| TableRow { f, er, tand };
    let t = Table::new(vec![row(1e8, 3.7, 0.01), row(1e9, 3.6, 0.012), row(1e10, 3.5, 0.015)]);
    let mut p = PlanarParams { upper_same: true, f: 1e9, ..PlanarParams::default() };
    p.materials.lower = own(Properties::Table(t));
    p.apply_materials().unwrap();
    assert_eq!((p.er2, p.tand2), (3.6, 0.012));
    let a = full_analysis_fem(&p, &Ctl::new()).unwrap();
    let d = &a.dispersion.as_ref().unwrap()[0];
    for f in [1e8, 1e10] {
        assert!(d.samples().iter().any(|s| s.f == f), "{f} not sampled");
    }
    // in one dielectric, exact between rows as well (the table is linear in log f, so is the sweep)
    let er_mid = 3.6 - 0.1 * 0.5;
    assert!(rel(eeff_of(d, 1e9 * 10f64.sqrt()), er_mid) < 1e-6);
    assert!(p.outside_tables(1e9).is_empty());
    assert_eq!(p.outside_tables(2e10), vec![(1e8, 1e10)]);
    assert!(p.table_warning().is_none());
    let far = PlanarParams { f: 2e10, ..p.clone() };
    assert!(far.table_warning().unwrap().contains("(0.1 to 10 GHz)"));
}

/// The loss plot is told when it shows frequencies outside a table.
#[test]
fn the_loss_plot_notes_frequencies_outside_a_table() {
    use transverse_lines::model::DielectricInfo;
    let info = DielectricInfo { dispersive: true, tables: vec![(1e8, 1e10)] };
    assert!(info.range_note(1e10).is_none());
    assert!(info.range_note(5e9).is_none(), "the table starts within the first 2 % of the plot");
    assert_eq!(
        info.range_note(2e10).unwrap(),
        "Outside 0.1 to 10 GHz a material table holds its end values."
    );
    assert!(info.range_note(1e9).is_some(), "most of the plot below the table");
    assert_eq!(DielectricInfo::default().caption(), "er, tan d constant");
    assert!(DielectricInfo::default().range_note(1e12).is_none());
}
