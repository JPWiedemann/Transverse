//! The results of an analysis as cards and tables, for frontends that lay them out themselves. Values are
//! formatted here, so that every frontend shows the same digits.

use serde::{Deserialize, Serialize};
use transverse_core::units::UnitSystem;

/// Everything of a result in the order it is shown.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ResultSheet {
    /// What was calculated: "Analysis", or the synthesis and its targets.
    pub title: String,
    /// The structure and its dimensions, one statement per line.
    pub description: Vec<String>,
    /// The headline values, each a row with one cell.
    pub cards: Vec<ResultRow>,
    pub warnings: Vec<String>,
    pub tables: Vec<ResultTable>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ResultTable {
    pub title: String,
    /// Headings of the value columns; empty if the single column needs none.
    pub columns: Vec<String>,
    pub rows: Vec<ResultRow>,
    /// Statements below the table.
    pub notes: Vec<String>,
}

/// One quantity.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ResultRow {
    pub label: String,
    /// Unit of the cells (empty for plain numbers and texts).
    pub unit: String,
    /// One value per column.
    pub cells: Vec<String>,
    /// The same values in the imperial unit, where that differs.
    pub imperial: Option<Converted>,
    /// Nesting level for display (0 = top level).
    pub indent: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Converted {
    pub unit: String,
    pub cells: Vec<String>,
}

impl ResultRow {
    /// A row whose value is the same in both unit systems.
    pub fn new(label: impl Into<String>, unit: &str, cells: Vec<String>) -> Self {
        Self { label: label.into(), unit: unit.into(), cells, imperial: None, indent: 0 }
    }

    /// A row of numbers with `digits` decimals. With `imperial`, `(unit, factor)`, the numbers times the
    /// factor are the values in that unit.
    pub fn numbers(
        label: impl Into<String>,
        unit: &str,
        digits: usize,
        values: &[f64],
        imperial: Option<(&str, f64)>,
    ) -> Self {
        let format = |k: f64| values.iter().map(|v| format!("{:.digits$}", v * k)).collect();
        let imperial = imperial.map(|(unit, k)| Converted { unit: unit.into(), cells: format(k) });
        Self { imperial, ..Self::new(label, unit, format(1.0)) }
    }

    /// The unit and the values to show in `system`.
    pub fn shown(&self, system: UnitSystem) -> (&str, &[String]) {
        match (&self.imperial, system) {
            (Some(c), UnitSystem::Imperial) => (&c.unit, &c.cells),
            _ => (&self.unit, &self.cells),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_shows_the_unit_of_the_system() {
        let r = ResultRow::numbers("Loss", "dB/mm", 3, &[0.5, 1.0], Some(("dB/in", 25.4)));
        assert_eq!(r.shown(UnitSystem::Metric), ("dB/mm", &["0.500".to_string(), "1.000".to_string()][..]));
        assert_eq!(
            r.shown(UnitSystem::Imperial),
            ("dB/in", &["12.700".to_string(), "25.400".to_string()][..])
        );
        let plain = ResultRow::numbers("eps_eff", "", 2, &[3.5], None);
        assert_eq!(plain.shown(UnitSystem::Imperial), plain.shown(UnitSystem::Metric));
    }
}
