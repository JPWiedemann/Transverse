//! The conductor loss checked against a second, independent way of computing it.
//!
//! Both solvers use Wheeler's rule: move all metal surfaces and take the change of Z0 in air. The same
//! quantity is the surface current squared, integrated over all metal surfaces, which moves nothing:
//! `dZ0_air/dn = eta0 * integral(J^2 ds) / I^2 = eta0 eps0^2 / C0^2 * integral(E_n^2 ds)` for 1 V.
//! Comparing the solvers with each other cannot find a mistake in the rule they share; this can.
//!
//! At a corner of the copper with the angle `b` on the side of the field, E^2 grows like `r^(2 pi / b - 2)`
//! (`r^(-2/3)` at 90 degrees, `b = 3 pi / 2`): integrable, but a mesh converges to that integral slowly. So within
//! `R` of a corner the discrete field is replaced by the integral of that power law, fitted on the ring `R..2R`,
//! which holds `2^(2 pi / b - 1) - 1` times as much as the disc inside it. Etched flanks give other angles than
//! 90 degrees, a different one at the wide and at the narrow face.

use std::collections::HashMap;

use transverse_core::fem::{FemInput, Order, corner_gradients};
use transverse_core::matrix::SymMatrix;
use transverse_core::modes::CapMatrices;
use transverse_core::{C_LIGHT, Ctl, EPS0, MU0};
use transverse_geom::{CrossSection, Item, Material, Paint, Shape, SizeSpec};
use transverse_lines::planar::{
    C_BND, EtchMode, FemSolution, PlanarParams, Signals, WideSide, analyze, analyze_fem, loss_models_fem,
    wheeler_dzdn, wheeler_dzdn_fem,
};
use transverse_lines::section_solve::{InputData, SectionSolution, refine_adaptively, solve_mesh};
use transverse_mesh::Mesh;

/// Impedance of free space [Ohm].
const ETA0: f64 = 376.730_313;

/// `dZ0_air/dn` [Ohm/m] from the air solution `sol`, with the corners handled analytically within `r0` [mm].
/// The grounded box far from an open structure is no conductor and is left out.
fn from_surface_current(p: &PlanarParams, sol: &FemSolution, r0: f64) -> f64 {
    let m = &sol.mesh;
    let (er, tand) = (vec![1.0; m.tris.len()], vec![0.0; m.tris.len()]);
    let edge_cond: Vec<([u32; 2], u8)> =
        m.edges.iter().map(|e| ([e.a.min(e.b), e.a.max(e.b)], e.id)).collect();
    let inp = FemInput {
        pts: &m.pts,
        tris: &m.tris,
        er: &er,
        tand: &tand,
        node_cond: &m.node_cond,
        edge_cond: &edge_cond,
    };
    let grad = corner_gradients(&inp, &sol.edges, &sol.v0).unwrap();
    // the corners of the copper, at the trace edges and, with a coplanar ground, at the gap edges: each with the
    // exponent `2 pi / b - 1` of the integral of E^2 around it
    let flank = std::f64::consts::PI * p.flank_angle_deg() / 180.0;
    let wide = if p.etch_wide == WideSide::Bottom { 0.0 } else { 1.0 };
    let stack = p.stackup();
    let corners: Vec<([f64; 2], f64)> = [0.0, 1.0]
        .into_iter()
        .flat_map(|f| {
            // the angle inside the copper: the flank angle at the wide face, its supplement at the narrow one
            let inside = if p.undercut() == 0.0 {
                std::f64::consts::FRAC_PI_2
            } else if f == wide {
                flank
            } else {
                std::f64::consts::PI - flank
            };
            let exponent = 2.0 * std::f64::consts::PI / (2.0 * std::f64::consts::PI - inside) - 1.0;
            stack.copper_edges_x_at(f).into_iter().map(move |x| ([x, f * p.t], exponent))
        })
        .collect();
    let outside_and_discs = surface_integral(m, &grad, &corners, r0, Some(C_BND));
    let scale = ETA0 * EPS0 * EPS0 / (sol.c0 * sol.c0);
    scale * outside_and_discs
}

