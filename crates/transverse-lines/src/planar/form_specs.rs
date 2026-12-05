//! The parameter form of the planar line: its fields, when each of them is shown, the synthesis targets and the
//! preset buttons.

use crate::materials::FINISH_NAMES;
use crate::materials::MaterialClass::{Conductor, Dielectric};
use crate::model::*;

const STRUCTURE: &str = "Structure";
const GEO: &str = "Geometry";
const UP: &str = "Upper half";
const LO: &str = "Lower half";
const GAP: &str = "Material beside the trace";
const MASK: &str = "Solder mask";
const COND: &str = "Conductor";
const FREQ: &str = "Frequency / length";
const MESH: &str = "Mesh";

const fn spec(key: &'static str, label: &'static str, group: &'static str, kind: ParamKind) -> ParamSpec {
    ParamSpec { key, label, group, kind, visible_when: &[] }
}

const fn when(mut s: ParamSpec, visible_when: Visibility) -> ParamSpec {
    s.visible_when = visible_when;
    s
}

const fn is(key: &'static str, value: usize) -> Condition {
    Condition { key, value, not: false }
}

/// Copper has a thickness, and with it flanks that can be etched.
const THICK: Condition = Condition { key: "t", value: 0, not: true };

const COPLANAR: Visibility = &[&[is("coplanar", 1)]];
const SINGLE: Visibility = &[&[is("signals", 0)]];
const PAIR: Visibility = &[&[is("signals", 1)]];
const PAIR_COPLANAR: Visibility = &[&[is("signals", 1), is("coplanar", 1)]];
const SINGLE_COPLANAR: Visibility = &[&[is("signals", 0), is("coplanar", 1)]];
const UPPER: Visibility = &[&[is("upper", 1)]];
const OUTER: Visibility = &[&[is("upper", 0)]];
const MASKED: Visibility = &[&[is("upper", 0), is("mask", 1)]];
/// Outer copper that is exposed somewhere: no mask, or a mask with cutouts.
const EXPOSED: Visibility = &[
    &[is("upper", 0), is("mask", 0)],
    &[is("upper", 0), is("mask", 1), Condition { key: "mask_open", value: 0, not: true }],
    &[is("upper", 0), is("mask", 1), is("finish_under_mask", 1)],
];
const OWN_UPPER_MATERIAL: Visibility = &[&[is("upper", 1), is("upper_same", 0)]];
const UPPER_FENCE: Visibility = &[&[is("upper", 1), is("coplanar", 1)]];
const SIDE_WALLS: Visibility = &[&[is("coplanar", 0), is("upper", 1), is("plane1", 1), is("plane2", 1)]];
/// The fence distance: next to a via fence on the coplanar ground, or next to a side wall.
const FENCE_DISTANCE: Visibility = &[
    &[is("coplanar", 1), is("upper", 1), is("fence1", 1)],
    &[is("coplanar", 1), is("fence2", 1)],
    &[is("coplanar", 0), is("upper", 1), is("plane1", 1), is("plane2", 1), is("side_walls", 1)],
];
const ETCHING: Visibility = &[&[THICK]];
const ETCHED: Visibility = &[&[THICK, is("etch", 1)], &[THICK, is("etch", 2)]];
const ETCH_FACTOR: Visibility = &[&[THICK, is("etch", 1)]];
const ETCH_DELTA: Visibility = &[&[THICK, is("etch", 2)]];
const CUSTOM_GAP: Visibility = &[&[is("gap_mode", 2)]];
const MANUAL_MESH: Visibility = &[&[is("mesh_mode", 1)]];

const fn len(mm: f64, unit: &'static str) -> ParamKind {
    ParamKind::Length { default_mm: mm, unit, lambda: false }
}

const fn mesh_len(mm: f64) -> ParamKind {
    ParamKind::Length { default_mm: mm, unit: "µm", lambda: true }
}

const fn num(default: f64, unit: &'static str) -> ParamKind {
    ParamKind::Number { default, unit, scale: 1.0 }
}

const fn material(class: crate::materials::MaterialClass, fields: &'static [&'static str]) -> ParamKind {
    ParamKind::Material { class, fields }
}

