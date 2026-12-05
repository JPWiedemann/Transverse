//! Solving one half of a symmetric structure against solving its whole width, on every kind of structure the
//! planar line has.
//!
//! 1. Exactly: the mirrored result is a mesh of the whole structure that is its own mirror image, and the solve of
//!    the whole structure on that mesh is the same discrete problem. Capacitances, potentials and the conductor loss
//!    have to agree to rounding. This tests the boundary conditions, the factors of two and the mirroring.
//! 2. Independently: the whole-width path with its own mesh and refinement. The two meshes differ, so the results
//!    agree within the discretisation error, and closer when the tolerance is tightened.

use transverse_core::fem::solve_signals;
use transverse_core::losses::LossModel;
use transverse_core::{Ctl, TvError};
use transverse_lines::planar::{
    DEFAULT_RTOL, EtchMode, FemOptions, FemSolution, GapMode, GroundCat, MeshMode, PlanarFemAnalysis,
    PlanarParams, Signals, Split, SynthVar, WideSide, analysis_from_fem, analyze_fem, field_data_fem,
    synthesize_fem, synthesize_pair_fem, wheeler_dzdn_fem,
};
use transverse_lines::section_solve::InputData;

fn structures() -> Vec<(&'static str, PlanarParams)> {
    let base = PlanarParams::default();
    let pair = PlanarParams { signals: Signals::Pair, w: 0.2, s: 0.2, d: 0.2, ..base.clone() };
    let etched = |p: &PlanarParams| PlanarParams { etch: EtchMode::Factor, t: 0.035, ..p.clone() };
    let strip = |p: &PlanarParams| PlanarParams { coplanar: false, w: 0.2, ..p.clone() };
    let micro =
        |p: &PlanarParams| PlanarParams { coplanar: false, upper: false, w: 0.4, t: 0.035, ..p.clone() };
    let walls = |p: &PlanarParams| PlanarParams { coplanar: false, side_walls: true, g: 0.15, ..p.clone() };
    let cpw = |p: &PlanarParams| PlanarParams { plane1: false, plane2: false, ..p.clone() };
    let flat = |p: &PlanarParams| PlanarParams { t: 0.0, ..p.clone() };
    vec![
        ("CPWG", base.clone()),
        ("CPWG, t = 0", flat(&base)),
        ("CPWG, open above", PlanarParams { plane1: false, fence1: false, ..base.clone() }),
        ("CPW without planes", cpw(&base)),
        ("stripline", strip(&base)),
        ("stripline, side walls", walls(&base)),
        ("microstrip", micro(&base)),
        ("etched", etched(&base)),
        (
            "etched, wide side up",
            PlanarParams { etch_wide: WideSide::Top, etch_factor: 0.7, ..etched(&base) },
        ),
        ("custom gap material", PlanarParams { gap_mode: GapMode::Custom, er_gap: 2.2, ..base.clone() }),
        ("pair, CPWG", pair.clone()),
        ("pair, t = 0", flat(&pair)),
        ("pair, tight gap", PlanarParams { d: 0.05, ..pair.clone() }),
        ("pair, wide gap", PlanarParams { d: 1.2, ..pair.clone() }),
        ("pair, stripline", strip(&pair)),
        ("pair, side walls", PlanarParams { w: 0.2, ..walls(&pair) }),
        ("pair, microstrip", micro(&pair)),
        ("pair, CPW without planes", cpw(&pair)),
        ("pair, etched", etched(&pair)),
        ("microstrip, solder mask", PlanarParams { mask: true, mask_open: 0.1, ..micro(&base) }),
        ("microstrip, etched, solder mask", PlanarParams { mask: true, ..etched(&micro(&base)) }),
        (
            "CPWG outer, mask on a filled gap",
            PlanarParams {
                mask: true,
                gap_mode: GapMode::Lower,
                ..PlanarParams { upper: false, ..base.clone() }
            },
        ),
        ("pair, microstrip, solder mask", PlanarParams { mask: true, mask_open: 0.15, ..micro(&pair) }),
    ]
}

fn solve(p: &PlanarParams, opt: &FemOptions) -> FemSolution {
    analyze_fem(p, opt, &Ctl::new()).unwrap()
}

fn full_width(p: &PlanarParams) -> FemOptions {
    FemOptions { symmetry: false, ..p.fem_options() }
}

fn rel(a: f64, b: f64) -> f64 {
    (a / b - 1.0).abs()
}

