//! The conductor loss face by face, from the surface current, for the faces with a surface finish.
//!
//! Wheeler's rule (moving all walls, [`super::fem_loss`]) gives the loss of the whole metal with one surface
//! resistance. The same quantity is the surface current squared, integrated over the metal surfaces:
//! `i' (dL/dn) i = mu0 integral(J^2 ds)` with `J = c eps0 E_n` in the air solution, so that
//! `dL/dn = L M L / mu0` with `M_ij = integral(E_i . E_j ds)` over the faces, `E_i` the field of signal `i` at 1 V
//! and `L` the inductance matrix. Taken over only some faces, it is their part of the loss: the finished faces then
//! get their own surface resistance, `R' = Rs_cu / mu0 (dL/dn - dL/dn_fin) + Rs_fin / mu0 dL/dn_fin`.
//!
//! At a corner of the copper with the angle `b` inside the metal, `E^2` grows like `r^(2 pi / (2 pi - b) - 2)`:
//! integrable, but a mesh converges to that integral slowly. Within `r0` of a corner the discrete field is replaced
//! by the integral of that power law, fitted on the ring `r0..2 r0`. The integral over the finished faces is then
//! scaled with the ratio of Wheeler's `dL/dn` to the integral over all faces, both on the same mesh: a finish on
//! every face is exactly a metal of its surface resistance, and copper on copper changes nothing.

use std::collections::HashMap;

use transverse_core::fem::{FemInput, corner_gradients};
use transverse_core::matrix::SymMatrix;
use transverse_core::surface::{LayerStack, Metal, Permeability};
use transverse_core::{MU0, TvResult};
use transverse_mesh::Mesh;

use super::stackup::CopperLayer;
use super::{C_BND, C_COP, C_SIG, FemSolution, GapMode, PlanarParams, WideSide};
use crate::materials::finish;

/// A corner of the copper: its position [mm] and the exponent `2 pi / (2 pi - b) - 1` of the integral of `E^2`
/// within a distance `r` of it (`r^exponent`).
pub type Corner = ([f64; 2], f64);

/// `integral(E_i . E_j ds)` [V^2/m] over the conductor edges of the mesh that `include` accepts (given the edge's
/// end points, the triangle it belongs to and its tag), from the corner gradients of each excitation (`grads[i]`,
/// see [`corner_gradients`]). Within `r0` [mm] of the `corners` the integral of the power law there is used.
pub fn surface_integral(
    m: &Mesh,
    grads: &[Vec<[[f64; 2]; 3]>],
    corners: &[Corner],
    r0: f64,
    include: impl Fn([f64; 2], [f64; 2], usize, u8) -> bool,
) -> SymMatrix {
    let n = grads.len();
    let tags: HashMap<(u32, u32), u8> =
        m.edges.iter().map(|e| ((e.a.min(e.b), e.a.max(e.b)), e.tag)).collect();
    // the nearest corner: its distance and exponent; none, far away
    let to_corner = |q: [f64; 2]| {
        corners
            .iter()
            .map(|(c, e)| ((q[0] - c[0]).hypot(q[1] - c[1]), *e))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((f64::INFINITY, 1.0))
    };
    let mut out = SymMatrix::zeros(n);
    for (k, t) in m.tris.iter().enumerate() {
        for i in 0..3 {
            let (a, b) = ((i + 1) % 3, (i + 2) % 3);
            let Some(&tag) = tags.get(&(t[a].min(t[b]), t[a].max(t[b]))) else { continue };
            let (pa, pb) = (m.pts[t[a] as usize], m.pts[t[b] as usize]);
            if !include(pa, pb, k, tag) {
                continue;
            }
            let length = (pa[0] - pb[0]).hypot(pa[1] - pb[1]);
            let ((ra, ea), (rb, eb)) = (to_corner(pa), to_corner(pb));
            let exponent = if ra < rb { ea } else { eb };
            for (r, s) in out.upper() {
                // E_r . E_s over the part u0..u1 of the edge, in V^2/m: both fields are linear along it, so
                // Simpson is exact
                let part = |u0: f64, u1: f64| {
                    let dot = |u: f64| {
                        let at =
                            |g: &[[[f64; 2]; 3]]| [0, 1].map(|c| g[k][a][c] + u * (g[k][b][c] - g[k][a][c]));
                        let (x, y) = (at(&grads[r]), at(&grads[s]));
                        x[0] * y[0] + x[1] * y[1]
                    };
                    // V/mm and mm: a factor of 1000 to V/m and m
                    (u1 - u0) * length / 6.0 * (dot(u0) + 4.0 * dot(0.5 * (u0 + u1)) + dot(u1)) * 1000.0
                };
                // the part of the edge farther than `r` from every corner (linear along an edge at a corner)
                let beyond = |r: f64| match (ra >= r, rb >= r) {
                    (true, true) => part(0.0, 1.0),
                    (false, false) => 0.0,
                    (false, true) => part((r - ra) / (rb - ra), 1.0),
                    (true, false) => part(0.0, (r - ra) / (rb - ra)),
                };
                let disc = (beyond(r0) - beyond(2.0 * r0)) / (2f64.powf(exponent) - 1.0);
                out.set(r, s, out.get(r, s) + beyond(r0) + disc);
            }
        }
    }
    out
}

