//! The result sheet of an analysis: the values of the text report as cards and tables.

use transverse_core::losses::{LossModel, LossPoint};
use transverse_core::units::format_g;
use transverse_core::{C_LIGHT, NP2DB, guided_wavelength_mm, phase_deg};

use super::report::geometry_text;
use super::{ModeKind, ModeValues, PlanarFemAnalysis, PlanarParams, analytic};
use crate::model::ModeResult;
use crate::results::{ResultRow, ResultSheet, ResultTable};

/// mm per inch.
const IN: f64 = 25.4;
/// mm per mil.
const MIL: f64 = 0.0254;

/// What the tables need of one mode.
struct Mode<'a> {
    values: &'a ModeValues,
    loss: &'a LossModel,
    at_f: LossPoint,
    wavelength_mm: f64,
}

impl Mode<'_> {
    /// Conductor, dielectric and total loss [dB/mm].
    fn losses(&self) -> [f64; 3] {
        let (c, d) = (self.at_f.alpha_c * NP2DB / 1000.0, self.at_f.alpha_d * NP2DB / 1000.0);
        [c, d, c + d]
    }

    /// Delay [ps/mm].
    fn delay(&self) -> f64 {
        1e12 / (C_LIGHT / self.values.eeff.sqrt()) * 1e-3
    }
}

fn row(
    modes: &[Mode],
    label: &str,
    unit: &str,
    digits: usize,
    imperial: Option<(&str, f64)>,
    value: impl for<'m> Fn(&'m Mode<'_>) -> f64,
) -> ResultRow {
    let values: Vec<f64> = modes.iter().map(value).collect();
    ResultRow::numbers(label, unit, digits, &values, imperial)
}

fn columns(modes: &[Mode]) -> Vec<String> {
    if modes.len() < 2 {
        return Vec::new();
    }
    modes
        .iter()
        .map(|m| match m.values.kind {
            ModeKind::Even => "Even (common)".to_string(),
            _ => "Odd (differential)".to_string(),
        })
        .collect()
}

fn line_table(modes: &[Mode]) -> ResultTable {
    let pair = modes.len() > 1;
    let each = |name: &str| if pair { format!("{name}, per trace") } else { name.to_string() };
    let rows = vec![
        row(modes, &each("Impedance"), "Ω", 3, None, |m| m.values.z0),
        row(modes, "ε_eff", "", 4, None, |m| m.values.eeff),
        row(modes, "Phase velocity", "c", 4, None, |m| 1.0 / m.values.eeff.sqrt()),
        row(modes, "Delay", "ps/mm", 3, Some(("ps/in", IN)), |m| m.delay()),
        row(modes, &each("L'"), "nH/mm", 4, Some(("nH/in", IN)), |m| m.values.l * 1e6),
        row(modes, &each("C'"), "pF/mm", 4, Some(("pF/in", IN)), |m| m.values.c * 1e9),
    ];
    let notes = if pair {
        vec!["Per trace: the values of one trace while both are driven.".to_string()]
    } else {
        Vec::new()
    };
    ResultTable { title: "Line".into(), columns: columns(modes), rows, notes }
}

