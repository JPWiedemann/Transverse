//! Measured values: rows of (f, er, tan d). Between rows er and tan d are linear in log f; outside the table they
//! keep the values of its first and last row (the analysis warns when it leaves the table, see
//! [`Table::range`]). Measured data are rarely exactly causal, so a table is only compared with what
//! Kramers-Kronig expects ([`Table::kramers_kronig`]), not refused.

use serde::{Deserialize, Serialize};

/// One row of a table.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TableRow {
    /// Frequency [Hz].
    pub f: f64,
    pub er: f64,
    pub tand: f64,
}

/// Rows sorted by frequency (made so by [`Table::new`]; a deserialised table is sorted on its first use by
/// [`Table::check`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Table {
    rows: Vec<TableRow>,
}

impl Table {
    /// The table of `rows` in any order.
    pub fn new(mut rows: Vec<TableRow>) -> Self {
        rows.sort_by(|a, b| a.f.total_cmp(&b.f));
        Self { rows }
    }

    pub fn rows(&self) -> &[TableRow] {
        &self.rows
    }

    /// Why the table cannot be used, if it cannot: at least two rows, sorted, distinct frequencies above 0,
    /// er >= 1 and 0 <= tan d < 1. Errors name the row (1-based, in frequency order).
    pub fn check(&self) -> Result<(), String> {
        if self.rows.len() < 2 {
            return Err("a table needs at least two rows".into());
        }
        for (k, r) in self.rows.iter().enumerate() {
            let row = k + 1;
            if !(r.f > 0.0 && r.f.is_finite()) {
                return Err(format!("row {row}: the frequency must be above 0"));
            }
            if k > 0 && r.f <= self.rows[k - 1].f {
                return Err(format!("row {row}: the frequencies must differ and rise"));
            }
            if !(r.er >= 1.0 && r.er.is_finite()) {
                return Err(format!("row {row}: er must be at least 1"));
            }
            if !(0.0..1.0).contains(&r.tand) {
                return Err(format!("row {row}: tan d must be at least 0 and below 1"));
            }
        }
        Ok(())
    }

    /// The first and last frequency [Hz].
    pub fn range(&self) -> (f64, f64) {
        (self.rows.first().map_or(0.0, |r| r.f), self.rows.last().map_or(0.0, |r| r.f))
    }

    /// (er, tan d) at `f` [Hz].
    pub fn at(&self, f: f64) -> (f64, f64) {
        let rows = &self.rows;
        let (Some(first), Some(last)) = (rows.first(), rows.last()) else { return (1.0, 0.0) };
        if f <= first.f {
            return (first.er, first.tand);
        }
        if f >= last.f {
            return (last.er, last.tand);
        }
        let k = rows.partition_point(|r| r.f <= f);
        let (a, b) = (&rows[k - 1], &rows[k]);
        let t = (f / a.f).ln() / (b.f / a.f).ln();
        (a.er + t * (b.er - a.er), a.tand + t * (b.tand - a.tand))
    }

    /// The change of er from the first to the last row that Kramers-Kronig expects of the loss in the table
    /// (`d eps' / d ln f = -(2/pi) eps''`, the local form for a slowly varying loss), and the change in the
    /// table: (expected, actual). Far apart means the data are not consistent; a hint, not a check.
    pub fn kramers_kronig(&self) -> (f64, f64) {
        let mut expected = 0.0;
        for w in self.rows.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            let loss = 0.5 * (a.er * a.tand + b.er * b.tand);
            expected -= 2.0 / std::f64::consts::PI * loss * (b.f / a.f).ln();
        }
        let actual = match (self.rows.first(), self.rows.last()) {
            (Some(a), Some(b)) => b.er - a.er,
            _ => 0.0,
        };
        (expected, actual)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dielectric::{DEFAULT_BAND, WidebandDebye};

    fn row(f: f64, er: f64, tand: f64) -> TableRow {
        TableRow { f, er, tand }
    }

    #[test]
    fn values_are_linear_in_log_f_between_rows_and_constant_outside() {
        let t = Table::new(vec![row(1e10, 3.4, 0.004), row(1e8, 3.6, 0.002)]);
        assert_eq!(t.range(), (1e8, 1e10));
        assert_eq!(t.at(1e9), (3.5, 0.003));
        assert_eq!(t.at(1e6), (3.6, 0.002));
        assert_eq!(t.at(1e12), (3.4, 0.004));
        let (er, _) = t.at(1e8 * 10f64.powf(0.5));
        assert!((er - 3.55).abs() < 1e-12);
        assert!(t.check().is_ok());
    }

    #[test]
    fn bad_tables_name_their_row() {
        assert!(Table::new(vec![row(1e9, 3.0, 0.0)]).check().unwrap_err().contains("two rows"));
        let same = Table::new(vec![row(1e9, 3.0, 0.0), row(1e9, 3.1, 0.0)]);
        assert!(same.check().unwrap_err().starts_with("row 2"));
        let er = Table::new(vec![row(1e9, 3.0, 0.0), row(2e9, 0.5, 0.0)]);
        assert!(er.check().unwrap_err().contains("row 2: er"));
        // an unsorted table (as JSON may hold one; new() sorts) is refused
        let raw = Table { rows: vec![row(2e9, 3.0, 0.0), row(1e9, 3.0, 0.0)] };
        assert!(raw.check().is_err());
    }

    #[test]
    fn a_table_of_a_causal_model_agrees_with_kramers_kronig_and_a_flat_lossy_one_does_not() {
        let m = WidebandDebye::from_point(4.0, 0.02, 1e9, DEFAULT_BAND).unwrap();
        let rows = (6..=11).map(|k| {
            let f = 10f64.powi(k);
            let (er, tand) = m.at(f);
            row(f, er, tand)
        });
        let (expected, actual) = Table::new(rows.collect()).kramers_kronig();
        assert!((expected / actual - 1.0).abs() < 0.05, "{expected} {actual}");
        let flat = Table::new(vec![row(1e6, 4.0, 0.02), row(1e11, 4.0, 0.02)]);
        let (expected, actual) = flat.kramers_kronig();
        assert!(expected < -0.5 && actual == 0.0);
    }
}
