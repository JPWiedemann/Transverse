//! The logic behind the material dialog, without any drawing: the editable draft of an own material, the rules
//! for names and ids, and the file format of import and export.

use serde::{Deserialize, Serialize};
use transverse_core::units::{self, FREQ_UNITS, format_g, parse_number};
use transverse_lines::materials::{self, Material, MaterialClass, OWN_PREFIX, Properties};

/// The texts of an own material as the editor shows them (kept as typed, like the form).
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    /// The id of the material it edits, or the id a new one will get.
    pub id: String,
    /// Not saved yet.
    pub is_new: bool,
    pub class: MaterialClass,
    pub name: String,
    pub er: String,
    pub tand: String,
    /// The frequency the dielectric values are given at; empty: constant over frequency.
    pub freq: String,
    pub freq_unit: String,
    /// Conductivity in MS/m.
    pub sigma: String,
    pub notes: String,
}

/// An error of the draft, with the field it belongs to.
#[derive(Clone, Debug, PartialEq)]
pub struct DraftError {
    /// "name", "er", "tand", "freq", "sigma", or "" for the material as a whole.
    pub field: &'static str,
    pub message: String,
}

const MS_PER_M: f64 = 1e6;

impl Draft {
    /// A new material of a class with the given values (or typical ones).
    pub fn new(id: String, class: MaterialClass, properties: Option<Properties>) -> Self {
        let properties = properties.unwrap_or(match class {
            MaterialClass::Dielectric => Properties::Dielectric { er: 4.0, tand: 0.02 },
            MaterialClass::Conductor => Properties::Conductor { sigma: 5.8e7 },
        });
        let m = Material { id, name: String::new(), properties, freq_hz: None, source: String::new() };
        Self { is_new: true, ..Self::of(&m) }
    }

    /// The draft of an existing material.
    pub fn of(m: &Material) -> Self {
        let (er, tand, sigma) = match m.properties {
            Properties::Dielectric { er, tand } => (format_g(er), format_g(tand), String::new()),
            Properties::Conductor { sigma } => (String::new(), String::new(), format_g(sigma / MS_PER_M)),
        };
        // the frequency in the largest unit that keeps it at 1 or more
        let (freq, freq_unit) = match m.freq_hz {
            Some(f) => {
                let (u, k) = FREQ_UNITS.iter().rev().find(|(_, k)| f >= *k).unwrap_or(&FREQ_UNITS[0]);
                (format_g(f / k), u.to_string())
            }
            None => (String::new(), "GHz".into()),
        };
        Self {
            id: m.id.clone(),
            is_new: false,
            class: m.class(),
            name: m.name.clone(),
            er,
            tand,
            freq,
            freq_unit,
            sigma,
            notes: m.source.clone(),
        }
    }

    /// The material the draft describes, or the first error (unique names among `own` other than itself, and
    /// different from the library's).
    pub fn to_material(&self, own: &[Material]) -> Result<Material, DraftError> {
        let err = |field, message: String| DraftError { field, message };
        let name = self.name.trim().to_string();
        if name.is_empty() {
            return Err(err("name", "the material needs a name".into()));
        }
        if let Some(clash) = name_clash(&name, &self.id, own) {
            return Err(err("name", clash));
        }
        let num = |field: &'static str, text: &str| {
            parse_number(text).ok_or_else(|| err(field, format!("'{}' is not a number", text.trim())))
        };
        let (properties, freq_hz) = match self.class {
            MaterialClass::Dielectric => {
                let p = Properties::Dielectric { er: num("er", &self.er)?, tand: num("tand", &self.tand)? };
                let f = if self.freq.trim().is_empty() {
                    None
                } else {
                    let k = units::factor(&FREQ_UNITS, &self.freq_unit, None).unwrap_or(1.0);
                    Some(num("freq", &self.freq)? * k)
                };
                (p, f)
            }
            MaterialClass::Conductor => {
                (Properties::Conductor { sigma: num("sigma", &self.sigma)? * MS_PER_M }, None)
            }
        };
        let m = Material {
            id: self.id.clone(),
            name,
            properties,
            freq_hz,
            source: self.notes.trim().to_string(),
        };
        m.check().map_err(|message| {
            let field = match message.as_str() {
                s if s.starts_with("er") => "er",
                s if s.starts_with("tan d") => "tand",
                s if s.contains("frequency") || s.contains("causal") => "freq",
                s if s.contains("conductivity") => "sigma",
                _ => "",
            };
            err(field, message)
        })?;
        Ok(m)
    }
}

