//! Names and ids of own materials: names are unique and differ from the library's, ids count up.

use crate::materials::{self, Material, OWN_PREFIX};

use super::Draft;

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
