//! The solder mask: a dielectric layer of one thickness over the outer copper layer, with a cutout around each
//! signal conductor.
//!
//! Over an air gap the mask is conformal: it covers the top and the flanks of every conductor and the laminate
//! between them, and fills a gap narrower than twice its thickness. Its outer surface is the upper boundary of
//! the laminate layer and of every conductor grown by the thickness (corners mitred). Over a filled gap (a gap
//! material that is not air) it lies flat on the copper top. The mask is painted over the dielectrics and under
//! the copper, so one polygon from the laminate up to its outer surface describes it per stretch between cutouts.

use transverse_geom::{P2, Shape};

use super::CopperLayer;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolderMask {
    /// Thickness [mm].
    pub t: f64,
    /// No mask where |x - x_c| < `cutout` for the centre x_c of any signal conductor [mm].
    pub cutout: f64,
    /// The mask lies flat on the copper top (the gap is filled with a material that is not air).
    pub flat: bool,
}

impl CopperLayer {
    /// The copper pieces of this layer in the domain `x0..x1` (the coplanar ground reaches to its edges), as the
    /// x of `[left bottom, left top, right bottom, right top]` corners.
    pub fn pieces(&self, x0: f64, x1: f64) -> Vec<[f64; 4]> {
        let [ib, it] = self.inset;
        let mut out: Vec<[f64; 4]> =
            self.traces.iter().map(|t| [t.x0 + ib, t.x0 + it, t.x1 - ib, t.x1 - it]).collect();
        if let Some([left, right]) = self.ground {
            out.push([x0, x0, left - ib, left - it]);
            out.push([right + ib, right + it, x1, x1]);
        }
        out
    }
}

impl SolderMask {
    /// The ranges in x within `x0..x1` that carry mask, ascending: all but the cutouts around the trace centres.
    pub fn spans(&self, layer: &CopperLayer, x0: f64, x1: f64) -> Vec<[f64; 2]> {
        let mut cuts: Vec<[f64; 2]> = if self.cutout > 0.0 {
            layer
                .traces
                .iter()
                .map(|t| {
                    let c = 0.5 * (t.x0 + t.x1);
                    [c - self.cutout, c + self.cutout]
                })
                .collect()
        } else {
            Vec::new()
        };
        cuts.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut spans = Vec::new();
        let mut from = x0;
        for [a, b] in cuts {
            if a > from {
                spans.push([from, a.min(x1)]);
            }
            from = from.max(b);
        }
        spans.push([from, x1]);
        let tiny = 1e-9 * (x1 - x0);
        spans.retain(|s| s[1] - s[0] > tiny);
        spans
    }

    /// The mask on `layer`, as regions to paint over the dielectrics and under the copper. `full` is the x range
    /// of the whole structure (where the coplanar ground ends), `view` the part to return (one half of a
    /// symmetric section).
    pub fn shapes(&self, layer: &CopperLayer, full: [f64; 2], view: [f64; 2]) -> Vec<Shape> {
        let (bottom, top) = (layer.y0, layer.y0 + layer.t);
        let spans = self.spans(layer, view[0], view[1]);
        if self.flat || layer.t <= 0.0 {
            let y = if self.flat { top } else { bottom };
            return spans.iter().map(|&[a, b]| Shape::rect(a, y, b, y + self.t)).collect();
        }
        let mut grown = vec![vec![
            [full[0], bottom],
            [full[1], bottom],
            [full[1], bottom + self.t],
            [full[0], bottom + self.t],
        ]];
        grown.extend(layer.pieces(full[0], full[1]).iter().map(|p| self.grown(*p, bottom, layer.t)));
        let tol = 1e-12 * (full[1] - full[0]);
        spans
            .iter()
            .filter_map(|&[a, b]| {
                let mut v = vec![[a, bottom], [b, bottom]];
                v.extend(envelope(&grown, a, b, tol).into_iter().rev());
                simplify(v, tol)
            })
            .map(Shape::Polygon)
            .collect()
    }

    /// A copper piece (corners as in [`CopperLayer::pieces`], thickness `t` from `y0`) grown by the mask
    /// thickness on its top and flanks, with mitred corners; the bottom stays on the laminate.
    fn grown(&self, piece: [f64; 4], y0: f64, t: f64) -> Vec<P2> {
        let m = self.t;
        // a flank from (b, y0) to (top, y0 + t), moved outwards (`side` -1 left, +1 right): where it meets the
        // laminate and the grown top face
        let flank = |b: f64, top: f64, side: f64| {
            let u = top - b;
            let x = b + side * m * u.hypot(t) / t;
            [x, x + (t + m) * u / t]
        };
        let [l0, l1] = flank(piece[0], piece[1], -1.0);
        let [r0, r1] = flank(piece[2], piece[3], 1.0);
        vec![[l0, y0], [r0, y0], [r1, y0 + t + m], [l1, y0 + t + m]]
    }
}

