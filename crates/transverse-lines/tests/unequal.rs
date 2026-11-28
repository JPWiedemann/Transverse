//! Pairs whose traces are not equal: the values from the matrices and the two modes. The planar line has no
//! geometry for such a pair yet, so the cross-sections are made here (zero-thickness striplines above each other);
//! equal traces of the planar line check that the general way gives the values of the odd and even mode.

use transverse_core::fem::Order;
use transverse_core::matrix::SymMatrix;
use transverse_core::modes::{
    CapMatrices, PairImpedances, WallDerivative, impedance_matrix, mode_loss_model,
};
use transverse_core::{Ctl, MU0};
use transverse_geom::{CrossSection, Item, Material, Paint, Shape, SizeSpec};
use transverse_lines::planar::{
    FemOptions, ModeKind, PlanarParams, Signals, analyze_fem, full_analysis_fem, mode_values,
};
use transverse_lines::section_solve::{refine_adaptively, solve_mesh};

fn rel(a: f64, b: f64) -> f64 {
    (a / b - 1.0).abs()
}

fn edge_pairs() -> [PlanarParams; 4] {
    let pair = PlanarParams { signals: Signals::Pair, w: 0.2, s: 0.2, d: 0.2, ..PlanarParams::default() };
    [
        pair.clone(),
        PlanarParams { d: 0.05, ..pair.clone() },
        PlanarParams { coplanar: false, w: 0.15, ..pair.clone() },
        PlanarParams { coplanar: false, upper: false, w: 0.4, t: 0.035, ..pair },
    ]
}

/// Equal traces: what the matrices say about the pair are the values of the odd and even mode, and the general
/// way to the modes (which assumes no equality) finds those two modes.
#[test]
fn for_equal_traces_the_matrices_and_the_general_modes_give_odd_and_even() {
    for p in edge_pairs() {
        let sol = analyze_fem(&p, &p.fem_options(), &Ctl::new()).unwrap();
        let [odd, even] = [&sol.modes[0], &sol.modes[1]];
        assert_eq!((odd.kind, even.kind), (ModeKind::Odd, ModeKind::Even));
        assert!(rel(sol.target_impedance(), 2.0 * odd.z0) < 1e-12);
        assert!(rel(sol.common_impedance().unwrap(), even.z0 / 2.0) < 1e-12);
        assert!((sol.coupling().unwrap() - (even.z0 - odd.z0) / (even.z0 + odd.z0)).abs() < 1e-12);
        assert!(sol.pair_impedances().unwrap().conversion.abs() < 1e-10);

        let (_, general) = mode_values(sol.caps.clone(), false).unwrap();
        assert_eq!((general[0].kind, general[1].kind), (ModeKind::ModeA, ModeKind::ModeB));
        for (g, want) in general.iter().zip([odd, even]) {
            assert!((g.voltage_ratio().unwrap() - want.voltage_ratio().unwrap()).abs() < 1e-9);
            for (a, b) in [(g.eeff, want.eeff), (g.z0, want.z0), (g.c, want.c), (g.l, want.l)] {
                assert!(rel(a, b) < 1e-9, "{a} {b}");
            }
            assert!(rel(g.g_over_omega, want.g_over_omega) < 1e-9);
        }
    }
}

/// The matrices of the report: for equal traces the diagonal and coupling terms add and subtract to the values per
/// trace of the two modes, also the resistance, which is the new quantity.
#[test]
fn the_matrices_of_equal_traces_hold_the_values_of_both_modes() {
    for p in edge_pairs() {
        let a = full_analysis_fem(&p, &Ctl::new()).unwrap();
        let m = a.matrices.as_ref().unwrap();
        let second = a.second.as_ref().unwrap();
        for (k, sign, loss) in [(0, -1.0, &a.loss), (1, 1.0, &second.loss)] {
            let at = loss.at(p.f);
            let per_trace = |x: &SymMatrix| x.get(0, 0) + sign * x.get(0, 1);
            let mode = &a.sol.modes[k];
            for (got, want, name) in [
                (per_trace(&m.z), mode.z0, "Z"),
                (per_trace(&m.l), mode.l, "L"),
                (per_trace(&m.c), mode.c, "C"),
                (per_trace(&m.r), at.r, "R"),
                (per_trace(&m.g), at.g, "G"),
            ] {
                assert!(rel(got, want) < 1e-9, "{name}, mode {k}: {got} {want}");
            }
        }
        assert!(m.c.get(0, 1) < 0.0 && m.z.get(0, 1) > 0.0 && m.l.get(0, 1) > 0.0);
    }
    let single = full_analysis_fem(&PlanarParams::default(), &Ctl::new()).unwrap();
    assert!(single.matrices.is_none() && single.second.is_none());
}

