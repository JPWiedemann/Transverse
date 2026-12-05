//! The built-in materials. Laminates carry their maker's design Dk (the value for impedance calculations, see
//! the help on process vs design Dk) and the Df at the stated frequency.

use std::sync::OnceLock;

use super::{Material, Properties};

/// A library entry as written below; [`library`] turns them into [`Material`]s.
struct Entry {
    id: &'static str,
    name: &'static str,
    properties: Properties,
    freq_hz: Option<f64>,
    source: &'static str,
}

const fn conductor(id: &'static str, name: &'static str, sigma: f64, source: &'static str) -> Entry {
    Entry { id, name, properties: Properties::Conductor { sigma }, freq_hz: None, source }
}

const fn dielectric(
    id: &'static str,
    name: &'static str,
    er: f64,
    tand: f64,
    freq_hz: Option<f64>,
    source: &'static str,
) -> Entry {
    Entry { id, name, properties: Properties::Dielectric { er, tand, band: None }, freq_hz, source }
}

const HANDBOOK: &str = "Resistivity of the pure metal at 20 °C (handbook value).";

static ENTRIES: [Entry; 29] = [
    conductor("copper", "Copper", 5.8e7, "International Annealed Copper Standard (IACS), 20 °C."),
    conductor("silver", "Silver", 6.30e7, HANDBOOK),
    conductor("gold", "Gold", 4.10e7, HANDBOOK),
    conductor("aluminium", "Aluminium", 3.77e7, HANDBOOK),
    conductor("tin", "Tin", 9.17e6, HANDBOOK),
    conductor("brass", "Brass", 1.5e7, "Typical of CuZn37 at 20 °C; varies with the alloy."),
    dielectric("air", "Air", 1.0006, 0.0, None, "Dry air at sea level."),
    dielectric("ptfe", "PTFE", 2.1, 0.0002, None, "Typical of unfilled PTFE (handbook value)."),
    dielectric(
        "fr4",
        "FR-4 (generic)",
        4.3,
        0.02,
        Some(1e9),
        "Typical of glass-epoxy FR-4. Real laminates range from about 3.8 to 4.8 with resin content and glass \
         style: take the datasheet of the laminate for impedance-critical work.",
    ),
    dielectric(
        "alumina",
        "Alumina 99.6 %",
        9.8,
        0.0001,
        Some(1e10),
        "Typical of 99.6 % alumina thin-film substrates.",
    ),
    dielectric(
        "ro4003c",
        "Rogers RO4003C",
        3.55,
        0.0027,
        Some(1e10),
        "Rogers RO4000 data sheet: design Dk (process Dk 3.38), Df at 10 GHz.",
    ),
    dielectric(
        "ro4350b",
        "Rogers RO4350B",
        3.66,
        0.0037,
        Some(1e10),
        "Rogers RO4000 data sheet: design Dk (differential phase length, 8-40 GHz; process Dk 3.48), Df at 10 GHz.",
    ),
    dielectric(
        "ro4835",
        "Rogers RO4835",
        3.66,
        0.0037,
        Some(1e10),
        "Rogers RO4835 data sheet: design Dk (differential phase length, 8-40 GHz; process Dk 3.48), Df at 10 GHz.",
    ),
    dielectric(
        "ro4835t",
        "Rogers RO4835T",
        3.48,
        0.0030,
        Some(1e10),
        "Rogers RO4835T data sheet: design Dk (process Dk 3.33), Df at 10 GHz.",
    ),
    dielectric(
        "ro4360g2",
        "Rogers RO4360G2",
        6.4,
        0.0038,
        Some(1e10),
        "Rogers RO4360G2 data sheet: design Dk (an average over lots and the common thicknesses; process Dk 6.15), Df at 10 GHz.",
    ),
    dielectric(
        "ro4450f",
        "Rogers RO4450F (prepreg)",
        3.52,
        0.004,
        Some(1e10),
        "Rogers RO4400 bondply data sheet: Dk and Df at 10 GHz (clamped stripline, IPC-TM-650 2.5.5.5).",
    ),
    dielectric(
        "ro3003",
        "Rogers RO3003",
        3.00,
        0.0010,
        Some(1e10),
        "Rogers RO3000 data sheet: design Dk (differential phase length, 8-40 GHz; process Dk 3.00), Df at 10 GHz.",
    ),
    dielectric(
        "ro3035",
        "Rogers RO3035",
        3.60,
        0.0015,
        Some(1e10),
        "Rogers RO3000 data sheet: design Dk (differential phase length, 8-40 GHz; process Dk 3.50), Df at 10 GHz.",
    ),
    dielectric(
        "ro3006",
        "Rogers RO3006",
        6.50,
        0.0020,
        Some(1e10),
        "Rogers RO3000 data sheet: design Dk (differential phase length, 8-40 GHz; process Dk 6.15), Df at 10 GHz.",
    ),
    dielectric(
        "ro3010",
        "Rogers RO3010",
        11.20,
        0.0022,
        Some(1e10),
        "Rogers RO3000 data sheet: design Dk (differential phase length, 8-40 GHz; process Dk 10.2), Df at 10 GHz.",
    ),
    dielectric(
        "rt5870",
        "Rogers RT/duroid 5870",
        2.33,
        0.0012,
        Some(1e10),
        "Rogers RT/duroid 5870/5880 data sheet: design Dk, Df at 10 GHz.",
    ),
    dielectric(
        "rt5880",
        "Rogers RT/duroid 5880",
        2.20,
        0.0009,
        Some(1e10),
        "Rogers RT/duroid 5870/5880 data sheet: design Dk, Df at 10 GHz.",
    ),
    dielectric(
        "rt6002",
        "Rogers RT/duroid 6002",
        2.94,
        0.0012,
        Some(1e10),
        "Rogers RT/duroid 6002 data sheet: design Dk (differential phase length, 8-40 GHz), Df at 10 GHz.",
    ),
    dielectric(
        "rt6006",
        "Rogers RT/duroid 6006",
        6.45,
        0.0027,
        Some(1e10),
        "Rogers RT/duroid 6006/6010LM data sheet: design Dk (process Dk 6.15), Df at 10 GHz.",
    ),
    dielectric(
        "rt6010",
        "Rogers RT/duroid 6010.2LM",
        10.7,
        0.0023,
        Some(1e10),
        "Rogers RT/duroid 6006/6010LM data sheet: design Dk (process Dk 10.2), Df at 10 GHz.",
    ),
    dielectric(
        "bondply2929",
        "Rogers 2929 bondply",
        2.94,
        0.003,
        Some(1e10),
        "Rogers 2929 bondply data sheet: typical Dk and Df at 10 GHz.",
    ),
    dielectric(
        "cuclad6250",
        "Rogers CuClad 6250 bonding film",
        2.32,
        0.0013,
        Some(1e10),
        "Rogers CuClad 6250/6700 data sheet: Dk and Df at 10 GHz.",
    ),
    dielectric(
        "astra_mt77",
        "Isola Astra MT77",
        3.00,
        0.0017,
        Some(1e10),
        "Isola Astra MT77 data sheet: Dk (z-axis) and Df at 10 GHz.",
    ),
    dielectric(
        "tly5",
        "AGC TLY-5",
        2.20,
        0.0009,
        Some(1e10),
        "AGC TLY-5 data sheet: Dk and Df at 10 GHz (IPC-TM-650 2.5.5.5).",
    ),
];

/// All built-in materials, conductors first.
pub fn library() -> &'static [Material] {
    static LIBRARY: OnceLock<Vec<Material>> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        ENTRIES
            .iter()
            .map(|e| Material {
                id: e.id.into(),
                name: e.name.into(),
                properties: e.properties.clone(),
                freq_hz: e.freq_hz,
                source: e.source.into(),
            })
            .collect()
    })
}
