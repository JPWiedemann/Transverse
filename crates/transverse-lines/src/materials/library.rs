//! The built-in materials. Laminates carry their maker's design Dk (the value for impedance calculations, see
//! the help on process vs design Dk) and the Df at the stated frequency. Where a data sheet gives values over
//! frequency that the Djordjevic-Sarkar model through one point misses (by more than 1 % in Dk or 30 % in Df),
//! the entry is a table of the published rows instead. Each source note ends with what the material is usually
//! used for. Prepregs are listed per glass style and resin content (the row of the maker's table), as
//! their Dk depends on the glass share by up to 15 %; the name says which row. Survey of the values and their sources: docs/materials-survey.md.

use std::sync::OnceLock;

use transverse_core::dielectric::{Table, TableRow};
use transverse_core::surface::Permeability;

use super::{Material, Properties};

/// The values of a library entry, in a form a `static` can hold.
enum Values {
    /// Conductivity [S/m] and permeability.
    Conductor(f64, Permeability),
    /// er and tan d (at the entry's frequency, if it has one).
    Dielectric(f64, f64),
    /// Rows of (frequency [Hz], er, tan d).
    Table(&'static [[f64; 3]]),
}

/// A library entry as written below; [`library`] turns them into [`Material`]s.
struct Entry {
    id: &'static str,
    name: &'static str,
    values: Values,
    freq_hz: Option<f64>,
    source: &'static str,
}

const fn conductor(id: &'static str, name: &'static str, sigma: f64, source: &'static str) -> Entry {
    Entry { id, name, values: Values::Conductor(sigma, Permeability::ONE), freq_hz: None, source }
}

const fn magnetic(
    id: &'static str,
    name: &'static str,
    sigma: f64,
    mu: Permeability,
    source: &'static str,
) -> Entry {
    Entry { id, name, values: Values::Conductor(sigma, mu), freq_hz: None, source }
}

const fn dielectric(
    id: &'static str,
    name: &'static str,
    er: f64,
    tand: f64,
    freq_hz: Option<f64>,
    source: &'static str,
) -> Entry {
    Entry { id, name, values: Values::Dielectric(er, tand), freq_hz, source }
}

const fn table(
    id: &'static str,
    name: &'static str,
    rows: &'static [[f64; 3]],
    source: &'static str,
) -> Entry {
    Entry { id, name, values: Values::Table(rows), freq_hz: None, source }
}

const GHZ: f64 = 1e9;

// Dk values of 3.14 are measured data, not an approximation of pi.
#[allow(clippy::approx_constant)]
static ENTRIES: [Entry; 93] = [
    conductor(
        "copper",
        "Copper",
        5.8e7,
        "International Annealed Copper Standard (IACS), 20 °C. Used for: PCB traces and planes, most RF \
         conductors.",
    ),
    conductor(
        "silver",
        "Silver",
        6.30e7,
        "Resistivity of the pure metal at 20 °C (handbook value). Used for: silver-plated RF parts, LTCC \
         conductors, immersion silver finish.",
    ),
    conductor(
        "gold",
        "Gold",
        4.10e7,
        "Resistivity of the pure metal at 20 °C (handbook value). Used for: thin-film circuits, bond pads, gold \
         plating.",
    ),
    conductor(
        "aluminium",
        "Aluminium",
        3.77e7,
        "Resistivity of the pure metal at 20 °C (handbook value). Used for: housings and waveguides, on-chip \
         metal layers.",
    ),
    conductor(
        "tin",
        "Tin",
        9.17e6,
        "Resistivity of the pure metal at 20 °C (handbook value). Used for: tin and HASL finishes (as a \
         surface layer).",
    ),
    conductor(
        "brass",
        "Brass",
        1.5e7,
        "Typical of CuZn37 at 20 °C; varies with the alloy. Used for: connectors, housings and shields.",
    ),
    conductor(
        "tungsten",
        "Tungsten",
        1.89e7,
        "Resistivity of the pure metal at 20 °C (CRC handbook: 52.8 nΩ·m). Co-fired tungsten paste conducts 2 to \
         4 times worse: for a fired conductor, make an own material from the maker's sheet resistance. Used for: \
         conductors of HTCC (alumina) packages, vias.",
    ),
    conductor(
        "molybdenum",
        "Molybdenum",
        1.87e7,
        "Resistivity of the pure metal at 20 °C (CRC handbook: 53.4 nΩ·m). Co-fired paste conducts 2 to 4 times \
         worse: for a fired conductor, make an own material from the maker's sheet resistance. Used for: \
         conductors of HTCC packages, Mo-Mn metallisation of ceramics.",
    ),
    magnetic(
        "nickel_p",
        "Electroless nickel (Ni-P, ENIG)",
        1.55e7,
        Permeability::LandauLifshits { mu_l: 5.7, mu_h: 1.4, f0: 2.5e9, damping: 0.22 },
        "Effective values fitted to measured ENIG lines (10 MHz to 40 GHz) by Shlepnev and McMorrow, \"Nickel \
         characterization for interconnect analysis\", IEEE EMC 2011: sigma 1.55e7 S/m with a Landau-Lifshits \
         permeability, 5.7 below the resonance at 2.5 GHz and 1.4 above it, damping 0.22 f0; the values only \
         hold as a set, and were fitted on one board. Plating data give mid-phosphorus Ni-P a far higher \
         resistivity (40 to 110 µΩ·cm; Cullen et al.: 55 to 90) and a permeability near 1: make an own material \
         for that view. Used for: the nickel barrier of ENIG and ENEPIG finishes.",
    ),
    conductor(
        "palladium",
        "Palladium",
        9.35e6,
        "Resistivity of pure palladium, 10.7 µΩ·cm (H. Holden, \"Palladium as a final finish\", I-Connect007, \
         2022); no value for the electroless Pd-P deposit was found. At the 0.05 to 0.3 µm of ENEPIG it hardly \
         changes the loss. Used for: the palladium layer of ENEPIG.",
    ),
    conductor(
        "solder_sncu",
        "Lead-free solder SnCu (SN100C)",
        7.7e6,
        "Data sheet of SN100C (Sn-Cu-Ni-Ge, Nihon Superior / DKL Metals): 0.13 µΩ·m by the four-terminal \
         method; SAC305 is about 0.13 µΩ·m too. Used for: lead-free HASL finishes, solder joints.",
    ),
    conductor(
        "solder_snpb",
        "Tin-lead solder Sn63Pb37",
        6.9e6,
        "Nathan Trotter Sn63/Pb37 data sheet: 144 nΩ·m (the DKL Metals sheet gives 0.17 µΩ·m, Cullen et al. \
         17 µΩ·cm for Sn60Pb40). Used for: tin-lead HASL finishes, solder joints.",
    ),
    dielectric(
        "air",
        "Air",
        1.0006,
        0.0,
        None,
        "Dry air at sea level. Used for: the space above microstrip, air gaps and suspended lines.",
    ),
    dielectric(
        "ptfe",
        "PTFE",
        2.1,
        0.0002,
        None,
        "Typical of unfilled PTFE (handbook value). Used for: coax dielectric and supports; the base resin of PTFE \
         laminates.",
    ),
    dielectric(
        "fr4",
        "FR-4 (generic)",
        4.3,
        0.02,
        Some(1e9),
        "Typical of glass-epoxy FR-4. Real laminates range from about 3.8 to 4.8 with resin content and glass \
         style: take the datasheet of the laminate for impedance-critical work. Used for: general-purpose PCBs, \
         digital and low-GHz RF.",
    ),
    dielectric(
        "alumina",
        "Alumina 99.6 %",
        9.8,
        0.0001,
        Some(1e10),
        "Typical of 99.6 % alumina thin-film substrates. Used for: thin- and thick-film hybrid circuits, MIC \
         substrates.",
    ),
    dielectric(
        "fused_silica",
        "Fused silica",
        3.80,
        0.0003,
        Some(1e10),
        "Corning HPFS fused silica wafer data sheet (2025): Dk 3.80, Df below 0.0003 at 10-50 GHz; the bound is \
         used here, so the dielectric loss is an upper estimate. NIST measured 3.87 ± 0.04 on wafer. Used for: \
         thin-film circuits and probes at mmWave, glass interposers.",
    ),
    table(
        "borofloat33",
        "Borosilicate glass (SCHOTT BOROFLOAT 33)",
        &[
            [1e6, 4.6, 0.0048],
            [1.0 * GHZ, 4.4, 0.0051],
            [2.0 * GHZ, 4.4, 0.0056],
            [2.45 * GHZ, 4.4, 0.0058],
            [5.0 * GHZ, 4.4, 0.0066],
            [10.0 * GHZ, 4.4, 0.0075],
            [15.0 * GHZ, 4.4, 0.0082],
            [24.0 * GHZ, 4.4, 0.0091],
            [77.0 * GHZ, 4.4, 0.0127],
            [110.0 * GHZ, 4.4, 0.0152],
        ],
        "SCHOTT BOROFLOAT 33 values as published by PGO: Dk and Df from 1 MHz to 110 GHz (Dk to two digits); a \
         5-115 GHz measurement (Penn State) found Dk 4.2. Df triples over the range. Used for: glass \
         interposers, MEMS caps, radomes and windows.",
    ),
    dielectric(
        "gaas",
        "GaAs (semi-insulating)",
        12.9,
        0.0006,
        Some(1e10),
        "Dk 12.9, flat to at least 70 GHz (Neidert 1980; Courtney 1977: 12.95). Df 5.6e-4 measured at 9.4 GHz \
         (1967) and about 6e-4 at 10 GHz in substrate tables; it depends on the resistivity of the wafer. Used \
         for: MMICs (pHEMT, HBT) and their test structures.",
    ),
    dielectric(
        "ltcc951",
        "LTCC GreenTape 951",
        7.8,
        0.006,
        Some(3e9),
        "Data-sheet values in the Fraunhofer IKTS and TTM LTCC design guides: Dk 7.8 ± 0.2, Df 0.006 at 3 GHz; \
         ring resonators at TTM agree (7.7 at 2-15 GHz). Made by Celanese (formerly DuPont). Used for: LTCC \
         modules and packages, automotive and RF front ends.",
    ),
    dielectric(
        "ltcc9k7",
        "LTCC GreenTape 9K7",
        7.1,
        0.0009,
        Some(1e10),
        "Data-sheet values in the Fraunhofer IKTS LTCC design guide: Dk 7.1, Df 0.0009 at 10 GHz; one published \
         simulation fit used 7.4. Made by Celanese (formerly DuPont). Used for: low-loss LTCC at microwave and \
         mmWave (radar, satellite modules).",
    ),
    dielectric(
        "rexolite",
        "Rexolite 1422",
        2.53,
        0.00066,
        Some(1e10),
        "C-Lec Rexolite 1422 data sheet: Dk 2.53 from 1 MHz to 500 GHz, Df 0.00066 at 10 GHz. Used for: lenses, \
         radomes, antenna supports and coax spacers.",
    ),
    dielectric(
        "fr408hr",
        "Isola FR408HR",
        3.65,
        0.0095,
        Some(1e10),
        "Isola FR408HR data sheet (rev. F): Dk and Df at 10 GHz (Bereskin stripline), 55 % resin; Dk spans about \
         3.3 to 3.8 over the constructions (see Isola's tables). Used for: multilayer digital boards (servers, \
         networking, backplanes) that need less loss than standard FR-4.",
    ),
    dielectric(
        "ispeed",
        "Isola I-Speed",
        3.63,
        0.0060,
        Some(1e10),
        "Isola I-Speed data sheet (rev. I): Dk and Df at 10 GHz (Bereskin stripline); older revisions gave Df \
         0.0071 (corrected in rev. G). Used for: high-speed digital multilayers (10-25 Gb/s links), networking \
         and storage.",
    ),
    dielectric(
        "tachyon100g",
        "Isola Tachyon 100G",
        3.02,
        0.0021,
        Some(1e10),
        "Isola Tachyon 100G data sheet: Dk and Df at 10 GHz (IPC-TM-650 2.5.5.5), flat from 2 to 10 GHz. Used \
         for: very-high-speed digital multilayers (100G Ethernet and up) and RF layers in mixed multilayers.",
    ),
    table(
        "370hr",
        "Isola 370HR",
        &[
            [0.1 * GHZ, 4.24, 0.0150],
            [1.0 * GHZ, 4.17, 0.0161],
            [2.0 * GHZ, 4.04, 0.0210],
            [5.0 * GHZ, 3.92, 0.0250],
            [10.0 * GHZ, 3.92, 0.0250],
        ],
        "Isola 370HR data sheet (rev. C): the Dk/Df table from 0.1 to 10 GHz, 50 % resin. The rows come from \
         different methods (2.5.5.3 at 100 MHz, 2.5.5.9 at 1 GHz, Bereskin stripline at 2 GHz, 2.5.5.5 at 5 and \
         10 GHz). Used for: high-Tg FR-4 multilayers in computing, telecom, automotive and industrial boards.",
    ),
    table(
        "fr408hr_pp1067",
        "Isola FR408HR prepreg 1067, 69 % resin",
        &[
            [0.1 * GHZ, 3.42, 0.008],
            [0.5 * GHZ, 3.4, 0.008],
            [1.0 * GHZ, 3.38, 0.01],
            [2.0 * GHZ, 3.36, 0.01],
            [5.0 * GHZ, 3.34, 0.011],
            [10.0 * GHZ, 3.33, 0.01],
        ],
        "Isola FR408HR prepreg data (Dk/Df tables rev. H, Dec 2026): 1067, 69 % resin, 58 µm pressed; 100 \
         MHz to 10 GHz. Used for: the prepreg (bonding) layers of FR408HR multilayers.",
    ),
    table(
        "fr408hr_pp1080",
        "Isola FR408HR prepreg 1080, 65.5 % resin",
        &[
            [0.1 * GHZ, 3.5, 0.007],
            [0.5 * GHZ, 3.49, 0.008],
            [1.0 * GHZ, 3.46, 0.009],
            [2.0 * GHZ, 3.44, 0.01],
            [5.0 * GHZ, 3.42, 0.01],
            [10.0 * GHZ, 3.42, 0.01],
        ],
        "Isola FR408HR prepreg data (Dk/Df tables rev. H, Dec 2026): 1080, 65.5 % resin, 81 µm pressed; \
         100 MHz to 10 GHz. Used for: the prepreg (bonding) layers of FR408HR multilayers.",
    ),
    table(
        "fr408hr_pp2116",
        "Isola FR408HR prepreg 2116, 55 % resin",
        &[
            [0.1 * GHZ, 3.72, 0.007],
            [0.5 * GHZ, 3.7, 0.008],
            [1.0 * GHZ, 3.68, 0.009],
            [2.0 * GHZ, 3.66, 0.009],
            [5.0 * GHZ, 3.65, 0.01],
            [10.0 * GHZ, 3.65, 0.009],
        ],
        "Isola FR408HR prepreg data (Dk/Df tables rev. H, Dec 2026): 2116, 55 % resin, 124 µm pressed; 100 \
         MHz to 10 GHz. Used for: the prepreg (bonding) layers of FR408HR multilayers.",
    ),
    table(
        "370hr_pp106",
        "Isola 370HR prepreg 106, 76 % resin",
        &[
            [0.1 * GHZ, 3.81, 0.019],
            [0.5 * GHZ, 3.75, 0.022],
            [1.0 * GHZ, 3.73, 0.025],
            [2.0 * GHZ, 3.69, 0.026],
            [5.0 * GHZ, 3.54, 0.031],
            [10.0 * GHZ, 3.54, 0.031],
        ],
        "Isola 370HR prepreg data (Dk/Df tables): 106, 76 % resin, 61 µm pressed; 100 MHz to 10 GHz. Used \
         for: the prepreg (bonding) layers of 370HR multilayers.",
    ),
    table(
        "370hr_pp1080",
        "Isola 370HR prepreg 1080, 66 % resin",
        &[
            [0.1 * GHZ, 3.97, 0.017],
            [0.5 * GHZ, 3.92, 0.02],
            [1.0 * GHZ, 3.9, 0.023],
            [2.0 * GHZ, 3.86, 0.024],
            [5.0 * GHZ, 3.72, 0.028],
            [10.0 * GHZ, 3.72, 0.028],
        ],
        "Isola 370HR prepreg data (Dk/Df tables): 1080, 66 % resin, 76 µm pressed; 100 MHz to 10 GHz. Used \
         for: the prepreg (bonding) layers of 370HR multilayers.",
    ),
    table(
        "370hr_pp2116",
        "Isola 370HR prepreg 2116, 56 % resin",
        &[
            [0.1 * GHZ, 4.14, 0.016],
            [0.5 * GHZ, 4.1, 0.018],
            [1.0 * GHZ, 4.08, 0.02],
            [2.0 * GHZ, 4.04, 0.021],
            [5.0 * GHZ, 3.92, 0.024],
            [10.0 * GHZ, 3.92, 0.025],
        ],
        "Isola 370HR prepreg data (Dk/Df tables): 2116, 56 % resin, 130 µm pressed; 100 MHz to 10 GHz. \
         Used for: the prepreg (bonding) layers of 370HR multilayers.",
    ),
    dielectric(
        "ispeed_pp1035",
        "Isola I-Speed prepreg 1035, 71.5 % resin",
        3.46,
        0.0059,
        Some(1e+10),
        "Isola I-Speed prepreg data (Dk/Df tables): 1035, 71.5 % resin, 61 µm pressed; Dk and Df at 10 \
         GHz, flat from 2 to 20 GHz. Used for: the prepreg (bonding) layers of I-Speed multilayers.",
    ),
    dielectric(
        "ispeed_pp1078",
        "Isola I-Speed prepreg 1078, 69.5 % resin",
        3.5,
        0.0059,
        Some(1e+10),
        "Isola I-Speed prepreg data (Dk/Df tables): 1078, 69.5 % resin, 91 µm pressed; Dk and Df at 10 \
         GHz, flat from 2 to 20 GHz. Used for: the prepreg (bonding) layers of I-Speed multilayers.",
    ),
    dielectric(
        "ispeed_pp2116",
        "Isola I-Speed prepreg 2116, 56.5 % resin",
        3.79,
        0.006,
        Some(1e+10),
        "Isola I-Speed prepreg data (Dk/Df tables): 2116, 56.5 % resin, 130 µm pressed; Dk and Df at 10 \
         GHz, flat from 2 to 20 GHz. Used for: the prepreg (bonding) layers of I-Speed multilayers.",
    ),
    dielectric(
        "tachyon100g_pp1035",
        "Isola Tachyon 100G prepreg 1035, 69 % resin",
        3.06,
        0.0017,
        Some(1e+10),
        "Isola Tachyon 100G prepreg data (Dk/Df tables): 1035, 69 % resin, 51 µm pressed; Dk and Df at 10 \
         GHz, flat from 1 to 20 GHz. Used for: the prepreg (bonding) layers of Tachyon 100G multilayers.",
    ),
    dielectric(
        "tachyon100g_pp1078",
        "Isola Tachyon 100G prepreg 1078, 70.5 % resin",
        3.04,
        0.0016,
        Some(1e+10),
        "Isola Tachyon 100G prepreg data (Dk/Df tables): 1078, 70.5 % resin, 89 µm pressed; Dk and Df at \
         10 GHz, flat from 1 to 20 GHz. Used for: the prepreg (bonding) layers of Tachyon 100G multilayers.",
    ),
    dielectric(
        "tachyon100g_pp2116",
        "Isola Tachyon 100G prepreg 2116, 62 % resin",
        3.19,
        0.0021,
        Some(1e+10),
        "Isola Tachyon 100G prepreg data (Dk/Df tables): 2116, 62 % resin, 147 µm pressed; Dk and Df at 10 \
         GHz, flat from 1 to 20 GHz. Used for: the prepreg (bonding) layers of Tachyon 100G multilayers.",
    ),
    table(
        "megtron6",
        "Panasonic Megtron 6 (R-5775, E-glass)",
        &[
            [1.0 * GHZ, 3.71, 0.002],
            [2.0 * GHZ, 3.64, 0.002],
            [4.0 * GHZ, 3.63, 0.003],
            [6.0 * GHZ, 3.63, 0.003],
            [8.0 * GHZ, 3.62, 0.004],
            [10.0 * GHZ, 3.61, 0.004],
        ],
        "Panasonic R-5775(K) data sheet (No. 21041931): 2116 core, 54 % resin. 1 GHz by IPC-TM-650 2.5.5.9, 2-10 \
         GHz by 2.5.5.5 (the step in Dk between 1 and 2 GHz comes with the change of method); Df to one digit. \
         Used for: high-speed digital multilayers (servers, routers, 25-56 Gb/s links).",
    ),
    table(
        "megtron6n",
        "Panasonic Megtron 6 (R-5775(N), low-Dk glass)",
        &[[1.0 * GHZ, 3.4, 0.002], [13.0 * GHZ, 3.34, 0.0037]],
        "Panasonic Megtron catalogue (Dk 3.4, Df 0.002 at 1 GHz, IPC-TM-650 2.5.5.9) and Panasonic's Megtron 6 \
         page (Dk 3.34, Df 0.0037 at 13 GHz, disk resonator); no table per construction is published. Used for: \
         high-speed digital multilayers where a lower Dk and less glass-weave skew are wanted.",
    ),
    table(
        "megtron7",
        "Panasonic Megtron 7 (R-5785(GN), low-Dk glass)",
        &[
            [1.0 * GHZ, 3.37, 0.001],
            [6.0 * GHZ, 3.35, 0.002],
            [12.0 * GHZ, 3.35, 0.002],
            [18.0 * GHZ, 3.34, 0.002],
            [23.0 * GHZ, 3.34, 0.003],
            [29.0 * GHZ, 3.34, 0.003],
            [34.0 * GHZ, 3.34, 0.003],
            [40.0 * GHZ, 3.34, 0.003],
            [45.0 * GHZ, 3.34, 0.003],
            [50.0 * GHZ, 3.34, 0.004],
        ],
        "Panasonic R-5785 data sheet (No. 19071228): 2116 core, 55 % resin; 1 GHz by IPC-TM-650 2.5.5.9, 6-50 GHz \
         by the disk resonator method; Df to one digit. Used for: 56-112 Gb/s links in high-end routers and \
         servers.",
    ),
    table(
        "megtron6_pp1035",
        "Panasonic Megtron 6 prepreg R-5670 1035, 73 % resin",
        &[
            [1.0 * GHZ, 3.29, 0.002],
            [2.0 * GHZ, 3.22, 0.002],
            [4.0 * GHZ, 3.22, 0.003],
            [6.0 * GHZ, 3.21, 0.003],
            [8.0 * GHZ, 3.21, 0.004],
            [10.0 * GHZ, 3.2, 0.004],
        ],
        "Panasonic R-5670(K) data sheet (No. 21041931): 1035, 73 % resin, 68 µm pressed. 1 GHz by \
         IPC-TM-650 2.5.5.9, 2-10 GHz by 2.5.5.5 (hence the step in Dk); Df to one digit. Used for: the \
         prepreg layers of Megtron 6 multilayers (servers, routers, 25-56 Gb/s links).",
    ),
    table(
        "megtron6_pp1078",
        "Panasonic Megtron 6 prepreg R-5670 1078, 64 % resin",
        &[
            [1.0 * GHZ, 3.47, 0.002],
            [2.0 * GHZ, 3.4, 0.002],
            [4.0 * GHZ, 3.39, 0.003],
            [6.0 * GHZ, 3.39, 0.003],
            [8.0 * GHZ, 3.39, 0.004],
            [10.0 * GHZ, 3.38, 0.004],
        ],
        "Panasonic R-5670(K) data sheet (No. 21041931): 1078, 64 % resin, 77 µm pressed. 1 GHz by \
         IPC-TM-650 2.5.5.9, 2-10 GHz by 2.5.5.5 (hence the step in Dk); Df to one digit. Used for: the \
         prepreg layers of Megtron 6 multilayers (servers, routers, 25-56 Gb/s links).",
    ),
    table(
        "megtron6_pp2116",
        "Panasonic Megtron 6 prepreg R-5670 2116, 54 % resin",
        &[
            [1.0 * GHZ, 3.71, 0.002],
            [2.0 * GHZ, 3.64, 0.002],
            [4.0 * GHZ, 3.63, 0.003],
            [6.0 * GHZ, 3.63, 0.003],
            [8.0 * GHZ, 3.62, 0.004],
            [10.0 * GHZ, 3.61, 0.004],
        ],
        "Panasonic R-5670(K) data sheet (No. 21041931): 2116, 54 % resin, 125 µm pressed. 1 GHz by \
         IPC-TM-650 2.5.5.9, 2-10 GHz by 2.5.5.5 (hence the step in Dk); Df to one digit. Used for: the \
         prepreg layers of Megtron 6 multilayers (servers, routers, 25-56 Gb/s links).",
    ),
    table(
        "megtron7_pp1035",
        "Panasonic Megtron 7 prepreg R-5680(GN) 1035, 72 % resin",
        &[
            [1.0 * GHZ, 3.15, 0.001],
            [6.0 * GHZ, 3.14, 0.002],
            [12.0 * GHZ, 3.14, 0.002],
            [18.0 * GHZ, 3.14, 0.002],
            [23.0 * GHZ, 3.14, 0.002],
            [29.0 * GHZ, 3.14, 0.002],
            [34.0 * GHZ, 3.14, 0.002],
            [40.0 * GHZ, 3.14, 0.003],
            [45.0 * GHZ, 3.14, 0.003],
            [50.0 * GHZ, 3.14, 0.003],
        ],
        "Panasonic R-5680(GN) data sheet (No. 19071228): low-Dk glass, 1035, 72 % resin, 60 µm pressed. 1 \
         GHz by IPC-TM-650 2.5.5.9, 6-50 GHz by the disk resonator method; Df to one digit. Used for: the \
         prepreg layers of Megtron 7 multilayers (56-112 Gb/s links).",
    ),
    table(
        "megtron7_pp1078",
        "Panasonic Megtron 7 prepreg R-5680(GN) 1078, 66 % resin",
        &[
            [1.0 * GHZ, 3.23, 0.001],
            [6.0 * GHZ, 3.22, 0.002],
            [12.0 * GHZ, 3.21, 0.002],
            [18.0 * GHZ, 3.21, 0.002],
            [23.0 * GHZ, 3.21, 0.002],
            [29.0 * GHZ, 3.21, 0.002],
            [34.0 * GHZ, 3.21, 0.003],
            [40.0 * GHZ, 3.21, 0.003],
            [45.0 * GHZ, 3.21, 0.003],
            [50.0 * GHZ, 3.21, 0.003],
        ],
        "Panasonic R-5680(GN) data sheet (No. 19071228): low-Dk glass, 1078, 66 % resin, 77 µm pressed. 1 \
         GHz by IPC-TM-650 2.5.5.9, 6-50 GHz by the disk resonator method; Df to one digit. Used for: the \
         prepreg layers of Megtron 7 multilayers (56-112 Gb/s links).",
    ),
    table(
        "megtron7_pp2116",
        "Panasonic Megtron 7 prepreg R-5680(GN) 2116, 58 % resin",
        &[
            [1.0 * GHZ, 3.33, 0.001],
            [6.0 * GHZ, 3.33, 0.002],
            [12.0 * GHZ, 3.33, 0.002],
            [18.0 * GHZ, 3.33, 0.002],
            [23.0 * GHZ, 3.32, 0.002],
            [29.0 * GHZ, 3.32, 0.003],
            [34.0 * GHZ, 3.32, 0.003],
            [40.0 * GHZ, 3.32, 0.003],
            [45.0 * GHZ, 3.32, 0.003],
            [50.0 * GHZ, 3.32, 0.003],
        ],
        "Panasonic R-5680(GN) data sheet (No. 19071228): low-Dk glass, 2116, 58 % resin, 132 µm pressed. 1 \
         GHz by IPC-TM-650 2.5.5.9, 6-50 GHz by the disk resonator method; Df to one digit. Used for: the \
         prepreg layers of Megtron 7 multilayers (56-112 Gb/s links).",
    ),
    dielectric(
        "ro4003c",
        "Rogers RO4003C",
        3.55,
        0.0027,
        Some(1e10),
        "Rogers RO4000 data sheet: design Dk (process Dk 3.38), Df at 10 GHz. Used for: RF and microwave boards \
         (amplifiers, antennas, sensors) processed like FR-4.",
    ),
    dielectric(
        "ro4350b",
        "Rogers RO4350B",
        3.66,
        0.0037,
        Some(1e10),
        "Rogers RO4000 data sheet: design Dk (differential phase length, 8-40 GHz; process Dk 3.48), Df at 10 GHz. \
         Used for: the common RF laminate, also as the RF layers of FR-4 multilayers (amplifiers, base \
         stations, radar sensors).",
    ),
    dielectric(
        "ro4835",
        "Rogers RO4835",
        3.66,
        0.0037,
        Some(1e10),
        "Rogers RO4835 data sheet: design Dk (differential phase length, 8-40 GHz; process Dk 3.48), Df at 10 GHz. \
         Used for: like RO4350B where resistance to oxidation matters (automotive radar, high temperatures).",
    ),
    dielectric(
        "ro4835t",
        "Rogers RO4835T",
        3.48,
        0.0030,
        Some(1e10),
        "Rogers RO4835T data sheet: design Dk (process Dk 3.33), Df at 10 GHz. Used for: thin inner layers of \
         RO4835 multilayers (automotive radar).",
    ),
    dielectric(
        "ro4360g2",
        "Rogers RO4360G2",
        6.4,
        0.0038,
        Some(1e10),
        "Rogers RO4360G2 data sheet: design Dk (an average over lots and the common thicknesses; process Dk 6.15), \
         Df at 10 GHz. Used for: power amplifiers and circuits made smaller by the higher Dk.",
    ),
    dielectric(
        "ro4450f",
        "Rogers RO4450F (prepreg)",
        3.52,
        0.004,
        Some(1e10),
        "Rogers RO4400 bondply data sheet: Dk and Df at 10 GHz (clamped stripline, IPC-TM-650 2.5.5.5). Used for: \
         bonding RO4000 multilayers.",
    ),
    dielectric(
        "ro4450t_30",
        "Rogers RO4450T prepreg 3.0 mil (106)",
        3.23,
        0.0039,
        Some(1e+10),
        "Rogers RO4450T data sheet: 3.0 mil (76 µm), 106 glass, 82 % resin; Dk and Df at 10 GHz \
         (IPC-TM-650 2.5.5.5). Used for: bonding RO4835T and other RO4000 multilayers (radios, power \
         amplifiers, small cells).",
    ),
    dielectric(
        "ro4450t_40",
        "Rogers RO4450T prepreg 4.0 mil (1078)",
        3.35,
        0.0042,
        Some(1e+10),
        "Rogers RO4450T data sheet: 4.0 mil (102 µm), 1078 glass, 75 % resin; Dk and Df at 10 GHz \
         (IPC-TM-650 2.5.5.5). Used for: bonding RO4835T and other RO4000 multilayers (radios, power \
         amplifiers, small cells).",
    ),
    dielectric(
        "ro4460g2",
        "Rogers RO4460G2 (prepreg)",
        6.15,
        0.004,
        Some(1e+10),
        "Rogers RO4400 bondply data sheet: Dk and Df at 10 GHz (clamped stripline, IPC-TM-650 2.5.5.5). \
         Used for: bonding RO4360G2 multilayers.",
    ),
    dielectric(
        "ro4533",
        "Rogers RO4533",
        3.45,
        0.0025,
        Some(1e10),
        "Rogers RO4500 page: design Dk (process 3.30), Df 0.0025 at 10 GHz (0.0020 at 2.5 GHz). Used for: \
         cellular base-station and other cost-sensitive antennas.",
    ),
    dielectric(
        "ro4730g3",
        "Rogers RO4730G3",
        2.98,
        0.0022,
        Some(2.5e9),
        "Rogers RO4725JXR/RO4730G3 data sheet: design Dk (1.7-5 GHz; process 3.00 at 10 GHz), Df at 2.5 GHz \
         (0.0028 at 10 GHz). Used for: cellular base-station antennas (low PIM, UL 94 V-0), light antenna \
         boards.",
    ),
    dielectric(
        "kappa438",
        "Rogers Kappa 438",
        4.38,
        0.005,
        Some(1e10),
        "Rogers Kappa 438 data sheet: design Dk (2.5 GHz, an average over lots and thicknesses; process 4.10 at 10 \
         GHz), Df at 10 GHz. Used for: RF boards that replace FR-4 at its Dk (Wi-Fi, small cells, IoT, V2X).",
    ),
    dielectric(
        "ro3003",
        "Rogers RO3003",
        3.00,
        0.0010,
        Some(1e10),
        "Rogers RO3000 data sheet: design Dk (differential phase length, 8-40 GHz; process Dk 3.00), Df at 10 GHz. \
         Used for: automotive radar (77 GHz) and mmWave antennas.",
    ),
    dielectric(
        "ro3035",
        "Rogers RO3035",
        3.60,
        0.0015,
        Some(1e10),
        "Rogers RO3000 data sheet: design Dk (differential phase length, 8-40 GHz; process Dk 3.50), Df at 10 GHz. \
         Used for: power amplifiers, antennas and backplanes.",
    ),
    dielectric(
        "ro3006",
        "Rogers RO3006",
        6.50,
        0.0020,
        Some(1e10),
        "Rogers RO3000 data sheet: design Dk (differential phase length, 8-40 GHz; process Dk 6.15), Df at 10 GHz. \
         Used for: circuits made smaller by the higher Dk (filters, couplers, GPS antennas).",
    ),
    dielectric(
        "ro3010",
        "Rogers RO3010",
        11.20,
        0.0022,
        Some(1e10),
        "Rogers RO3000 data sheet: design Dk (differential phase length, 8-40 GHz; process Dk 10.2), Df at 10 GHz. \
         Used for: circuits made smaller by the high Dk (filters, couplers, GPS and satellite antennas).",
    ),
    dielectric(
        "rt5870",
        "Rogers RT/duroid 5870",
        2.33,
        0.0012,
        Some(1e10),
        "Rogers RT/duroid 5870/5880 data sheet: design Dk, Df at 10 GHz. Used for: low-loss microwave circuits, \
         stripline, airborne antennas.",
    ),
    dielectric(
        "rt5880",
        "Rogers RT/duroid 5880",
        2.20,
        0.0009,
        Some(1e10),
        "Rogers RT/duroid 5870/5880 data sheet: design Dk, Df at 10 GHz. Used for: low-loss microwave and mmWave \
         circuits, airborne and point-to-point antennas.",
    ),
    dielectric(
        "rt5880lz",
        "Rogers RT/duroid 5880LZ",
        2.00,
        0.0021,
        Some(1e10),
        "Rogers RT/duroid 5880LZ data sheet: design Dk (8-40 GHz; process 2.00), Df at 10 GHz (an early article \
         gave 1.96). Used for: light airborne antennas and feed networks, radar.",
    ),
    dielectric(
        "rt6002",
        "Rogers RT/duroid 6002",
        2.94,
        0.0012,
        Some(1e10),
        "Rogers RT/duroid 6002 data sheet: design Dk (differential phase length, 8-40 GHz), Df at 10 GHz. Used \
         for: phase-stable multilayer microwave circuits, space and airborne hardware.",
    ),
    dielectric(
        "rt6006",
        "Rogers RT/duroid 6006",
        6.45,
        0.0027,
        Some(1e10),
        "Rogers RT/duroid 6006/6010LM data sheet: design Dk (process Dk 6.15), Df at 10 GHz. Used for: circuits \
         made smaller by the higher Dk (filters, patch antennas, ground radar).",
    ),
    dielectric(
        "rt6010",
        "Rogers RT/duroid 6010.2LM",
        10.7,
        0.0023,
        Some(1e10),
        "Rogers RT/duroid 6006/6010LM data sheet: design Dk (process Dk 10.2), Df at 10 GHz. Used for: circuits \
         made smaller by the high Dk (filters, couplers, satellite parts).",
    ),
    dielectric(
        "tmm3",
        "Rogers TMM3",
        3.45,
        0.0020,
        Some(1e10),
        "Rogers TMM data sheet: design Dk (differential phase length, 8-40 GHz; process 3.27), Df at 10 GHz. Used \
         for: ceramic-thermoset microwave parts that are wire-bonded (filters, couplers, GPS and patch antennas).",
    ),
    dielectric(
        "tmm4",
        "Rogers TMM4",
        4.70,
        0.0020,
        Some(1e10),
        "Rogers TMM data sheet: design Dk (differential phase length, 8-40 GHz; process 4.50), Df at 10 GHz. Used \
         for: ceramic-thermoset microwave parts (filters, couplers, patch antennas, chip testers).",
    ),
    dielectric(
        "tmm6",
        "Rogers TMM6",
        6.3,
        0.0023,
        Some(1e10),
        "Rogers TMM data sheet: design Dk (differential phase length, 8-40 GHz; process 6.00), Df at 10 GHz. Used \
         for: smaller filters, couplers and patch antennas, power amplifiers.",
    ),
    dielectric(
        "tmm10",
        "Rogers TMM10",
        9.8,
        0.0022,
        Some(1e10),
        "Rogers TMM data sheet: design Dk (differential phase length, 8-40 GHz; process 9.20), Df at 10 GHz. Used \
         for: high-Dk microwave parts that replace alumina (filters, satellite and GPS antennas).",
    ),
    dielectric(
        "tmm10i",
        "Rogers TMM10i",
        9.9,
        0.0020,
        Some(1e10),
        "Rogers TMM data sheet: design Dk (differential phase length, 8-40 GHz; process 9.80, isotropic), Df at \
         10 GHz. Used for: high-Dk microwave parts that replace alumina; patch antennas that need the same Dk in \
         every direction.",
    ),
    dielectric(
        "ad255c",
        "Rogers AD255C",
        2.60,
        0.0013,
        Some(1e10),
        "Rogers AD Series data sheet: design Dk (microstrip differential phase length at 10 GHz; process 2.55), \
         Df at 10 GHz. Used for: base-station antennas, automotive telematics and satellite radio antennas.",
    ),
    dielectric(
        "ad300d",
        "Rogers AD300D",
        2.94,
        0.0021,
        Some(1e10),
        "Rogers AD Series data sheet: design Dk (microstrip differential phase length at 10 GHz; process 2.97), \
         Df at 10 GHz. Used for: base-station and other low-PIM antennas.",
    ),
    dielectric(
        "ad350a",
        "Rogers AD350A",
        3.50,
        0.0033,
        Some(1e10),
        "Rogers AD Series data sheet: design Dk (microstrip differential phase length at 10 GHz; process 3.54), \
         Df at 10 GHz. Used for: base-station antennas and power amplifiers.",
    ),
    dielectric(
        "bondply2929",
        "Rogers 2929 bondply",
        2.94,
        0.003,
        Some(1e10),
        "Rogers 2929 bondply data sheet: typical Dk and Df at 10 GHz. Used for: bonding RT/duroid and RO4000 \
         multilayers.",
    ),
    dielectric(
        "cuclad6250",
        "Rogers CuClad 6250 bonding film",
        2.32,
        0.0013,
        Some(1e10),
        "Rogers CuClad 6250/6700 data sheet: Dk and Df at 10 GHz. Used for: bonding PTFE multilayers (a \
         thermoplastic film).",
    ),
    table(
        "speedwave300p_1035",
        "Rogers SpeedWave 300P prepreg 1035, 67 % resin",
        &[
            [1.0 * GHZ, 3.14, 0.0013],
            [3.0 * GHZ, 3.14, 0.0016],
            [5.0 * GHZ, 3.13, 0.0019],
            [10.0 * GHZ, 3.12, 0.002],
            [15.0 * GHZ, 3.11, 0.0022],
            [20.0 * GHZ, 3.1, 0.0023],
        ],
        "Rogers SpeedWave 300P data sheet: 1035, 67 % resin, 2.0 mil (51 µm); typical Dk and Df from 1 to \
         20 GHz. Used for: low-loss bonding layers of RF and high-speed multilayers (77 GHz radar, ATE, \
         computing) with RO4000, RO3000 or RO1200 cores.",
    ),
    table(
        "speedwave300p_1078",
        "Rogers SpeedWave 300P prepreg 1078, 64 % resin",
        &[
            [1.0 * GHZ, 3.18, 0.0014],
            [3.0 * GHZ, 3.18, 0.0016],
            [5.0 * GHZ, 3.17, 0.0019],
            [10.0 * GHZ, 3.16, 0.0021],
            [15.0 * GHZ, 3.15, 0.0023],
            [20.0 * GHZ, 3.14, 0.0024],
        ],
        "Rogers SpeedWave 300P data sheet: 1078, 64 % resin, 3.0 mil (76 µm); typical Dk and Df from 1 to \
         20 GHz. Used for: low-loss bonding layers of RF and high-speed multilayers (77 GHz radar, ATE, \
         computing) with RO4000, RO3000 or RO1200 cores.",
    ),
    table(
        "speedwave300p_2116",
        "Rogers SpeedWave 300P prepreg 2116, 56 % resin",
        &[
            [1.0 * GHZ, 3.29, 0.0015],
            [3.0 * GHZ, 3.29, 0.0018],
            [5.0 * GHZ, 3.28, 0.002],
            [10.0 * GHZ, 3.27, 0.0022],
            [15.0 * GHZ, 3.26, 0.0024],
            [20.0 * GHZ, 3.25, 0.0025],
        ],
        "Rogers SpeedWave 300P data sheet: 2116, 56 % resin, 5.0 mil (127 µm); typical Dk and Df from 1 to \
         20 GHz. Used for: low-loss bonding layers of RF and high-speed multilayers (77 GHz radar, ATE, \
         computing) with RO4000, RO3000 or RO1200 cores.",
    ),
    dielectric(
        "astra_mt77",
        "Isola Astra MT77",
        3.00,
        0.0017,
        Some(1e10),
        "Isola Astra MT77 data sheet: Dk (z-axis) and Df at 10 GHz. Used for: automotive radar and mmWave layers \
         in multilayers processed like FR-4.",
    ),
    dielectric(
        "astra_mt77_pp1035",
        "Isola Astra MT77 prepreg 1035, 73 % resin",
        2.97,
        0.0019,
        Some(1e+10),
        "Isola Astra MT77 prepreg data (Dk/Df tables): 1035, 73 % resin, 64 µm pressed; Dk and Df at 10 \
         GHz, flat from 2 to 20 GHz. Used for: the prepreg (bonding) layers of Astra MT77 radar and mmWave \
         multilayers.",
    ),
    dielectric(
        "astra_mt77_pp1078",
        "Isola Astra MT77 prepreg 1078, 70 % resin",
        3.01,
        0.0019,
        Some(1e+10),
        "Isola Astra MT77 prepreg data (Dk/Df tables): 1078, 70 % resin, 91 µm pressed; Dk and Df at 10 \
         GHz, flat from 2 to 20 GHz. Used for: the prepreg (bonding) layers of Astra MT77 radar and mmWave \
         multilayers.",
    ),
    dielectric(
        "tly5",
        "AGC TLY-5",
        2.20,
        0.0009,
        Some(1e10),
        "AGC TLY-5 data sheet: Dk and Df at 10 GHz (IPC-TM-650 2.5.5.5). Used for: low-loss PTFE circuits in \
         radar, satellite and mmWave antennas.",
    ),
    table(
        "tlx8",
        "AGC TLX-8",
        &[[1.9 * GHZ, 2.55, 0.0012], [10.0 * GHZ, 2.55, 0.0018]],
        "AGC TLX-8 data sheet (2024-03): Dk 2.55 ± 0.04, Df 0.0018 at 10 GHz; Df 0.0012 at 1.9 GHz from its graph \
         of Df over Dk (AGC's TLX line table: 0.0012 and 0.0017). Used for: PTFE/woven-glass circuits with space \
         heritage (antennas, filters, couplers, mixers).",
    ),
    table(
        "tsmds3",
        "AGC TSM-DS3",
        &[
            [3.0 * GHZ, 2.988, 0.00103],
            [10.0 * GHZ, 2.980, 0.00131],
            [20.0 * GHZ, 2.972, 0.00151],
            [40.0 * GHZ, 2.965, 0.00173],
            [60.0 * GHZ, 2.959, 0.00186],
            [80.0 * GHZ, 2.954, 0.00195],
            [97.0 * GHZ, 2.950, 0.00207],
        ],
        "AGC TSM-DS3 data sheet (2026-07): design Dk and Df read from its microstrip ring-resonator graph (5 mil \
         core, 3-97 GHz). The sheet's table gives Dk 3.00 ± 0.05 and Df 0.0014 at 10 GHz, older sheets Df \
         0.0011. Used for: low-loss RF multilayers (phased arrays, radar manifolds, couplers, mmWave automotive \
         antennas, test boards).",
    ),
    dielectric(
        "rf60tc",
        "AGC RF-60TC",
        6.15,
        0.0020,
        Some(1e10),
        "AGC RF-60TC data sheet (2024-02): Dk and Df at 10 GHz (IPC-TM-650 2.5.5.5.1 mod.); its graphs show Dk \
         6.17 to 6.15 and Df 0.0019 to 0.0022 from 2 to 20 GHz. Used for: high-power amplifiers, small \
         antennas (GPS, patch, RFID), filters and couplers.",
    ),
    table(
        "rf10",
        "AGC RF-10",
        &[
            [1.0 * GHZ, 10.265, 0.00157],
            [2.0 * GHZ, 10.245, 0.00167],
            [3.0 * GHZ, 10.233, 0.00180],
            [5.0 * GHZ, 10.230, 0.00207],
            [7.0 * GHZ, 10.228, 0.00228],
            [10.0 * GHZ, 10.219, 0.00235],
            [11.3 * GHZ, 10.217, 0.00242],
        ],
        "AGC RF-10 data sheet (2024-02): Dk and Df read from its graph over frequency (1-11 GHz); the sheet's \
         table gives Dk 10.2 ± 0.3 and Df 0.0025 at 10 GHz. Used for: circuits made smaller by the high Dk (patch \
         and GPS antennas, filters, couplers, power dividers).",
    ),
    dielectric(
        "lpi_mask",
        "Generic LPI solder mask",
        3.8,
        0.025,
        Some(GHZ),
        "Generic liquid photoimageable (LPI) solder mask; Dk and Df at 1 GHz. Df 0.020-0.025 at 1 GHz agrees \
         across sources (Taiyo, Rogers, Tang et al. IPC APEX E39, Barnes et al. IPC APEX E17&S12-2, patent \
         US20170363958A1); Dk spreads from 3.3 to 4.3 with formulation, colour, method and moisture (Rogers: \
         typical LPI 3.3-3.8; Taiyo PSR-4000 and Tang's in-line extraction: 4.2-4.3). Moisture raises Dk by up to \
         9 % and Df as well (Barnes et al.). Use the fab's value when known. Used for: the solder mask over outer \
         layer traces (coated microstrip and CPWG).",
    ),
    dielectric(
        "fastrise27",
        "AGC fastRise FR-27-0040-43F (prepreg)",
        2.77,
        0.0014,
        Some(1e+10),
        "AGC fastRise data sheet: nominal Dk at 10 GHz, Df 0.0014 at 10 GHz and 0.0017 at 40 GHz (the \
         model through 10 GHz gives 0.0014 at 40 GHz); no glass, so no weave effects. Used for: low-loss \
         bonding of PTFE and hydrocarbon multilayers (77 GHz radar, ATE boards, filters, avionics).",
    ),
    dielectric(
        "fastrise28",
        "AGC fastRise FR-28-0040-50 (prepreg)",
        2.74,
        0.0014,
        Some(1e+10),
        "AGC fastRise data sheet: nominal Dk at 10 GHz (AGC's product list gives 2.76), Df at 10 GHz; no \
         glass. A higher-flow grade than FR-27-0040-43F. Used for: low-loss bonding of RF and high-speed \
         multilayers (radar, ATE boards).",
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
                properties: match e.values {
                    Values::Conductor(sigma, mu) => Properties::Conductor { sigma, mu },
                    Values::Dielectric(er, tand) => Properties::dielectric(er, tand),
                    Values::Table(rows) => Properties::Table(Table::new(
                        rows.iter().map(|&[f, er, tand]| TableRow { f, er, tand }).collect(),
                    )),
                },
                freq_hz: e.freq_hz,
                source: e.source.into(),
            })
            .collect()
    })
}
