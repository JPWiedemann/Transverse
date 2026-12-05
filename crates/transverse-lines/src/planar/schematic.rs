//! Sketch of the CPWG cross-section (not to scale), ported from the Python tool's canvas drawing.

use super::schematic_mask::solder_mask;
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
    ]
    .into_iter()
    .filter(|(col, _)| used(*col))
    .collect();
    // centred: five entries fill the width
    let left = 16.0 + 5usize.saturating_sub(entries.len()) as f64 * 69.0;
    for (i, (col, txt)) in entries.into_iter().enumerate() {
        let lx = left + i as f64 * 138.0;
        rect(&mut it, lx, ly - 6.0, lx + 14.0, ly + 6.0, col, Some(Muted));
        text(&mut it, lx + 20.0, ly, txt, Anchor::Left, false, Text);
    }
    Schematic { width: 700.0, height: 340.0, items: it }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flags(plane1: bool, plane2: bool, fence1: bool, fence2: bool, gap_mode: GapMode) -> SchematicFlags {
        SchematicFlags {
            pair: false,
            coplanar: true,
            upper: true,
            upper_same: false,
            side_walls: false,
            plane1,
            plane2,
            fence1,
            fence2,
            gap_mode,
            etched: None,
            mask: false,
            mask_cutout: false,
        }
    }

    fn count(s: &Schematic, pred: impl Fn(&SchemItem) -> bool) -> usize {
        s.items.iter().filter(|i| pred(i)).count()
    }

    #[test]
    fn everything_stays_inside_the_canvas() {
        let masked = |pair, gap_mode| SchematicFlags {
            pair,
            upper: false,
            mask: true,
            mask_cutout: true,
            ..flags(false, true, false, true, gap_mode)
        };
        for f in [
            flags(true, true, true, true, GapMode::Custom),
            masked(false, GapMode::Upper),
            masked(true, GapMode::Lower),
        ] {
            inside_the_canvas(&schematic(&f));
        }
    }

    fn inside_the_canvas(s: &Schematic) {
        for i in &s.items {
            let (xs, ys): (Vec<f64>, Vec<f64>) = match i {
                SchemItem::Rect { x0, y0, x1, y1, .. } | SchemItem::Line { x0, y0, x1, y1, .. } => {
                    (vec![*x0, *x1], vec![*y0, *y1])
                }
                SchemItem::Text { x, y, .. } => (vec![*x], vec![*y]),
                SchemItem::Polygon { points, .. } => points.iter().map(|p| (p[0], p[1])).unzip(),
            };
            assert!(
                xs.iter().all(|x| (0.0..=s.width).contains(x))
                    && ys.iter().all(|y| (0.0..=s.height).contains(y)),
                "{i:?}"
            );
        }
    }

    #[test]
    fn legend_lists_only_the_materials_in_the_drawing() {
        let has = |f: SchematicFlags, name: &str| {
            count(&schematic(&f), |i| matches!(i, SchemItem::Text { text, .. } if text == name)) > 0
        };
        for (mode, custom) in [(GapMode::Upper, false), (GapMode::Lower, false), (GapMode::Custom, true)] {
            assert_eq!(has(flags(true, true, true, true, mode), "custom gap material"), custom, "{mode:?}");
        }
        assert!(has(flags(true, true, true, true, GapMode::Upper), "signal conductor"));
    }

    #[test]
    fn legend_names_the_conductors_and_the_signal() {
        let s = schematic(&flags(true, true, true, true, GapMode::Custom));
        let legend: Vec<(&str, f64)> = s
            .items
            .iter()
            .filter_map(|i| match i {
                SchemItem::Text { text, y, x, .. } if *y == 316.0 => Some((text.as_str(), *x)),
                _ => None,
            })
            .collect();
        let names: Vec<&str> = legend.iter().map(|l| l.0).collect();
        assert_eq!(
            names,
            ["upper dielectric", "lower dielectric", "custom gap material", "conductor", "signal conductor"]
        );
        // each entry has its own swatch colour and the signal swatch uses the signal colour
        let swatches: Vec<SchemColor> = s
            .items
            .iter()
            .filter_map(|i| match i {
                SchemItem::Rect { y0, fill, outline: Some(SchemColor::Muted), .. } if *y0 == 310.0 => {
                    Some(*fill)
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            swatches,
            [
                SchemColor::UpperDielectric,
                SchemColor::LowerDielectric,
                SchemColor::CustomGap,
                SchemColor::Conductor,
                SchemColor::Signal
            ]
        );
        // entries do not overlap: an 11 pt proportional font is about 6 points per character
        for w in legend.windows(2) {
            let end = w[0].1 + 6.0 * (w[0].0.len() as f64);
            assert!(end < w[1].1 - 20.0, "{w:?}");
        }
        assert!(
            !s.items.iter().any(|i| matches!(i, SchemItem::Text { text, .. } if text.contains("copper")))
        );
    }

    #[test]
    fn upper_half_with_the_lower_material_looks_like_the_lower_one() {
        let s =
            schematic(&SchematicFlags { upper_same: true, ..flags(true, true, true, true, GapMode::Upper) });
        // the legend swatches are the only other rectangles and have an outline
        assert_eq!(
            count(&s, |i| matches!(
                i,
                SchemItem::Rect { fill: SchemColor::UpperDielectric, outline: None, .. }
            )),
            0
        );
        // upper half, lower half and the gap material beside the trace
        assert_eq!(
            count(&s, |i| matches!(
                i,
                SchemItem::Rect { fill: SchemColor::LowerDielectric, outline: None, .. }
            )),
            3
        );
        assert!(s.items.iter().any(|i| matches!(i, SchemItem::Text { text, .. }
            if text == "Upper dielectric:  h1, er2, tan d2 (as lower)")));
    }

    #[test]
    fn etched_copper_is_drawn_as_trapezoids_with_the_wide_face_as_selected() {
        for (side, wide_y) in [(WideSide::Bottom, 176.0), (WideSide::Top, 162.0)] {
            let s = schematic(&SchematicFlags {
                etched: Some(side),
                ..flags(true, true, true, true, GapMode::Upper)
            });
            let signal = s
                .items
                .iter()
                .find_map(|i| match i {
                    SchemItem::Polygon { points, fill: SchemColor::Signal } => Some(points.clone()),
                    _ => None,
                })
                .unwrap();
            let width = |y: f64| {
                let x: Vec<f64> = signal.iter().filter(|p| p[1] == y).map(|p| p[0]).collect();
                (x[0] - x[1]).abs()
            };
            let narrow_y = 162.0 + 176.0 - wide_y;
            assert!(width(wide_y) > width(narrow_y), "{side:?}");
            // the extension lines of w and s end on the wide face
            assert!(s.items.iter().any(|i| matches!(i, SchemItem::Line { y0, y1, dashed: true, .. }
                if *y0 == 142.0 && *y1 == wide_y)));
            assert_eq!(count(&s, |i| matches!(i, SchemItem::Polygon { .. })), 3);
        }
    }

    #[test]
    fn planes_fences_and_gap_material_change_the_picture() {
        let all = schematic(&flags(true, true, true, true, GapMode::Upper));
        let none = schematic(&flags(false, false, false, false, GapMode::Upper));
        let fences = |s: &Schematic| {
            count(s, |i| matches!(i, SchemItem::Rect { outline: Some(SchemColor::ConductorEdge), .. }))
        };
        assert_eq!((fences(&all), fences(&none)), (4, 0));
        let has = |s: &Schematic, t: &str| {
            s.items.iter().any(|i| matches!(i, SchemItem::Text { text, .. } if text == t))
        };
        assert!(
            has(&all, "Ground plane 1") && has(&all, "Via fence 2") && !has(&all, "no ground plane 1  (air)")
        );
        assert!(
            !has(&none, "Ground plane 1")
                && has(&none, "no ground plane 2  (air)")
                && !has(&none, "Via fence 1")
        );
        // the layer between signal and ground takes the colour of the selected gap material
        let gap_fill = |m| {
            let s = schematic(&flags(true, true, true, true, m));
            s.items.iter().find_map(|i| match i {
                SchemItem::Rect { y0, y1, x0, fill, .. }
                    if *y0 == 162.0 && *y1 == 176.0 && *x0 == 40.0 && *fill != SchemColor::Conductor =>
                {
                    Some(*fill)
                }
                _ => None,
            })
        };
        assert_eq!(gap_fill(GapMode::Upper), Some(SchemColor::UpperDielectric));
        assert_eq!(gap_fill(GapMode::Lower), Some(SchemColor::LowerDielectric));
        assert_eq!(gap_fill(GapMode::Custom), Some(SchemColor::CustomGap));
        // dimension arrows for s, w, s, g, h1, h2
        assert_eq!(count(&all, |i| matches!(i, SchemItem::Line { arrows: true, .. })), 6);
    }
}