const SIGNAL_CHOICES: &[&str] = &["Single", "Differential pair"];
const GAP_CHOICES: &[&str] = &["upper (or air)", "lower", "custom"];
const ETCH_CHOICES: &[&str] = &["Rectangular", "Etch factor", "Width difference"];
const WIDE_CHOICES: &[&str] = &["bottom", "top"];
const MESH_CHOICES: &[&str] = &["Auto (target error)", "Manual"];

/// Parameter form of the planar line (defaults equal [`PlanarParams::default`]).
pub(super) static SPECS: [ParamSpec; 49] = [
    spec("signals", "Signals", STRUCTURE, ParamKind::Choice(SIGNAL_CHOICES, 0)),
    spec("coplanar", "Coplanar ground", STRUCTURE, ParamKind::Bool(true)),
    spec("upper", "Upper half (else air above)", STRUCTURE, ParamKind::Bool(true)),
    spec("w", "Trace width w", GEO, len(0.3605, "mm")),
    when(spec("d", "Pair gap d (edge to edge)", GEO, len(0.2, "mm")), PAIR),
    when(spec("s", "Gap s", GEO, len(0.11, "mm")), COPLANAR),
    spec("t", "Copper thickness t", GEO, len(0.018, "µm")),
    when(spec("etch", "Etched flanks", GEO, ParamKind::Choice(ETCH_CHOICES, 0)), ETCHING),
    when(spec("etch_factor", "Etch factor (t / undercut per side)", GEO, num(2.0, "")), ETCH_FACTOR),
    when(spec("etch_delta", "Width difference (wide - narrow)", GEO, len(0.02, "µm")), ETCH_DELTA),
    when(spec("etch_wide", "Wide side (w, s, g are there)", GEO, ParamKind::Choice(WIDE_CHOICES, 0)), ETCHED),
    when(spec("side_walls", "Via fences (plane to plane)", GEO, ParamKind::Bool(false)), SIDE_WALLS),
    when(spec("g", "Via fence distance g", GEO, len(1.0, "mm")), FENCE_DISTANCE),
    when(spec("upper_same", "Same er, tan d as lower", UP, ParamKind::Bool(false)), UPPER),
    when(spec("h1", "Height h1", UP, len(0.204, "mm")), UPPER),
    when(spec("mat1", "Material", UP, material(Dielectric, &["er1", "tand1"])), OWN_UPPER_MATERIAL),
    when(spec("er1", "er1", UP, num(3.52, "")), OWN_UPPER_MATERIAL),
    when(spec("tand1", "tan d1", UP, num(0.02, "")), OWN_UPPER_MATERIAL),
    when(spec("plane1", "Ground plane 1 (top)", UP, ParamKind::Bool(true)), UPPER),
    when(spec("fence1", "Via fence 1 (coplanar to top)", UP, ParamKind::Bool(true)), UPPER_FENCE),
    spec("h2", "Height h2", LO, len(0.254, "mm")),
    spec("mat2", "Material", LO, material(Dielectric, &["er2", "tand2"])),
    spec("er2", "er2", LO, num(3.66, "")),
    spec("tand2", "tan d2", LO, num(0.02, "")),
    spec("plane2", "Ground plane 2 (bottom)", LO, ParamKind::Bool(true)),
    when(spec("fence2", "Via fence 2 (coplanar to bottom)", LO, ParamKind::Bool(true)), COPLANAR),
    spec("gap_mode", "Material", GAP, ParamKind::Choice(GAP_CHOICES, 0)),
    when(spec("mat_gap", "Custom material", GAP, material(Dielectric, &["er_gap", "tand_gap"])), CUSTOM_GAP),
    when(spec("er_gap", "er gap (custom)", GAP, num(3.52, "")), CUSTOM_GAP),
    when(spec("tand_gap", "tan d gap (custom)", GAP, num(0.02, "")), CUSTOM_GAP),
    when(spec("mask", "With solder mask", MASK, ParamKind::Bool(false)), OUTER),
    when(spec("mask_t", "Solder mask thickness", MASK, len(0.020, "µm")), MASKED),
    when(spec("mask_open", "Mask cutout (from signal centre)", MASK, len(0.0, "µm")), MASKED),
    when(spec("finish_under_mask", "Finish under the mask too", MASK, ParamKind::Bool(false)), MASKED),
    when(spec("mat_mask", "Material", MASK, material(Dielectric, &["er_mask", "tand_mask"])), MASKED),
    when(spec("er_mask", "er mask", MASK, num(3.8, "")), MASKED),
    when(spec("tand_mask", "tan d mask", MASK, num(0.025, "")), MASKED),
    spec("mat_cond", "Metal", COND, material(Conductor, &["sigma"])),
    when(spec("finish", "Surface finish", COND, ParamKind::Choice(&FINISH_NAMES, 0)), EXPOSED),
    spec("sigma", "Conductivity", COND, ParamKind::Number { default: 5.8e7, unit: "MS/m", scale: 1e6 }),
    spec("rq", "Roughness Rq", COND, len(0.0, "µm")),
    spec("f", "Frequency", FREQ, ParamKind::Frequency { default_hz: 1e9, unit: "GHz" }),
    spec("length", "Line length", FREQ, len(100.0, "mm")),
    spec("mesh_mode", "Mode", MESH, ParamKind::Choice(MESH_CHOICES, 0)),
    spec("tol", "Target error", MESH, num(0.5, "%")),
    when(spec("dmin", "Min. cell (edges)", MESH, mesh_len(0.002)), MANUAL_MESH),
    when(spec("dmax", "Max. cell (core)", MESH, mesh_len(0.02)), MANUAL_MESH),
    spec("max_nodes", "Max. nodes", MESH, num(600_000.0, "")),
    spec("margin", "Domain margin (0=auto)", MESH, len(0.0, "mm")),
];