/// `integral(E_n^2 ds)` [V^2/m] over the conductor edges of the mesh (without those tagged `skip`), from the
/// corner gradients `grad`. Within `r0` [mm] of the `corners` (position and exponent) the integral of the power law
/// there is used.
fn surface_integral(
    m: &Mesh,
    grad: &[[[f64; 2]; 3]],
    corners: &[([f64; 2], f64)],
    r0: f64,
    skip: Option<u8>,
) -> f64 {
    let tags: HashMap<(u32, u32), u8> =
        m.edges.iter().map(|e| ((e.a.min(e.b), e.a.max(e.b)), e.tag)).collect();
    // the nearest corner: its distance and exponent
    let to_corner = |q: [f64; 2]| {
        corners
            .iter()
            .map(|(c, e)| ((q[0] - c[0]).hypot(q[1] - c[1]), *e))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap()
    };

    // the integral far from the corners, and what the discs around them hold
    let (mut outside, mut discs) = (0.0, 0.0);
    for (k, t) in m.tris.iter().enumerate() {
        for i in 0..3 {
            let (a, b) = ((i + 1) % 3, (i + 2) % 3);
            let Some(&tag) = tags.get(&(t[a].min(t[b]), t[a].max(t[b]))) else { continue };
            if Some(tag) == skip {
                continue;
            }
            let (pa, pb) = (m.pts[t[a] as usize], m.pts[t[b] as usize]);
            let length = (pa[0] - pb[0]).hypot(pa[1] - pb[1]);
            // E^2 over the part u0..u1 of the edge, in V^2/m: the field is linear along it, so Simpson is exact
            let part = |u0: f64, u1: f64| {
                let squared = |u: f64| {
                    let g = [0, 1].map(|c| grad[k][a][c] + u * (grad[k][b][c] - grad[k][a][c]));
                    g[0] * g[0] + g[1] * g[1]
                };
                // V/mm and mm: a factor of 1000 to V/m and m
                (u1 - u0) * length / 6.0
                    * (squared(u0) + 4.0 * squared(0.5 * (u0 + u1)) + squared(u1))
                    * 1000.0
            };
            // the part of the edge farther than `r` from every corner (along an edge at a corner the distance
            // is linear)
            let ((ra, ea), (rb, eb)) = (to_corner(pa), to_corner(pb));
            let beyond = |r: f64| match (ra >= r, rb >= r) {
                (true, true) => part(0.0, 1.0),
                (false, false) => 0.0,
                (false, true) => part((r - ra) / (rb - ra), 1.0),
                (true, false) => part(0.0, (r - ra) / (rb - ra)),
            };
            outside += beyond(r0);
            let exponent = if ra < rb { ea } else { eb };
            discs += (beyond(r0) - beyond(2.0 * r0)) / (2f64.powf(exponent) - 1.0);
        }
    }
    outside + discs
}

#[test]
fn wheeler_agrees_with_the_integral_of_the_surface_current() {
    let base = PlanarParams::default();
    let cases = [
        ("default stack-up", base.clone()),
        ("narrow strip, 50 Ohm", PlanarParams { w: 0.18, s: 0.15, ..base.clone() }),
        ("tight gap", PlanarParams { w: 0.2, s: 0.075, ..base.clone() }),
        ("wide gap", PlanarParams { w: 0.3, s: 0.5, ..base.clone() }),
        ("35 um copper", PlanarParams { t: 0.035, ..base.clone() }),
        ("no plane 1, no fence 1", PlanarParams { plane1: false, fence1: false, ..base.clone() }),
        ("stripline", PlanarParams { coplanar: false, w: 0.2, ..base.clone() }),
        (
            "stripline, side walls close by",
            PlanarParams { coplanar: false, side_walls: true, w: 0.25, g: 0.12, t: 0.035, ..base.clone() },
        ),
        ("microstrip", PlanarParams { coplanar: false, upper: false, w: 0.5, t: 0.035, ..base.clone() }),
        ("CPWG, outer layer", PlanarParams { upper: false, w: 0.35, s: 0.15, g: 0.3, ..base }),
    ];
    for (name, p) in cases {
        // a fine mesh for the integral; the loss itself is taken at the default accuracy, as the apps do
        let fine = PlanarParams { tol: 0.001, ..p.clone() };
        let air = analyze_fem(&fine, &fine.fem_options(), &Ctl::new()).unwrap();
        // 0.5 um is small against the copper thickness, where the power law holds
        let reference = from_surface_current(&p, &air, 0.5e-3);

        let grid = analyze(&p, &Ctl::new()).unwrap();
        let fd = wheeler_dzdn(&p, &grid, &Ctl::new()).unwrap();
        let sol = analyze_fem(&p, &p.fem_options(), &Ctl::new()).unwrap();
        let fem = wheeler_dzdn_fem(&p, &sol, &Ctl::new()).unwrap();
        println!(
            "{name:24} integral {reference:.0}, FD {fd:.0} ({:+.2e}), FEM {fem:.0} ({:+.2e})",
            fd / reference - 1.0,
            fem / reference - 1.0
        );
        // measured: within 2.4e-3; the old rule, which left planes and the gap face in place, was 14 to 22 % low
        assert!((fd / reference - 1.0).abs() < 5e-3, "{name}: FD {fd} vs integral {reference}");
        assert!((fem / reference - 1.0).abs() < 5e-3, "{name}: FEM {fem} vs integral {reference}");
    }
}