/// Why `name` cannot be used by the own material `id`, if it cannot: names are unique among the own materials
/// and differ from the library's (case and surrounding spaces ignored), so no dropdown shows two equal entries.
pub fn name_clash(name: &str, id: &str, own: &[Material]) -> Option<String> {
    let key = name.trim().to_lowercase();
    if materials::library().iter().any(|m| m.name.to_lowercase() == key) {
        return Some(format!("'{}' is the name of a built-in material", name.trim()));
    }
    own.iter()
        .any(|m| m.id != id && m.name.trim().to_lowercase() == key)
        .then(|| format!("there already is a material named '{}'", name.trim()))
}

/// An id for a new own material: `user:<n>` above all ids in use.
pub fn next_id(own: &[Material]) -> String {
    let n = own.iter().filter_map(|m| m.id.strip_prefix(OWN_PREFIX)?.parse::<u64>().ok()).max().unwrap_or(0);
    format!("{OWN_PREFIX}{}", n + 1)
}

/// A name not used yet, from `name`: "name (2)", "name (3)", ...
pub fn free_name(name: &str, own: &[Material]) -> String {
    let base = name.trim();
    (1..)
        .map(|k| if k == 1 { base.to_string() } else { format!("{base} ({k})") })
        .find(|n| name_clash(n, "", own).is_none())
        .unwrap_or_default()
}

/// A copy of a material (built-in or own) as a new own material.
pub fn duplicate(m: &Material, own: &[Material]) -> Draft {
    let mut d = Draft::of(m);
    d.id = next_id(own);
    d.is_new = true;
    d.name = free_name(&format!("{} (copy)", m.name), own);
    d
}

/// The file of exported materials.
#[derive(Debug, Serialize, Deserialize)]
pub struct MaterialFile {
    /// Always [`MaterialFile::FORMAT`]: tells the file apart from other JSON.
    pub format: String,
    pub version: u32,
    pub materials: Vec<Material>,
}

impl MaterialFile {
    pub const FORMAT: &'static str = "transverse-materials";

    pub fn new(materials: Vec<Material>) -> Self {
        Self { format: Self::FORMAT.into(), version: 1, materials }
    }
}

/// The result of an import: the materials to add (with new ids and free names) and what was skipped.
#[derive(Debug, Default, PartialEq)]
pub struct Imported {
    pub added: Vec<Material>,
    /// Name and reason of each material that was not taken.
    pub skipped: Vec<(String, String)>,
    /// Materials that were renamed because their name was taken: (old, new).
    pub renamed: Vec<(String, String)>,
}