/// The upper side of the convex polygon `p` above `x`, strictly inside its range: height and slope there.
fn upper(p: &[P2], x: f64) -> Option<(f64, f64)> {
    let mut best: Option<(f64, f64)> = None;
    for k in 0..p.len() {
        let (a, b) = (p[k], p[(k + 1) % p.len()]);
        if a[0] == b[0] || x <= a[0].min(b[0]) || x >= a[0].max(b[0]) {
            continue;
        }
        let slope = (b[1] - a[1]) / (b[0] - a[0]);
        let y = a[1] + (x - a[0]) * slope;
        if best.is_none_or(|(v, _)| y > v) {
            best = Some((y, slope));
        }
    }
    best
}

/// x of the proper crossing of two segments, if any.
fn crossing_x(e: (P2, P2), f: (P2, P2)) -> Option<f64> {
    let (r, s) = ([e.1[0] - e.0[0], e.1[1] - e.0[1]], [f.1[0] - f.0[0], f.1[1] - f.0[1]]);
    let den = r[0] * s[1] - r[1] * s[0];
    if den.abs() <= 1e-12 * r[0].hypot(r[1]) * s[0].hypot(s[1]) {
        return None;
    }
    let q = [f.0[0] - e.0[0], f.0[1] - e.0[1]];
    let (u, v) = ((q[0] * s[1] - q[1] * s[0]) / den, (q[0] * r[1] - q[1] * r[0]) / den);
    ((0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v)).then(|| e.0[0] + u * r[0])
}

/// The upper boundary of the union of the convex polygons `polys` over `a..b`, left to right; a vertical step is
/// two points at one x. Some polygon must cover all of `a..b`.
fn envelope(polys: &[Vec<P2>], a: f64, b: f64, tol: f64) -> Vec<P2> {
    let edges: Vec<(P2, P2)> =
        polys.iter().flat_map(|p| (0..p.len()).map(move |k| (p[k], p[(k + 1) % p.len()]))).collect();
    // between these, every polygon's upper side is straight and no two of them cross
    let mut xs = vec![a, b];
    for (i, e) in edges.iter().enumerate() {
        xs.push(e.0[0]);
        xs.extend(edges[i + 1..].iter().filter_map(|f| crossing_x(*e, *f)));
    }
    xs.retain(|x| *x >= a && *x <= b);
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|x, y| *x - *y <= tol);
    let mut out: Vec<P2> = Vec::new();
    for w in xs.windows(2) {
        let (xa, xb) = (w[0], w[1]);
        // the polygon highest in the middle; its upper side is a straight line across the interval
        let mid = 0.5 * (xa + xb);
        let top = polys.iter().filter_map(|p| upper(p, mid)).max_by(|p, q| p.0.total_cmp(&q.0));
        if let Some((y, slope)) = top {
            out.extend([[xa, y + (xa - mid) * slope], [xb, y + (xb - mid) * slope]]);
        }
    }
    out
}

/// Drop repeated points and points on a straight line between their neighbours; `None` if no area is left.
fn simplify(v: Vec<P2>, tol: f64) -> Option<Vec<P2>> {
    let mut out: Vec<P2> = Vec::with_capacity(v.len());
    for p in v {
        if out.last().is_none_or(|q| (q[0] - p[0]).hypot(q[1] - p[1]) > tol) {
            out.push(p);
        }
    }
    while out.len() > 1 && (out[0][0] - out[out.len() - 1][0]).hypot(out[0][1] - out[out.len() - 1][1]) <= tol
    {
        out.pop();
    }
    let mut k = 0;
    while out.len() >= 3 && k < out.len() {
        let n = out.len();
        let (a, p, b) = (out[(k + n - 1) % n], out[k], out[(k + 1) % n]);
        let cross = (p[0] - a[0]) * (b[1] - a[1]) - (p[1] - a[1]) * (b[0] - a[0]);
        if cross.abs() <= tol * (b[0] - a[0]).hypot(b[1] - a[1]) {
            out.remove(k);
            k = k.saturating_sub(1);
        } else {
            k += 1;
        }
    }
    (out.len() >= 3).then_some(out)
}

#[cfg(test)]
mod tests {
    use crate::planar::{GapMode, MAT_MASK, PlanarParams, Signals};
    use transverse_geom::{Paint, Shape};

    fn outer(mask_open: f64) -> PlanarParams {
        PlanarParams {
            upper: false,
            plane1: false,
            fence1: false,
            mask: true,
            mask_t: 0.02,
            mask_open,
            ..PlanarParams::default()
        }
    }

    fn mask_shapes(p: &PlanarParams, half: bool) -> Vec<Shape> {
        let cs = if half { p.half_cross_section(1.0) } else { p.cross_section(1.0) };
        cs.validate().unwrap();
        cs.items.into_iter().filter(|it| it.paint == Paint::Dielectric(MAT_MASK)).map(|it| it.shape).collect()
    }

    fn area(shapes: &[Shape]) -> f64 {
        shapes.iter().map(Shape::area).sum()
    }

