//! Rows of a material table pasted from a spreadsheet or a datasheet: frequency, Dk, Df per line.
//!
//! Values are separated by tabs, semicolons, commas or spaces. With tabs or semicolons a comma is taken as the
//! decimal mark (European spreadsheets); otherwise a comma separates values. A first line that is not numbers is
//! a header and skipped; other lines that are not three numbers are reported with their line number. Columns
//! after the third are ignored.

use serde::{Deserialize, Serialize};

/// What a paste gave.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pasted {
    /// (frequency in the unit of the column, Dk, Df), in the pasted order.
    pub rows: Vec<[f64; 3]>,
    /// The first line was skipped as a header.
    pub header: bool,
    /// Lines that could not be read: (line number, 1-based; why).
    pub errors: Vec<(usize, String)>,
}

/// The fields of one line, each a number or not.
fn fields(line: &str) -> Vec<Option<f64>> {
    let decimal_comma = line.contains('\t') || line.contains(';');
    let fields: Vec<String> = if decimal_comma {
        line.split(['\t', ';']).map(|f| f.trim().replace(',', ".")).collect()
    } else if line.contains(',') {
        line.split(',').map(|f| f.trim().to_string()).collect()
    } else {
        line.split_whitespace().map(str::to_string).collect()
    };
    fields.iter().filter(|f| !f.is_empty()).map(|f| f.parse::<f64>().ok().filter(|v| v.is_finite())).collect()
}

/// Read pasted text.
pub fn parse_table(text: &str) -> Pasted {
    let mut out = Pasted::default();
    let mut first = true;
    for (k, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let was_first = std::mem::take(&mut first);
        let v = fields(line);
        // the first three columns count
        let numbers: Vec<f64> = v.iter().map_while(|x| *x).take(3).collect();
        if let [f, dk, df] = numbers[..] {
            out.rows.push([f, dk, df]);
        } else if was_first && numbers.is_empty() {
            out.header = true;
        } else if numbers.is_empty() {
            out.errors.push((k + 1, format!("not numbers: '{}'", line.trim())));
        } else {
            out.errors.push((k + 1, format!("{} values, three expected (f, Dk, Df)", numbers.len())));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separators_headers_and_decimal_commas() {
        let tabs = parse_table("Frequency (GHz)\tDk\tDf\n1\t3,66\t0,0031\n10\t3,62\t0,0037\n");
        assert!(tabs.header && tabs.errors.is_empty());
        assert_eq!(tabs.rows, vec![[1.0, 3.66, 0.0031], [10.0, 3.62, 0.0037]]);
        let csv = parse_table("1, 3.66, 0.0031, extra\n2,3.65,0.0032");
        assert_eq!(csv.rows, vec![[1.0, 3.66, 0.0031], [2.0, 3.65, 0.0032]]);
        assert!(!csv.header);
        let semi = parse_table("f;Dk;Df\n1;3,66;0,0031");
        assert_eq!(semi.rows, vec![[1.0, 3.66, 0.0031]]);
        let spaces = parse_table("  1e9   3.66  3.1e-3 \n\n 2e9 3.6 0.003");
        assert_eq!(spaces.rows.len(), 2);
    }

    #[test]
    fn bad_lines_are_reported_with_their_number() {
        let p = parse_table("f Dk Df\n1 3.66 0.003\n2 3.65\nfoo bar baz\n3 3.6 0.004");
        assert_eq!(p.rows.len(), 2);
        assert_eq!(p.errors.iter().map(|e| e.0).collect::<Vec<_>>(), [3, 4]);
        assert!(p.errors[0].1.contains("2 values"));
        // a header only on the first line
        assert!(parse_table("1 2 3\nf Dk Df").errors[0].0 == 2);
    }
}
