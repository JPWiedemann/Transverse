//! Text report of an analysis (same content as the Python tool).

use std::fmt::Write;

use super::{
    EtchMode, GapMode, GroundCat, LineMatrices, PlanarAnalysis, PlanarFemAnalysis, PlanarParams, Shares,
    Split, WideSide, analytic,
};
use crate::materials::{Pick, finish};
use transverse_core::losses::LossModel;
use transverse_core::units::format_g;
use transverse_core::{C_LIGHT, NP2DB, guided_wavelength_mm, phase_deg};

/// The lumped values of a solution (any solver).
struct Lumped {
    z0: f64,
    eeff: f64,
    l: f64,
    c: f64,
}

pub fn report(title: &str, p: &PlanarParams, a: &PlanarAnalysis) -> String {
    let sol = &a.sol;
    let mut s = heading(title, p);
    if let Some(w) = p.table_warning() {
        let _ = writeln!(s, "(!) {w}\n");
    }
    let lumped = Lumped { z0: sol.z0, eeff: sol.eeff, l: sol.l, c: sol.c };
    mode_lines(&mut s, p, "Z0", &lumped, &a.loss, &a.split);
    analytic_line(&mut s, p);
    let acc = &sol.accuracy;
    let _ = writeln!(
        s,
        "Mesh            : {} x {} = {} nodes, min. cell {:.2} um",
        acc.nx,
        acc.ny,
        acc.nodes,
        acc.dmin_actual * 1e3
    );
    if let (Some(e), Some((za, zb))) = (acc.est_err, acc.levels) {
        let _ = writeln!(
            s,
            "Accuracy        : levels {za:.3} / {zb:.3} Ohm -> extrapolated {:.3} Ohm (fine-level error {:.2} %, extrapolated value better)",
            sol.z0,
            e * 100.0
        );
    }
    domain_line(&mut s, p, acc.margin);
    s
}

/// Report of a finite-element analysis.
pub fn report_fem(title: &str, p: &PlanarParams, a: &PlanarFemAnalysis) -> String {
    let sol = &a.sol;
    let mut s = heading(title, p);
    if let Some(w) = p.table_warning() {
        let _ = writeln!(s, "(!) {w}\n");
    }
    let lumped = |k: usize| {
        let m = &sol.modes[k];
        Lumped { z0: m.z0, eeff: m.eeff, l: m.l, c: m.c }
    };
    match (&a.second, sol.common_impedance(), sol.coupling()) {
        (Some(second), Some(common), Some(coupling)) => {
            let _ =
                writeln!(s, "Zdiff           = {:8.3} Ohm  (2 x odd-mode impedance)", sol.target_impedance());
            let _ = writeln!(s, "Zcomm           = {common:8.3} Ohm  (even-mode impedance / 2)");
            let _ = writeln!(s, "Coupling        = {coupling:8.4}      ((Zeven - Zodd) / (Zeven + Zodd))\n");
            let _ = writeln!(
                s,
                "Per mode below: impedance, L', C', R' and G' are those of one trace; the losses in dB, delay and phase\nare those of the mode as a whole.\n"
            );
            for (k, (loss, split)) in
                [(&a.loss, &a.split), (&second.loss, &second.split)].into_iter().enumerate()
            {
                let kind = sol.modes[k].kind;
                let _ = writeln!(s, "--- {} ---", kind.label());
                mode_lines(&mut s, p, kind.impedance_name(), &lumped(k), loss, split);
            }
        }
        _ => mode_lines(&mut s, p, "Z0", &lumped(0), &a.loss, &a.split),
    }
    if let Some(m) = &a.matrices {
        matrix_lines(&mut s, p, m);
    }
    analytic_line(&mut s, p);
    let acc = &sol.accuracy;
    let (nodes, elements) = (sol.mesh.pts.len(), sol.mesh.tris.len());
    let _ = writeln!(
        s,
        "Mesh            : finite elements (quadratic), {nodes} nodes, {elements} triangles, min. edge {:.2} um",
        super::fem_summary::min_edge(&sol.mesh) * 1e3
    );
    if sol.half.is_some() {
        let _ = writeln!(s, "                  (the structure is symmetric: one half solved, then mirrored)");
    }
    if acc.nodes.len() >= 2 {
        let z0 = acc.z0();
        let k = z0.len();
        let how = match (sol.adaptive, acc.order) {
            (true, _) => format!("adaptive refinement, {k} meshes"),
            (false, Some(_)) => format!("{k} mesh levels, extrapolated"),
            (false, None) => format!("{k} mesh levels"),
        };
        // of a pair the refinement is judged by every entry of the impedance matrix; Z11 is shown
        let name = if p.pair() { "Z11" } else { "Z0" };
        let _ = writeln!(
            s,
            "Accuracy        : {how}; {name} of the last two {:.3} / {:.3} Ohm (estimated error {:.2} %)",
            z0[k - 2],
            z0[k - 1],
            acc.est_err * 100.0
        );
    }
    domain_line(&mut s, p, sol.margin);
    s
}