#[test]
fn a_mirrored_half_is_the_exact_solution_of_the_whole_on_its_mesh() {
    let mut worst = [0.0f64; 4];
    for (name, p) in structures() {
        let sol = solve(&p, &p.fem_options());
        let half = sol.half.as_ref().expect("solved on a half");
        // the mesh is its own mirror image, with no node left of the line without a partner
        assert!(half.pts.iter().all(|q| q[0] >= 0.0));
        assert_eq!(sol.mesh.tris.len(), 2 * half.tris.len(), "{name}");
        // every triangle turns the same way
        for t in &sol.mesh.tris {
            let [a, b, c] = t.map(|k| sol.mesh.pts[k as usize]);
            assert!((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]) > 0.0, "{name}");
        }
        let cs = p.cross_section(sol.margin);
        let data = InputData::new(&cs, &sol.mesh);
        let full = solve_signals(&data.input(&sol.mesh), sol.order, &Ctl::new()).unwrap();
        assert_eq!(full.edges, sol.edges, "{name}");
        // the whole is solved without being told about the symmetry
        let caps = if p.pair() { full.caps.symmetrised(&[1, 0]).unwrap() } else { full.caps.clone() };
        for (a, b) in
            [(&sol.caps.c, &caps.c), (&sol.caps.c0, &caps.c0), (&sol.caps.g_over_omega, &caps.g_over_omega)]
        {
            for (i, j) in a.upper() {
                let off = (a.get(i, j) - b.get(i, j)).abs() / b.get(0, 0).abs().max(1e-30);
                worst[0] = worst[0].max(off);
                assert!(off < 1e-9, "{name} ({i}, {j}): {} {}", a.get(i, j), b.get(i, j));
            }
        }
        for (mirrored, direct) in [(&sol.signal_v, &full.v), (&sol.signal_v0, &full.v0)] {
            for (signal, (a, b)) in mirrored.iter().zip(direct).enumerate() {
                let off = a.iter().zip(b).fold(0.0f64, |m, (a, b)| m.max((a - b).abs()));
                worst[1] = worst[1].max(off);
                assert!(off < 1e-8, "{name}: potential of signal {} off by {off}", signal + 1);
            }
        }
        // the conductor loss with the walls moved on the half and on the whole
        let whole = FemSolution { half: None, ..sol.clone() };
        for k in 0..sol.modes.len() {
            let a = wheeler_dzdn_fem(&p, &sol.in_mode(k), &Ctl::new()).unwrap();
            let b = wheeler_dzdn_fem(&p, &whole.in_mode(k), &Ctl::new()).unwrap();
            worst[2] = worst[2].max(rel(a, b));
            assert!(rel(a, b) < 1e-6, "{name}, mode {k}: dZ/dn {a} {b}");
        }
        worst[3] = worst[3].max(sol.mesh.pts.len() as f64);
    }
    println!("worst: capacitance {:.1e}, potential {:.1e} V, dZ/dn {:.1e}", worst[0], worst[1], worst[2]);
}

/// The largest differences between two analyses: impedances, eps_eff, losses (relative), ground shares
/// (percentage points) and the 90 % widths (relative).
#[derive(Default, Debug, Clone, Copy)]
struct Difference {
    z: f64,
    eeff: f64,
    conductor: f64,
    dielectric: f64,
    split: f64,
    x90: f64,
}

impl Difference {
    fn merge(&mut self, o: Self) {
        self.z = self.z.max(o.z);
        self.eeff = self.eeff.max(o.eeff);
        self.conductor = self.conductor.max(o.conductor);
        self.dielectric = self.dielectric.max(o.dielectric);
        self.split = self.split.max(o.split);
        self.x90 = self.x90.max(o.x90);
    }
}

/// Loss model and ground split of mode `k`.
fn of_mode(a: &PlanarFemAnalysis, k: usize) -> (&LossModel, &Split) {
    match &a.second {
        Some(second) if k == 1 => (&second.loss, &second.split),
        _ => (&a.loss, &a.split),
    }
}

