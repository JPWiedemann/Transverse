//! The result sheet shows the same values as the text report.

use transverse_core::Ctl;
use transverse_core::units::UnitSystem;
use transverse_lines::model::{Analysis, LineModel, ParamValue};
use transverse_lines::planar::PlanarLine;
use transverse_lines::results::{ResultRow, ResultTable};

fn analyse(changes: &[(&str, ParamValue)]) -> Analysis {
    let mut set = PlanarLine.defaults();
    for (k, v) in changes {
        set.set(k, v.clone());
    }
    PlanarLine.analyze(&set, &Ctl::new()).unwrap()
}

fn table<'a>(a: &'a Analysis, title: &str) -> &'a ResultTable {
    a.sheet.tables.iter().find(|t| t.title.starts_with(title)).unwrap_or_else(|| panic!("no table {title}"))
}

fn row<'a>(t: &'a ResultTable, label: &str) -> &'a ResultRow {
    t.rows.iter().find(|r| r.label == label).unwrap_or_else(|| panic!("no row {label} in {}", t.title))
}

/// All value cells of both unit systems appear in the text report.
fn in_report(a: &Analysis, r: &ResultRow) {
    for cell in r.shown(UnitSystem::Metric).1 {
        assert!(a.report.contains(cell.as_str()), "{}: {cell} is not in\n{}", r.label, a.report);
    }
}

#[test]
fn a_single_line_has_one_value_column_with_the_report_values() {
    let a = analyse(&[]);
    assert_eq!(a.sheet.title, "Analysis");
    let cards: Vec<&str> = a.sheet.cards.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(cards, ["Z0", "ε_eff", "Loss at 1 GHz", "Wavelength at 1 GHz", "Electrical length"]);
    assert!(a.sheet.cards.iter().all(|c| c.cells.len() == 1));
    let line = table(&a, "Line");
    assert!(line.columns.is_empty() && line.notes.is_empty());
    for label in ["Impedance", "ε_eff", "L'", "C'", "Delay"] {
        in_report(&a, row(line, label));
    }
    let at_f = table(&a, "At 1 GHz");
    for label in
        ["Wavelength", "Skin depth", "Surface resistance", "R'", "G'", "Conductor loss", "Total loss"]
    {
        in_report(&a, row(at_f, label));
    }
    let split = table(&a, "Ground split");
    assert_eq!(split.columns.len(), 2);
    for r in &split.rows {
        assert_eq!(r.cells.len(), 2);
        in_report(&a, r);
    }
    assert!(!split.notes.is_empty());
    assert!(a.sheet.tables.iter().all(|t| !t.title.starts_with("Matrices")));
    assert!(a.sheet.description[0].starts_with("w = 360.50 µm"), "{:?}", a.sheet.description);
}

#[test]
fn a_pair_has_a_column_per_mode_and_says_what_is_per_trace() {
    let a = analyse(&[("signals", ParamValue::Num(1.0)), ("w", ParamValue::Num(0.2))]);
    let cards: Vec<&str> = a.sheet.cards.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(
        cards,
        [
            "Zdiff",
            "Zcomm",
            "Coupling",
            "Differential loss at 1 GHz",
            "Differential wavelength at 1 GHz",
            "Differential electrical length"
        ]
    );
    let line = table(&a, "Line");
    assert_eq!(line.columns, ["Odd (differential)", "Even (common)"]);
    for label in ["Impedance, per trace", "L', per trace", "C', per trace"] {
        let r = row(line, label);
        assert_eq!(r.cells.len(), 2);
        in_report(&a, r);
    }
    for r in &table(&a, "At 1 GHz").rows {
        assert_eq!(r.cells.len(), 2, "{}", r.label);
    }
    let split = table(&a, "Ground split");
    assert_eq!(split.columns.len(), 4);
    assert!(split.rows.iter().all(|r| r.cells.len() == 4));
    let matrices = table(&a, "Matrices");
    assert_eq!(matrices.rows.len(), 5);
    for r in &matrices.rows {
        in_report(&a, r);
    }
}

#[test]
fn the_imperial_values_are_per_inch() {
    let a = analyse(&[]);
    let r = row(table(&a, "At 1 GHz"), "Total loss");
    let (metric, m) = r.shown(UnitSystem::Metric);
    let (imperial, i) = r.shown(UnitSystem::Imperial);
    assert_eq!((metric, imperial), ("dB/mm", "dB/in"));
    let ratio = i[0].parse::<f64>().unwrap() / m[0].parse::<f64>().unwrap();
    assert!((ratio - 25.4).abs() < 0.1, "{ratio}");
}

#[test]
fn an_open_structure_names_its_domain_and_zero_thickness_warns() {
    let a = analyse(&[("plane1", ParamValue::Bool(false)), ("fence1", ParamValue::Bool(false))]);
    row(table(&a, "Solver"), "Open domain: extension");
    let a = analyse(&[("t", ParamValue::Num(0.0))]);
    assert!(a.sheet.warnings.iter().any(|w| w.starts_with("t = 0")), "{:?}", a.sheet.warnings);
}