/// Etched flanks: the grid cannot follow them, so the finite elements stand against the integral alone.
#[test]
fn wheeler_with_etched_flanks_agrees_with_the_integral_of_the_surface_current() {
    let base = PlanarParams { etch: EtchMode::Factor, etch_factor: 2.0, t: 0.035, ..PlanarParams::default() };
    let top = WideSide::Top;
    let cases = [
        ("etch factor 2", base.clone()),
        ("etch factor 2, wide side up", PlanarParams { etch_wide: top, ..base.clone() }),
        ("etch factor 1 (45 deg)", PlanarParams { etch_factor: 1.0, ..base.clone() }),
        ("flat flanks, factor 0.6", PlanarParams { etch_factor: 0.6, w: 0.3, s: 0.15, ..base.clone() }),
        ("tight gap", PlanarParams { w: 0.2, s: 0.075, ..base.clone() }),
        ("stripline", PlanarParams { coplanar: false, w: 0.2, ..base.clone() }),
        ("microstrip", PlanarParams { coplanar: false, upper: false, w: 0.5, ..base.clone() }),
        (
            "stripline, side walls",
            PlanarParams { coplanar: false, side_walls: true, w: 0.25, g: 0.12, ..base.clone() },
        ),
        (
            "CPWG outer layer, width difference",
            PlanarParams { upper: false, w: 0.35, s: 0.15, g: 0.3, etch: EtchMode::Delta, ..base },
        ),
    ];
    for (name, p) in cases {
        let fine = PlanarParams { tol: 0.001, ..p.clone() };
        let air = analyze_fem(&fine, &fine.fem_options(), &Ctl::new()).unwrap();
        let reference = from_surface_current(&p, &air, 0.5e-3);
        let sol = analyze_fem(&p, &p.fem_options(), &Ctl::new()).unwrap();
        let fem = wheeler_dzdn_fem(&p, &sol, &Ctl::new()).unwrap();
        println!("{name:36} integral {reference:.0}, FEM {fem:.0} ({:+.2e})", fem / reference - 1.0);
        assert!((fem / reference - 1.0).abs() < 5e-3, "{name}: FEM {fem} vs integral {reference}");
    }
}