fn domain_line(s: &mut String, p: &PlanarParams, margin: f64) {
    if margin > 0.0 {
        let _ = writeln!(
            s,
            "Domain          : open structure, extension {margin:.3} mm (converged to < {} %)",
            p.tol / 4.0
        );
    }
}

/// The structure and its dimensions.
fn geometry_lines(w: &mut String, e: &PlanarParams) {
    let mut sizes = vec![format!("w = {:.2} um", e.w * 1e3)];
    if e.pair() {
        sizes.push(format!("d = {:.2} um", e.d * 1e3));
    }
    if e.coplanar {
        sizes.push(format!("s = {:.2} um", e.s * 1e3));
    }
    sizes.push(format!("t = {:.2} um", e.t * 1e3));
    if e.fence1 || e.fence2 || e.side_walls {
        sizes.push(format!("g = {:.3} mm", e.g));
    }
    let _ = writeln!(w, "Geometry : {}", sizes.join(", "));
    if e.undercut() > 0.0 {
        let given = match e.etch {
            EtchMode::Factor => format!("etch factor {}", format_g(e.etch_factor)),
            _ => format!("width difference {:.2} um", e.etch_delta * 1e3),
        };
        let face = if e.etch_wide == WideSide::Bottom { "bottom" } else { "top" };
        let _ = writeln!(w, "Etching  : {given}, wide side at the {face}; w, s and g are measured there");
        let _ = writeln!(
            w,
            "           narrow width {:.2} um, undercut {:.2} um per side, flank angle {:.1} deg",
            e.narrow_width() * 1e3,
            e.undercut() * 1e3,
            e.flank_angle_deg()
        );
    }
    if e.mask {
        let lies = if e.gap_mode == GapMode::Upper { "conformal" } else { "flat on the filled gap" };
        let cutout = if e.mask_open > 0.0 {
            format!("cutout {:.2} um from each signal centre", e.mask_open * 1e3)
        } else {
            "no cutout".to_string()
        };
        let over = if e.finish_under_mask && finish(&e.finish).is_some_and(|f| !f.is_bare()) {
            ", over the finish"
        } else {
            ""
        };
        let _ = writeln!(w, "Mask     : solder mask {:.2} um, {lies}, {cutout}{over}", e.mask_t * 1e3);
    }
    let yn = |on: bool, name: &str| if on { name.to_string() } else { format!("no {name}") };
    let mut parts = Vec::new();
    if !e.upper {
        parts.push("air above".to_string());
    }
    if e.upper {
        parts.push(yn(e.plane1, "plane 1"));
    }
    parts.push(yn(e.plane2, "plane 2"));
    if e.coplanar {
        if e.upper {
            parts.push(yn(e.fence1, "fence 1"));
        }
        parts.push(yn(e.fence2, "fence 2"));
    } else if e.side_walls {
        parts.push("via fences".to_string());
    }
    let total = match (e.coplanar, e.pair()) {
        (true, false) => format!("2s + w = {:.2} um   ", (2.0 * e.s + e.w) * 1e3),
        (true, true) => format!("2s + 2w + d = {:.2} um   ", (2.0 * e.s + e.trace_span()) * 1e3),
        _ => String::new(),
    };
    let kind = if e.pair() { "edge-coupled differential pair, " } else { "" };
    let _ = writeln!(w, "           {total}{kind}{}  [{}]", e.structure_name(), parts.join(", "));
    let _ = writeln!(w, "Materials: {}\n", e.materials_summary());
}

/// The name of a picked material and the values used, e.g. "Rogers RO4350B (er 3.66, tan d 0.0037)".
fn material_text(pick: &Pick, values: String) -> String {
    match pick.name() {
        Some(name) => format!("{name} ({values})"),
        None => values,
    }
}

impl PlanarParams {
    /// The materials and their values, e.g. "lower Rogers RO4350B (er 3.66, tan d 0.0037); metal ...".
    pub fn materials_summary(&self) -> String {
        material_parts(&self.effective()).join("; ")
    }
}