    #[test]
    fn a_conformal_mask_covers_laminate_trace_and_ground_once() {
        let p = outer(0.0);
        let shapes = mask_shapes(&p, false);
        assert_eq!(shapes.len(), 1, "one polygon without a cutout");
        let g = p.geometry(1.0);
        let (m, t, s) = (p.mask_t, p.t, p.s);
        // polygon from the laminate up to the outer surface, copper included: the whole width at m, plus
        // the copper and its grown flanks up to t + m; the gaps (2 s wide, s > 2 m) keep a dip
        let copper_and_flanks = 2.0 * g.xd - 2.0 * s + 4.0 * m;
        let want = 2.0 * g.xd * m + copper_and_flanks * t;
        assert!((area(&shapes) - want).abs() < 1e-9 * want, "{} vs {want}", area(&shapes));
        // the top of the mask over the trace
        let Shape::Polygon(v) = &shapes[0] else { panic!() };
        assert!(v.iter().any(|q| (q[1] - (t + m)).abs() < 1e-12 && q[0].abs() < p.w / 2.0 + m + 1e-12));
    }

    #[test]
    fn a_narrow_gap_is_filled_and_cutouts_are_symmetric() {
        let p = PlanarParams { s: 0.03, ..outer(0.0) };
        let Shape::Polygon(v) = &mask_shapes(&p, false)[0] else { panic!() };
        // the outer surface stays at t + m across the whole copper region: no dip over the gap
        assert!(!v.iter().any(|q| q[1] > 0.0 && q[1] < p.t + p.mask_t - 1e-9 && q[0].abs() < 0.5));
        // a cutout wider than the trace and the gap leaves two pieces, mirror images of each other
        let open = outer(p.w / 2.0 + p.s + 0.05);
        let shapes = mask_shapes(&open, false);
        assert_eq!(shapes.len(), 2);
        let b: Vec<[f64; 4]> = shapes.iter().map(Shape::bounds).collect();
        assert!((b[0][1] + b[1][0]).abs() < 1e-12 && (b[0][1] - -(open.mask_open)).abs() < 1e-12);
        assert!((area(&shapes[..1]) - area(&shapes[1..])).abs() < 1e-12);
        // the half section holds one of them
        let half = mask_shapes(&open, true);
        assert_eq!(half.len(), 1);
        assert!((area(&half) - area(&shapes[1..])).abs() < 1e-12);
        // a cutout beyond the domain leaves no mask
        assert!(mask_shapes(&outer(100.0), false).is_empty());
    }

    #[test]
    fn the_cutouts_of_a_pair_sit_on_both_trace_centres_and_merge() {
        let pair = PlanarParams { signals: Signals::Pair, ..outer(0.05) };
        let shapes = mask_shapes(&pair, false);
        // two cutouts: left, middle and right pieces
        assert_eq!(shapes.len(), 3);
        let c = (pair.d + pair.w) / 2.0;
        let b: Vec<[f64; 4]> = shapes.iter().map(Shape::bounds).collect();
        assert!((b[1][0] - (-c + 0.05)).abs() < 1e-12 && (b[1][1] - (c - 0.05)).abs() < 1e-12);
        // cutouts wider than half the centre distance merge into one
        assert_eq!(mask_shapes(&PlanarParams { mask_open: c + 0.01, ..pair }, false).len(), 2);
    }

    #[test]
    fn over_a_filled_gap_the_mask_lies_flat_on_the_copper() {
        let p = PlanarParams { gap_mode: GapMode::Lower, ..outer(0.0) };
        let shapes = mask_shapes(&p, false);
        let g = p.geometry(1.0);
        assert_eq!(shapes, [Shape::rect(-g.xd, p.t, g.xd, p.t + p.mask_t)]);
    }

    #[test]
    fn etched_flanks_are_followed_at_the_mask_thickness() {
        use crate::planar::{EtchMode, WideSide};
        for etch_wide in [WideSide::Bottom, WideSide::Top] {
            let p = PlanarParams {
                etch: EtchMode::Factor,
                etch_factor: 1.0,
                coplanar: false,
                etch_wide,
                ..outer(0.0)
            };
            let Shape::Polygon(v) = &mask_shapes(&p, false)[0] else { panic!() };
            // the outer surface over the trace: flat at t + m, as wide as the top face grown by the mitre
            let top: Vec<f64> =
                v.iter().filter(|q| (q[1] - (p.t + p.mask_t)).abs() < 1e-12).map(|q| q[0]).collect();
            assert_eq!(top.len(), 2, "{etch_wide:?}: {v:?}");
            // the mitre of a 45 degree flank beyond the top corner: m (sqrt 2 - 1) at the obtuse corner of a
            // trace wide at the bottom, m (sqrt 2 + 1) at the acute one of an overhang
            let want = match etch_wide {
                WideSide::Bottom => p.w / 2.0 - p.t + p.mask_t * (2.0f64.sqrt() - 1.0),
                WideSide::Top => p.w / 2.0 + p.mask_t * (2.0f64.sqrt() + 1.0),
            };
            assert!(top.iter().all(|x| (x.abs() - want).abs() < 1e-12), "{etch_wide:?}: {top:?} vs {want}");
        }
    }
}
