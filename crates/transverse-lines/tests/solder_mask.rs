//! The solder mask on an outer layer: a dielectric of its own over the copper. No closed-form value of a coated
//! line is used (the owner's decision); the mask is held against what must hold whatever its exact effect is: a
//! mask of air changes nothing, a cutout beyond the domain removes it, a thicker one raises eps_eff, and a
//! dispersive mask material is swept like any other dielectric.

use transverse_core::losses::FreqResponse;
use transverse_core::{Ctl, TvError};
use transverse_lines::materials::{Material, Pick, Properties};
use transverse_lines::planar::{FemSolution, PlanarParams, Signals, analyze, analyze_fem, full_analysis_fem};

fn rel(a: f64, b: f64) -> f64 {
    (a / b - 1.0).abs()
}

/// A microstrip on 0.2 mm laminate, the mask switched on with its defaults (20 µm, er 3.8).
fn coated(changes: impl FnOnce(&mut PlanarParams)) -> PlanarParams {
    let mut p = PlanarParams {
        coplanar: false,
        upper: false,
        w: 0.3,
        h2: 0.2,
        t: 0.035,
        mask: true,
        ..PlanarParams::default()
    };
    changes(&mut p);
    p
}

fn solve(p: &PlanarParams) -> FemSolution {
    analyze_fem(p, &p.fem_options(), &Ctl::new()).unwrap()
}

#[test]
fn a_mask_of_air_and_a_mask_cut_away_change_nothing() {
    let bare = solve(&coated(|p| p.mask = false));
    let air = solve(&coated(|p| (p.er_mask, p.tand_mask) = (1.0, 0.0)));
    // other meshes (the mask outline is in the air one): equal within the discretisation error
    assert!(rel(air.z0, bare.z0) < 2e-3 && rel(air.eeff, bare.eeff) < 1e-3, "{} {}", air.z0, bare.z0);
    assert!(rel(air.g_over_omega, bare.g_over_omega) < 2e-3);
    // a cutout wider than the domain leaves no mask: the same section and mesh as without one
    let cut = solve(&coated(|p| p.mask_open = 1e3));
    assert_eq!((cut.z0, cut.eeff, cut.mesh.pts.len()), (bare.z0, bare.eeff, bare.mesh.pts.len()));
    // with an upper half there is no mask, whatever its fields say
    let inner = PlanarParams { mask: true, mask_t: 0.05, er_mask: 9.0, ..PlanarParams::default() };
    let plain = PlanarParams::default();
    assert_eq!(inner.cross_section(0.0), plain.cross_section(0.0));
}

#[test]
fn a_thicker_mask_raises_eps_eff_and_lowers_z0() {
    let bare = solve(&coated(|p| p.mask = false));
    let mut last = (bare.eeff, bare.z0, bare.g_over_omega);
    for t in [0.01, 0.02, 0.04] {
        let s = solve(&coated(|p| p.mask_t = t));
        assert!(s.eeff > last.0 && s.z0 < last.1 && s.g_over_omega > last.2, "{t}: {} {}", s.eeff, s.z0);
        last = (s.eeff, s.z0, s.g_over_omega);
    }
    // a 20 µm mask of er 3.8 lowers Z0 of a 60 Ohm microstrip by a few percent, not more
    let m = solve(&coated(|_| ()));
    assert!((0.01..0.06).contains(&(1.0 - m.z0 / bare.z0)), "{} vs {}", m.z0, bare.z0);
}

#[test]
fn the_cutout_removes_the_mask_where_the_field_is_strongest() {
    let bare = solve(&coated(|p| p.mask = false));
    let full = solve(&coated(|_| ()));
    let eeff = |open: f64| solve(&coated(|p| p.mask_open = open)).eeff;
    // opening the mask over half the trace, over all of it and over its surroundings brings eps_eff back down
    let steps = [full.eeff, eeff(0.075), eeff(0.2), eeff(0.6)];
    assert!(steps.windows(2).all(|w| w[1] < w[0]), "{steps:?}");
    assert!(steps[3] > bare.eeff && rel(steps[3], bare.eeff) < rel(steps[0], bare.eeff) / 4.0, "{steps:?}");
}

#[test]
fn a_pair_keeps_its_symmetry_and_the_odd_mode_feels_the_mask_in_the_gap() {
    let pair = |mask: bool| {
        let p = coated(|p| {
            (p.signals, p.w, p.d, p.mask) = (Signals::Pair, 0.2, 0.15, mask);
        });
        solve(&p)
    };
    let (bare, masked) = (pair(false), pair(true));
    // odd (first) and even mode both slow down; the odd one more, its field runs through the mask in the gap
    let raised = |m: usize| masked.modes[m].eeff / bare.modes[m].eeff - 1.0;
    assert!(raised(1) > 0.0 && raised(0) > raised(1), "odd {} even {}", raised(0), raised(1));
}

#[test]
fn the_mask_material_can_be_dispersive_and_the_grid_solver_refuses_a_mask() {
    let mut p = coated(|p| p.f = 1e9);
    p.materials.mask = Pick::Id("lpi_mask".into());
    p.apply_materials().unwrap();
    assert_eq!((p.er_mask, p.tand_mask), (3.8, 0.025));
    assert_eq!(p.dispersive_dielectrics().len(), 1);
    // a strongly dispersive own mask: the sweep follows it
    p.materials.mask = Pick::Inline(Box::new(Material {
        id: "user:1".into(),
        name: "Test mask".into(),
        properties: Properties::Debye(transverse_core::dielectric::MultiDebye {
            eps_inf: 3.0,
            poles: vec![transverse_core::dielectric::Pole { delta: 3.0, f: 3e9 }],
        }),
        freq_hz: None,
        source: String::new(),
    }));
    p.apply_materials().unwrap();
    let a = full_analysis_fem(&p, &Ctl::new()).unwrap();
    let d = a.dispersion.as_ref().expect("the mask is swept");
    let z = |f: f64| d[0].at(f).z0;
    assert!(z(1e8) < z(1e11), "the mask's er falls with frequency: Z0 rises");
    // without the mask no sweep
    assert!(PlanarParams { mask: false, ..p.clone() }.dispersive_dielectrics().is_empty());
    let fd = analyze(&coated(|_| ()), &Ctl::new());
    assert!(matches!(fd, Err(TvError::InvalidParam(m)) if m.contains("solder mask")));
}

#[test]
fn invalid_mask_values_are_refused_only_when_the_mask_is_used() {
    for bad in [
        coated(|p| p.mask_t = 0.0),
        coated(|p| p.mask_t = 0.3),
        coated(|p| p.mask_open = -0.1),
        coated(|p| p.er_mask = 0.5),
    ] {
        assert!(bad.validate().is_err(), "{bad:?}");
        assert!(PlanarParams { mask: false, ..bad.clone() }.validate().is_ok());
        assert!(PlanarParams { upper: true, ..bad }.validate().is_ok());
    }
}
