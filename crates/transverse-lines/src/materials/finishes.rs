//! PCB surface finishes: metal layers on the exposed copper, outermost first. The metals are library
//! conductors, so their conductivity and permeability live in one place. Thicknesses are the typical ones of the
//! IPC specifications; their ranges are in the notes.

use transverse_core::surface::{Layer, LayerStack};
use transverse_core::{TvError, TvResult};

use super::find;

/// A surface finish.
#[derive(Debug)]
pub struct Finish {
    pub id: &'static str,
    pub name: &'static str,
    /// Library metal ids and thicknesses [µm], outermost first; empty: electrically bare copper.
    pub layers: &'static [(&'static str, f64)],
    pub source: &'static str,
}

/// The id of bare copper.
pub const BARE: &str = "none";

pub static FINISHES: [Finish; 8] = [
    Finish { id: BARE, name: "None (bare copper)", layers: &[], source: "The copper as it is." },
    Finish {
        id: "osp",
        name: "OSP",
        layers: &[],
        source: "Organic solderability preservative, 0.2 to 0.5 µm of an organic film that does not conduct: \
                 electrically bare copper.",
    },
    Finish {
        id: "enig",
        name: "ENIG",
        layers: &[("gold", 0.05), ("nickel_p", 5.0)],
        source: "Electroless nickel, immersion gold (IPC-4552B): gold 0.04 to 0.1 µm over nickel 3 to 6 µm.",
    },
    Finish {
        id: "enepig",
        name: "ENEPIG",
        layers: &[("gold", 0.05), ("palladium", 0.1), ("nickel_p", 5.0)],
        source: "Electroless nickel, electroless palladium, immersion gold (IPC-4556): gold 0.03 to 0.07 µm, \
                 palladium 0.05 to 0.3 µm, nickel 3 to 6 µm.",
    },
    Finish {
        id: "silver",
        name: "Immersion silver",
        layers: &[("silver", 0.2)],
        source: "Immersion silver (IPC-4553A): 0.12 to 0.4 µm.",
    },
    Finish {
        id: "tin",
        name: "Immersion tin",
        layers: &[("tin", 1.2)],
        source: "Immersion tin (IPC-4554): at least 1 µm.",
    },
    Finish {
        id: "hasl_free",
        name: "HASL, lead-free (SnCu)",
        layers: &[("solder_sncu", 5.0)],
        source: "Hot-air solder levelling: 1 to 25 µm of solder and uneven, thick on small pads and thin on \
                 large ones; 5 µm is assumed.",
    },
    Finish {
        id: "hasl_snpb",
        name: "HASL, tin-lead",
        layers: &[("solder_snpb", 5.0)],
        source: "Hot-air solder levelling with Sn63Pb37: 1 to 25 µm and uneven; 5 µm is assumed.",
    },
];

/// The names in the order of [`FINISHES`], for a choice field.
pub static FINISH_NAMES: [&str; 8] = [
    "None (bare copper)",
    "OSP",
    "ENIG",
    "ENEPIG",
    "Immersion silver",
    "Immersion tin",
    "HASL, lead-free (SnCu)",
    "HASL, tin-lead",
];

/// A finish by id.
pub fn finish(id: &str) -> Option<&'static Finish> {
    FINISHES.iter().find(|f| f.id == id)
}

impl Finish {
    /// Whether the copper stays electrically bare.
    pub fn is_bare(&self) -> bool {
        self.layers.is_empty()
    }

    /// The layers as metals.
    pub fn stack(&self) -> TvResult<LayerStack> {
        let layers = self
            .layers
            .iter()
            .map(|&(id, um)| {
                let metal = find(id)
                    .and_then(|m| m.properties.metal())
                    .ok_or_else(|| TvError::InvalidParam(format!("finish {}: no metal '{id}'", self.id)))?;
                Ok(Layer { metal, thickness: um * 1e-6 })
            })
            .collect::<TvResult<Vec<_>>>()?;
        LayerStack::new(&layers)
    }

    /// The layers in a few words, e.g. "Au 0.05 µm / Ni-P 5 µm".
    pub fn summary(&self) -> String {
        use transverse_core::units::format_g;
        if self.is_bare() {
            return "bare copper".into();
        }
        self.layers
            .iter()
            .map(|&(id, um)| {
                let name = find(id).map_or(id, |m| m.name.as_str());
                format!("{name} {} µm", format_g(um))
            })
            .collect::<Vec<_>>()
            .join(" over ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_finish_has_its_metals_and_its_name_in_the_list() {
        for (f, name) in FINISHES.iter().zip(FINISH_NAMES) {
            assert_eq!(f.name, name);
            let stack = f.stack().unwrap();
            assert_eq!(stack.layers().len(), f.layers.len(), "{}", f.id);
            assert!(!f.source.is_empty());
        }
        assert!(finish(BARE).unwrap().is_bare() && finish("osp").unwrap().is_bare());
        assert!(finish("enig").unwrap().summary().contains("Gold 0.05 µm over Electroless nickel"));
        assert!(finish("nope").is_none());
    }
}
