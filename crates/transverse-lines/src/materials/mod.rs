//! Materials to pick in a parameter form instead of typing their values.
//!
//! A form field of kind [`ParamKind::Material`] holds a [`Pick`]: [`CUSTOM`], the id of a library material, or a
//! whole material definition (the user's own materials travel this way, so that a result never depends on a
//! settings file). It names the number fields it controls; [`resolve`] writes the values of a picked material into
//! them, so a line type only ever sees numbers; the frontends show the same values, locked, in those fields.
//!
//! A dielectric whose values are stated at a frequency follows the Djordjevic-Sarkar model through that point
//! ([`WidebandDebye`]), so the values written are those at the analysis frequency of the form. Conductors and
//! dielectrics without a stated frequency are constant.

mod library;
mod search;

use serde::{Deserialize, Serialize};
use transverse_core::dielectric::{DEFAULT_BAND, WidebandDebye};
use transverse_core::{TvError, TvResult};

use crate::model::{ParamKind, ParamSet, ParamSpec, ParamValue};

pub use library::library;
pub use search::{custom_matches, search, search_in, search_sorted};

/// The id of "no material: the values as typed".
pub const CUSTOM: &str = "custom";

/// The prefix of the ids of the user's own materials (they never collide with library ids).
pub const OWN_PREFIX: &str = "user:";

/// What a material field picks from, and which values a material of it gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MaterialClass {
    /// Gives (er, tan d): a field of this class controls an er and a tan d field, in that order.
    Dielectric,
    /// Gives the conductivity [S/m]: a field of this class controls one field.
    Conductor,
}

/// The stated values of a material (at [`Material::freq_hz`] for a dielectric that has one).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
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

/// A material: one of the library, or one of the user's own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Material {
    pub id: String,
    pub name: String,
    pub properties: Properties,
    /// The frequency the values are given at [Hz] (`None`: no frequency stated, e.g. a conductivity).
    #[serde(default)]
    pub freq_hz: Option<f64>,
    /// Where the values come from, and how far they can be trusted (notes for the user's own materials).
    #[serde(default)]
    pub source: String,
}

impl Material {
    pub fn class(&self) -> MaterialClass {
        self.properties.class()
    }

    /// Whether this is one of the user's own materials.
    pub fn is_own(&self) -> bool {
        self.id.starts_with(OWN_PREFIX)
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

    /// Why the material cannot be used, if it cannot: a name, physical values, and a frequency model when a
    /// frequency is stated.
    pub fn check(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("the material needs a name".into());
        }
        if self.id.trim().is_empty() || self.id == CUSTOM {
            return Err("the material needs an id other than \"custom\"".into());
        }
        match self.properties {
            Properties::Dielectric { er, tand } => {
                if !(er >= 1.0 && er.is_finite()) {
                    return Err("er must be at least 1".into());
                }
                if !(0.0..1.0).contains(&tand) {
                    return Err("tan d must be at least 0 and below 1".into());
                }
            }
            Properties::Conductor { sigma } => {
                if !(sigma > 0.0 && sigma.is_finite()) {
                    return Err("the conductivity must be above 0".into());
                }
            }
        }
        if let Some(f) = self.freq_hz {
            if !(f > 0.0 && f.is_finite()) {
                return Err("the frequency must be above 0".into());
            }
            if let Properties::Dielectric { tand, .. } = self.properties
                && tand > 0.0
                && self.model().is_none()
            {
                return Err(
                    "no causal frequency model has these values: the loss is too high for this er".into()
                );
            }
        }
        Ok(())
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

/// What a material field holds: an id ([`CUSTOM`] or a library material), or a whole material.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Pick {
    Id(String),
    Inline(Box<Material>),
}

impl Default for Pick {
    fn default() -> Self {
        Pick::Id(CUSTOM.into())
    }
}

impl Pick {
    /// The pick of a parameter value; `None` for a value that is no material.
    pub fn of_value(v: &ParamValue) -> Option<Self> {
        match v {
            ParamValue::Text(id) => Some(Pick::Id(id.clone())),
            ParamValue::Material(m) => Some(Pick::Inline(m.clone())),
            _ => None,
        }
    }

    pub fn to_value(&self) -> ParamValue {
        match self {
            Pick::Id(id) => ParamValue::Text(id.clone()),
            Pick::Inline(m) => ParamValue::Material(m.clone()),
        }
    }

