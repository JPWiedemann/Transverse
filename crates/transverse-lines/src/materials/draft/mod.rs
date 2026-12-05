//! The logic behind the material dialogs of both apps, without any drawing: the editable draft of an own material (with the
//! frequency model of a dielectric), the rules for names and ids, and the file format of import and export.

mod convert;
mod file;
mod names;

use crate::materials::{Material, MaterialClass, Properties, REFERENCE_HZ, parse_table};
use serde::{Deserialize, Serialize};
use transverse_core::dielectric::{DEFAULT_BAND, WidebandDebye};
use transverse_core::surface::Permeability;
use transverse_core::units::{FREQ_UNITS, format_g, parse_number};

pub use file::{Imported, MaterialFile, import};
pub use names::{duplicate, free_name, name_clash, next_id};

/// How a dielectric changes with frequency.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Model {
    /// The same er and tan d at every frequency.
    Constant,
    /// Djordjevic-Sarkar.
    Wideband,
    /// Multi-pole Debye.
    Debye,
    /// Measured rows.
    Table,
}

impl Model {
    pub const ALL: [Model; 4] = [Model::Constant, Model::Wideband, Model::Debye, Model::Table];

    pub fn label(self) -> &'static str {
        match self {
            Model::Constant => "Constant",
            Model::Wideband => "Djordjevic-Sarkar",
            Model::Debye => "Multi-pole Debye",
            Model::Table => "Table",
        }
    }
}

/// How a Djordjevic-Sarkar model is entered (the stored record is the same).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WidebandEntry {
    /// Dk and Df at one frequency, as datasheets give them.
    Point,
    /// eps_inf and delta_eps directly (from another tool).
    Parameters,
}

/// The texts of an own material as the editor shows them (kept as typed, like the form).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    /// The id of the material it edits, or the id a new one will get.
    pub id: String,
    /// Not saved yet.
    pub is_new: bool,
    pub class: MaterialClass,
    pub name: String,
    pub notes: String,
    pub model: Model,
    /// Constant, and the point of a Djordjevic-Sarkar model.
    pub er: String,
    pub tand: String,
    /// The frequency of the point.
    pub freq: String,
    pub freq_unit: String,
    pub entry: WidebandEntry,
    pub eps_inf: String,
    pub delta: String,
    /// The relaxation band f1, f2, each with its unit.
    pub band: [(String, String); 2],
    /// eps_inf of a Debye model and its poles (step, frequency in `pole_unit`).
    pub debye_inf: String,
    pub poles: Vec<[String; 2]>,
    pub pole_unit: String,
    /// Rows of a table (frequency in `row_unit`, Dk, Df).
    pub rows: Vec<[String; 3]>,
    pub row_unit: String,
    /// Conductivity in MS/m.
    pub sigma: String,
    /// Constant relative permeability of a metal (empty: 1, or `mu_model` when there is one).
    #[serde(default)]
    pub mu: String,
    /// A frequency-dependent permeability the material came with (e.g. a library nickel duplicated to edit); it
    /// is kept while `mu` stays empty, and a typed `mu` replaces it.
    #[serde(default)]
    pub mu_model: Option<Permeability>,
}

/// An error of the draft, with the field it belongs to.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DraftError {
    /// "name", "er", "tand", "freq", "band", "eps_inf", "delta", "debye_inf", "poles", "rows", "sigma", "mu", or "" for
    /// the material as a whole.
    pub field: &'static str,
    pub message: String,
}

const MS_PER_M: f64 = 1e6;

/// A frequency in the largest unit that keeps it at 1 or more: (text, unit).
fn freq_text(f: f64) -> (String, String) {
    let (u, k) = FREQ_UNITS.iter().rev().find(|(_, k)| f >= *k).unwrap_or(&FREQ_UNITS[0]);
    (format_g(f / k), u.to_string())
}

/// The largest unit in which every frequency of `fs` is at least 1 (GHz for none).
fn column_unit(fs: impl Iterator<Item = f64>) -> &'static str {
    let low = fs.fold(f64::INFINITY, f64::min);
    if !low.is_finite() {
        return "GHz";
    }
    FREQ_UNITS.iter().rev().find(|(_, k)| low >= *k).unwrap_or(&FREQ_UNITS[0]).0
}

fn unit_factor(unit: &str) -> f64 {
    FREQ_UNITS.iter().find(|(u, _)| *u == unit).map_or(1.0, |(_, k)| *k)
}

impl Draft {
    /// A new material of a class with the given values (or typical ones).
    pub fn new(id: String, class: MaterialClass, properties: Option<Properties>) -> Self {
        let properties = properties.unwrap_or(match class {
            MaterialClass::Dielectric => Properties::dielectric(4.0, 0.02),
            MaterialClass::Conductor => Properties::conductor(5.8e7),
        });
        let m = Material { id, name: String::new(), properties, freq_hz: None, source: String::new() };
        Self { is_new: true, ..Self::of(&m) }
    }

