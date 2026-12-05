//! Materials to pick in a parameter form instead of typing their values.
//!
//! A form field of kind [`ParamKind::Material`] holds a [`Pick`]: [`CUSTOM`], the id of a library material, or a
//! whole material definition (the user's own materials travel this way, so that a result never depends on a
//! settings file). It names the number fields it controls; [`resolve`] writes the values of a picked material into
//! them, so a line type only ever sees numbers; the frontends show the same values, locked, in those fields.
//!
//! A dielectric follows one of these models, and the values written are those at the analysis frequency of the
//! form:
//!
//! - values stated at a frequency ([`Material::freq_hz`]) with loss: Djordjevic-Sarkar through that point
//!   ([`WidebandDebye`], with the material's relaxation band or [`DEFAULT_BAND`]);
//! - a multi-pole Debye model ([`MultiDebye`]) or a table of measured values ([`Table`]);
//! - otherwise constant. Conductors have a constant conductivity and a permeability (1, a constant, or the
//!   Landau-Lifshits model of a ferromagnetic metal); a field picks the conductivity, the loss takes the
//!   permeability from the picked material.

mod curves;
pub mod draft;
mod finishes;
mod library;
mod paste;
mod search;

use serde::{Deserialize, Serialize};
use transverse_core::dielectric::{DEFAULT_BAND, Dispersion, MultiDebye, Table, WidebandDebye};
use transverse_core::surface::{Metal, Permeability};
use transverse_core::{TvError, TvResult};

use crate::model::{ParamKind, ParamSet, ParamSpec, ParamValue};

pub use curves::{Curves, PREVIEW_RANGE, curves, notes};
pub use finishes::{BARE, FINISH_NAMES, FINISHES, Finish, finish};
pub use library::library;
pub use paste::{Pasted, parse_table};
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

/// The values of a material. A dielectric is stated as (er, tan d) at [`Material::freq_hz`], as a multi-pole
/// Debye model, or as a table.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Properties {
    Dielectric {
        er: f64,
        tand: f64,
        /// The relaxation band of the Djordjevic-Sarkar model through (er, tan d) at the stated frequency [Hz];
        /// `None`: [`DEFAULT_BAND`].
        #[serde(default, skip_serializing_if = "Option::is_none")]
        band: Option<[f64; 2]>,
    },
    Debye(MultiDebye),
    Table(Table),
    /// Conductivity [S/m] and relative permeability.
    Conductor {
        sigma: f64,
        #[serde(default, skip_serializing_if = "Permeability::is_one")]
        mu: Permeability,
    },
}

impl Properties {
    /// A dielectric stated as (er, tan d), with the default band.
    pub fn dielectric(er: f64, tand: f64) -> Self {
        Properties::Dielectric { er, tand, band: None }
    }

    /// A non-magnetic conductor.
    pub fn conductor(sigma: f64) -> Self {
        Properties::Conductor { sigma, mu: Permeability::ONE }
    }

    /// The metal of a conductor (`None` for a dielectric).
    pub fn metal(&self) -> Option<Metal> {
        match self {
            Properties::Conductor { sigma, mu } => Some(Metal::new(*sigma, *mu)),
            _ => None,
        }
    }

    pub fn class(&self) -> MaterialClass {
        match self {
            Properties::Conductor { .. } => MaterialClass::Conductor,
            _ => MaterialClass::Dielectric,
        }
    }
}

/// The frequency the values of a model without a stated frequency are shown at when no other is known [Hz].
pub const REFERENCE_HZ: f64 = 1e9;

