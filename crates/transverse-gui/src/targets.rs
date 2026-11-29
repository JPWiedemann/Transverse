//! The synthesis target values as typed: one for each quantity (Z0, Zdiff, Zcomm), so that choosing another kind of
//! line or of search keeps what was typed for each.

use std::collections::BTreeMap;

use serde_json::Value;
use transverse_lines::model::SynthTarget;

/// Under this name in the settings of a line type.
const KEY: &str = "targets";

#[derive(Clone, Debug, Default)]
pub struct TargetValues(BTreeMap<String, String>);

fn default_value(quantity: &str) -> &'static str {
    match quantity {
        "Zdiff" => "100",
        "Zcomm" => "30",
        _ => "35",
    }
}

impl TargetValues {
    /// The text of `quantity`, to show and edit.
    pub fn text(&mut self, quantity: &str) -> &mut String {
        self.0.entry(quantity.to_string()).or_insert_with(|| default_value(quantity).to_string())
    }

    /// From the saved settings. Older ones had one value for the first target (`z_target`) and one for the second
    /// (`z_second`): they belong to the quantities of the target that was chosen then (`chosen`).
    pub fn load(saved: &BTreeMap<String, Value>, chosen: Option<&SynthTarget>) -> Self {
        let mut out = Self::default();
        if let Some(map) = saved.get(KEY).and_then(Value::as_object) {
            for (quantity, text) in map {
                if let Some(text) = text.as_str() {
                    out.0.insert(quantity.clone(), text.to_string());
                }
            }
            return out;
        }
        let old = |key: &str| saved.get(key).and_then(Value::as_str);
        if let Some(text) = old("z_target") {
            *out.text(chosen.map_or("Z0", |t| t.quantity)) = text.to_string();
        }
        if let Some(text) = old("z_second") {
            *out.text(chosen.and_then(|t| t.second).unwrap_or("Zcomm")) = text.to_string();
        }
        out
    }

    pub fn save(&self, into: &mut BTreeMap<String, Value>) {
        into.remove("z_target");
        into.remove("z_second");
        let map = self.0.iter().map(|(k, v)| (k.clone(), Value::from(v.clone()))).collect();
        into.insert(KEY.into(), Value::Object(map));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use transverse_lines::model::LineModel;
    use transverse_lines::planar::PlanarLine;

    fn target(id: &str) -> Option<&'static SynthTarget> {
        PlanarLine.synth_targets().iter().find(|t| t.id == id)
    }

    #[test]
    fn every_quantity_keeps_its_own_value_through_the_settings() {
        let mut values = TargetValues::default();
        assert_eq!((values.text("Z0").clone(), values.text("Zdiff").clone()), ("35".into(), "100".into()));
        *values.text("Z0") = "50".into();
        *values.text("Zdiff") = "90".into();
        *values.text("Zcomm") = "28".into();
        let mut saved = BTreeMap::new();
        values.save(&mut saved);
        let mut back = TargetValues::load(&saved, target("w"));
        for (quantity, want) in [("Z0", "50"), ("Zdiff", "90"), ("Zcomm", "28")] {
            assert_eq!(back.text(quantity), want);
        }
    }

    #[test]
    fn the_single_value_of_older_settings_goes_to_the_quantity_it_was_for() {
        let old: BTreeMap<String, Value> =
            [("z_target".into(), Value::from("100")), ("z_second".into(), Value::from("31"))].into();
        let mut pair = TargetValues::load(&old, target("d"));
        assert_eq!((pair.text("Zdiff").clone(), pair.text("Z0").clone()), ("100".into(), "35".into()));
        assert_eq!(pair.text("Zcomm"), "31");
        let mut single = TargetValues::load(&old, target("w"));
        assert_eq!((single.text("Z0").clone(), single.text("Zdiff").clone()), ("100".into(), "100".into()));
        // saving removes the old names
        let mut saved = old.clone();
        single.save(&mut saved);
        assert_eq!(saved.keys().collect::<Vec<_>>(), [KEY]);
    }
}