/// Pairs, both modes. The integral takes the metal around both traces while the current is that of one, so each
/// trace has half of it. The grid cannot solve pairs.
#[test]
fn wheeler_of_both_modes_of_a_pair_agrees_with_the_integral_of_the_surface_current() {
    let base = PlanarParams { signals: Signals::Pair, w: 0.2, s: 0.2, d: 0.15, ..PlanarParams::default() };
    let cases = [
        ("pair, CPWG", base.clone()),
        ("pair, tight pair gap", PlanarParams { d: 0.06, ..base.clone() }),
        ("pair, stripline", PlanarParams { coplanar: false, ..base.clone() }),
        ("pair, microstrip", PlanarParams { coplanar: false, upper: false, w: 0.4, ..base.clone() }),
        (
            "pair, side walls close by",
            PlanarParams { coplanar: false, side_walls: true, g: 0.12, t: 0.035, ..base.clone() },
        ),
        ("pair, etched", PlanarParams { etch: EtchMode::Factor, t: 0.035, ..base }),
    ];
    for (name, p) in cases {
        let fine = PlanarParams { tol: 0.001, ..p.clone() };
        let air = analyze_fem(&fine, &fine.fem_options(), &Ctl::new()).unwrap();
        let sol = analyze_fem(&p, &p.fem_options(), &Ctl::new()).unwrap();
        let losses = loss_models_fem(&p, &sol, &Ctl::new()).unwrap();
        for (k, loss) in losses.iter().enumerate() {
            let reference = from_surface_current(&p, &air.in_mode(k), 0.5e-3) / 2.0;
            let mode = air.modes[k].kind.key();
            println!(
                "{name:28} {mode:4}: integral {reference:.0}, FEM {:.0} ({:+.2e})",
                loss.dzdn,
                loss.dzdn / reference - 1.0
            );
            assert!(
                (loss.dzdn / reference - 1.0).abs() < 5e-3,
                "{name} {mode}: FEM {} vs integral {reference}",
                loss.dzdn
            );
        }
    }
}

/// Two thick strips of different widths above each other between two planes, in air: strip 1 (narrow, upper) and
/// strip 2 (wide, lower). The planar line has no such structure, so it is made here, together with the moving of
/// its mesh with the walls: it tests the coupling term of the resistance matrix with entries that all differ.
#[derive(Clone, Copy)]
struct Stacked {
    /// Widths of strip 1 and 2, thickness, gap between them, and distances to the planes above and below.
    w: [f64; 2],
    t: f64,
    hm: f64,
    h1: f64,
    h2: f64,
}

const HALF_WIDTH: f64 = 3.0;

impl Stacked {
    /// Every metal surface moved by `d` into its metal.
    fn receded(self, d: f64) -> Self {
        Self {
            w: [self.w[0] - 2.0 * d, self.w[1] - 2.0 * d],
            t: self.t - 2.0 * d,
            hm: self.hm + 2.0 * d,
            h1: self.h1 + 2.0 * d,
            h2: self.h2 + 2.0 * d,
        }
    }

    /// The wall positions in y, with the bottom of the lower strip of the unmoved structure at 0 when `lift` is 0.
    fn walls_y(self, lift: f64) -> [f64; 6] {
        let (b0, b1) = (lift, lift + self.t);
        let (a0, a1) = (b1 + self.hm, b1 + self.hm + self.t);
        [b0 - self.h2, b0, b1, a0, a1, a1 + self.h1]
    }

    fn walls_x(self) -> [f64; 6] {
        let [narrow, wide] = self.w.map(|w| w / 2.0);
        [-HALF_WIDTH, -wide, -narrow, narrow, wide, HALF_WIDTH]
    }

    fn section(self, lift: f64) -> CrossSection {
        let y = self.walls_y(lift);
        let strip = |w: f64, y0: f64, y1: f64, id: u8| Item {
            shape: Shape::rect(-w / 2.0, y0, w / 2.0, y1),
            paint: Paint::Conductor { id, tag: id },
        };
        CrossSection {
            domain: [-HALF_WIDTH, HALF_WIDTH, y[0], y[5]],
            background: 0,
            materials: vec![Material { er: 1.0, tand: 0.0 }],
            items: vec![strip(self.w[0], y[3], y[4], 1), strip(self.w[1], y[1], y[2], 2)],
            box_grounded: true,
            box_tag: 0,
            mirrored: false,
        }
    }
}

/// Piecewise linear: every `from[i]` goes to `to[i]`.
fn stretch(v: f64, from: &[f64], to: &[f64]) -> f64 {
    let i = (1..from.len() - 1).take_while(|&i| v > from[i]).count();
    to[i] + (v - from[i]) / (from[i + 1] - from[i]) * (to[i + 1] - to[i])
}

fn solved(cs: &CrossSection, tol_pct: f64, dmin: f64) -> (CapMatrices, SectionSolution) {
    let spec = SizeSpec { dmin, dmax: 0.15, growth: 1.3, power: 1.0, far: None };
    let ctl = Ctl::new();
    let (caps, sol, _) = refine_adaptively(cs, tol_pct, 400_000, &ctl, || {
        solve_mesh(cs, transverse_mesh::mesh(cs, &spec, 400_000, &ctl)?, Order::P2, &ctl)
    })
    .unwrap();
    (caps, sol)
}

