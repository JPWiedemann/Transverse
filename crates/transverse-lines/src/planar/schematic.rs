//! Sketch of the CPWG cross-section (not to scale), ported from the Python tool's canvas drawing.

use super::schematic_mask::{solder_mask, surface_finish};
use super::{GapMode, PlanarParams, WideSide};
use crate::model::{Anchor, SchemColor, SchemItem, Schematic};

/// What the sketch shows (all other parameters do not change the picture).
#[derive(Clone, Copy, Debug)]
pub struct SchematicFlags {
    /// Two traces (differential pair).
    pub pair: bool,
    pub coplanar: bool,
    pub upper: bool,
    /// The upper dielectric has the material of the lower one.
    pub upper_same: bool,
    pub side_walls: bool,
    pub plane1: bool,
    pub plane2: bool,
    pub fence1: bool,
    pub fence2: bool,
    pub gap_mode: GapMode,
    /// Etched flanks, with the face that is the wide one.
    pub etched: Option<WideSide>,
    /// Solder mask (only without an upper half), and whether it has a cutout around the signals.
    pub mask: bool,
    pub mask_cutout: bool,
    /// A surface finish on the exposed copper, and whether it lies under the mask too.
    pub finish: bool,
    pub finish_under_mask: bool,
}

impl SchematicFlags {
    /// The flags of the structure that `p` describes (switches resolved).
    pub fn of(p: &PlanarParams) -> Self {
        let e = p.effective();
        Self {
            pair: e.pair(),
            coplanar: e.coplanar,
            upper: e.upper,
            upper_same: e.upper_same,
            side_walls: e.side_walls,
            plane1: e.plane1,
            plane2: e.plane2,
            fence1: e.fence1,
            fence2: e.fence2,
            gap_mode: e.gap_mode,
            etched: (e.undercut() > 0.0).then_some(e.etch_wide),
            mask: e.mask,
            mask_cutout: e.mask && e.mask_open > 0.0,
            finish: e.finish_stack().is_ok_and(|s| s.is_some()),
            finish_under_mask: e.finish_under_mask,
        }
    }
}

