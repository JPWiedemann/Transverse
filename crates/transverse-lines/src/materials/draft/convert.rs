//! From a draft to a material: every text read, the model built, and the solver's checks; an error names the
//! field it belongs to.

use crate::materials::{Material, MaterialClass, Properties, REFERENCE_HZ};
use transverse_core::dielectric::{DEFAULT_BAND, MultiDebye, Pole, Table, TableRow, WidebandDebye};
use transverse_core::surface::Permeability;
use transverse_core::units::parse_number;

use super::names::name_clash;
use super::{Draft, DraftError, MS_PER_M, Model, WidebandEntry, unit_factor};

fn err(field: &'static str, message: impl Into<String>) -> DraftError {
    DraftError { field, message: message.into() }
}

fn num(field: &'static str, text: &str) -> Result<f64, DraftError> {
    parse_number(text).ok_or_else(|| err(field, format!("'{}' is not a number", text.trim())))
}

/// The field a message of [`Material::check`] belongs to.
fn field_of(model: Model, message: &str) -> &'static str {
    match message {
        s if s.starts_with("row ") || s.contains("table") => "rows",
        s if s.starts_with("pole ") || s.contains("pole") => "poles",
        s if s.starts_with("eps_inf") && model == Model::Debye => "debye_inf",
        s if s.starts_with("er") => "er",
        s if s.starts_with("tan d") => "tand",
        s if s.contains("band") => "band",
        s if s.contains("frequency") || s.contains("causal") => "freq",
        s if s.contains("conductivity") => "sigma",
        s if s.contains("permeability") => "mu",
        _ => "",
    }
}

impl Draft {
    /// The material the draft describes, or the first error (unique names among `own` other than itself, and
    /// different from the library's).
    pub fn to_material(&self, own: &[Material]) -> Result<Material, DraftError> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(err("name", "the material needs a name"));
        }
        if let Some(clash) = name_clash(name, &self.id, own) {
            return Err(err("name", clash));
        }
        self.build()
    }

    /// The material without the name rules.
    pub(super) fn build(&self) -> Result<Material, DraftError> {
        let (properties, freq_hz) = match self.class {
            MaterialClass::Conductor => (self.conductor()?, None),
            MaterialClass::Dielectric => self.dielectric()?,
        };
        let m = Material {
            id: self.id.clone(),
            name: self.name.trim().to_string(),
            properties,
            freq_hz,
            source: self.notes.trim().to_string(),
        };
        m.check().map_err(|message| err(field_of(self.model, &message), message))?;
        Ok(m)
    }

    fn conductor(&self) -> Result<Properties, DraftError> {
        let sigma = num("sigma", &self.sigma)? * MS_PER_M;
        let mu = match (self.mu.trim(), self.mu_model) {
            ("", Some(model)) => model,
            ("", None) => Permeability::ONE,
            (text, _) => Permeability::Constant(num("mu", text)?),
        };
        Ok(Properties::Conductor { sigma, mu })
    }

    fn dielectric(&self) -> Result<(Properties, Option<f64>), DraftError> {
        match self.model {
            Model::Constant => {
                Ok((Properties::dielectric(num("er", &self.er)?, num("tand", &self.tand)?), None))
            }
            Model::Wideband => {
                let band = [
                    num("band", &self.band[0].0)? * unit_factor(&self.band[0].1),
                    num("band", &self.band[1].0)? * unit_factor(&self.band[1].1),
                ];
                if !(band[0] > 0.0 && band[1] > band[0]) {
                    return Err(err("band", "the band must run from a frequency above 0 to a higher one"));
                }
                let f0 = if self.entry == WidebandEntry::Parameters && self.freq.trim().is_empty() {
                    REFERENCE_HZ
                } else {
                    num("freq", &self.freq)? * unit_factor(&self.freq_unit)
                };
                let (er, tand) = match self.entry {
                    WidebandEntry::Point => (num("er", &self.er)?, num("tand", &self.tand)?),
                    WidebandEntry::Parameters => {
                        let eps_inf = num("eps_inf", &self.eps_inf)?;
                        let delta = num("delta", &self.delta)?;
                        if eps_inf < 1.0 {
                            return Err(err("eps_inf", "eps_inf must be at least 1"));
                        }
                        if delta <= 0.0 {
                            return Err(err("delta", "delta_eps must be above 0"));
                        }
                        WidebandDebye { eps_inf, delta, f1: band[0], f2: band[1] }.at(f0)
                    }
                };
                // the default band is not written out
                let band = (band != [DEFAULT_BAND.0, DEFAULT_BAND.1]).then_some(band);
                Ok((Properties::Dielectric { er, tand, band }, Some(f0)))
            }
            Model::Debye => {
                let k = unit_factor(&self.pole_unit);
                let poles = self
                    .poles
                    .iter()
                    .enumerate()
                    .map(|(i, [delta, f])| {
                        let at = |e: DraftError| err("poles", format!("pole {}: {}", i + 1, e.message));
                        Ok(Pole {
                            delta: num("poles", delta).map_err(at)?,
                            f: num("poles", f).map_err(at)? * k,
                        })
                    })
                    .collect::<Result<Vec<_>, DraftError>>()?;
                let eps_inf = num("debye_inf", &self.debye_inf)?;
                Ok((Properties::Debye(MultiDebye { eps_inf, poles }), None))
            }
            Model::Table => {
                let k = unit_factor(&self.row_unit);
                let rows = self
                    .rows
                    .iter()
                    .enumerate()
                    .map(|(i, [f, er, tand])| {
                        let at = |e: DraftError| err("rows", format!("row {}: {}", i + 1, e.message));
                        Ok(TableRow {
                            f: num("rows", f).map_err(at)? * k,
                            er: num("rows", er).map_err(at)?,
                            tand: num("rows", tand).map_err(at)?,
                        })
                    })
                    .collect::<Result<Vec<_>, DraftError>>()?;
                // sorted by frequency on save
                Ok((Properties::Table(Table::new(rows)), None))
            }
        }
    }
}
