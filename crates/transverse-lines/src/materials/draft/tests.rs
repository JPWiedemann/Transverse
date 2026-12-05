use crate::materials::{self, Material, MaterialClass, Properties};
use transverse_core::dielectric::{MultiDebye, Pole, Table, TableRow};

use super::*;

fn own(id: &str, name: &str, er: f64) -> Material {
    Material {
        id: id.into(),
        name: name.into(),
        properties: Properties::dielectric(er, 0.01),
        freq_hz: None,
        source: String::new(),
    }
}

fn named(properties: Properties, freq_hz: Option<f64>) -> Material {
    Material {
        id: "user:3".into(),
        name: "House prepreg".into(),
        properties,
        freq_hz,
        source: "measured".into(),
    }
}

#[test]
fn every_model_round_trips_through_its_draft() {
    let debye =
        MultiDebye { eps_inf: 3.2, poles: vec![Pole { delta: 0.4, f: 2e8 }, Pole { delta: 0.2, f: 5e9 }] };
    let row = |f: f64, er: f64, tand: f64| TableRow { f, er, tand };
    let table = Table::new(vec![row(1e8, 3.7, 0.01), row(1e9, 3.6, 0.012), row(1e10, 3.5, 0.015)]);
    for m in [
        named(Properties::dielectric(3.4, 0.01), None),
        named(Properties::dielectric(3.4, 0.01), Some(2.4e9)),
        named(Properties::Dielectric { er: 3.4, tand: 0.01, band: Some([1e6, 1e11]) }, Some(2.4e9)),
        named(Properties::Debye(debye), None),
        named(Properties::Table(table), None),
        named(Properties::conductor(4.1e7), None),
    ] {
        let d = Draft::of(&m);
        assert_eq!(d.to_material(std::slice::from_ref(&m)).unwrap(), m, "{:?}", d.model);
    }
    let d = Draft::of(&named(Properties::dielectric(3.4, 0.01), Some(2.4e9)));
    assert_eq!((d.model, d.freq.as_str(), d.freq_unit.as_str()), (Model::Wideband, "2.4", "GHz"));
    // a table typed in GHz comes back in MHz: still the same material, no unsaved changes
    let mut t = Draft { model: Model::Table, row_unit: "GHz".into(), ..d.clone() };
    t.rows = vec![["0.1", "3.7", "0.01"].map(String::from), ["1", "3.6", "0.01"].map(String::from)];
    let saved = t.to_material(&[]).unwrap();
    assert_ne!(Draft::of(&saved), t);
    assert!(t.describes(&saved) && Draft::of(&saved).describes(&saved));
    assert!(!Draft { er: "3.5".into(), ..d.clone() }.describes(&d.to_material(&[]).unwrap()));
    assert_eq!((d.band[0].0.as_str(), d.band[0].1.as_str(), d.band[1].0.as_str()), ("1", "kHz", "1000"));
}

#[test]
fn errors_name_their_field_and_row() {
    let d = Draft::of(&named(Properties::dielectric(3.4, 0.01), Some(2.4e9)));
    let field = |d: Draft| d.to_material(&[]).unwrap_err().field;
    assert_eq!(field(Draft { er: "abc".into(), ..d.clone() }), "er");
    assert_eq!(field(Draft { er: "0.5".into(), ..d.clone() }), "er");
    assert_eq!(field(Draft { freq: "0".into(), ..d.clone() }), "freq");
    assert_eq!(
        field(Draft { band: [("1".into(), "GHz".into()), ("1".into(), "MHz".into())], ..d.clone() }),
        "band"
    );
    assert_eq!(field(Draft { name: " ".into(), ..d.clone() }), "name");
    // a table: the row is named
    let mut t = Draft { model: Model::Table, ..d.clone() };
    t.rows[1][1] = "x".into();
    let e = t.to_material(&[]).unwrap_err();
    assert_eq!((e.field, e.message.as_str()), ("rows", "row 2: 'x' is not a number"));
    t.rows.truncate(1);
    t.rows[0][1] = "4".into();
    assert!(t.to_material(&[]).unwrap_err().message.contains("two rows"));
    let mut p = Draft { model: Model::Debye, ..d.clone() };
    p.poles[0][0] = "-1".into();
    let e = p.to_material(&[]).unwrap_err();
    assert_eq!((e.field, e.message.as_str()), ("poles", "pole 1: the step must be above 0"));
    // constant: no frequency
    let c = Draft { model: Model::Constant, ..d };
    assert_eq!(c.to_material(&[]).unwrap().freq_hz, None);
    // a conductor in MS/m
    let mut m = Draft::new("user:4".into(), MaterialClass::Conductor, None);
    assert_eq!(m.sigma, "58");
    m.name = "Plated copper".into();
    assert_eq!(m.to_material(&[]).unwrap().properties, Properties::conductor(5.8e7));
    // with a constant permeability, and a bad one
    m.mu = "3".into();
    let mu = |m: &Draft| match m.to_material(&[]).unwrap().properties {
        Properties::Conductor { mu, .. } => mu,
        _ => unreachable!(),
    };
    assert_eq!(mu(&m), Permeability::Constant(3.0));
    assert_eq!(field(Draft { mu: "0.5".into(), ..m.clone() }), "mu");
    assert_eq!(field(Draft { mu: "x".into(), ..m.clone() }), "mu");
}

