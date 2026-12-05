//! The materials: the library, the search of the dropdowns, and the material dialog (its draft logic lives in
//! `transverse_lines::materials::draft`, shared with the desktop app).

use serde::Serialize;
use transverse_lines::materials::draft::{self, Draft, WidebandEntry};
use transverse_lines::materials::{Material, MaterialClass, Properties};
use wasm_bindgen::prelude::*;

use crate::{js_err, json};

fn own_of(own_json: &str) -> Result<Vec<Material>, JsError> {
    serde_json::from_str(own_json).map_err(|e| JsError::new(&format!("invalid materials: {e}")))
}

fn draft_of_json(draft_json: &str) -> Result<Draft, JsError> {
    serde_json::from_str(draft_json).map_err(|e| JsError::new(&format!("invalid draft: {e}")))
}

fn class_of(class: &str) -> Result<MaterialClass, JsError> {
    match class {
        "dielectric" => Ok(MaterialClass::Dielectric),
        "conductor" => Ok(MaterialClass::Conductor),
        _ => Err(JsError::new(&format!("unknown material class '{class}'"))),
    }
}

/// The built-in materials (`Material` list: `{id, name, properties: {Dielectric: {er, tand}} | {Conductor:
/// {sigma}}, freq_hz, source}`), for the material dropdowns of the form.
#[wasm_bindgen]
pub fn materials() -> Result<String, JsError> {
    json(transverse_lines::materials::library())
}

/// A material of the frontend (library or own), as JSON.
pub(crate) fn material_of(material_json: &str) -> Result<Material, JsError> {
    serde_json::from_str(material_json).map_err(|e| JsError::new(&format!("invalid material: {e}")))
}

/// The values of a material (JSON, as [`materials`] lists them or an own one) at the frequency `f_hz` (stated
/// values for `undefined`), in the order of the fields a material field controls (`[er, tan d]` or `[sigma]`).
#[wasm_bindgen]
pub fn material_values(material_json: &str, f_hz: Option<f64>) -> Result<Vec<f64>, JsError> {
    Ok(material_of(material_json)?.values_at(f_hz))
}

/// Why a material (JSON) cannot be used, `undefined` if it can: the checks the solver makes of an own material.
#[wasm_bindgen]
pub fn material_check(material_json: &str) -> Result<Option<String>, JsError> {
    Ok(material_of(material_json)?.check().err())
}

/// The materials of a class (`"dielectric"`, `"conductor"`) among the own ones (`own_json`, a list) and the
/// library that match a query, best first, and whether "Custom" matches too: `{custom: bool, ids: [string]}` (the
/// fuzzy search of the desktop app): by name for an empty query, else best first and by name among equal matches.
#[wasm_bindgen]
pub fn material_search(class: &str, query: &str, own_json: &str) -> Result<String, JsError> {
    use transverse_lines::materials::{custom_matches, search_sorted};
    let class = class_of(class)?;
    let own = own_of(own_json)?;
    #[derive(Serialize)]
    struct Found<'a> {
        custom: bool,
        ids: Vec<&'a str>,
    }
    let ids = search_sorted(&own, class, query).into_iter().map(|m| m.id.as_str()).collect();
    json(&Found { custom: custom_matches(query), ids })
}

/// A short description of a material's values ("er 3.66, tan d 0.0037 at 10 GHz", "table, 5 rows, ...").
#[wasm_bindgen]
pub fn material_summary(material_json: &str) -> Result<String, JsError> {
    Ok(material_of(material_json)?.summary())
}

/// A metal's permeability in a few words ("1", "5.7 below 2.5 GHz, 1.4 above (Landau-Lifshits, ...)").
#[wasm_bindgen]
pub fn permeability_text(mu_json: &str) -> Result<String, JsError> {
    let mu: transverse_core::surface::Permeability =
        serde_json::from_str(mu_json).map_err(|e| JsError::new(&format!("invalid permeability: {e}")))?;
    Ok(transverse_lines::materials::permeability_text(&mu))
}

/// The curves of a dielectric for the preview (`{f, er, tand, table}`, frequencies in Hz), `null` for a metal.
#[wasm_bindgen]
pub fn material_curves(material_json: &str) -> Result<String, JsError> {
    json(&transverse_lines::materials::curves(&material_of(material_json)?))
}