fn frequency_table(p: &PlanarParams, modes: &[Mode]) -> ResultTable {
    let pair = modes.len() > 1;
    let each = |name: &str| if pair { format!("{name}, per trace") } else { name.to_string() };
    let loss =
        |label: &str, k: usize| row(modes, label, "dB/mm", 5, Some(("dB/in", IN)), move |m| m.losses()[k]);
    let length = format!("{} mm", format_g(p.length));
    let mut rows = vec![
        row(modes, "Wavelength", "mm", 3, Some(("in", 1.0 / IN)), |m| m.wavelength_mm),
        row(modes, "Wavelength in free space", "mm", 3, Some(("in", 1.0 / IN)), |_| {
            guided_wavelength_mm(p.f, 1.0)
        }),
        row(modes, "Skin depth", "µm", 3, Some(("mil", 1e-3 / MIL)), |m| m.at_f.delta * 1e6),
        row(modes, "Surface resistance", "mΩ/sq", 3, None, |m| m.at_f.rs * 1e3),
        row(modes, "Roughness factor", "", 3, None, |m| m.at_f.krough),
        row(modes, &each("R'"), "Ω/mm", 4, Some(("Ω/in", IN)), |m| m.at_f.r * 1e-3),
        row(modes, &each("G'"), "mS/mm", 5, Some(("mS/in", IN)), |m| m.at_f.g),
        loss("Conductor loss", 0),
    ];
    if modes.iter().any(|m| m.loss.finish.is_some()) {
        let finished = |m: &Mode| m.at_f.alpha_c_finish * NP2DB / 1000.0;
        rows.extend([
            row(modes, "on finished faces", "dB/mm", 5, Some(("dB/in", IN)), finished),
            row(modes, "on bare copper", "dB/mm", 5, Some(("dB/in", IN)), move |m| {
                m.losses()[0] - finished(m)
            }),
            row(modes, "Surface resistance, finished", "mΩ/sq", 3, None, |m| m.at_f.rs_finish * 1e3),
        ]);
    }
    rows.extend([
        loss("Dielectric loss", 1),
        loss("Total loss", 2),
        row(modes, &format!("Loss of {length}"), "dB", 3, None, |m| m.losses()[2] * p.length),
        row(modes, &format!("Delay of {length}"), "ps", 1, None, |m| m.delay() * p.length),
        row(modes, &format!("Phase of {length}"), "°", 2, None, |m| phase_deg(p.length, m.wavelength_mm)),
        row(modes, "Length in wavelengths", "", 4, None, |m| p.length / m.wavelength_mm),
    ]);
    let notes = if pair {
        vec!["Losses, delay and phase are those of the mode as a whole.".to_string()]
    } else {
        vec![]
    };
    let title = format!("At {} GHz", format_g(p.f / 1e9));
    ResultTable { title, columns: columns(modes), rows, notes }
}

/// The ground split of all modes, from the rows the frontends also plot.
fn split_table(results: &[ModeResult]) -> Option<ResultTable> {
    let splits: Vec<_> = results.iter().filter_map(|m| m.split.as_ref()).collect();
    let first = splits.first()?;
    let columns = if splits.len() > 1 {
        ["Odd: E-field", "Odd: current", "Even: E-field", "Even: current"].map(String::from).to_vec()
    } else {
        ["E-field", "Return current (HF)"].map(String::from).to_vec()
    };
    // both modes have the same structure; a row that only one of them lists is empty for the other
    let rows = first
        .rows
        .iter()
        .map(|r| {
            let values: Vec<f64> = splits
                .iter()
                .flat_map(|s| {
                    let found = s.rows.iter().find(|o| o.key == r.key);
                    found.map_or([0.0, 0.0], |o| [o.field_pct, o.current_pct])
                })
                .collect();
            ResultRow { indent: r.indent, ..ResultRow::numbers(&r.label, "%", 1, &values, None) }
        })
        .collect();
    let mut notes = Vec::new();
    for (k, s) in splits.iter().enumerate() {
        let mode = match (splits.len(), k) {
            (1, _) => "",
            (_, 0) => "Odd mode: ",
            _ => "Even mode: ",
        };
        for (label, mm) in &s.x90 {
            notes.push(format!("{mode}{label} {mm:.3} mm"));
        }
    }
    Some(ResultTable { title: "Ground split".into(), columns, rows, notes })
}

fn matrix_table(a: &PlanarFemAnalysis) -> Option<ResultTable> {
    let m = a.matrices.as_ref()?;
    let rows = m
        .rows()
        .into_iter()
        .map(|(name, values, digits)| {
            // names are "Quantity [unit]"
            let (label, unit) = name.split_once(" [").unwrap_or((name, ""));
            let unit = unit.trim_end_matches(']').replace("Ohm", "Ω");
            let imperial = unit.ends_with("/mm").then(|| (unit.replace("/mm", "/in"), IN));
            let imperial = imperial.as_ref().map(|(u, k)| (u.as_str(), *k));
            ResultRow::numbers(label, &unit, digits, &values, imperial)
        })
        .collect();
    Some(ResultTable {
        title: "Matrices per unit length".into(),
        columns: ["11", "12", "22"].map(String::from).to_vec(),
        rows,
        notes: vec!["1 = left trace, 2 = right trace; R' and G' at the analysis frequency.".into()],
    })
}

