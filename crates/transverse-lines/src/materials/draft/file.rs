//! The file of exported materials, and importing one.

use crate::materials::Material;
use serde::{Deserialize, Serialize};

use super::names::{free_name, next_id};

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
#[derive(Debug, Default, PartialEq, Serialize)]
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
