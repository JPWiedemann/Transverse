//! What the material dialog shows of a dielectric's frequency model: the curves of er and tan d, and the notes
//! (leaving a table, a table that Kramers-Kronig would not expect). Shared by both apps.

use serde::{Deserialize, Serialize};
use transverse_core::dielectric::Dispersion;
use transverse_core::units::format_g;

use super::{Material, Properties};

/// The frequencies a preview covers [Hz], widened to a table's rows and a model's poles.
pub const PREVIEW_RANGE: (f64, f64) = (1e6, 2e11);
const POINTS: usize = 121;

/// er and tan d over frequency (log-spaced).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Curves {
    pub f: Vec<f64>,
    pub er: Vec<f64>,
    pub tand: Vec<f64>,
    /// The range a table covers [Hz] (outside it, its end values hold).
    pub table: Option<(f64, f64)>,
}

/// The curves of a dielectric (constant ones too, as flat lines); `None` for a metal.
pub fn curves(m: &Material) -> Option<Curves> {
    let model = m.model();
    let (mut lo, mut hi) = PREVIEW_RANGE;
    let (er0, tand0) = match &m.properties {
        Properties::Dielectric { er, tand, .. } => (*er, *tand),
        Properties::Conductor { .. } => return None,
        _ => (0.0, 0.0),
    };
    match &m.properties {
        Properties::Table(t) => {
            let (a, b) = t.range();
            (lo, hi) = (lo.min(a / 3.0), hi.max(b * 3.0));
        }
        Properties::Debye(d) => {
            for p in &d.poles {
                (lo, hi) = (lo.min(p.f / 30.0), hi.max(p.f * 30.0));
            }
        }
        _ => {}
    }
    let f: Vec<f64> = (0..POINTS).map(|k| lo * (hi / lo).powf(k as f64 / (POINTS - 1) as f64)).collect();
    let values: Vec<(f64, f64)> =
        f.iter().map(|&f| model.as_ref().map_or((er0, tand0), |d| d.at(f))).collect();
    Some(Curves {
        er: values.iter().map(|v| v.0).collect(),
        tand: values.iter().map(|v| v.1).collect(),
        table: model.as_ref().and_then(Dispersion::valid_range),
        f,
    })
}

/// Notes on a dielectric's model at the analysis frequency `f` [Hz], if any: outside a table, and a table whose
/// change of er does not fit its loss.
pub fn notes(m: &Material, f: Option<f64>) -> Vec<String> {
    let mut out = Vec::new();
    let Properties::Table(t) = &m.properties else { return out };
    if t.check().is_err() {
        return out;
    }
    let (a, b) = t.range();
    let ghz = |f: f64| format_g(f / 1e9);
    if let Some(f) = f.filter(|f| *f < a * (1.0 - 1e-9) || *f > b * (1.0 + 1e-9)) {
        out.push(format!(
            "The analysis frequency ({} GHz) lies outside the table ({} to {} GHz): its end values are used.",
            ghz(f),
            ghz(a),
            ghz(b)
        ));
    }
    let (expected, actual) = t.kramers_kronig();
    // only when the loss asks for a visible change: a hint, the table is used as it is
    if expected.abs() > 0.01 && !(0.5..=2.0).contains(&(actual / expected)) {
        out.push(format!(
            "Kramers-Kronig: a loss like this one goes with er falling by about {} over the table, the table \
             changes by {}. The data may not be causal; the solver uses them as they are.",
            format_g((-expected * 1000.0).round() / 1000.0),
            format_g((actual * 1000.0).round() / 1000.0)
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use transverse_core::dielectric::{MultiDebye, Pole, Table, TableRow};

    use super::*;

    fn material(properties: Properties, freq_hz: Option<f64>) -> Material {
        Material { id: "user:1".into(), name: "x".into(), properties, freq_hz, source: String::new() }
    }

    #[test]
    fn curves_cover_poles_and_tables_and_constants_are_flat() {
        let flat = curves(&material(Properties::dielectric(3.0, 0.01), None)).unwrap();
        assert!(flat.er.iter().all(|e| *e == 3.0) && flat.table.is_none());
        let d = MultiDebye { eps_inf: 3.0, poles: vec![Pole { delta: 1.0, f: 1e5 }] };
        let c = curves(&material(Properties::Debye(d), None)).unwrap();
        assert!(c.f[0] <= 1e5 / 30.0 * 1.0001 && c.er[0] > 3.9 && *c.er.last().unwrap() < 3.01);
        let row = |f: f64, er: f64, tand: f64| TableRow { f, er, tand };
        let t = Table::new(vec![row(1e9, 3.6, 0.01), row(1e10, 3.55, 0.01)]);
        let c = curves(&material(Properties::Table(t), None)).unwrap();
        assert_eq!(c.table, Some((1e9, 1e10)));
        assert!(curves(&material(Properties::Conductor { sigma: 1e7 }, None)).is_none());
    }

    #[test]
    fn notes_on_tables() {
        let row = |f: f64, er: f64, tand: f64| TableRow { f, er, tand };
        // consistent: er falls as the loss says (2/pi * 0.036 * ln 100 = 0.106)
        let ok = Table::new(vec![row(1e8, 3.66, 0.01), row(1e10, 3.554, 0.01)]);
        let m = material(Properties::Table(ok), None);
        assert!(notes(&m, Some(1e9)).is_empty());
        assert!(notes(&m, Some(2e10))[0].contains("outside the table (0.1 to 10 GHz)"));
        let flat = Table::new(vec![row(1e8, 3.6, 0.02), row(1e10, 3.6, 0.02)]);
        let n = notes(&material(Properties::Table(flat), None), None);
        assert!(n[0].starts_with("Kramers-Kronig"), "{n:?}");
        // a low-loss table needs no change
        let low = Table::new(vec![row(1e8, 2.1, 0.0002), row(1e10, 2.1, 0.0002)]);
        assert!(notes(&material(Properties::Table(low), None), None).is_empty());
    }
}