fn solver_table(p: &PlanarParams, a: &PlanarFemAnalysis) -> ResultTable {
    let sol = &a.sol;
    let text = |label: &str, value: String| ResultRow::new(label, "", vec![value]);
    let mut rows = vec![
        text("Mesh", format!("quadratic finite elements, {} triangles", sol.mesh.tris.len())),
        text("Nodes", sol.mesh.pts.len().to_string()),
        ResultRow::numbers(
            "Smallest edge",
            "µm",
            2,
            &[super::fem_summary::min_edge(&sol.mesh) * 1e3],
            Some(("mil", 1e-3 / MIL)),
        ),
    ];
    if sol.half.is_some() {
        rows.push(text("Symmetry", "one half solved, then mirrored".into()));
    }
    let acc = &sol.accuracy;
    if acc.nodes.len() >= 2 {
        let how = match (sol.adaptive, acc.order) {
            (true, _) => "adaptive refinement",
            (false, Some(_)) => "mesh levels, extrapolated",
            (false, None) => "mesh levels",
        };
        rows.push(text("Method", format!("{how}, {} meshes", acc.z0().len())));
        rows.push(ResultRow::numbers("Estimated error", "%", 2, &[acc.est_err * 100.0], None));
    }
    if sol.margin > 0.0 {
        rows.push(ResultRow::numbers(
            "Open domain: extension",
            "mm",
            3,
            &[sol.margin],
            Some(("mil", 1.0 / MIL)),
        ));
    }
    if let Some(an) = analytic(p) {
        let label = format!("Analytic estimate (t = 0, {})", an.method);
        rows.push(text(&label, format!("Z0 = {:.2} Ω, ε_eff = {:.3}", an.z0, an.eeff)));
    }
    ResultTable { title: "Solver".into(), columns: Vec::new(), rows, notes: Vec::new() }
}

/// The sheet of an analysis. `results` are the generic results of its modes, in the order of the solution.
pub fn sheet(title: &str, p: &PlanarParams, a: &PlanarFemAnalysis, results: &[ModeResult]) -> ResultSheet {
    let losses = std::iter::once(&a.loss).chain(a.second.as_ref().map(|s| &s.loss));
    let modes: Vec<Mode> = a
        .sol
        .modes
        .iter()
        .zip(losses)
        .map(|(values, loss)| Mode {
            values,
            loss,
            at_f: loss.at(p.f),
            wavelength_mm: guided_wavelength_mm(p.f, values.eeff),
        })
        .collect();

    // the headline values are those of the first mode: the differential one of a pair
    let first = &modes[..1];
    let one =
        |label: &str, unit: &str, digits: usize, v: f64| ResultRow::numbers(label, unit, digits, &[v], None);
    let at = format!("at {} GHz", format_g(p.f / 1e9));
    let pair = a.sol.common_impedance().zip(a.sol.coupling());
    let mode = if pair.is_some() { "Differential " } else { "" };
    let named = |name: &str| {
        let mut s = format!("{mode}{}", if mode.is_empty() { name.to_string() } else { name.to_lowercase() });
        s.push(' ');
        s + &at
    };
    let mut cards = match pair {
        Some((z_comm, coupling)) => vec![
            one("Zdiff", "Ω", 3, a.sol.target_impedance()),
            one("Zcomm", "Ω", 3, z_comm),
            one("Coupling", "", 4, coupling),
        ],
        None => vec![one("Z0", "Ω", 3, modes[0].values.z0), one("ε_eff", "", 4, modes[0].values.eeff)],
    };
    cards.push(row(first, &named("Loss"), "dB/mm", 5, Some(("dB/in", IN)), |m| m.losses()[2]));
    cards.push(row(first, &named("Wavelength"), "mm", 3, Some(("in", 1.0 / IN)), |m| m.wavelength_mm));
    let phase = if pair.is_some() { "Differential electrical length" } else { "Electrical length" };
    cards.push(row(first, phase, "°", 2, None, |m| phase_deg(p.length, m.wavelength_mm)));

    let mut warnings = Vec::new();
    if p.t == 0.0 {
        warnings.push("t = 0: the conductor loss is only indicative.".to_string());
    } else if modes.iter().any(|m| p.t * 1e-3 < 3.0 * m.loss.at(p.f).delta) {
        warnings.push("t < 3 skin depths: the surface resistance model is inaccurate.".to_string());
    }
    warnings.extend(p.table_warning());

    let mut tables = vec![line_table(&modes), frequency_table(p, &modes)];
    tables.extend(split_table(results));
    tables.extend(matrix_table(a));
    tables.push(solver_table(p, a));

    ResultSheet { title: title.into(), description: geometry_text(p), cards, warnings, tables }
}
