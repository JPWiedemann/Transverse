//! Conductor and dielectric loss of the FEM backend.
//!
//! Conductor loss by Wheeler's incremental-inductance rule, as for the grid ([`super::wheeler`]), for all signals
//! at once: all metal walls move by +dn / -dn in the air solution, and the change of the inductance matrix `L`
//! with them gives the resistance matrix `R = Rs / mu0 * dL/dn` and the loss of every mode
//! ([`transverse_core::modes::mode_loss_model`]; for one signal this is `dZ0_air/dn`). The shifted geometries are
//! not meshed anew: the final mesh of the main solution is moved with the walls ([`super::fem_morph`]). Both
//! solves then have the same elements, so their discretisation errors cancel in the difference.

use transverse_core::losses::LossModel;
use transverse_core::matrix::SymMatrix;
use transverse_core::modes::{WallDerivative, mode_loss_model};
use transverse_core::{Ctl, TvResult};

use super::fem::FemSolution;
use super::fem_modes::mode_values;
use super::fem_morph::move_mesh;
use super::surface_loss::finished_dl_dn;
use super::wheeler::wheeler_step;
use super::{GapMode, MeshMode, PlanarParams};
use crate::section_solve::half::solve_half_mesh;
use crate::section_solve::solve_mesh;

/// `dL/dn` of the solution `sol`, with its mesh settings and domain, and the metal it was made of.
pub fn wall_derivative_fem(p: &PlanarParams, sol: &FemSolution, ctl: &Ctl) -> TvResult<WallDerivative> {
    let dn = wheeler_step(p);
    let pa = PlanarParams {
        er1: 1.0,
        er2: 1.0,
        gap_mode: GapMode::Custom,
        er_gap: 1.0,
        er_mask: 1.0,
        mesh_mode: MeshMode::Auto,
        margin: if sol.margin > 0.0 { sol.margin } else { 1.0 },
        ..p.clone()
    };
    let inductance = |d: f64| -> TvResult<SymMatrix> {
        ctl.msg(&format!("Conductor loss (Wheeler): wall shift {:+.2} um ...", d * 1e3));
        let q = pa.walls_receded(d);
        // where one half was solved, that half is moved and solved again
        let caps = match &sol.half {
            Some(half) => {
                let mesh = move_mesh(half, p, &q, sol.margin, q.margin);
                let cs = q.half_cross_section(q.margin);
                solve_half_mesh(&cs, mesh, sol.caps.signals(), sol.order, ctl)?.caps
            }
            None => {
                let mesh = move_mesh(&sol.mesh, p, &q, sol.margin, q.margin);
                solve_mesh(&q.cross_section(q.margin), mesh, sol.order, ctl)?.caps
            }
        };
        mode_values(caps)?.0.inductance()
    };
    let (out, back) = (inductance(dn)?, inductance(-dn)?);
    let per_metre = 2.0 * dn * 1e-3;
    let dl_dn = SymMatrix::from_fn(out.n(), |i, j| (out.get(i, j) - back.get(i, j)) / per_metre);
    let metal = p.conductor_metal();
    let finish = match p.finish_stack()? {
        Some(stack) => {
            ctl.msg("Conductor loss: finished faces ...");
            Some((finished_dl_dn(p, sol, &dl_dn)?, stack))
        }
        None => None,
    };
    Ok(WallDerivative { dl_dn, sigma: metal.sigma, rq_mm: p.rq, mu: metal.mu, finish })
}

/// The loss model of every mode of `sol`: dielectric loss from G/omega, conductor loss from `walls`.
pub fn loss_models(sol: &FemSolution, walls: &WallDerivative) -> Vec<LossModel> {
    sol.modes
        .iter()
        .map(|m| LossModel {
            z0: m.z0,
            eeff: m.eeff,
            g_over_omega: m.g_over_omega,
            ..mode_loss_model(&sol.caps, &m.mode, walls)
        })
        .collect()
}

/// [`wall_derivative_fem`] and [`loss_models`] in one.
pub fn loss_models_fem(p: &PlanarParams, sol: &FemSolution, ctl: &Ctl) -> TvResult<Vec<LossModel>> {
    Ok(loss_models(sol, &wall_derivative_fem(p, sol, ctl)?))
}

/// The loss model of the mode `sol` is in.
pub fn loss_model_fem(p: &PlanarParams, sol: &FemSolution, ctl: &Ctl) -> TvResult<LossModel> {
    Ok(loss_models_fem(p, sol, ctl)?[sol.mode])
}

/// dZ0_air/dn [Ohm/m] of the mode `sol` is in, as its equivalent line.
pub fn wheeler_dzdn_fem(p: &PlanarParams, sol: &FemSolution, ctl: &Ctl) -> TvResult<f64> {
    Ok(loss_model_fem(p, sol, ctl)?.dzdn)
}