/// The materials of the effective structure: the upper half only if there is one, the material beside the trace
/// only if it is not one of the halves.
fn material_parts(e: &PlanarParams) -> Vec<String> {
    let diel = |er: f64, tand: f64| format!("er {}, tan d {}", format_g(er), format_g(tand));
    let m = &e.materials;
    let mut parts = Vec::new();
    if e.upper {
        parts.push(format!("upper {}", material_text(&m.upper, diel(e.er1, e.tand1))));
    }
    parts.push(format!("lower {}", material_text(&m.lower, diel(e.er2, e.tand2))));
    if e.gap_mode == GapMode::Custom {
        let (er, tand) = e.gap_props();
        parts.push(format!("beside the trace {}", material_text(&m.gap, diel(er, tand))));
    }
    if e.mask {
        parts.push(format!("mask {}", material_text(&m.mask, diel(e.er_mask, e.tand_mask))));
    }
    let sigma = format!("{} MS/m", format_g(e.sigma / 1e6));
    parts.push(format!("metal {}", material_text(&m.conductor, sigma)));
    if let Some(f) = finish(&e.finish).filter(|f| !f.is_bare()) {
        let on = if e.mask && e.finish_under_mask {
            "on the copper, under the mask too"
        } else {
            "on the exposed copper"
        };
        parts.push(format!("finish {} ({}) {on}", f.name, f.summary()));
    }
    parts
}

/// The structure and its dimensions as lines of text without the report's indentation.
pub(super) fn geometry_text(p: &PlanarParams) -> Vec<String> {
    let mut s = String::new();
    geometry_lines(&mut s, &p.effective());
    s.lines()
        .map(|l| {
            let l = l.trim();
            ["Geometry : ", "Etching  : ", "Mask     : ", "Materials: "]
                .iter()
                .fold(l, |l, p| l.trim_start_matches(p))
                .to_string()
        })
        .filter(|l| !l.is_empty())
        .map(|l| l.replace(" um", " µm"))
        .collect()
}

/// Title and geometry.
fn heading(title: &str, p: &PlanarParams) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "=== {title} ===");
    geometry_lines(&mut s, &p.effective());
    s
}

