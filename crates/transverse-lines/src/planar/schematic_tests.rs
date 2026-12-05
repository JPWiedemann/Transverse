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
        finish: false,
        finish_under_mask: false,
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
        SchematicFlags { finish: true, ..masked(true, GapMode::Upper) },
        SchematicFlags { finish: true, etched: Some(WideSide::Bottom), ..masked(false, GapMode::Custom) },
    ] {
        inside_the_canvas(&schematic(&f));
    }
}

#[test]
fn the_finish_covers_the_exposed_copper_only() {
    let outer =
        SchematicFlags { upper: false, finish: true, ..flags(false, true, false, true, GapMode::Upper) };
    let bands = |f: SchematicFlags| {
        let s = schematic(&f);
        let rects = count(&s, |i| matches!(i, SchemItem::Rect { fill: SchemColor::Finish, .. }));
        let flanks = count(&s, |i| matches!(i, SchemItem::Polygon { fill: SchemColor::Finish, .. }));
        let legend = count(&s, |i| matches!(i, SchemItem::Text { text, .. } if text == "surface finish"));
        (rects, flanks, legend)
    };
    // the tops of the trace and both grounds (and the legend swatch), the flanks next to the two gaps
    assert_eq!(bands(outer), (4, 4, 1));
    // a filled gap buries the flanks
    assert_eq!(bands(SchematicFlags { gap_mode: GapMode::Lower, ..outer }), (4, 0, 1));
    // a mask with a cutout leaves the middle of the trace's top
    let masked = SchematicFlags { mask: true, mask_cutout: true, ..outer };
    assert_eq!(bands(masked), (2, 0, 1));
    // plated before the mask: all of it again, under the mask
    assert_eq!(bands(SchematicFlags { finish_under_mask: true, ..masked }), (4, 4, 1));
    // no finish: nothing, not even in the legend
    assert_eq!(bands(SchematicFlags { finish: false, ..outer }), (0, 0, 0));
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
            xs.iter().all(|x| (0.0..=s.width).contains(x)) && ys.iter().all(|y| (0.0..=s.height).contains(y)),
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
            SchemItem::Rect { y0, fill, outline: Some(SchemColor::Muted), .. } if *y0 == 310.0 => Some(*fill),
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
    assert!(!s.items.iter().any(|i| matches!(i, SchemItem::Text { text, .. } if text.contains("copper"))));
}

#[test]
fn upper_half_with_the_lower_material_looks_like_the_lower_one() {
    let s = schematic(&SchematicFlags { upper_same: true, ..flags(true, true, true, true, GapMode::Upper) });
    // the legend swatches are the only other rectangles and have an outline
    assert_eq!(
        count(&s, |i| matches!(i, SchemItem::Rect { fill: SchemColor::UpperDielectric, outline: None, .. })),
        0
    );
    // upper half, lower half and the gap material beside the trace
    assert_eq!(
        count(&s, |i| matches!(i, SchemItem::Rect { fill: SchemColor::LowerDielectric, outline: None, .. })),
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
        !has(&none, "Ground plane 1") && has(&none, "no ground plane 2  (air)") && !has(&none, "Via fence 1")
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