    /// The material picked: `None` for [`CUSTOM`], an error for an unknown id or an unusable definition.
    pub fn material(&self) -> TvResult<Option<&Material>> {
        self.material_or_why().map_err(TvError::InvalidParam)
    }

    fn material_or_why(&self) -> Result<Option<&Material>, String> {
        match self {
            Pick::Id(id) if id == CUSTOM => Ok(None),
            Pick::Id(id) => find(id).map(Some).ok_or_else(|| format!("unknown material '{id}'")),
            Pick::Inline(m) => {
                m.check().map_err(|e| format!("material '{}': {e}", m.name))?;
                Ok(Some(m))
            }
        }
    }

    /// The id of the material picked ([`CUSTOM`] for none).
    pub fn id(&self) -> &str {
        match self {
            Pick::Id(id) => id,
            Pick::Inline(m) => &m.id,
        }
    }

    /// The name of the material, `None` for "Custom" or an unknown id.
    pub fn name(&self) -> Option<&str> {
        self.material().ok().flatten().map(|m| m.name.as_str())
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

/// The pick of a material field: [`CUSTOM`] when the value is missing, an error for a value that is no material.
pub fn pick_of(spec: &ParamSpec, set: &ParamSet) -> TvResult<Pick> {
    match set.get(spec.key) {
        None => Ok(Pick::default()),
        Some(v) => Pick::of_value(&v)
            .ok_or_else(|| TvError::InvalidParam(format!("{}: material expected", spec.key))),
    }
}

/// The material a field picks: `None` for [`CUSTOM`], an error for an unknown id, an unusable definition or a
/// material of the wrong class.
pub fn picked(spec: &ParamSpec, set: &ParamSet) -> TvResult<Option<Material>> {
    let ParamKind::Material { class, .. } = spec.kind else { return Ok(None) };
    let pick = pick_of(spec, set)?;
    let m = pick.material_or_why().map_err(|e| TvError::InvalidParam(format!("{}: {e}", spec.key)))?;
    match m {
        Some(m) if m.class() != class => {
            Err(TvError::InvalidParam(format!("{}: '{}' is not a {class:?} material", spec.key, m.name)))
        }
        m => Ok(m.cloned()),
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
            assert!(!m.source.is_empty() && !m.is_own(), "{}", m.id);
            m.check().unwrap_or_else(|e| panic!("{}: {e}", m.id));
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

#[cfg(test)]
mod own_tests {
    use super::*;

    fn own(er: f64, tand: f64, freq_hz: Option<f64>) -> Material {
        Material {
            id: "user:1".into(),
            name: "House prepreg".into(),
            properties: Properties::Dielectric { er, tand },
            freq_hz,
            source: String::new(),
        }
    }

    #[test]
    fn own_materials_are_checked() {
        assert!(own(3.4, 0.004, Some(1e9)).check().is_ok());
        assert!(own(3.4, 0.004, None).check().is_ok());
        assert!(own(0.9, 0.0, None).check().unwrap_err().contains("er"));
        assert!(own(3.4, -0.1, None).check().unwrap_err().contains("tan d"));
        assert!(own(3.4, 0.004, Some(0.0)).check().unwrap_err().contains("frequency"));
        assert!(own(1.01, 0.3, Some(1e9)).check().unwrap_err().contains("causal"));
        let mut m = own(3.4, 0.004, None);
        m.name = " ".into();
        assert!(m.check().is_err());
        m.name = "x".into();
        m.id = CUSTOM.into();
        assert!(m.check().is_err());
        assert!(own(3.4, 0.0, None).is_own());
    }

    #[test]
    fn a_pick_is_an_id_or_an_inline_material_in_json() {
        let id: Pick = serde_json::from_str("\"ro4350b\"").unwrap();
        assert_eq!(id.name(), Some("Rogers RO4350B"));
        let inline: Pick = serde_json::from_str(
            r#"{"id": "user:1", "name": "House prepreg", "properties": {"Dielectric": {"er": 3.4, "tand": 0.004}}}"#,
        )
        .unwrap();
        assert_eq!(inline, Pick::Inline(Box::new(own(3.4, 0.004, None))));
        assert_eq!(inline.name(), Some("House prepreg"));
        assert_eq!(Pick::default().material().unwrap(), None);
        assert!(Pick::Id("gone".into()).material().is_err());
        assert!(Pick::Inline(Box::new(own(0.5, 0.0, None))).material().is_err());
    }
}
