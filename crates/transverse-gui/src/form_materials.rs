//! The material fields of a form: picking a material fills and locks the number fields it controls; "Custom"
//! unlocks them and keeps the values shown. A dielectric shows its values at the frequency typed in the form
//! (the values the analysis uses), and follows when that frequency changes.

use transverse_core::units::{format_g, format_sig, parse_number};
use transverse_lines::materials::{self, CUSTOM, Material, MaterialClass, Properties};
use transverse_lines::model::{LineModel, ParamKind, ParamSpec, ParamValue};

use crate::form::{FieldState, FormState, factor};

/// Significant digits of the er and tan d a picked dielectric shows (the analysis uses the exact values).
pub const DIELECTRIC_DIGITS: usize = 3;

/// The frequency field of a line type.
fn frequency_spec(model: &dyn LineModel) -> Option<&'static ParamSpec> {
    model.params().iter().find(|s| matches!(s.kind, ParamKind::Frequency { .. }))
}

impl FormState {
    /// A material by id: from the library or the user's own.
    pub fn lookup(&self, id: &str) -> Option<&Material> {
        materials::find(id).or_else(|| self.own_materials.iter().find(|m| m.id == id))
    }

    /// The name a material field shows for an id ("Custom" for none).
    pub fn material_label(&self, id: &str) -> String {
        self.lookup(id).map_or("Custom".into(), |m| m.name.clone())
    }

    /// The parameter value of a material field: the id, or for an own material its whole definition (the
    /// solver does not know the user's materials).
    pub fn material_value(&self, id: &str) -> ParamValue {
        match self.own_materials.iter().find(|m| m.id == id) {
            Some(m) => ParamValue::Material(Box::new(m.clone())),
            None => ParamValue::Text(id.to_string()),
        }
    }

    /// Replace the user's own materials. A field whose material is gone falls back to "Custom" and keeps the
    /// values it shows; the others show the new values.
    pub fn set_own_materials(&mut self, model: &dyn LineModel, own: Vec<Material>) {
        self.own_materials = own;
        let gone: Vec<&'static str> = model
            .params()
            .iter()
            .filter(|s| matches!(self.fields.get(s.key), Some(FieldState::Material(id)) if self.lookup(id).is_none()))
            .map(|s| s.key)
            .collect();
        for key in gone {
            self.fields.insert(key, FieldState::Material(CUSTOM.into()));
        }
        self.refresh_materials(model);
    }

    /// The labels of the material fields that show the material `id` (shown or not).
    pub fn fields_using(&self, model: &dyn LineModel, id: &str) -> Vec<&'static ParamSpec> {
        model
            .params()
            .iter()
            .filter(|s| matches!(self.fields.get(s.key), Some(FieldState::Material(m)) if m == id))
            .collect()
    }

    /// The values typed in the fields a material field controls, as the properties of a new material (for "Save
    /// as material"); `None` if one of them is no number.
    pub fn typed_properties(&self, model: &dyn LineModel, key: &str) -> Option<Properties> {
        let spec = model.params().iter().find(|s| s.key == key)?;
        let ParamKind::Material { class, fields } = spec.kind else { return None };
        let value = |field: &str| {
            let target = model.params().iter().find(|s| s.key == field)?;
            let Some(FieldState::Quantity { text, unit }) = self.fields.get(target.key) else { return None };
            Some(parse_number(text)? * factor(target, unit, None)?)
        };
        match class {
            MaterialClass::Dielectric => {
                Some(Properties::Dielectric { er: value(fields[0])?, tand: value(fields[1])? })
            }
            MaterialClass::Conductor => Some(Properties::Conductor { sigma: value(fields[0])? }),
        }
    }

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
        match self.lookup(id) {
            Some(m) if m.class() == class => {}
            None if id == CUSTOM => {}
            _ => return,
        }
        self.fields.insert(spec.key, FieldState::Material(id.to_string()));
        self.refresh_materials(model);
    }

    /// Write the values of every picked material at the typed frequency into the fields it controls
    /// (the stated values while the frequency is no number). Called after every change of the form.
    pub fn refresh_materials(&mut self, model: &dyn LineModel) {
        let f = self.frequency(model);
        for spec in model.params() {
            let ParamKind::Material { class, fields } = spec.kind else { continue };
            let Some(FieldState::Material(id)) = self.fields.get(spec.key) else { continue };
            let Some(values) = self.lookup(id).map(|m| m.values_at(f)) else { continue };
            // a dielectric's values come from a model at the frequency: three significant digits
            let show = |v: f64| match class {
                MaterialClass::Dielectric => format_sig(v, DIELECTRIC_DIGITS),
                MaterialClass::Conductor => format_g(v),
            };
            for (field, v) in fields.iter().zip(values) {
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

    /// The class of the picked material that sets a field, if one does.
    fn locking_class(&self, model: &dyn LineModel, key: &str) -> Option<MaterialClass> {
        let spec = controlling_field(model, key)?;
        let Some(FieldState::Material(id)) = self.fields.get(spec.key) else { return None };
        self.lookup(id).map(|m| m.class())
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
        assert_eq!((p.sigma, p.materials.lower.id()), (4.1e7, "ro4003c"));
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
    fn own_materials_are_picked_sent_inline_and_fall_back_to_custom_when_gone() {
        use transverse_lines::model::ParamValue;
        let m = PlanarLine;
        let mut f = FormState::new(&m);
        assert_eq!(f.material_label(CUSTOM), "Custom");
        assert_eq!(f.material_label("ro4350b"), "Rogers RO4350B");
        let own = Material {
            id: "user:1".into(),
            name: "House prepreg".into(),
            properties: Properties::Dielectric { er: 3.4, tand: 0.004 },
            freq_hz: None,
            source: String::new(),
        };
        f.set_own_materials(&m, vec![own.clone()]);
        f.pick_material(&m, "mat1", "user:1");
        assert_eq!((text(&f, "er1"), text(&f, "tand1")), ("3.40".into(), "0.00400".into()));
        assert_eq!(f.material_label("user:1"), "House prepreg");
        assert_eq!(f.fields_using(&m, "user:1").iter().map(|s| s.key).collect::<Vec<_>>(), ["mat1"]);
        let set = f.to_params(&m).unwrap();
        assert_eq!(set.get("mat1"), Some(ParamValue::Material(Box::new(own.clone()))));
        let p = PlanarParams::from_set(&set).unwrap();
        assert_eq!((p.er1, p.materials.upper.name()), (3.4, Some("House prepreg")));
        // an edit of the material shows at once
        let mut changed = own.clone();
        changed.properties = Properties::Dielectric { er: 3.3, tand: 0.004 };
        f.set_own_materials(&m, vec![changed]);
        assert_eq!(text(&f, "er1"), "3.30");
        // deleted: custom, with the values it showed
        f.set_own_materials(&m, Vec::new());
        assert_eq!(f.fields["mat1"], FieldState::Material(CUSTOM.into()));
        assert_eq!(text(&f, "er1"), "3.30");
        assert!(!f.locked(&m, "er1"));
    }

    #[test]
    fn typed_values_become_the_properties_of_a_new_material() {
        let m = PlanarLine;
        let f = FormState::new(&m);
        assert_eq!(f.typed_properties(&m, "mat2"), Some(Properties::Dielectric { er: 3.66, tand: 0.02 }));
        assert_eq!(f.typed_properties(&m, "mat_cond"), Some(Properties::Conductor { sigma: 5.8e7 }));
        assert_eq!(f.typed_properties(&m, "w"), None);
    }
}