const fn target(
    id: &'static str,
    label: &'static str,
    quantity: &'static str,
    visible_when: Visibility,
) -> SynthTarget {
    SynthTarget { id, label, quantity, second: None, visible_when }
}

pub(super) static SYNTH: [SynthTarget; 7] = [
    target("w", "w", "Z0", SINGLE),
    target("s", "s (w fixed)", "Z0", SINGLE_COPLANAR),
    target("w_total", "w (2s+w fixed)", "Z0", SINGLE_COPLANAR),
    target("pair_w", "w", "Zdiff", PAIR),
    target("d", "pair gap d (w fixed)", "Zdiff", PAIR),
    target("pair_s", "s (w fixed)", "Zdiff", PAIR_COPLANAR),
    SynthTarget {
        id: "pair_wd",
        label: "w and d (Zdiff + Zcomm)",
        quantity: "Zdiff",
        second: Some("Zcomm"),
        visible_when: PAIR,
    },
];

/// The settings of a preset: all structure switches, and the upper dielectric beside the trace (which is air
/// without an upper half). Dimensions and materials stay as they are.
macro_rules! structure {
    ($coplanar:expr, $upper:expr, $plane1:expr, $plane2:expr, $fence1:expr, $fence2:expr) => {
        &[
            ("coplanar", ParamValue::Bool($coplanar)),
            ("upper", ParamValue::Bool($upper)),
            ("plane1", ParamValue::Bool($plane1)),
            ("plane2", ParamValue::Bool($plane2)),
            ("fence1", ParamValue::Bool($fence1)),
            ("fence2", ParamValue::Bool($fence2)),
            ("side_walls", ParamValue::Bool(false)),
            ("gap_mode", ParamValue::Num(0.0)),
        ]
    };
}

pub(super) static PRESETS: [Preset; 5] = [
    Preset {
        id: "cpwg_inner",
        label: "CPWG, inner layer",
        values: structure!(true, true, true, true, true, true),
    },
    Preset {
        id: "cpwg_outer",
        label: "CPWG, outer layer",
        values: structure!(true, false, false, true, false, true),
    },
    Preset {
        id: "cpw",
        label: "CPW, no planes",
        values: structure!(true, false, false, false, false, false),
    },
    Preset { id: "stripline", label: "Stripline", values: structure!(false, true, true, true, false, false) },
    Preset {
        id: "microstrip",
        label: "Microstrip",
        values: structure!(false, false, false, true, false, false),
    },
];
