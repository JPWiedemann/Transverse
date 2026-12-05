//! Full FEM analysis: Z0 and friends, losses and the ground split (the counterpart of [`super::full_analysis`]).

use transverse_core::dispersive::DispersiveLoss;
use transverse_core::losses::LossModel;
use transverse_core::{Ctl, TvResult};

use super::dispersion::dispersive_losses;
use super::fem::{FemSolution, analyze_fem};
use super::fem_loss::{loss_models, wall_derivative_fem};
use super::fem_split::ground_split_fem;
use super::{LineMatrices, PlanarParams, Split};

/// Losses and ground split of one mode.
pub struct ModeAnalysis {
    pub loss: LossModel,
    pub split: Split,
}

pub struct PlanarFemAnalysis {
    /// In the first mode: the line itself, or the odd (differential) mode of a pair.
    pub sol: FemSolution,
    /// Of the first mode.
    pub loss: LossModel,
    pub split: Split,
    /// The second mode of a pair: the even (common) one of equal traces.
    pub second: Option<ModeAnalysis>,
    /// The matrices per unit length of a pair.
    pub matrices: Option<LineMatrices>,
    /// The losses of every mode over frequency with dielectrics that change with it (`None`: all constant).
    pub dispersion: Option<Vec<DispersiveLoss>>,
}

/// Losses and ground splits for an existing solution.
pub fn analysis_from_fem(p: &PlanarParams, sol: FemSolution, ctl: &Ctl) -> TvResult<PlanarFemAnalysis> {
    let walls = wall_derivative_fem(p, &sol, ctl)?;
    let mut losses = loss_models(&sol, &walls).into_iter();
    let split = ground_split_fem(p, &sol)?;
    let loss = losses.next().expect("every solution has a mode");
    let second = match losses.next() {
        Some(loss) => Some(ModeAnalysis { loss, split: ground_split_fem(p, &sol.in_mode(1))? }),
        None => None,
    };
    let matrices = if second.is_some() { Some(LineMatrices::new(&sol, &walls, p.f)?) } else { None };
    let models: Vec<LossModel> = std::iter::once(loss).chain(second.as_ref().map(|s| s.loss)).collect();
    let dispersion = dispersive_losses(p, &sol, &models, ctl)?;
    Ok(PlanarFemAnalysis { sol, loss, split, second, matrices, dispersion })
}

/// FEM solution, Wheeler conductor loss with the dielectric loss model, and the ground split.
pub fn full_analysis_fem(p: &PlanarParams, ctl: &Ctl) -> TvResult<PlanarFemAnalysis> {
    analysis_from_fem(p, analyze_fem(p, &p.fem_options(), ctl)?, ctl)
}