/// Which faces an integral takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faces {
    /// Every metal face (not the grounded box of an open structure).
    All,
    /// The faces with the surface finish.
    Finished,
}

impl PlanarParams {
    /// The metal of the conductors: the typed conductivity, and the permeability of the picked metal (1 for a
    /// typed one).
    pub fn conductor_metal(&self) -> Metal {
        let mu = match self.materials.conductor.material() {
            Ok(Some(m)) => m.properties.metal().map_or(Permeability::ONE, |m| m.mu),
            _ => Permeability::ONE,
        };
        Metal::new(self.sigma, mu)
    }

    /// The layers of the surface finish on the exposed copper; `None` where there is none or it is electrically
    /// bare copper.
    pub fn finish_stack(&self) -> TvResult<Option<LayerStack>> {
        let e = self.effective();
        match finish(&e.finish) {
            Some(f) if !f.is_bare() => f.stack().map(Some),
            _ => Ok(None),
        }
    }

    /// The corners of the copper for [`surface_integral`]; none for copper without thickness.
    fn copper_corners(&self) -> Vec<Corner> {
        let e = self.effective();
        if e.t.is_nan() || e.t <= 0.0 {
            return Vec::new();
        }
        use std::f64::consts::{FRAC_PI_2, PI};
        let flank = PI * e.flank_angle_deg() / 180.0;
        let wide = if e.etch_wide == WideSide::Bottom { 0.0 } else { 1.0 };
        let stack = e.stackup();
        let y0 = stack.layers.first().map_or(0.0, |l| l.y0);
        [0.0, 1.0]
            .into_iter()
            .flat_map(|f| {
                // the angle inside the copper: the flank angle at the wide face, its supplement at the narrow one
                let inside = if e.undercut() == 0.0 {
                    FRAC_PI_2
                } else if f == wide {
                    flank
                } else {
                    PI - flank
                };
                let exponent = 2.0 * PI / (2.0 * PI - inside) - 1.0;
                stack.copper_edges_x_at(f).into_iter().map(move |x| ([x, y0 + f * e.t], exponent))
            })
            .collect()
    }
}