/// With unequal traces the loss of a mode needs the whole matrix `dL/dn`. Wheeler's rule on the moved mesh against
/// the surface-current integral: for the currents `i = c C0 v` of any voltages, `i' (dL/dn) i = mu0 integral(J^2)`
/// with `J = c eps0 E_n`. Four excitations fix all three entries, the coupling term with both signs.
#[test]
fn the_resistance_matrix_of_unequal_traces_agrees_with_the_integral_of_the_surface_current() {
    let s = Stacked { w: [0.15, 0.3], t: 0.035, hm: 0.12, h1: 0.2, h2: 0.254 };
    let dmin = s.t / 8.0;

    // dL/dn as the apps compute it: at the default accuracy, on one mesh moved with the walls
    let (_, usual) = solved(&s.section(0.0), 0.5, dmin);
    let dn = s.t / 8.0;
    let inductance = |d: f64| {
        let moved = s.receded(d);
        // the lower strip's bottom face moves up by d
        let (from, to) = ((s.walls_x(), s.walls_y(0.0)), (moved.walls_x(), moved.walls_y(d)));
        let mut mesh = usual.mesh.clone();
        for p in &mut mesh.pts {
            *p = [stretch(p[0], &from.0, &to.0), stretch(p[1], &from.1, &to.1)];
        }
        let cs = moved.section(d);
        solve_mesh(&cs, mesh, Order::P2, &Ctl::new()).unwrap().caps.inductance().unwrap()
    };
    let (out, back) = (inductance(dn), inductance(-dn));
    let dl = SymMatrix::from_fn(2, |i, j| (out.get(i, j) - back.get(i, j)) / (2.0 * dn * 1e-3));

    // the reference: a fine mesh, nothing moved
    let cs = s.section(0.0);
    let (caps, fine) = solved(&cs, 0.001, dmin);
    let data = InputData::new(&cs, &fine.mesh);
    let inp = data.input(&fine.mesh);
    let y = s.walls_y(0.0);
    let quarter =
        2.0 * std::f64::consts::PI / (2.0 * std::f64::consts::PI - std::f64::consts::FRAC_PI_2) - 1.0;
    let corners: Vec<([f64; 2], f64)> = [(s.w[0], y[3], y[4]), (s.w[1], y[1], y[2])]
        .into_iter()
        .flat_map(|(w, y0, y1)| [[-w / 2.0, y0], [w / 2.0, y0], [-w / 2.0, y1], [w / 2.0, y1]])
        .map(|c| (c, quarter))
        .collect();
    for v in [[1.0, 0.0], [0.0, 1.0], [1.0, -1.0], [1.0, 1.0]] {
        let potential: Vec<f64> =
            fine.solved.v0[0].iter().zip(&fine.solved.v0[1]).map(|(a, b)| v[0] * a + v[1] * b).collect();
        let grad = corner_gradients(&inp, &fine.solved.edges, &potential).unwrap();
        // the box is metal here: its top and bottom are the planes
        let integral = surface_integral(&fine.mesh, &grad, &corners, 0.5e-3, None);
        let current: Vec<f64> = caps.c0.mul_vec(&v).iter().map(|q| C_LIGHT * q).collect();
        let wheeler = dl.form(&current, &current);
        let reference = MU0 * (C_LIGHT * EPS0).powi(2) * integral;
        println!(
            "v = {v:?}: integral {reference:.4e}, Wheeler {wheeler:.4e} ({:+.2e})",
            wheeler / reference - 1.0
        );
        assert!((wheeler / reference - 1.0).abs() < 5e-3, "v = {v:?}: {wheeler} vs {reference}");
    }
    // the traces really differ, and the matrix is a resistance: positive for every current
    assert!(dl.get(0, 0) > 1.2 * dl.get(1, 1), "{} {}", dl.get(0, 0), dl.get(1, 1));
    assert!(dl.get(0, 0) * dl.get(1, 1) > dl.get(0, 1).powi(2));
}
