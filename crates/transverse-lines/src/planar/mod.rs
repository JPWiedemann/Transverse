//! CPWG / stripline-type coplanar waveguide in a PCB inner layer.
//!
//! Cross-section (not to scale), y = 0 at the bottom of the signal layer:
//!
//! ```text
//!     =============================================  ground plane 1 (optional), y = t + h1
//!           upper dielectric   h1, er1, tand1        | via fence 1 (optional)
//!     #######  s  [====== w ======]  s  ########      t   (signal + coplanar ground)
//!           lower dielectric   h2, er2, tand2        | via fence 2 (optional)
//!     =============================================  ground plane 2 (optional), y = -h2
//! ```
//!
//! All lengths in mm, frequency in Hz.

mod dispersion;
mod fem;
mod fem_analysis;
mod fem_field;
mod fem_loss;
mod fem_modes;
mod fem_morph;
mod fem_split;
mod fem_summary;
mod field;
mod form_specs;
mod grid;
mod ground_split;
mod mask;
mod matrices;
mod model;
mod params;
mod report;
mod schematic;
mod schematic_mask;
mod section;
mod sheet;
mod stackup;
mod structure;
mod surface_loss;
mod synthesis;
mod wheeler;

pub use dispersion::{SWEEP_RANGE, dispersive_losses};
pub use fem::{FemOptions, FemSolution, analyze_fem};
pub use fem_analysis::{ModeAnalysis, PlanarFemAnalysis, analysis_from_fem, full_analysis_fem};
pub use fem_field::field_data_fem;
pub use fem_loss::{loss_model_fem, loss_models, loss_models_fem, wall_derivative_fem, wheeler_dzdn_fem};
pub use fem_modes::{ModeKind, ModeValues, mode_values};
pub use fem_split::ground_split_fem;
pub use fem_summary::fem_accuracy;
pub use field::field_data;
pub use grid::*;
pub use ground_split::{GroundCat, Profile, Shares, Split, ground_split};
pub use mask::SolderMask;
pub use matrices::LineMatrices;
pub use model::PlanarLine;
pub use params::{
    Analytic, EtchMode, GapMode, MaterialIds, MeshMode, PlanarParams, Signals, WideSide, analytic,
};
pub use report::{report, report_fem};
pub use schematic::{SchematicFlags, schematic};
pub use section::GROWTH;
pub use stackup::{
    CopperLayer, MAT_AIR, MAT_GAP, MAT_LOWER, MAT_MASK, MAT_UPPER, Slab, Stackup, Trace, WallSpan,
};
pub use surface_loss::{Corner, Faces, corner_radius, finished_dl_dn, surface_dl_dn, surface_integral};
pub use synthesis::{DEFAULT_RTOL, SynthVar, synthesize, synthesize_fem, synthesize_pair_fem};
pub use wheeler::wheeler_dzdn;

use transverse_core::losses::LossModel;
use transverse_core::quasistatic::{self, Solution};
use transverse_core::{Ctl, TvError, TvResult};

/// Full analysis of one geometry (Z0, eps_eff, L', C', G'/omega, fields).
pub fn analyze(p: &PlanarParams, ctl: &Ctl) -> TvResult<Solution> {
    p.validate()?;
    if p.pair() {
        return Err(TvError::InvalidParam(
            "the grid solver has one signal conductor only: use the finite elements".into(),
        ));
    }
    if p.undercut() > 0.0 {
        return Err(TvError::InvalidParam(
            "the grid solver cannot represent etched (slanted) flanks: use the finite elements".into(),
        ));
    }
    if p.effective().mask {
        return Err(TvError::InvalidParam(
            "the grid solver cannot represent a solder mask: use the finite elements".into(),
        ));
    }
    if p.finish_stack()?.is_some() {
        return Err(TvError::InvalidParam(
            "the grid solver has no surface finish: use the finite elements".into(),
        ));
    }
    quasistatic::solve(p, &p.fd_options(), ctl)
}

/// Analysis with losses and ground split (CPWG-specific; [`PlanarLine`] converts it to the generic
/// [`crate::model::Analysis`]).
pub struct PlanarAnalysis {
    pub sol: Solution,
    pub loss: LossModel,
    pub split: Split,
}

/// Wheeler conductor loss and ground split for an existing solution.
pub fn analysis_from_solution(p: &PlanarParams, sol: Solution, ctl: &Ctl) -> TvResult<PlanarAnalysis> {
    let dzdn = wheeler_dzdn(p, &sol, ctl)?;
    let loss = LossModel {
        z0: sol.z0,
        eeff: sol.eeff,
        g_over_omega: sol.g_over_omega,
        dzdn,
        sigma: p.sigma,
        rq_mm: p.rq,
        mu: transverse_core::surface::Permeability::ONE,
        finish: None,
    };
    let split = ground_split(p, &sol);
    Ok(PlanarAnalysis { sol, loss, split })
}

/// Field solution + Wheeler conductor loss + dielectric loss model + ground split.
pub fn full_analysis(p: &PlanarParams, ctl: &Ctl) -> TvResult<PlanarAnalysis> {
    analysis_from_solution(p, analyze(p, ctl)?, ctl)
}