fn difference(a: &PlanarFemAnalysis, b: &PlanarFemAnalysis) -> Difference {
    let mut out = Difference::default();
    assert_eq!(a.sol.modes.len(), b.sol.modes.len());
    for (k, (ma, mb)) in a.sol.modes.iter().zip(&b.sol.modes).enumerate() {
        let ((la, sa), (lb, sb)) = (of_mode(a, k), of_mode(b, k));
        let (pa, pb) = (la.at(1e9), lb.at(1e9));
        let mut here = Difference {
            z: rel(ma.z0, mb.z0),
            eeff: rel(ma.eeff, mb.eeff),
            conductor: rel(pa.alpha_c, pb.alpha_c),
            dielectric: rel(pa.alpha_d, pb.alpha_d),
            ..Default::default()
        };
        for c in GroundCat::ALL {
            here.split = here.split.max((sa.field.get(c) - sb.field.get(c)).abs());
            here.split = here.split.max((sa.current.get(c) - sb.current.get(c)).abs());
        }
        if let (Some(x), Some(y)) = (sa.x90_planes, sb.x90_planes) {
            here.x90 = rel(x, y);
        }
        out.merge(here);
    }
    out
}

fn analyse(p: &PlanarParams, symmetry: bool, margin: f64) -> PlanarFemAnalysis {
    let opt = FemOptions { symmetry, margin, ..p.fem_options() };
    analysis_from_fem(p, solve(p, &opt), &Ctl::new()).unwrap()
}

/// The two paths with their own meshes. Open structures get the same domain, so that only the meshes differ.
fn compare(p: &PlanarParams) -> (Difference, usize, usize) {
    let half = analyse(p, true, 0.0);
    let whole = analyse(p, false, half.sol.margin.max(0.0));
    assert!(whole.sol.half.is_none() && half.sol.half.is_some());
    (difference(&half, &whole), half.sol.mesh.pts.len(), whole.sol.mesh.pts.len())
}

#[test]
fn half_and_whole_width_agree_within_the_mesh_tolerance_on_every_structure() {
    let mut worst = Difference::default();
    for (name, p) in structures() {
        let (d, n_half, n_whole) = compare(&p);
        println!(
            "{name:26} Z {:.1e} eeff {:.1e} ac {:.1e} ad {:.1e} split {:.2} pp x90 {:.1e}  nodes {n_half} / {n_whole}",
            d.z, d.eeff, d.conductor, d.dielectric, d.split, d.x90
        );
        let thin = p.t == 0.0;
        assert!(d.z < 1.5e-3, "{name}: {d:?}");
        assert!(d.eeff < 5e-4, "{name}: {d:?}");
        assert!(d.dielectric < 2e-3, "{name}: {d:?}");
        // at t = 0 the conductor loss is only indicative, and the flux at the sharp tips depends on the mesh
        assert!(d.conductor < if thin { 3e-2 } else { 5e-3 }, "{name}: {d:?}");
        assert!(d.split < if thin { 1.5 } else { 0.6 }, "{name}: {d:?}");
        assert!(d.x90 < 0.04, "{name}: {d:?}");
        // the whole of a symmetric mesh has about as many nodes as the whole-width mesh
        assert!((n_half as f64) < 1.3 * n_whole as f64, "{name}: {n_half} / {n_whole}");
        worst.merge(d);
    }
    println!("worst: {worst:?}");
}

#[test]
fn half_and_whole_width_converge_to_the_same_values() {
    for (name, p) in structures().into_iter().filter(|(n, _)| {
        ["CPWG", "CPWG, open above", "etched", "pair, CPWG", "pair, tight gap", "pair, microstrip"]
            .contains(n)
    }) {
        let (coarse, ..) = compare(&p);
        let fine = PlanarParams { tol: 0.02, ..p };
        let (d, ..) = compare(&fine);
        println!(
            "{name:18} Z {:.1e} -> {:.1e}, ac {:.1e} -> {:.1e}",
            coarse.z, d.z, coarse.conductor, d.conductor
        );
        assert!(d.z < 2e-4, "{name}: {d:?}");
        assert!(d.eeff < 1e-4 && d.dielectric < 3e-4, "{name}: {d:?}");
        assert!(d.conductor < 2.5e-3 && d.split < 0.25, "{name}: {d:?}");
    }
}

