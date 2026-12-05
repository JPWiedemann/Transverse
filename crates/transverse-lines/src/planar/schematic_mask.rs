//! The solder mask and the surface finish in the cross-section sketch.

use super::{GapMode, SchematicFlags};
use crate::model::{Anchor, SchemColor, SchemItem};

/// Thickness of the solder mask in the sketch.
const MASK_T: f64 = 8.0;

/// Thickness of the surface finish in the sketch.
const FINISH_T: f64 = 3.0;

/// The ranges in x the mask covers, the trace centres and the half width of the cutout around them: half of the
/// trace and a little of the gap on each side.
fn mask_spans(
    f: &SchematicFlags,
    [x0, x1]: [f64; 2],
    [cx, hw, hd, s]: [f64; 4],
) -> (Vec<[f64; 2]>, Vec<f64>, f64) {
    let centres = if f.pair { vec![cx - (hw + hd) / 2.0, cx + (hw + hd) / 2.0] } else { vec![cx] };
    let open = (hw - hd) / 2.0 + 0.3 * s;
    let mut spans = Vec::new();
    let mut from = x0;
    for c in centres.iter().filter(|_| f.mask_cutout) {
        if c - open > from {
            spans.push([from, c - open]);
        }
        from = from.max(c + open);
    }
    spans.push([from, x1]);
    (spans, centres, open)
}

/// The surface finish on the exposed copper (`x` the ends of the layer, `y` its top and bottom, `trace` as for
/// [`solder_mask`], `lean` how far etched flanks lean at the top and bottom face): a thin band on the tops, and on
/// the flanks where the gap is open, but not under the mask unless it was plated first. Drawn after the copper
/// (and so over the lower edge of the mask, which lies on it).
pub(super) fn surface_finish(
    it: &mut Vec<SchemItem>,
    f: &SchematicFlags,
    x: [f64; 2],
    y: [f64; 2],
    trace: [f64; 4],
    [lean_top, lean_bottom]: [f64; 2],
) {
    let ([x0, x1], [yc, y2], [cx, hw, hd, s]) = (x, y, trace);
    let covered = if f.mask && !f.finish_under_mask { mask_spans(f, x, trace).0 } else { Vec::new() };
    let free = |xm: f64| !covered.iter().any(|[a, b]| xm > *a && xm < *b);
    // the copper pieces and which of their sides are flanks
    let mut pieces = if f.pair {
        vec![(cx - hw, cx - hd, [true, true]), (cx + hd, cx + hw, [true, true])]
    } else {
        vec![(cx - hw, cx + hw, [true, true])]
    };
    if f.coplanar {
        pieces.extend([(x0, cx - hw - s, [false, true]), (cx + hw + s, x1, [true, false])]);
    }
    let fin = SchemColor::Finish;
    for (a, b, flank) in pieces {
        let shift = |on: bool, d: f64| if on && f.etched.is_some() { d } else { 0.0 };
        let (ta, tb) = (a + shift(flank[0], lean_top), b - shift(flank[1], lean_top));
        // the top, cut where the mask covers it
        let mut cuts: Vec<f64> = covered.iter().flatten().copied().filter(|c| *c > ta && *c < tb).collect();
        cuts.insert(0, ta);
        cuts.push(tb);
        for w in cuts.windows(2) {
            if free(0.5 * (w[0] + w[1])) {
                it.push(SchemItem::Rect {
                    x0: w[0],
                    y0: yc - FINISH_T,
                    x1: w[1],
                    y1: yc,
                    fill: fin,
                    outline: None,
                });
            }
        }
        if f.gap_mode != GapMode::Upper {
            continue;
        }
        // the flanks, outwards of the copper
        let ba = a + shift(flank[0], lean_bottom);
        let bb = b - shift(flank[1], lean_bottom);
        for (on, top, bottom, out) in [(flank[0], ta, ba, -FINISH_T), (flank[1], tb, bb, FINISH_T)] {
            if on && free(0.5 * (top + bottom) + out / 2.0) {
                let points =
                    vec![[top, yc - FINISH_T], [top + out, yc - FINISH_T], [bottom + out, y2], [bottom, y2]];
                it.push(SchemItem::Polygon { points, fill: fin });
            }
        }
    }
}

/// The solder mask over the copper layer (`x` its ends, `y` its top and bottom; the traces at `cx`, outer and
/// inner half widths `hw`, `hd`, the gap `s`): conformal over an air gap, flat on a filled one, with its
/// thickness and cutout dimensioned. Drawn before the copper, which covers it.
pub(super) fn solder_mask(
    it: &mut Vec<SchemItem>,
    f: &SchematicFlags,
    x: [f64; 2],
    y: [f64; 2],
    trace: [f64; 4],
) {
    use SchemColor::*;
    let ([x0, x1], [yc, y2], [cx, hw, hd, s]) = (x, y, trace);
    // conformal: a band on the laminate and each copper piece grown by the thickness; flat: one band
    let mut pieces: Vec<[f64; 4]> = Vec::new();
    if f.gap_mode == GapMode::Upper {
        pieces.push([x0, y2 - MASK_T, x1, y2]);
        let mut copper =
            if f.pair { vec![[cx - hw, cx - hd], [cx + hd, cx + hw]] } else { vec![[cx - hw, cx + hw]] };
        if f.coplanar {
            copper.extend([[x0, cx - hw - s], [cx + hw + s, x1]]);
        }
        pieces.extend(
            copper.iter().map(|[a, b]| [(a - MASK_T).max(x0), yc - MASK_T, (b + MASK_T).min(x1), y2]),
        );
    } else {
        pieces.push([x0, yc - MASK_T, x1, yc]);
    }
    let (spans, centres, open) = mask_spans(f, x, trace);
    for [a, b] in &spans {
        for p in &pieces {
            let (l, r) = (p[0].max(*a), p[2].min(*b));
            if r > l {
                it.push(SchemItem::Rect {
                    x0: l,
                    y0: p[1],
                    x1: r,
                    y1: p[3],
                    fill: SolderMask,
                    outline: None,
                });
            }
        }
    }
    // dimensions: the thickness on the coplanar ground or the laminate at the left, the cutout above the trace
    let xt = x0 + 22.0;
    let top = if f.coplanar || f.gap_mode != GapMode::Upper { yc } else { y2 };
    let line = |it: &mut Vec<SchemItem>, a: f64, b: f64, c: f64, d: f64, color, dashed, arrows| {
        it.push(SchemItem::Line { x0: a, y0: b, x1: c, y1: d, color, dashed, arrows });
    };
    let text = |it: &mut Vec<SchemItem>, x: f64, y: f64, t: &str, anchor| {
        it.push(SchemItem::Text { x, y, text: t.to_string(), anchor, bold: false, color: Text });
    };
    line(it, xt, top - MASK_T - 14.0, xt, top - MASK_T, Text, false, false);
    line(it, xt - 6.0, top - MASK_T, xt + 6.0, top - MASK_T, Muted, false, false);
    text(it, xt + 4.0, top - MASK_T - 20.0, "solder mask t", Anchor::Left);
    if f.mask_cutout {
        let (c, ym) = (centres[centres.len() - 1], yc - 44.0);
        line(it, c, ym, c + open, ym, Text, false, true);
        line(it, c, ym - 6.0, c, yc - MASK_T, Muted, true, false);
        line(it, c + open, ym - 6.0, c + open, yc - MASK_T, Muted, true, false);
        text(it, c + open / 2.0, ym - 9.0, "cutout", Anchor::Center);
    }
}
