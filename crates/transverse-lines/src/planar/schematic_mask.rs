//! The solder mask in the cross-section sketch.

use super::{GapMode, SchematicFlags};
use crate::model::{Anchor, SchemColor, SchemItem};

/// Thickness of the solder mask in the sketch.
const MASK_T: f64 = 8.0;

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
    // the cutouts around the trace centres: half of the trace and a little of the gap on each side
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