/// Two zero-thickness striplines above each other, `hm` apart, with the planes `h1` above the upper (trace 1) and
/// `h2` below the lower one (trace 2).
#[derive(Clone, Copy)]
struct Broadside {
    w: [f64; 2],
    hm: f64,
    h: [f64; 2],
    er: [f64; 2],
    er_middle: f64,
}

const DEFAULT: Broadside =
    Broadside { w: [0.15, 0.15], hm: 0.2, h: [0.204, 0.254], er: [3.52, 3.66], er_middle: 3.66 };

impl Broadside {
    /// The same structure upside down: the two traces change places.
    fn flipped(self) -> Self {
        Self { w: [self.w[1], self.w[0]], h: [self.h[1], self.h[0]], er: [self.er[1], self.er[0]], ..self }
    }

    fn solve(self) -> CapMatrices {
        let half = 4.0;
        let (upper, lower) = (self.hm, 0.0);
        let (top, bottom) = (upper + self.h[0], lower - self.h[1]);
        let layer = |y0, y1, m| Item { shape: Shape::rect(-half, y0, half, y1), paint: Paint::Dielectric(m) };
        let strip = |w: f64, y: f64, id: u8| Item {
            shape: Shape::segment([-w / 2.0, y], [w / 2.0, y]),
            paint: Paint::Conductor { id, tag: id },
        };
        let material = |er| Material { er, tand: 0.02 };
        let cs = CrossSection {
            domain: [-half, half, bottom, top],
            background: 0,
            materials: vec![material(self.er[0]), material(self.er_middle), material(self.er[1])],
            items: vec![
                layer(upper, top, 0),
                layer(lower, upper, 1),
                layer(bottom, lower, 2),
                strip(self.w[0], upper, 1),
                strip(self.w[1], lower, 2),
            ],
            box_grounded: true,
            box_tag: 0,
            mirrored: false,
        };
        let w = self.w[0].min(self.w[1]);
        let spec =
            SizeSpec { dmin: w / 25.0, dmax: (top - bottom) / 8.0, growth: 1.3, power: 1.0, far: None };
        let ctl = Ctl::new();
        refine_adaptively(&cs, 0.05, 300_000, &ctl, || {
            solve_mesh(&cs, transverse_mesh::mesh(&cs, &spec, 300_000, &ctl)?, Order::P2, &ctl)
        })
        .unwrap()
        .0
    }
}

/// Unequal heights and permittivities: the pair values stay close to those of the nearly equal structure, while the
/// modes are far from odd and even.
#[test]
fn unequal_traces_have_pair_impedances_and_two_modes_that_are_neither_odd_nor_even() {
    let caps = DEFAULT.solve();
    let (kept, modes) = mode_values(caps.clone(), false).unwrap();
    assert_eq!(kept, caps, "nothing is made symmetric");
    let zc = impedance_matrix(&caps).unwrap();
    let pair = PairImpedances::new(&zc).unwrap();
    assert!(zc.get(1, 1) - zc.get(0, 0) > 2.0, "{} {}", zc.get(0, 0), zc.get(1, 1));
    assert!((pair.differential - 99.4).abs() < 0.2, "{}", pair.differential);
    assert!((pair.coupling - 0.315).abs() < 0.005, "{}", pair.coupling);

    // mode A is the more differential one: its voltages are opposed; the other mode's are not
    let [a, b] = [modes[0].voltage_ratio().unwrap(), modes[1].voltage_ratio().unwrap()];
    println!("V2/V1: mode A {a:.3}, mode B {b:.3}; eps_eff {:.4} {:.4}", modes[0].eeff, modes[1].eeff);
    assert!(a < -10.0 && (0.25..0.45).contains(&b), "{a} {b}");
    assert!(modes[0].eeff > 1.01 * modes[1].eeff);
    let walls = WallDerivative {
        dl_dn: SymMatrix::from_fn(2, |i, j| if i == j { 5e-4 } else { -5e-5 }),
        sigma: 5.8e7,
        rq_mm: 0.0,
    };
    for m in &modes {
        // the equivalent line has the speed of the mode, and the loss formulas are those of the matrices
        assert!(rel(m.l * m.c, m.eeff / transverse_core::C_LIGHT.powi(2)) < 1e-12);
        let model = mode_loss_model(&caps, &m.mode, &walls);
        assert!(rel(model.g_over_omega, m.g_over_omega) < 1e-12 && rel(model.z0, m.z0) < 1e-12);
        let rs = transverse_core::losses::surface_resistance(1e9, 5.8e7, 0.0).0;
        let i = &m.mode.currents;
        let alpha_c = rs / MU0 * walls.dl_dn.form(i, i) / (2.0 * zc.form(i, i));
        assert!(rel(model.at(1e9).alpha_c, alpha_c) < 1e-9);
    }
}

