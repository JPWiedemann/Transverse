//! Pairs: what the impedance matrix and the matrices per unit length say against the values of the odd and even
//! mode, and the guards of the way there.

use transverse_core::Ctl;
use transverse_core::matrix::SymMatrix;
use transverse_core::modes::CapMatrices;
use transverse_lines::planar::{
    FemOptions, PlanarParams, Signals, analyze_fem, full_analysis_fem, mode_values,
};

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

/// Zdiff, Zcomm and coupling come from the impedance matrix; they are the values of the odd and even mode.
#[test]
fn the_pair_values_of_the_impedance_matrix_are_those_of_the_odd_and_even_mode() {
    for p in edge_pairs() {
        let sol = analyze_fem(&p, &p.fem_options(), &Ctl::new()).unwrap();
        let [odd, even] = [&sol.modes[0], &sol.modes[1]];
        assert!(rel(sol.target_impedance(), 2.0 * odd.z0) < 1e-12);
        assert!(rel(sol.common_impedance().unwrap(), even.z0 / 2.0) < 1e-12);
        assert!((sol.coupling().unwrap() - (even.z0 - odd.z0) / (even.z0 + odd.z0)).abs() < 1e-12);
        assert!(sol.pair_impedances().unwrap().conversion.abs() < 1e-10);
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

/// Taking traces that differ for equal ones would give wrong numbers without a sign of it: refused.
#[test]
fn traces_that_differ_are_not_accepted_as_a_pair() {
    let matrix =
        |own: [f64; 2], coupling: f64| SymMatrix::from_fn(2, |i, j| if i == j { own[i] } else { coupling });
    let caps = |own: [f64; 2]| CapMatrices {
        c: matrix(own, -20e-12),
        c0: matrix([own[0] / 3.5, own[1] / 3.5], -20e-12 / 3.5),
        g_over_omega: matrix([0.02 * own[0], 0.02 * own[1]], -0.4e-12),
    };
    let err = mode_values(caps([100e-12, 110e-12])).err().unwrap().to_string();
    assert!(err.contains("taken as equal"), "{err}");
    // the asymmetry of a mesh is accepted and taken out
    let (kept, _) = mode_values(caps([100e-12, 100.1e-12])).unwrap();
    assert_eq!(kept.c.get(0, 0), kept.c.get(1, 1));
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