/// Read an exported file: every usable material gets a new id and, on a clash, a new name.
pub fn import(text: &str, own: &[Material]) -> Result<Imported, String> {
    let file: MaterialFile = serde_json::from_str(text).map_err(|e| format!("not a material file: {e}"))?;
    if file.format != MaterialFile::FORMAT {
        return Err(format!("not a material file (format '{}')", file.format));
    }
    let mut out = Imported::default();
    let mut all = own.to_vec();
    for mut m in file.materials {
        m.id = next_id(&all);
        let name = free_name(&m.name, &all);
        if let Err(e) = m.check() {
            out.skipped.push((m.name.clone(), e));
            continue;
        }
        if name != m.name.trim() {
            out.renamed.push((m.name.clone(), name.clone()));
        }
        m.name = name;
        all.push(m.clone());
        out.added.push(m);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn own(id: &str, name: &str, er: f64) -> Material {
        Material {
            id: id.into(),
            name: name.into(),
            properties: Properties::Dielectric { er, tand: 0.01 },
            freq_hz: None,
            source: String::new(),
        }
    }

    #[test]
    fn a_draft_round_trips_and_reports_the_field_of_an_error() {
        let mut m = own("user:3", "House prepreg", 3.4);
        m.freq_hz = Some(2.4e9);
        m.source = "measured 2026".into();
        let d = Draft::of(&m);
        assert_eq!((d.freq.as_str(), d.freq_unit.as_str()), ("2.4", "GHz"));
        assert_eq!(d.to_material(std::slice::from_ref(&m)).unwrap(), m);
        let mut bad = d.clone();
        bad.er = "abc".into();
        assert_eq!(bad.to_material(&[]).unwrap_err().field, "er");
        bad.er = "0.5".into();
        assert_eq!(bad.to_material(&[]).unwrap_err().field, "er");
        let mut bad = d.clone();
        bad.freq = "0".into();
        assert_eq!(bad.to_material(&[]).unwrap_err().field, "freq");
        // an empty frequency: constant
        let mut constant = d.clone();
        constant.freq = " ".into();
        assert_eq!(constant.to_material(&[]).unwrap().freq_hz, None);
        // a conductor in MS/m
        let c = Draft::new("user:4".into(), MaterialClass::Conductor, None);
        assert_eq!(c.sigma, "58");
        let mut c = c;
        c.name = "Plated copper".into();
        assert_eq!(c.to_material(&[]).unwrap().properties, Properties::Conductor { sigma: 5.8e7 });
    }

    #[test]
    fn names_are_unique_and_differ_from_the_library() {
        let list = [own("user:1", "Prepreg A", 3.4)];
        assert!(name_clash("prepreg a ", "user:2", &list).is_some());
        assert!(name_clash("Prepreg A", "user:1", &list).is_none(), "its own name");
        assert!(name_clash("rogers ro4350b", "user:2", &list).unwrap().contains("built-in"));
        let mut d = Draft::new("user:2".into(), MaterialClass::Dielectric, None);
        d.name = "PREPREG A".into();
        assert_eq!(d.to_material(&list).unwrap_err().field, "name");
        assert_eq!(free_name("Prepreg A", &list), "Prepreg A (2)");
        assert_eq!(next_id(&list), "user:2");
        assert_eq!(next_id(&[]), "user:1");
        let copy = duplicate(materials::find("ro4350b").unwrap(), &list);
        assert_eq!(
            (copy.id.as_str(), copy.name.as_str(), copy.is_new),
            ("user:2", "Rogers RO4350B (copy)", true)
        );
        assert_eq!((copy.freq.as_str(), copy.freq_unit.as_str()), ("10", "GHz"));
    }

    #[test]
    fn import_gives_new_ids_renames_clashes_and_skips_bad_entries() {
        let list = vec![own("user:1", "Prepreg A", 3.4)];
        let file = MaterialFile::new(vec![
            own("user:1", "Prepreg A", 3.5),
            own("user:9", "Core B", 3.7),
            own("user:2", "Broken", 0.2),
        ]);
        let text = serde_json::to_string(&file).unwrap();
        let r = import(&text, &list).unwrap();
        let names: Vec<_> = r.added.iter().map(|m| (m.id.as_str(), m.name.as_str())).collect();
        assert_eq!(names, [("user:2", "Prepreg A (2)"), ("user:3", "Core B")]);
        assert_eq!(r.renamed, [("Prepreg A".to_string(), "Prepreg A (2)".to_string())]);
        assert_eq!(r.skipped.len(), 1);
        assert!(import("{}", &list).is_err());
        assert!(import(r#"{"format": "other", "version": 1, "materials": []}"#, &list).is_err());
    }
}