/// Notes on a dielectric's model at the analysis frequency (a list of texts).
#[wasm_bindgen]
pub fn material_notes(material_json: &str, f_hz: Option<f64>) -> Result<String, JsError> {
    json(&transverse_lines::materials::notes(&material_of(material_json)?, f_hz))
}

/// The draft of a material (JSON) for the editor.
#[wasm_bindgen]
pub fn draft_of(material_json: &str) -> Result<String, JsError> {
    json(&Draft::of(&material_of(material_json)?))
}

/// The draft of a new own material of a class, with the given properties (JSON) or typical ones.
#[wasm_bindgen]
pub fn draft_new(id: &str, class: &str, properties_json: Option<String>) -> Result<String, JsError> {
    let properties: Option<Properties> = match properties_json {
        Some(p) => Some(serde_json::from_str(&p).map_err(js_err)?),
        None => None,
    };
    json(&Draft::new(id.to_string(), class_of(class)?, properties))
}

/// The material a draft describes, checked against the own materials: `{material}` or `{error: {field,
/// message}}`.
#[wasm_bindgen]
pub fn draft_to_material(draft_json: &str, own_json: &str) -> Result<String, JsError> {
    #[derive(Serialize)]
    #[serde(rename_all = "lowercase")]
    enum Out {
        Material(Material),
        Error(draft::DraftError),
    }
    let out = match draft_of_json(draft_json)?.to_material(&own_of(own_json)?) {
        Ok(m) => Out::Material(m),
        Err(e) => Out::Error(e),
    };
    json(&out)
}

/// Whether a draft describes a material as it is saved (no unsaved changes).
#[wasm_bindgen]
pub fn draft_describes(draft_json: &str, material_json: &str) -> Result<bool, JsError> {
    Ok(draft_of_json(draft_json)?.describes(&material_of(material_json)?))
}

/// The material a draft stands for, for the preview (no name needed), `null` if it is not valid.
#[wasm_bindgen]
pub fn draft_preview(draft_json: &str) -> Result<String, JsError> {
    json(&draft_of_json(draft_json)?.preview())
}

/// eps_inf and delta_eps of the Djordjevic-Sarkar model through a draft's point: `{eps_inf, delta, f1, f2}` or
/// `null`.
#[wasm_bindgen]
pub fn draft_derived(draft_json: &str) -> Result<String, JsError> {
    json(&draft_of_json(draft_json)?.derived())
}

/// The draft with the Djordjevic-Sarkar model entered the other way (`"Point"` or `"Parameters"`).
#[wasm_bindgen]
pub fn draft_set_entry(draft_json: &str, entry: &str) -> Result<String, JsError> {
    let mut d = draft_of_json(draft_json)?;
    let entry: WidebandEntry =
        serde_json::from_value(serde_json::Value::String(entry.into())).map_err(js_err)?;
    d.set_entry(entry);
    json(&d)
}

/// Pasted table rows into a draft: `{draft, note}`.
#[wasm_bindgen]
pub fn draft_paste(draft_json: &str, text: &str) -> Result<String, JsError> {
    #[derive(Serialize)]
    struct Out {
        draft: Draft,
        note: String,
    }
    let mut draft = draft_of_json(draft_json)?;
    let note = draft.paste_rows(text);
    json(&Out { draft, note })
}

/// A copy of a material as a new own draft (new id, free name).
#[wasm_bindgen]
pub fn draft_duplicate(material_json: &str, own_json: &str) -> Result<String, JsError> {
    json(&draft::duplicate(&material_of(material_json)?, &own_of(own_json)?))
}

/// The id of the next own material.
#[wasm_bindgen]
pub fn material_next_id(own_json: &str) -> Result<String, JsError> {
    Ok(draft::next_id(&own_of(own_json)?))
}

/// The text of an export file of the own materials.
#[wasm_bindgen]
pub fn materials_export(own_json: &str) -> Result<String, JsError> {
    serde_json::to_string_pretty(&draft::MaterialFile::new(own_of(own_json)?)).map_err(js_err)
}

/// Read an export file: `{added, skipped: [[name, why]], renamed: [[old, new]]}`; an error for a file that is no
/// material file.
#[wasm_bindgen]
pub fn materials_import(text: &str, own_json: &str) -> Result<String, JsError> {
    json(&draft::import(text, &own_of(own_json)?).map_err(js_err)?)
}