    /// The draft of an existing material. The fields of the other models hold typical values, so that switching
    /// the model shows something sensible.
    pub fn of(m: &Material) -> Self {
        let band = |b: Option<[f64; 2]>| {
            let [a, b] = b.unwrap_or([DEFAULT_BAND.0, DEFAULT_BAND.1]);
            [freq_text(a), freq_text(b)]
        };
        let mut d = Self {
            id: m.id.clone(),
            is_new: false,
            class: m.class(),
            name: m.name.clone(),
            notes: m.source.clone(),
            model: Model::Constant,
            er: "4".into(),
            tand: "0.02".into(),
            freq: "1".into(),
            freq_unit: "GHz".into(),
            entry: WidebandEntry::Point,
            eps_inf: String::new(),
            delta: String::new(),
            band: band(None),
            debye_inf: "3.5".into(),
            poles: vec![["0.5".into(), "1".into()]],
            pole_unit: "GHz".into(),
            rows: vec![["1".into(), "4".into(), "0.02".into()], ["10".into(), "3.9".into(), "0.02".into()]],
            row_unit: "GHz".into(),
            sigma: String::new(),
            mu: String::new(),
            mu_model: None,
        };
        match &m.properties {
            Properties::Conductor { sigma, mu } => {
                d.sigma = format_g(sigma / MS_PER_M);
                match mu {
                    Permeability::Constant(m) if *m == 1.0 => {}
                    Permeability::Constant(m) => d.mu = format_g(*m),
                    model => d.mu_model = Some(*model),
                }
            }
            Properties::Dielectric { er, tand, band: b } => {
                (d.er, d.tand) = (format_g(*er), format_g(*tand));
                if let Some(f) = m.freq_hz {
                    d.model = Model::Wideband;
                    (d.freq, d.freq_unit) = freq_text(f);
                }
                d.band = band(*b);
            }
            Properties::Debye(md) => {
                d.model = Model::Debye;
                d.debye_inf = format_g(md.eps_inf);
                d.pole_unit = column_unit(md.poles.iter().map(|p| p.f)).into();
                let k = unit_factor(&d.pole_unit);
                d.poles = md.poles.iter().map(|p| [format_g(p.delta), format_g(p.f / k)]).collect();
            }
            Properties::Table(t) => {
                d.model = Model::Table;
                d.row_unit = column_unit(t.rows().iter().map(|r| r.f)).into();
                let k = unit_factor(&d.row_unit);
                d.rows =
                    t.rows().iter().map(|r| [format_g(r.f / k), format_g(r.er), format_g(r.tand)]).collect();
            }
        }
        d.fill_parameters();
        d
    }

    /// eps_inf and delta_eps of the Djordjevic-Sarkar model through the point, if the point's texts make one.
    pub fn derived(&self) -> Option<WidebandDebye> {
        let (er, tand) = (parse_number(&self.er)?, parse_number(&self.tand)?);
        let f0 = parse_number(&self.freq)? * unit_factor(&self.freq_unit);
        WidebandDebye::from_point(er, tand, f0, self.band_hz()?)
    }

    /// The band in Hz, if both texts are numbers.
    fn band_hz(&self) -> Option<(f64, f64)> {
        let f = |(t, u): &(String, String)| Some(parse_number(t)? * unit_factor(u));
        Some((f(&self.band[0])?, f(&self.band[1])?))
    }

    /// Show the parameters of the model through the point (for the parameter entry).
    fn fill_parameters(&mut self) {
        if let Some(m) = self.derived() {
            (self.eps_inf, self.delta) = (format_g(m.eps_inf), format_g(m.delta));
        }
    }

    /// Switch how a Djordjevic-Sarkar model is entered, carrying the values over.
    pub fn set_entry(&mut self, entry: WidebandEntry) {
        if entry == self.entry {
            return;
        }
        match entry {
            WidebandEntry::Parameters => self.fill_parameters(),
            WidebandEntry::Point => {
                let (Some(eps_inf), Some(delta), Some((f1, f2))) =
                    (parse_number(&self.eps_inf), parse_number(&self.delta), self.band_hz())
                else {
                    self.entry = entry;
                    return;
                };
                let m = WidebandDebye { eps_inf, delta, f1, f2 };
                let f0 = parse_number(&self.freq).map_or(REFERENCE_HZ, |f| f * unit_factor(&self.freq_unit));
                let (er, tand) = m.at(f0);
                (self.er, self.tand) = (format_g(er), format_g(tand));
            }
        }
        self.entry = entry;
    }

    /// Take the rows of pasted text (in the unit of the frequency column), replacing the table. Returns what
    /// happened, for the editor to show; the table is left alone if nothing could be read.
    pub fn paste_rows(&mut self, text: &str) -> String {
        let p = parse_table(text);
        let problems: Vec<String> = p.errors.iter().map(|(line, e)| format!("line {line}: {e}")).collect();
        if p.rows.is_empty() {
            return if problems.is_empty() {
                "Nothing to paste: copy rows of frequency, Dk and Df.".into()
            } else {
                format!("No rows read. {}", problems.join("; "))
            };
        }
        self.rows = p.rows.iter().map(|r| r.map(format_g)).collect();
        let mut text = format!("Pasted {} rows", p.rows.len());
        if p.header {
            text += " (header skipped)";
        }
        if problems.is_empty() { text + "." } else { format!("{text}; skipped {}.", problems.join("; ")) }
    }

    /// Whether the draft describes `m` as it is saved: unsaved changes are a different material, not different
    /// texts (a saved table may come back with its frequencies in another unit).
    pub fn describes(&self, m: &Material) -> bool {
        self.build().is_ok_and(|b| b == *m)
    }

    /// The material the draft stands for, for the preview: as [`Draft::to_material`] without the name rules.
    pub fn preview(&self) -> Option<Material> {
        // a name is not needed to draw the curves
        let named = Draft { name: "preview".into(), ..self.clone() };
        named.build().ok()
    }
}

#[cfg(test)]
mod tests;