/// The values, losses and ground split of one mode.
fn mode_lines(w: &mut String, p: &PlanarParams, z: &str, sol: &Lumped, loss: &LossModel, split: &Split) {
    let lo = loss.at(p.f);
    let to_db_mm = NP2DB / 1000.0;
    let (ac, ad) = (lo.alpha_c * to_db_mm, lo.alpha_d * to_db_mm);
    let tot = ac + ad;
    let vp = C_LIGHT / sol.eeff.sqrt();
    let e = p.effective();
    let _ = writeln!(w, "{z:15} = {:8.3} Ohm", sol.z0);
    let _ = writeln!(w, "eps_eff         = {:8.4}", sol.eeff);
    let _ = writeln!(w, "v_p             = {:8.4} c", vp / C_LIGHT);
    let _ =
        writeln!(w, "Delay           = {:8.3} ps/mm   ({:.2} ps/in)", 1e12 / vp * 1e-3, 1e12 / vp * 0.0254);
    let _ = writeln!(w, "L'              = {:8.4} nH/mm", sol.l * 1e6);
    let _ = writeln!(w, "C'              = {:8.4} pF/mm\n", sol.c * 1e9);
    let _ = writeln!(w, "@ f = {} GHz", p.f / 1e9);
    let lambda = guided_wavelength_mm(p.f, sol.eeff);
    let _ = writeln!(
        w,
        "Wavelength      = {lambda:8.3} mm  (free space {:.3} mm)",
        guided_wavelength_mm(p.f, 1.0)
    );
    let mut warn = String::new();
    if p.t > 0.0 && p.t * 1e-3 < 3.0 * lo.delta {
        warn.push_str("   (!) t < 3*delta: Rs model inaccurate");
    }
    if p.t == 0.0 {
        warn.push_str("   (!) t = 0: conductor loss only indicative");
    }
    let _ = writeln!(w, "Skin depth      = {:8.3} um{warn}", lo.delta * 1e6);
    let _ = writeln!(w, "Rs              = {:8.3} mOhm/sq  (roughness factor {:.3})", lo.rs * 1e3, lo.krough);
    let _ = writeln!(w, "R'              = {:8.4} Ohm/mm", lo.r * 1e-3);
    let _ = writeln!(w, "G'              = {:8.5} mS/mm", lo.g * 1e3 * 1e-3);
    let _ = writeln!(w, "Conductor loss  = {ac:8.5} dB/mm  ({:.4} dB/in)", ac * 25.4);
    if loss.finish.is_some() {
        let af = lo.alpha_c_finish * to_db_mm;
        let _ = writeln!(
            w,
            "  on finished   = {af:8.5} dB/mm  ({:.4} dB/in), Rs {:.3} mOhm/sq",
            af * 25.4,
            lo.rs_finish * 1e3
        );
        let _ = writeln!(
            w,
            "  on bare copper= {:8.5} dB/mm  ({:.4} dB/in), Rs {:.3} mOhm/sq",
            ac - af,
            (ac - af) * 25.4,
            lo.rs * 1e3
        );
    }
    let _ = writeln!(w, "Dielectric loss = {ad:8.5} dB/mm  ({:.4} dB/in)", ad * 25.4);
    let _ = writeln!(w, "Total loss      = {tot:8.5} dB/mm  ({:.4} dB/in)", tot * 25.4);
    let _ = writeln!(
        w,
        "Length {} mm : {:.3} dB, delay {:.1} ps, phase {:.2} deg ({:.4} wavelengths)\n",
        format_g(p.length),
        tot * p.length,
        1e12 / vp * p.length * 1e-3,
        phase_deg(p.length, lambda),
        p.length / lambda
    );

    let (fd, cur) = (&split.field, &split.current);
    let _ = writeln!(w, "Ground split                     E-field   Return current (HF)");
    let row = |w: &mut String, indent: &str, width: usize, c: GroundCat| {
        let _ = writeln!(
            w,
            "{indent}{:width$}{:6.1} %   {:6.1} %",
            c.label(),
            fd.get(c),
            cur.get(c),
            width = width
        );
    };
    if e.plane1 {
        row(w, "  ", 31, GroundCat::Plane1);
    }
    if e.plane2 {
        row(w, "  ", 31, GroundCat::Plane2);
    }
    if e.coplanar {
        let _ =
            writeln!(w, "  {:31}{:6.1} %   {:6.1} %", "Coplanar ground (total)", fd.coplanar, cur.coplanar);
        for c in GroundCat::COPLANAR {
            if c == GroundCat::CopOuter && fd.get(c) < 0.05 && cur.get(c) < 0.05 {
                continue;
            }
            row(w, "    ", 29, c);
        }
    }
    if e.fence1 {
        row(w, "  ", 31, GroundCat::Fence1);
    }
    if e.fence2 {
        row(w, "  ", 31, GroundCat::Fence2);
    }
    if e.side_walls {
        let sum = |s: &Shares| s.get(GroundCat::Fence1) + s.get(GroundCat::Fence2);
        let _ = writeln!(w, "  {:31}{:6.1} %   {:6.1} %", "Via fences", sum(fd), sum(cur));
    }
    if !p.closed() {
        row(w, "  ", 31, GroundCat::Boundary);
    }
    if let Some(x) = split.x90_planes {
        let _ = writeln!(w, "  90 % of plane current within |x| <= {x:.3} mm");
    }
    if e.coplanar {
        let _ = writeln!(w, "  90 % of coplanar current within {:.3} mm of the gap edge", split.x90_cop);
    }
    let _ = writeln!(w);
}

/// The matrices per unit length of a pair.
fn matrix_lines(w: &mut String, p: &PlanarParams, m: &LineMatrices) {
    let _ =
        writeln!(w, "Matrices (1 = left trace, 2 = right trace; R' and G' at {} GHz)", format_g(p.f / 1e9));
    let _ = writeln!(w, "{:24}{:>12}{:>12}{:>12}", "", "11", "12", "22");
    for (name, values, digits) in m.rows() {
        let [a, b, c] = values;
        let _ = writeln!(w, "  {name:22}{a:12.digits$}{b:12.digits$}{c:12.digits$}");
    }
    let _ = writeln!(w);
}

fn analytic_line(w: &mut String, p: &PlanarParams) {
    let e = p.effective();
    if let Some(a) = analytic(p) {
        let note = match (a.method, a.exact) {
            ("conformal mapping", true) => String::new(),
            ("conformal mapping", false) if e.coplanar => {
                "  (rough: open side treated as filled half-space)".into()
            }
            (method, false) => format!("  (estimate: {method})"),
            (_, true) => String::new(),
        };
        let _ = writeln!(w, "Analytic (t=0)  : Z0 = {:.2} Ohm, eps_eff = {:.3}{note}", a.z0, a.eeff);
    }
}
