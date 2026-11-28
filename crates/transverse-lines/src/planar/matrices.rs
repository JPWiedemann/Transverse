//! The matrices per unit length of a line with several signals: what a pair is made of, whether its traces are
//! equal or not, and what a circuit simulator wants.

use serde::{Deserialize, Serialize};
use transverse_core::losses::surface_resistance;
use transverse_core::matrix::SymMatrix;
use transverse_core::modes::{WallDerivative, impedance_matrix};
use transverse_core::{MU0, TvResult};

use super::FemSolution;

/// Symmetric matrices over the signals (trace 1, trace 2), per metre.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LineMatrices {
    /// Characteristic impedance [Ohm].
    pub z: SymMatrix,
    /// Inductance [H/m].
    pub l: SymMatrix,
    /// Capacitance (Maxwell: negative off the diagonal) [F/m].
    pub c: SymMatrix,
    /// Series resistance at the analysis frequency [Ohm/m].
    pub r: SymMatrix,
    /// Shunt conductance at the analysis frequency [S/m].
    pub g: SymMatrix,
}

impl LineMatrices {
    /// The rows of a table in the usual units: name, the entries 11, 12 and 22, and the decimals to show.
    pub fn rows(&self) -> [(&'static str, [f64; 3], usize); 5] {
        let row = |name, m: &SymMatrix, k: f64, digits| {
            (name, [(0, 0), (0, 1), (1, 1)].map(|(i, j)| k * m.get(i, j)), digits)
        };
        [
            row("Zc [Ohm]", &self.z, 1.0, 3),
            row("L' [nH/mm]", &self.l, 1e6, 5),
            row("C' [pF/mm]", &self.c, 1e9, 5),
            row("R' [Ohm/mm]", &self.r, 1e-3, 5),
            row("G' [mS/mm]", &self.g, 1.0, 5),
        ]
    }

    /// Of a solution and its metal walls, with the resistance and conductance at `f_hz`.
    pub fn new(sol: &FemSolution, walls: &WallDerivative, f_hz: f64) -> TvResult<Self> {
        let n = sol.caps.signals();
        let (rs, _) = surface_resistance(f_hz, walls.sigma, walls.rq_mm);
        let omega = 2.0 * std::f64::consts::PI * f_hz;
        let scaled = |m: &SymMatrix, k: f64| SymMatrix::from_fn(n, |i, j| k * m.get(i, j));
        Ok(Self {
            z: impedance_matrix(&sol.caps)?,
            l: sol.caps.inductance()?,
            c: sol.caps.c.clone(),
            r: scaled(&walls.dl_dn, rs / MU0),
            g: scaled(&sol.caps.g_over_omega, omega),
        })
    }
}