/// A material: one of the library, or one of the user's own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Material {
    pub id: String,
    pub name: String,
    pub properties: Properties,
    /// The frequency (er, tan d) of a dielectric are given at [Hz] (`None`: constant; not used by the other
    /// models).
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

    /// The frequency model of a dielectric (`None`: constant).
    pub fn model(&self) -> Option<Dispersion> {
        match &self.properties {
            Properties::Dielectric { er, tand, band } => {
                let f0 = self.freq_hz?;
                if *tand <= 0.0 {
                    return None;
                }
                let band = band.map_or(DEFAULT_BAND, |[a, b]| (a, b));
                WidebandDebye::from_point(*er, *tand, f0, band).map(Dispersion::Wideband)
            }
            Properties::Debye(m) => Some(Dispersion::Debye(m.clone())),
            Properties::Table(t) => Some(Dispersion::Table(t.clone())),
            Properties::Conductor { .. } => None,
        }
    }

    /// The values at the frequency `f` [Hz], in the order of the fields a material field controls (er and tan d,
    /// or sigma). Without a frequency: the stated values, or a model's at its stated frequency or at
    /// [`REFERENCE_HZ`].
    pub fn values_at(&self, f: Option<f64>) -> Vec<f64> {
        match &self.properties {
            Properties::Conductor { sigma, .. } => vec![*sigma],
            Properties::Dielectric { er, tand, .. } if f.is_none() => vec![*er, *tand],
            _ => match self.model() {
                Some(m) => {
                    let (er, tand) = m.at(f.filter(|f| *f > 0.0).or(self.freq_hz).unwrap_or(REFERENCE_HZ));
                    vec![er, tand]
                }
                None => match self.properties {
                    Properties::Dielectric { er, tand, .. } => vec![er, tand],
                    _ => Vec::new(),
                },
            },
        }
    }

    /// Whether the values change with frequency.
    pub fn is_dispersive(&self) -> bool {
        self.model().is_some()
    }

    /// The values in a few words, e.g. "er 3.66, tan d 0.0037 at 10 GHz", "Debye, 2 poles", "58 MS/m".
    pub fn summary(&self) -> String {
        use transverse_core::units::format_g;
        let ghz = |f: f64| format!("{} GHz", format_g(f / 1e9));
        match &self.properties {
            Properties::Dielectric { er, tand, .. } => {
                let at = self.freq_hz.map(|f| format!(" at {}", ghz(f))).unwrap_or_default();
                format!("er {}, tan d {}{at}", format_g(*er), format_g(*tand))
            }
            Properties::Debye(m) => {
                let n = m.poles.len();
                format!(
                    "multi-pole Debye, {n} pole{}, eps_inf {}",
                    if n == 1 { "" } else { "s" },
                    format_g(m.eps_inf)
                )
            }
            Properties::Table(t) => {
                let (a, b) = t.range();
                format!("table, {} rows, {} to {}", t.rows().len(), ghz(a), ghz(b))
            }
            Properties::Conductor { sigma, mu } => {
                let mu =
                    if mu.is_one() { String::new() } else { format!(", mu_r {}", permeability_text(mu)) };
                format!("{} MS/m{mu}", format_g(sigma / 1e6))
            }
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
        match &self.properties {
            Properties::Dielectric { er, tand, band } => {
                if !(*er >= 1.0 && er.is_finite()) {
                    return Err("er must be at least 1".into());
                }
                if !(0.0..1.0).contains(tand) {
                    return Err("tan d must be at least 0 and below 1".into());
                }
                if let Some([a, b]) = band
                    && !(*a > 0.0 && b > a && b.is_finite())
                {
                    return Err("the band must run from a frequency above 0 to a higher one".into());
                }
            }
            Properties::Debye(m) => m.check()?,
            Properties::Table(t) => t.check()?,
            Properties::Conductor { sigma, mu } => {
                if !(*sigma > 0.0 && sigma.is_finite()) {
                    return Err("the conductivity must be above 0".into());
                }
                if mu.check().is_err() {
                    return Err("the permeability mu_r must be at least 1".into());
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
                    "no causal frequency model has these values: the loss is too high for this er and band"
                        .into(),
                );
            }
        }
        Ok(())
    }
}

/// A permeability in a few words: "1", "3", or "5.7 below 2.5 GHz, 1.4 above (Landau-Lifshits, damping 0.22)".
pub fn permeability_text(mu: &Permeability) -> String {
    use transverse_core::units::format_g;
    match mu {
        Permeability::Constant(m) => format_g(*m),
        Permeability::LandauLifshits { mu_l, mu_h, f0, damping } => format!(
            "{} below {} GHz, {} above (Landau-Lifshits, damping {})",
            format_g(*mu_l),
            format_g(f0 / 1e9),
            format_g(*mu_h),
            format_g(*damping)
        ),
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
                Properties::Dielectric { er, tand, .. } => {
                    assert!((1.0..=100.0).contains(&er) && (0.0..0.1).contains(&tand), "{}", m.id);
                }
                Properties::Conductor { sigma, .. } => assert!((1e6..1e8).contains(&sigma), "{}", m.id),
                _ => {}
            }
            if let Some(f) = m.freq_hz {
                assert!(f > 0.0, "{}", m.id);
                // the model exists and passes through the stated values
                if let Properties::Dielectric { er, tand, .. } = m.properties {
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
            properties: Properties::dielectric(er, tand),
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
