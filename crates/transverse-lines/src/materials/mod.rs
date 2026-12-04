//! Materials to pick in a parameter form instead of typing their values.
//!
//! A form field of kind [`ParamKind::Material`] holds a material id ([`CUSTOM`] or a library id) and names the
//! number fields it controls. [`resolve`] writes the values of a picked material into those fields, so a line
//! type only ever sees numbers; the frontends show the same values, locked, in the controlled fields.
//!
//! A dielectric whose values are stated at a frequency follows the Djordjevic-Sarkar model through that point
//! ([`WidebandDebye`]), so the values written are those at the analysis frequency of the form. Conductors and
//! dielectrics without a stated frequency are constant.

mod library;
mod search;

use serde::Serialize;
use transverse_core::dielectric::{DEFAULT_BAND, WidebandDebye};
use transverse_core::{TvError, TvResult};

use crate::model::{ParamKind, ParamSet, ParamSpec, ParamValue};

pub use library::library;
pub use search::{custom_matches, search};

/// The id of "no material: the values as typed".
pub const CUSTOM: &str = "custom";

/// What a material field picks from, and which values a material of it gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MaterialClass {
    /// Gives (er, tan d): a field of this class controls an er and a tan d field, in that order.
    Dielectric,
    /// Gives the conductivity [S/m]: a field of this class controls one field.
    Conductor,
}

/// The stated values of a material (at [`Material::freq_hz`] for a dielectric that has one).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Properties {
    Dielectric {
        er: f64,
        tand: f64,
    },
    /// Conductivity [S/m].
    Conductor {
        sigma: f64,
    },
}

impl Properties {
    pub fn class(&self) -> MaterialClass {
        match self {
            Properties::Dielectric { .. } => MaterialClass::Dielectric,
            Properties::Conductor { .. } => MaterialClass::Conductor,
        }
    }

    /// The values in the order of the fields a material field of this class controls.
    pub fn values(&self) -> Vec<f64> {
        match *self {
            Properties::Dielectric { er, tand } => vec![er, tand],
            Properties::Conductor { sigma } => vec![sigma],
        }
    }
}

/// One material of the library.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Material {
    pub id: &'static str,
    pub name: &'static str,
    pub properties: Properties,
    /// The frequency the values are given at [Hz] (`None`: no frequency stated, e.g. a conductivity).
    pub freq_hz: Option<f64>,
    /// Where the values come from, and how far they can be trusted.
    pub source: &'static str,
}

impl Material {
    pub fn class(&self) -> MaterialClass {
        self.properties.class()
    }

    /// The frequency model of a dielectric with a stated frequency and loss (`None`: constant).
    pub fn model(&self) -> Option<WidebandDebye> {
        match (self.properties, self.freq_hz) {
            (Properties::Dielectric { er, tand }, Some(f0)) if tand > 0.0 => {
                WidebandDebye::from_point(er, tand, f0, DEFAULT_BAND)
            }
            _ => None,
        }
    }

    /// The values at the frequency `f` [Hz], in the order of the fields a material field controls; the stated
    /// values without a frequency or for a constant material.
    pub fn values_at(&self, f: Option<f64>) -> Vec<f64> {
        match (self.model(), f) {
            (Some(m), Some(f)) if f > 0.0 => {
                let (er, tand) = m.at(f);
                vec![er, tand]
            }
            _ => self.properties.values(),
        }
    }
}

/// The analysis frequency of a parameter set: the value of its first frequency field.
pub fn frequency(specs: &[ParamSpec], set: &ParamSet) -> Option<f64> {
    let spec = specs.iter().find(|s| matches!(s.kind, ParamKind::Frequency { .. }))?;
    match set.get(spec.key) {
        Some(ParamValue::Num(f)) => Some(f),
        _ => match spec.kind {
            ParamKind::Frequency { default_hz, .. } => Some(default_hz),
            _ => None,
        },
    }
}

/// A library material by id.
pub fn find(id: &str) -> Option<&'static Material> {
    library().iter().find(|m| m.id == id)
}

/// The library materials of one class, in the order a dropdown lists them (after "Custom").
pub fn of_class(class: MaterialClass) -> impl Iterator<Item = &'static Material> {
    library().iter().filter(move |m| m.class() == class)
}

/// The material a field picks: `None` for [`CUSTOM`] (or a missing value), an error for an unknown id or a
/// material of the wrong class.
pub fn picked(spec: &ParamSpec, set: &ParamSet) -> TvResult<Option<&'static Material>> {
    let ParamKind::Material { class, .. } = spec.kind else { return Ok(None) };
    let id = match set.get(spec.key) {
        None => return Ok(None),
        Some(ParamValue::Text(id)) => id,
        Some(_) => return Err(TvError::InvalidParam(format!("{}: material id expected", spec.key))),
    };
    if id == CUSTOM {
        return Ok(None);
    }
    match find(&id) {
        Some(m) if m.class() == class => Ok(Some(m)),
        Some(m) => {
            Err(TvError::InvalidParam(format!("{}: '{}' is not a {class:?} material", spec.key, m.id)))
        }
        None => Err(TvError::InvalidParam(format!("{}: unknown material '{id}'", spec.key))),
    }
}

/// Write the values of every picked material at the analysis frequency into the fields it controls. Fields of
/// "Custom" stay as they are.
pub fn resolve(specs: &[ParamSpec], set: &mut ParamSet) -> TvResult<()> {
    let f = frequency(specs, set);
    for spec in specs {
        let ParamKind::Material { fields, .. } = spec.kind else { continue };
        if let Some(m) = picked(spec, set)? {
            for (key, v) in fields.iter().zip(m.values_at(f)) {
                set.set(key, ParamValue::Num(v));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_ids_are_unique_and_values_are_valid() {
        let lib = library();
        for (i, m) in lib.iter().enumerate() {
            assert!(m.id != CUSTOM && !m.id.is_empty() && !m.name.is_empty() && !m.source.is_empty());
            assert!(lib[..i].iter().all(|o| o.id != m.id && o.name != m.name), "{} twice", m.id);
            match m.properties {
                Properties::Dielectric { er, tand } => {
                    assert!((1.0..=100.0).contains(&er) && (0.0..0.1).contains(&tand), "{}", m.id);
                }
                Properties::Conductor { sigma } => assert!((1e6..1e8).contains(&sigma), "{}", m.id),
            }
            if let Some(f) = m.freq_hz {
                assert!(f > 0.0, "{}", m.id);
                // the model exists and passes through the stated values
                if let Properties::Dielectric { er, tand } = m.properties {
                    assert!(tand == 0.0 || m.model().is_some(), "{}: no model", m.id);
                    let v = m.values_at(Some(f));
                    assert!((v[0] - er).abs() < 1e-12 && (v[1] - tand).abs() < 1e-15, "{}: {v:?}", m.id);
                }
            }
        }
        assert!(of_class(MaterialClass::Dielectric).count() > 0);
        assert!(of_class(MaterialClass::Conductor).count() > 0);
    }
}
