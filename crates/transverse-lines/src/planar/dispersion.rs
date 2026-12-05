//! Losses over frequency with dielectrics that change with frequency.
//!
//! The analysis is made at the frequency of the form, with the materials' values there. For the loss plot the
//! dielectric problem is solved again on the final mesh (same elements, other material values) at the
//! frequencies [`sample_frequencies`] picks from the material curves, and the modes are interpolated in log f
//! ([`DispersiveLoss`]). Constant materials need none of this: the analysis is all there is.

use transverse_core::dielectric::Dispersion;
use transverse_core::dispersive::{DispersiveLoss, ModeSample, sample_frequencies};
use transverse_core::losses::LossModel;
use transverse_core::{Ctl, TvResult};

use super::fem::FemSolution;
use super::fem_modes::mode_values;
use super::{GapMode, PlanarParams};
use crate::section_solve::half::solve_half_mesh;
use crate::section_solve::solve_mesh;

/// Frequencies the sweep covers [Hz]: the loss plot starts at a 400th of its top; above 200 GHz a quasi-static
/// line means little. Outside, the end values are kept.
pub const SWEEP_RANGE: (f64, f64) = (1e6, 2e11);
/// Largest error of the linear interpolation of the material curves between samples, relative to their largest
/// value: er (well below the target error of the analysis), and er tan d (the dielectric loss, to 1 %).
const CURVE_TOL: [f64; 2] = [1e-3, 1e-2];
/// Most frequencies solved (the analysis frequency included).
const MAX_SAMPLES: usize = 40;

impl PlanarParams {
    /// The frequency models of the dielectrics the structure uses (upper, lower, beside the trace, solder mask); none for
    /// constant ones.
    pub fn dispersive_dielectrics(&self) -> Vec<Dispersion> {
        let e = self.effective();
        let m = &e.materials;
        let mut picks = vec![&m.lower];
        if e.upper && !e.upper_same {
            picks.push(&m.upper);
        }
        if e.gap_mode == GapMode::Custom {
            picks.push(&m.gap);
        }
        if e.mask {
            picks.push(&m.mask);
        }
        picks.into_iter().filter_map(|p| p.material().ok().flatten().and_then(|m| m.model())).collect()
    }

    /// The same line with the material values at `f` [Hz] (typed values stay).
    pub fn at_frequency(&self, f: f64) -> TvResult<Self> {
        let mut q = self.clone();
        q.f = f;
        q.apply_materials()?;
        Ok(q)
    }

    /// The table ranges the frequency `f` [Hz] lies outside of: values there are the table's end values.
    pub fn outside_tables(&self, f: f64) -> Vec<(f64, f64)> {
        self.dispersive_dielectrics()
            .iter()
            .filter_map(Dispersion::valid_range)
            .filter(|(a, b)| f < *a * (1.0 - 1e-9) || f > *b * (1.0 + 1e-9))
            .collect()
    }
}

impl PlanarParams {
    /// A warning when the analysis frequency lies outside a material table: the table's end values are used.
    pub fn table_warning(&self) -> Option<String> {
        use transverse_core::units::format_g;
        let (a, b) = *self.outside_tables(self.f).first()?;
        Some(format!(
            "The analysis frequency lies outside a material table ({} to {} GHz): its end values are used.",
            format_g(a / 1e9),
            format_g(b / 1e9)
        ))
    }
}

/// The frequency responses of the modes of `sol` (in its order), with `losses` their loss models at the analysis
/// frequency; `None` when every dielectric in use is constant (the loss models are then exact at every
/// frequency).
pub fn dispersive_losses(
    p: &PlanarParams,
    sol: &FemSolution,
    losses: &[LossModel],
    ctl: &Ctl,
) -> TvResult<Option<Vec<DispersiveLoss>>> {
    let models = p.dispersive_dielectrics();
    if models.is_empty() {
        return Ok(None);
    }
    let curves = |f: f64| -> Vec<f64> {
        models
            .iter()
            .flat_map(|m| {
                let (er, tand) = m.at(f);
                [er, er * tand]
            })
            .collect()
    };
    let breakpoints: Vec<f64> = models.iter().flat_map(Dispersion::breakpoints).collect();
    let fs = sample_frequencies(&curves, &breakpoints, p.f, SWEEP_RANGE, &CURVE_TOL, MAX_SAMPLES);
    let mut samples: Vec<Vec<ModeSample>> = vec![Vec::new(); sol.modes.len()];
    let sample = |m: &super::fem_modes::ModeValues, f: f64| ModeSample {
        f,
        z0: m.z0,
        eeff: m.eeff,
        g_over_omega: m.g_over_omega,
    };
    for (k, &f) in fs.iter().enumerate() {
        ctl.check()?;
        if (f / p.f - 1.0).abs() < 1e-9 {
            // the analysis itself
            for (out, m) in samples.iter_mut().zip(&sol.modes) {
                out.push(sample(m, f));
            }
            continue;
        }
        ctl.msg(&format!("Dielectric dispersion: {} of {}, {:.4} GHz ...", k + 1, fs.len(), f / 1e9));
        let q = p.at_frequency(f)?;
        let caps = match &sol.half {
            Some(half) => {
                let cs = q.half_cross_section(sol.margin);
                solve_half_mesh(&cs, half.clone(), sol.caps.signals(), sol.order, ctl)?.caps
            }
            None => solve_mesh(&q.cross_section(sol.margin), sol.mesh.clone(), sol.order, ctl)?.caps,
        };
        let (_, modes) = mode_values(caps)?;
        for (out, m) in samples.iter_mut().zip(&modes) {
            out.push(sample(m, f));
        }
    }
    Ok(Some(losses.iter().zip(samples).map(|(l, s)| DispersiveLoss::new(*l, s)).collect()))
}
