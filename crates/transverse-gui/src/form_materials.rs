//! The material fields of a form: picking a material fills and locks the number fields it controls; "Custom"
//! unlocks them and keeps the values shown. A dielectric shows its values at the frequency typed in the form
//! (the values the analysis uses), and follows when that frequency changes.

use transverse_core::units::{format_g, format_sig, parse_number};
use transverse_lines::materials::{self, CUSTOM, MaterialClass};
use transverse_lines::model::{LineModel, ParamKind, ParamSpec};

use crate::form::{FieldState, FormState, factor};

/// Significant digits of the er and tan d a picked dielectric shows (the analysis uses the exact values).
pub const DIELECTRIC_DIGITS: usize = 3;

/// The name a material field shows for an id.
pub fn material_label(id: &str) -> &'static str {
    materials::find(id).map_or("Custom", |m| m.name)
}

/// The frequency field of a line type.
fn frequency_spec(model: &dyn LineModel) -> Option<&'static ParamSpec> {
    model.params().iter().find(|s| matches!(s.kind, ParamKind::Frequency { .. }))
}

impl FormState {
    /// The frequency typed in the form [Hz], if its text is a number.
    pub fn frequency(&self, model: &dyn LineModel) -> Option<f64> {
        let spec = frequency_spec(model)?;
        let Some(FieldState::Quantity { text, unit }) = self.fields.get(spec.key) else { return None };
        Some(parse_number(text)? * factor(spec, unit, None)?)
    }

    /// The frequency as its field shows it, e.g. "2.4 GHz", if its text is a number.
    pub fn frequency_text(&self, model: &dyn LineModel) -> Option<String> {
        let spec = frequency_spec(model)?;
        let Some(FieldState::Quantity { text, unit }) = self.fields.get(spec.key) else { return None };
        parse_number(text).map(|v| format!("{} {unit}", format_g(v)))
    }

    /// Pick a material in a material field: a library material writes its values into the fields it controls
    /// (in their display units); "Custom" leaves them as they are. An unknown id or one of another class is
    /// ignored.
    pub fn pick_material(&mut self, model: &dyn LineModel, key: &str, id: &str) {
        let Some(spec) = model.params().iter().find(|s| s.key == key) else { return };
        let ParamKind::Material { class, .. } = spec.kind else { return };
        match materials::find(id) {
            Some(m) if m.class() == class => {}
            None if id == CUSTOM => {}
            _ => return,
        }
        self.fields.insert(spec.key, FieldState::Material(id.to_string()));
        self.refresh_materials(model);
    }

    /// Write the values of every picked library material at the typed frequency into the fields it controls
    /// (the stated values while the frequency is no number). Called after every change of the form.
    pub fn refresh_materials(&mut self, model: &dyn LineModel) {
        let f = self.frequency(model);
        for spec in model.params() {
            let ParamKind::Material { class, fields } = spec.kind else { continue };
            let Some(FieldState::Material(id)) = self.fields.get(spec.key) else { continue };
            let Some(m) = materials::find(id) else { continue };
            // a dielectric's values come from a model at the frequency: three significant digits
            let show = |v: f64| match class {
                MaterialClass::Dielectric => format_sig(v, DIELECTRIC_DIGITS),
                MaterialClass::Conductor => format_g(v),
            };
            for (field, v) in fields.iter().zip(m.values_at(f)) {
                let Some(target) = model.params().iter().find(|s| s.key == *field) else { continue };
                if let Some(FieldState::Quantity { text, unit }) = self.fields.get_mut(target.key) {
                    let shown = show(v / factor(target, unit, None).unwrap_or(1.0));
                    if *text != shown {
                        *text = shown;
                    }
                }
            }
        }
    }

    /// Whether a field is set by a picked material (and so cannot be edited).
    pub fn locked(&self, model: &dyn LineModel, key: &str) -> bool {
        self.locking_class(model, key).is_some()
    }

    /// Whether a field shows the value of a dielectric at the typed frequency (which the form then names).
    pub fn at_frequency(&self, model: &dyn LineModel, key: &str) -> bool {
        self.locking_class(model, key) == Some(MaterialClass::Dielectric)
    }

    /// The class of the picked library material that sets a field, if one does.
    fn locking_class(&self, model: &dyn LineModel, key: &str) -> Option<MaterialClass> {
        let spec = controlling_field(model, key)?;
        let Some(FieldState::Material(id)) = self.fields.get(spec.key) else { return None };
        materials::find(id).map(|m| m.class())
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
        // at the 1 GHz of the form, not the 10 GHz of the data sheet
        let ro = materials::find("ro4003c").unwrap().values_at(Some(1e9));
        assert_eq!((text(&f, "er2"), text(&f, "tand2")), ("3.56".into(), "0.00270".into()));
        assert_eq!(text(&f, "er2"), format_sig(ro[0], 3));
        assert!(f.at_frequency(&m, "er2") && f.at_frequency(&m, "tand2"));
        assert!(f.locked(&m, "er2") && f.locked(&m, "tand2") && !f.locked(&m, "er1"));
        // the conductivity is shown in MS/m
        f.pick_material(&m, "mat_cond", "gold");
        assert_eq!(text(&f, "sigma"), "41");
        let p = PlanarParams::from_set(&f.to_params(&m).unwrap()).unwrap();
        // the analysis takes the exact values of the material, not the three digits shown
        assert_eq!(p.er2, ro[0]);
        assert_eq!((p.sigma, p.materials.lower.as_str()), (4.1e7, "ro4003c"));
        assert!(!f.at_frequency(&m, "sigma") && f.locked(&m, "sigma"));
        assert_eq!(f.frequency_text(&m).as_deref(), Some("1 GHz"));
        // a new frequency moves the shown values; while it is no number, no frequency is named
        let Some(FieldState::Quantity { text: ft, .. }) = f.fields.get_mut("f") else { panic!() };
        *ft = "10".into();
        f.refresh_materials(&m);
        assert_eq!((text(&f, "er2"), text(&f, "tand2")), ("3.55".into(), "0.00270".into()));
        assert_eq!(f.frequency_text(&m).as_deref(), Some("10 GHz"));
        let Some(FieldState::Quantity { text: ft, .. }) = f.fields.get_mut("f") else { panic!() };
        *ft = "abc".into();
        assert_eq!(f.frequency_text(&m), None);
        // back to custom: unlocked, the values stay
        f.pick_material(&m, "mat2", CUSTOM);
        assert!(!f.locked(&m, "er2") && !f.at_frequency(&m, "er2"));
        let kept = text(&f, "er2");
        f.refresh_materials(&m);
        assert_eq!(text(&f, "er2"), kept, "custom values do not follow the frequency");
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