#[test]
fn turning_the_structure_upside_down_swaps_the_traces() {
    for s in [DEFAULT, Broadside { w: [0.1, 0.22], ..DEFAULT }] {
        let (a, b) = (s.solve(), s.flipped().solve());
        let (za, zb) = (impedance_matrix(&a).unwrap(), impedance_matrix(&b).unwrap());
        for (i, j) in [(0, 1), (1, 0)] {
            assert!(rel(za.get(i, i), zb.get(j, j)) < 1e-3, "{} {}", za.get(i, i), zb.get(j, j));
        }
        let (pa, pb) = (PairImpedances::new(&za).unwrap(), PairImpedances::new(&zb).unwrap());
        assert!(rel(pa.differential, pb.differential) < 1e-3 && rel(pa.common, pb.common) < 1e-3);
        assert!((pa.conversion + pb.conversion).abs() < 2e-2, "{} {}", pa.conversion, pb.conversion);
        let (ma, mb) = (mode_values(a, false).unwrap().1, mode_values(b, false).unwrap().1);
        for m in &ma {
            // the same mode in the flipped structure: same speed, the ratio of its voltages upside down
            let twin =
                mb.iter().min_by(|x, y| (x.eeff - m.eeff).abs().total_cmp(&(y.eeff - m.eeff).abs())).unwrap();
            assert!(rel(twin.eeff, m.eeff) < 2e-4);
            let product = twin.voltage_ratio().unwrap() * m.voltage_ratio().unwrap();
            assert!((product - 1.0).abs() < 0.03, "{product}");
        }
    }
}

/// One dielectric: both modes of unequal traces travel at its speed (`L C = mu eps`).
#[test]
fn unequal_traces_in_one_dielectric_have_two_modes_of_the_same_speed() {
    let caps = Broadside { w: [0.1, 0.22], er: [3.66, 3.66], ..DEFAULT }.solve();
    for (i, j) in caps.c.upper() {
        assert!((caps.c.get(i, j) - 3.66 * caps.c0.get(i, j)).abs() < 1e-9 * caps.c.get(0, 0));
    }
    let (_, modes) = mode_values(caps, false).unwrap();
    assert!(modes.iter().all(|m| rel(m.eeff, 3.66) < 1e-9));
    // their voltages are then a convention: one opposed, one not
    assert!(modes[0].voltage_ratio().unwrap() < 0.0 && modes[1].voltage_ratio().unwrap() > 0.0);
}

/// Taking unequal traces for equal ones would give wrong numbers without a sign of it: refused.
#[test]
fn unequal_traces_are_not_accepted_as_equal() {
    let caps = Broadside { w: [0.1, 0.22], ..DEFAULT }.solve();
    let err = mode_values(caps, true).err().unwrap().to_string();
    assert!(err.contains("taken as equal"), "{err}");
}

/// The domain of an open pair solved over its whole width: the asymmetry of the coarse meshes must not drive it up
/// (with Z11 and Z22 watched on their own this stripline pair ran to the node limit).
#[test]
fn the_domain_of_a_pair_solved_over_its_whole_width_stays_small() {
    for d in [0.05, 0.8] {
        let p = PlanarParams {
            signals: Signals::Pair,
            coplanar: false,
            t: 0.0,
            h1: 0.25,
            h2: 0.25,
            er1: 3.5,
            er2: 3.5,
            w: 0.2,
            d,
            tol: 0.05,
            ..PlanarParams::default()
        };
        let opt = FemOptions { symmetry: false, ..p.fem_options() };
        let sol = analyze_fem(&p, &opt, &Ctl::new()).unwrap();
        assert!(
            sol.margin < 6.0 && sol.mesh.pts.len() < 30_000,
            "d {d}: {} {}",
            sol.margin,
            sol.mesh.pts.len()
        );
    }
}