/// Manual meshes, uniform levels and linear elements go through the same code.
#[test]
fn the_other_mesh_modes_work_on_a_half() {
    for signals in [Signals::Single, Signals::Pair] {
        let p = PlanarParams { signals, w: 0.2, s: 0.2, ..PlanarParams::default() };
        let manual = PlanarParams { mesh_mode: MeshMode::Manual, dmin: 0.001, dmax: 0.03, ..p.clone() };
        let (a, b) = (solve(&manual, &manual.fem_options()), solve(&manual, &full_width(&manual)));
        assert!(rel(a.z0, b.z0) < 2e-3, "manual {signals:?}: {} {}", a.z0, b.z0);
        let uniform = |o: FemOptions| o.uniform();
        let (a, b) = (solve(&p, &uniform(p.fem_options())), solve(&p, &uniform(full_width(&p))));
        assert!(rel(a.z0, b.z0) < 3e-3, "uniform {signals:?}: {} {}", a.z0, b.z0);
        assert!(a.half.is_some() && b.half.is_none());
    }
}

/// The node limit counts the nodes of the whole structure, as before.
#[test]
fn the_node_limit_is_that_of_the_whole_structure() {
    let p = PlanarParams::default();
    let used = solve(&p, &p.fem_options()).mesh.pts.len();
    let err = analyze_fem(&p, &FemOptions { max_nodes: 600, ..p.fem_options() }, &Ctl::new()).err().unwrap();
    match err {
        // in terms of the whole structure: the limit as given, and at least as many nodes
        TvError::MeshTooLarge { nodes, max } => assert!(max == 600 && nodes >= 600, "{nodes} {max}"),
        e => panic!("{e}"),
    }
    // a limit just below what the analysis would use stops the refinement with the mesh so far
    let capped = solve(&p, &FemOptions { max_nodes: used - 100, ..p.fem_options() });
    assert!(capped.mesh.pts.len() <= used - 100 + 2, "{} {}", capped.mesh.pts.len(), used);
}

/// The field views are made from the mirrored solution: mirrored points behave as the symmetry of every drive asks.
#[test]
fn fields_of_a_mirrored_solution_are_symmetric() {
    for (name, p) in structures()
        .into_iter()
        .filter(|(n, _)| ["CPWG", "etched", "pair, CPWG", "pair, microstrip"].contains(n))
    {
        let sol = solve(&p, &p.fem_options());
        let mut f = field_data_fem(&p, &sol).unwrap();
        let signs: &[f64] = if p.pair() { &[-1.0, 1.0] } else { &[1.0] };
        for (k, &sign) in signs.iter().enumerate() {
            if p.pair() {
                f.select(k);
            }
            for point in [[0.01, 0.1], [0.13, -0.08], [0.31, 0.12], [0.8, 0.05]] {
                let mirrored = [-point[0], point[1]];
                let (a, b) = (f.potential(point, false).unwrap(), f.potential(mirrored, false).unwrap());
                assert!((a - sign * b).abs() < 1e-9, "{name}, drive {k}: V {a} {b}");
                let (a, b) = (f.e_vector(point).unwrap(), f.e_vector(mirrored).unwrap());
                let scale = a[0].hypot(a[1]).max(1e-9);
                assert!(
                    (a[0] + sign * b[0]).abs() < 1e-6 * scale && (a[1] - sign * b[1]).abs() < 1e-6 * scale,
                    "{name}, drive {k}: E {a:?} {b:?}"
                );
            }
            // on the line itself: 0 V against each other
            if sign < 0.0 {
                assert!(f.potential([0.0, 0.1], false).unwrap().abs() < 1e-12);
            }
        }
    }
}

/// Synthesis runs on halves: the dimensions it finds reach their targets when the whole width is solved.
#[test]
fn synthesised_dimensions_reach_their_targets_at_full_width() {
    let check = |q: &PlanarParams, want: &[f64]| {
        let sol = solve(q, &full_width(q));
        let got = [Some(sol.target_impedance()), sol.common_impedance()];
        for (g, w) in got.into_iter().zip(want) {
            assert!(rel(g.unwrap(), *w) < 3e-3, "{g:?} for {w}");
        }
    };
    let ctl = Ctl::new();
    let single = PlanarParams::default();
    let (q, _) = synthesize_fem(&single, 50.0, SynthVar::W, DEFAULT_RTOL, &ctl).unwrap();
    check(&q, &[50.0]);
    let pair = PlanarParams { signals: Signals::Pair, w: 0.2, s: 0.2, coplanar: false, ..single };
    let (q, _) = synthesize_fem(&pair, 100.0, SynthVar::D, DEFAULT_RTOL, &ctl).unwrap();
    check(&q, &[100.0]);
    let (q, _) = synthesize_pair_fem(&pair, 100.0, 30.0, DEFAULT_RTOL, &ctl).unwrap();
    check(&q, &[100.0, 30.0]);
}