pub fn schematic(f: &SchematicFlags) -> Schematic {
    use SchemColor::*;
    let (x0, x1) = (40.0, 610.0);
    let (xf0, xf1) = (95.0, 555.0); // fences / coplanar outer ends
    let (yt, y1, yc, y2, yb) = (62.0, 72.0, 162.0, 176.0, 266.0);
    let (cx, hw, s) = (325.0, 70.0, 45.0);
    // the traces of a pair: from the inner edge at `cx -+ hd` to the outer one at `cx -+ hw`
    let (hw, hd) = if f.pair { (96.0, 20.0) } else { (hw, 0.0) };
    // the same material is drawn in the same colour
    let upper_col = if f.upper_same { LowerDielectric } else { UpperDielectric };
    let gap_col = match f.gap_mode {
        GapMode::Upper => upper_col,
        GapMode::Lower => LowerDielectric,
        GapMode::Custom => CustomGap,
    };
    let mut it: Vec<SchemItem> = Vec::new();
    let rect = |it: &mut Vec<SchemItem>, a: f64, b: f64, c: f64, d: f64, fill, outline| {
        it.push(SchemItem::Rect { x0: a, y0: b, x1: c, y1: d, fill, outline });
    };
    let line = |it: &mut Vec<SchemItem>, a: f64, b: f64, c: f64, d: f64, color, dashed, arrows| {
        it.push(SchemItem::Line { x0: a, y0: b, x1: c, y1: d, color, dashed, arrows });
    };
    let text = |it: &mut Vec<SchemItem>, x: f64, y: f64, t: &str, anchor, bold, color| {
        it.push(SchemItem::Text { x, y, text: t.to_string(), anchor, bold, color });
    };

    text(&mut it, 330.0, 16.0, "Cross-section (not to scale)", Anchor::Center, true, Text);
    if f.upper {
        rect(&mut it, x0, y1, x1, yc, upper_col, None);
    }
    rect(&mut it, x0, y2, x1, yb, LowerDielectric, None);
    // copper layer: what is not copper is filled with the gap material (air for the upper one without an upper half)
    if f.upper || f.gap_mode != GapMode::Upper {
        rect(&mut it, x0, yc, x1, y2, gap_col, None);
    }
    if !f.upper {
        text(&mut it, 330.0, y1 + 20.0, "air", Anchor::Center, false, Muted);
    } else if f.plane1 {
        rect(&mut it, x0, yt, x1, y1, Conductor, None);
        text(&mut it, x1, yt - 8.0, "Ground plane 1", Anchor::Right, false, Muted);
    } else {
        line(&mut it, x0, y1, x1, y1, Muted, true, false);
        text(&mut it, 330.0, y1 - 22.0, "no ground plane 1  (air)", Anchor::Center, false, Muted);
    }
    if f.plane2 {
        rect(&mut it, x0, yb, x1, yb + 10.0, Conductor, None);
        text(&mut it, x1, yb + 22.0, "Ground plane 2", Anchor::Right, false, Muted);
    } else {
        line(&mut it, x0, yb, x1, yb, Muted, true, false);
        text(&mut it, 330.0, yb + 22.0, "no ground plane 2  (air)", Anchor::Center, false, Muted);
    }
    // how far the flanks lean in the sketch (exaggerated), at the top and at the bottom face
    let lean = 10.0;
    let (lean_top, lean_bottom) = match f.etched {
        Some(WideSide::Bottom) => (lean, 0.0),
        Some(WideSide::Top) => (0.0, lean),
        None => (0.0, 0.0),
    };
    // a piece of copper from `a` to `b` at the wide face; `flank` tells which of its sides are etched
    let copper = |it: &mut Vec<SchemItem>, a: f64, b: f64, flank: [bool; 2], fill| {
        if f.etched.is_none() {
            return rect(it, a, yc, b, y2, fill, None);
        }
        let at = |on: bool, i: f64| if on { i } else { 0.0 };
        let points = vec![
            [a + at(flank[0], lean_top), yc],
            [b - at(flank[1], lean_top), yc],
            [b - at(flank[1], lean_bottom), y2],
            [a + at(flank[0], lean_bottom), y2],
        ];
        it.push(SchemItem::Polygon { points, fill });
    };
    if f.mask {
        solder_mask(&mut it, f, [x0, x1], [yc, y2], [cx, hw, hd, s]);
    }
    if f.coplanar {
        copper(&mut it, x0, cx - hw - s, [false, true], Conductor);
        copper(&mut it, cx + hw + s, x1, [true, false], Conductor);
    }
    if f.pair {
        copper(&mut it, cx - hw, cx - hd, [true, true], Signal);
        copper(&mut it, cx + hd, cx + hw, [true, true], Signal);
    } else {
        copper(&mut it, cx - hw, cx + hw, [true, true], Signal);
    }
    if f.finish {
        surface_finish(&mut it, f, [x0, x1], [yc, y2], [cx, hw, hd, s], [lean_top, lean_bottom]);
    }
    for xv in [xf0, xf1] {
        if f.fence1 {
            rect(&mut it, xv - 4.0, y1, xv + 4.0, yc, Conductor, Some(ConductorEdge));
        }
        if f.fence2 {
            rect(&mut it, xv - 4.0, y2, xv + 4.0, yb, Conductor, Some(ConductorEdge));
        }
        if f.side_walls {
            rect(&mut it, xv - 4.0, y1, xv + 4.0, yb, Conductor, Some(ConductorEdge));
        }
    }
    if f.side_walls {
        text(&mut it, xf1 - 8.0, y1 + 14.0, "Via fences", Anchor::Right, false, Muted);
    }
    if f.fence1 {
        text(&mut it, xf1 - 8.0, y1 + 14.0, "Via fence 1", Anchor::Right, false, Muted);
    }
    if f.fence2 {
        text(&mut it, xf1 - 8.0, yb - 14.0, "Via fence 2", Anchor::Right, false, Muted);
    }
    if f.upper {
        let label = if f.upper_same {
            "Upper dielectric:  h1, er2, tan d2 (as lower)"
        } else {
            "Upper dielectric:  h1, er1, tan d1"
        };
        text(&mut it, x0 + 70.0, y1 + 20.0, label, Anchor::Left, false, Text);
    }
    text(&mut it, x0 + 70.0, yb - 20.0, "Lower dielectric:  h2, er2, tan d2", Anchor::Left, false, Text);
    let label = if f.pair { "Signals (+ and -)" } else { "Signal" };
    text(&mut it, cx, y2 + 16.0, label, Anchor::Center, true, Text);
    if f.coplanar {
        text(&mut it, (xf0 + cx - hw - s) / 2.0, y2 + 14.0, "Coplanar ground", Anchor::Center, false, Text);
    }

    // dimensions
    let ya = yc - 14.0;
    // w, s and g refer to the wide face
    let y_wide = if f.etched == Some(WideSide::Bottom) { y2 } else { yc };
    // the edges next to the trace: the gap edges of a coplanar ground, or the trace edges alone
    let mut spans = if f.pair {
        vec![(cx - hw, cx - hd, "w"), (cx - hd, cx + hd, "d"), (cx + hd, cx + hw, "w")]
    } else {
        vec![(cx - hw, cx + hw, "w")]
    };
    if f.coplanar {
        spans.extend([(cx - hw - s, cx - hw, "s"), (cx + hw, cx + hw + s, "s")]);
    }
    for (xa, xb, lab) in spans {
        line(&mut it, xa, ya, xb, ya, Text, false, true);
        text(&mut it, (xa + xb) / 2.0, ya - 9.0, lab, Anchor::Center, false, Text);
        for xv in [xa, xb] {
            line(&mut it, xv, ya - 6.0, xv, y_wide, Muted, true, false);
        }
    }
    if f.fence1 || f.fence2 || f.side_walls {
        let inner = if f.coplanar { cx + hw + s } else { cx + hw };
        let yg = y2 + 34.0;
        let from = if f.etched == Some(WideSide::Top) { yc } else { y2 };
        line(&mut it, inner, from, inner, yg + 4.0, Muted, true, false);
        line(&mut it, xf1, y2, xf1, yg + 4.0, Muted, true, false);
        line(&mut it, inner, yg, xf1, yg, Text, false, true);
        text(&mut it, (inner + xf1) / 2.0, yg - 9.0, "g", Anchor::Center, false, Text);
    }
    let xd = x1 + 28.0;
    // reference levels of the heights: h1 and h2 count from the copper surfaces to the planes
    let mut level = |from: f64, y: f64| line(&mut it, from, y, xd + 6.0, y, Muted, true, false);
    level(cx + hw, yc);
    level(cx + hw, y2);
    level(x1, yb);
    if f.upper {
        level(x1, y1);
    }
    if f.upper {
        line(&mut it, xd, y1, xd, yc, Text, false, true);
        text(&mut it, xd + 14.0, (y1 + yc) / 2.0, "h1", Anchor::Center, false, Text);
    }
    line(&mut it, xd, y2, xd, yb, Text, false, true);
    text(&mut it, xd + 14.0, (y2 + yb) / 2.0, "h2", Anchor::Center, false, Text);
    line(&mut it, x1 + 10.0, yc, x1 + 10.0, y2, Text, false, false);
    text(&mut it, x1 + 14.0, (yc + y2) / 2.0, "t", Anchor::Left, false, Text);
    line(&mut it, x0 - 6.0, y2, x0, y2, Muted, false, false);
    text(&mut it, x0 - 8.0, y2, "y=0", Anchor::Right, false, Muted);

    // legend: only what the drawing uses
    let ly = 316.0;
    let used = |col: SchemColor| {
        it.iter().any(|i| match i {
            SchemItem::Rect { fill, .. } | SchemItem::Polygon { fill, .. } => *fill == col,
            _ => false,
        })
    };
    let entries: Vec<(SchemColor, &str)> = [
        (UpperDielectric, "upper dielectric"),
        (LowerDielectric, "lower dielectric"),
        (CustomGap, "custom gap material"),
        (SolderMask, "solder mask"),
        (Conductor, "conductor"),
        (Signal, "signal conductor"),
        (Finish, "surface finish"),
    ]
    .into_iter()
    .filter(|(col, _)| used(*col))
    .collect();
    // centred: five entries fill the width, six are set closer
    let step = if entries.len() > 5 { 112.0 } else { 138.0 };
    let left = 16.0 + 5usize.saturating_sub(entries.len()) as f64 * 69.0;
    for (i, (col, txt)) in entries.into_iter().enumerate() {
        let lx = left + i as f64 * step;
        rect(&mut it, lx, ly - 6.0, lx + 14.0, ly + 6.0, col, Some(Muted));
        text(&mut it, lx + 20.0, ly, txt, Anchor::Left, false, Text);
    }
    Schematic { width: 700.0, height: 340.0, items: it }
}

#[cfg(test)]
#[path = "schematic_tests.rs"]
mod tests;
