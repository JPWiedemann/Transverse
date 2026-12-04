//! The material fields of a form: picking a material fills and locks the number fields it controls; "Custom"
//! unlocks them and keeps the values shown.

use transverse_core::units::format_g;
use transverse_lines::materials::{self, CUSTOM};
use transverse_lines::model::{LineModel, ParamKind, ParamSpec};

use crate::form::{FieldState, FormState, factor};

/// The name a material field shows for an id.
pub fn material_label(id: &str) -> &'static str {
    materials::find(id).map_or("Custom", |m| m.name)
}

impl FormState {
    /// Pick a material in a material field: a library material writes its values into the fields it controls
    /// (in their display units); "Custom" leaves them as they are. An unknown id or one of another class is
    /// ignored.
    pub fn pick_material(&mut self, model: &dyn LineModel, key: &str, id: &str) {
        let Some(spec) = model.params().iter().find(|s| s.key == key) else { return };
        let ParamKind::Material { class, fields } = spec.kind else { return };
        let material = match materials::find(id) {
            Some(m) if m.class() == class => Some(m),
            Some(_) => return,
            None if id == CUSTOM => None,
            None => return,
        };
        self.fields.insert(spec.key, FieldState::Material(id.to_string()));
        let Some(m) = material else { return };
        for (field, v) in fields.iter().zip(m.properties.values()) {
            let Some(target) = model.params().iter().find(|s| s.key == *field) else { continue };
            if let Some(FieldState::Quantity { text, unit }) = self.fields.get_mut(target.key) {
                let f = factor(target, unit, None).unwrap_or(1.0);
                *text = format_g(v / f);
            }
        }
    }

    /// Whether a field is set by a picked material (and so cannot be edited).
    pub fn locked(&self, model: &dyn LineModel, key: &str) -> bool {
        model.params().iter().any(|s| match s.kind {
            ParamKind::Material { fields, .. } => {
                fields.contains(&key)
                    && matches!(self.fields.get(s.key), Some(FieldState::Material(id)) if id != CUSTOM)
            }
            _ => false,
        })
    }
}

/// The material field that controls a number field, if any.
pub fn controlling_field(model: &dyn LineModel, key: &str) -> Option<&'static ParamSpec> {
    model
        .params()
        .iter()
        .find(|s| matches!(s.kind, ParamKind::Material { fields, .. } if fields.contains(&key)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form::SavedField;
    use std::collections::BTreeMap;
    use transverse_lines::planar::{PlanarLine, PlanarParams};

    fn text(f: &FormState, k: &str) -> String {
        match &f.fields[k] {
            FieldState::Quantity { text, .. } => text.clone(),
            other => panic!("{k}: {other:?}"),
        }
    }

    #[test]
    fn picking_fills_and_locks_and_custom_keeps_the_values() {
        let m = PlanarLine;
        let mut f = FormState::new(&m);
        assert_eq!(f.fields["mat2"], FieldState::Material(CUSTOM.into()));
        assert!(!f.locked(&m, "er2"));
        f.pick_material(&m, "mat2", "ro4003c");
        assert_eq!((text(&f, "er2"), text(&f, "tand2")), ("3.55".into(), "0.0027".into()));
        assert!(f.locked(&m, "er2") && f.locked(&m, "tand2") && !f.locked(&m, "er1"));
        // the conductivity is shown in MS/m
        f.pick_material(&m, "mat_cond", "gold");
        assert_eq!(text(&f, "sigma"), "41");
        let p = PlanarParams::from_set(&f.to_params(&m).unwrap()).unwrap();
        assert_eq!((p.er2, p.sigma, p.materials.lower.as_str()), (3.55, 4.1e7, "ro4003c"));
        // back to custom: unlocked, the values stay
        f.pick_material(&m, "mat2", CUSTOM);
        assert!(!f.locked(&m, "er2"));
        assert_eq!(text(&f, "er2"), "3.55");
        // wrong class and unknown ids change nothing
        let before = f.clone();
        f.pick_material(&m, "mat2", "copper");
        f.pick_material(&m, "mat2", "unobtainium");
        f.pick_material(&m, "w", "ro4003c");
        assert_eq!(f, before);
        assert_eq!(controlling_field(&m, "tand1").map(|s| s.key), Some("mat1"));
        assert!(controlling_field(&m, "w").is_none());
    }

    #[test]
    fn saved_materials_load_with_the_current_library_values() {
        let m = PlanarLine;
        let mut f = FormState::new(&m);
        f.pick_material(&m, "mat1", "rt5880");
        let mut saved = f.to_saved();
        assert_eq!(saved["mat1"].material.as_deref(), Some("rt5880"));
        // a stale value in the file is replaced by the library's
        saved.insert("er1".into(), SavedField { value: Some("9".into()), ..Default::default() });
        let mut g = FormState::new(&m);
        g.load_saved(&m, &saved);
        assert_eq!(g, f);
        // an id that is gone (or of the wrong class) leaves the field on custom
        let mut bad = BTreeMap::new();
        bad.insert("mat1".to_string(), SavedField { material: Some("gone".into()), ..Default::default() });
        bad.insert(
            "mat_cond".to_string(),
            SavedField { material: Some("rt5880".into()), ..Default::default() },
        );
        let mut h = FormState::new(&m);
        h.load_saved(&m, &bad);
        assert_eq!(h, FormState::new(&m));
    }

    #[test]
    fn the_label_is_the_name_or_custom() {
        assert_eq!(material_label(CUSTOM), "Custom");
        assert_eq!(material_label("ro4350b"), "Rogers RO4350B");
    }
}