/// Whether the edge `pa`-`pb` of the triangle with the centroid `c` lies on a face with the finish: the top or a
/// flank of the copper layer, not under the mask (`covered`), a flank only where the gap is open.
fn on_finished_face(
    layer: &CopperLayer,
    open_gap: bool,
    covered: &[[f64; 2]],
    (pa, pb, c): ([f64; 2], [f64; 2], [f64; 2]),
) -> bool {
    let eps = 1e-6 * (layer.t + (pa[0] - pb[0]).hypot(pa[1] - pb[1]));
    let top = layer.y0 + layer.t;
    let within = |y: f64| y >= layer.y0 - eps && y <= top + eps;
    if !(within(pa[1]) && within(pb[1])) {
        return false;
    }
    let xm = 0.5 * (pa[0] + pb[0]);
    if covered.iter().any(|[a, b]| xm > *a && xm < *b) {
        return false;
    }
    let horizontal = (pa[1] - pb[1]).abs() <= eps;
    if horizontal {
        // the top face, seen from above (copper without thickness has a top and a bottom side)
        (pa[1] - top).abs() <= eps && c[1] > pa[1]
    } else {
        open_gap
    }
}

/// `dL/dn` [H/m per m] of the faces `faces` from the surface current of the air solution of `sol`, with the
/// corners handled analytically within `r0` [mm]. The grounded box of an open structure is no conductor.
pub fn surface_dl_dn(p: &PlanarParams, sol: &FemSolution, faces: Faces, r0: f64) -> TvResult<SymMatrix> {
    let e = p.effective();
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
    let grads =
        sol.signal_v0.iter().map(|v| corner_gradients(&inp, &sol.edges, v)).collect::<TvResult<Vec<_>>>()?;
    let stack = e.stackup();
    let layer = stack.layers.first();
    let (x0, x1) =
        m.pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(q[0]), b.max(q[0])));
    // the finish lies in the cutouts only, unless it was plated before the mask
    let covered = match (&stack.mask, layer) {
        (Some(mask), Some(layer)) if !e.finish_under_mask => mask.spans(layer, x0, x1),
        _ => Vec::new(),
    };
    let open_gap = e.gap_mode == GapMode::Upper;
    let centroid = |k: usize| {
        let t = m.tris[k].map(|i| m.pts[i as usize]);
        [(t[0][0] + t[1][0] + t[2][0]) / 3.0, (t[0][1] + t[1][1] + t[2][1]) / 3.0]
    };
    let integral = surface_integral(m, &grads, &e.copper_corners(), r0, |pa, pb, k, tag| match faces {
        Faces::All => tag != C_BND,
        Faces::Finished => {
            (tag == C_SIG || tag == C_COP)
                && layer.is_some_and(|l| on_finished_face(l, open_gap, &covered, (pa, pb, centroid(k))))
        }
    });
    let l = sol.caps.inductance()?;
    let n = l.n();
    let lm = SymMatrix::from_fn(n, |i, j| (0..n).map(|k| l.get(i, k) * integral.get(k, j)).sum());
    // `lm` is L M, and L M L is symmetric: built from the upper triangle
    Ok(SymMatrix::from_fn(n, |i, j| (0..n).map(|k| lm.get(i, k) * l.get(k, j)).sum::<f64>() / MU0))
}

/// The radius around the corners within which the power law stands for the discrete field [mm]: small against
/// the copper, about the element size there.
pub fn corner_radius(p: &PlanarParams) -> f64 {
    let e = p.effective();
    let t = if e.t > 0.0 { e.t } else { e.w };
    t.min(e.narrow_width()) / 16.0
}

/// `dL/dn` of the finished faces, scaled so that the integral over all faces matches `wheeler`, the `dL/dn` of
/// Wheeler's rule.
pub fn finished_dl_dn(p: &PlanarParams, sol: &FemSolution, wheeler: &SymMatrix) -> TvResult<SymMatrix> {
    let r0 = corner_radius(p);
    let all = surface_dl_dn(p, sol, Faces::All, r0)?;
    let fin = surface_dl_dn(p, sol, Faces::Finished, r0)?;
    let trace = |m: &SymMatrix| (0..m.n()).map(|i| m.get(i, i)).sum::<f64>();
    let k = trace(wheeler) / trace(&all);
    Ok(SymMatrix::from_fn(fin.n(), |i, j| k * fin.get(i, j)))
}