#[test]
fn a_frequency_dependent_permeability_is_kept_until_a_value_is_typed() {
    let nickel = crate::materials::find("nickel_p").unwrap();
    let mut d = duplicate(nickel, &[]);
    assert!(d.mu.is_empty() && d.mu_model.is_some());
    let kept = d.to_material(&[]).unwrap();
    assert_eq!(kept.properties, nickel.properties);
    d.mu = "2".into();
    let typed = d.to_material(&[]).unwrap();
    assert_eq!(typed.properties.metal().unwrap().mu, Permeability::Constant(2.0));
    // round trip of a constant permeability
    let own = named(Properties::Conductor { sigma: 1e7, mu: Permeability::Constant(4.0) }, None);
    assert_eq!(Draft::of(&own).mu, "4");
    assert_eq!(Draft::of(&own).to_material(&[]).unwrap(), own);
}

#[test]
fn the_wideband_model_is_entered_as_a_point_or_as_its_parameters() {
    let mut d = Draft::of(&named(Properties::dielectric(3.66, 0.0037), Some(1e10)));
    let model = d.derived().unwrap();
    d.set_entry(WidebandEntry::Parameters);
    assert_eq!(d.eps_inf, transverse_core::units::format_g(model.eps_inf));
    let m = d.to_material(&[]).unwrap();
    // the same record (to the digits shown)
    let Properties::Dielectric { er, tand, .. } = m.properties else { panic!() };
    assert!((er - 3.66).abs() < 1e-4 && (tand - 0.0037).abs() < 1e-6, "{er} {tand}");
    // parameters from another tool give the point at the stated frequency
    d.eps_inf = "3.5".into();
    d.delta = "0.4".into();
    d.set_entry(WidebandEntry::Point);
    let back = WidebandDebye { eps_inf: 3.5, delta: 0.4, f1: 1e3, f2: 1e12 }.at(1e10);
    assert!((parse_number(&d.er).unwrap() - back.0).abs() < 1e-4);
    assert_eq!(d.entry, WidebandEntry::Point);
}

#[test]
fn pasted_rows_replace_the_table_and_problems_are_told() {
    let mut d = Draft { model: Model::Table, ..Draft::new("user:1".into(), MaterialClass::Dielectric, None) };
    let said = d.paste_rows("f\tDk\tDf\n1\t3,66\t0,003\n10\t3,6\n100\t3,55\t0,004");
    assert_eq!(
        d.rows,
        vec![["1", "3.66", "0.003"].map(String::from), ["100", "3.55", "0.004"].map(String::from)]
    );
    assert_eq!(said, "Pasted 2 rows (header skipped); skipped line 3: 2 values, three expected (f, Dk, Df).");
    let before = d.rows.clone();
    assert!(d.paste_rows("hello").starts_with("Nothing to paste"));
    assert_eq!(d.rows, before);
    assert!(d.preview().is_some());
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
    assert_eq!((copy.freq.as_str(), copy.freq_unit.as_str(), copy.model), ("10", "GHz", Model::Wideband));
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
