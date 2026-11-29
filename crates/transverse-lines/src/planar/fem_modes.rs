//! The modes of a planar line, each as an equivalent line.
//!
//! One trace has one mode. The two traces of a pair are each other's image: they have the odd mode (driven against
//! each other: the differential signal) and the even mode (driven together: the common signal). Their voltage
//! vectors are known from the symmetry, and each is a line per trace: its capacitances are `x' C x / x' x`,
//! `C11 - C12` for the odd and `C11 + C12` for the even mode.
//!
//! What a pair is as a whole (Zdiff, Zcomm, coupling) comes from the impedance matrix.

use serde::{Deserialize, Serialize};
use transverse_core::fem::Lumped;
use transverse_core::matrix::SymMatrix;
use transverse_core::modes::{
    CapMatrices, Mode, PairImpedances, impedance_matrix, modes, symmetric_pair_modes,
};
use transverse_core::{TvError, TvResult};

use super::FemSolution;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModeKind {
    /// The mode of a line with one trace.
    Single,
    /// Of a pair: driven against each other.
    Odd,
    /// Of a pair: driven together.
    Even,
}

impl ModeKind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::Odd => "odd",
            Self::Even => "even",
        }
    }

    /// What the impedance of one trace in this mode is called.
    pub fn impedance_name(self) -> &'static str {
        match self {
            Self::Single => "Z0",
            Self::Odd => "Zodd",
            Self::Even => "Zeven",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Single => "Single-ended",
            Self::Odd => "Odd mode (differential)",
            Self::Even => "Even mode (common)",
        }
    }
}

/// One mode as an equivalent line: the values of one trace while all are driven with `voltages`.
#[derive(Clone, Debug)]
pub struct ModeValues {
    pub kind: ModeKind,
    /// Voltage of every signal [V].
    pub voltages: Vec<f64>,
    /// The mode itself: voltages, currents and `eps_eff`.
    pub mode: Mode,
    /// Capacitance with dielectrics [F/m].
    pub c: f64,
    /// Capacitance in air [F/m].
    pub c0: f64,
    pub g_over_omega: f64,
    pub z0: f64,
    pub eeff: f64,
    /// Inductance per metre [H/m].
    pub l: f64,
}

impl ModeValues {
    fn new(kind: ModeKind, mode: Mode, v: Lumped) -> Self {
        Self {
            kind,
            voltages: mode.voltages.clone(),
            mode,
            c: v.c,
            c0: v.c0,
            g_over_omega: v.g_over_omega,
            z0: v.z0(),
            eeff: v.eeff(),
            l: v.l(),
        }
    }
}

/// How unequal the capacitances of the two traces may be: far more than the asymmetry of any mesh. A larger
/// difference means that the structure is not the symmetric pair it is taken for, and the modes would be wrong
/// without a sign of it.
const EQUAL_WITHIN: f64 = 0.02;

/// The modes of the capacitance matrices, the one a line is designed for first (single; odd, then even), and the
/// matrices to go on with: those of a pair are made exactly symmetric (the mesh is not quite).
pub fn mode_values(caps: CapMatrices) -> TvResult<(CapMatrices, Vec<ModeValues>)> {
    match caps.signals() {
        1 => {
            let mode = modes(&caps)?.swap_remove(0);
            let single = ModeValues::new(ModeKind::Single, mode, caps.single()?);
            Ok((caps, vec![single]))
        }
        2 => {
            let (a, b) = (caps.c.get(0, 0), caps.c.get(1, 1));
            if (a - b).abs() > EQUAL_WITHIN * 0.5 * (a + b) {
                return Err(TvError::Solver(format!(
                    "modes: the traces were taken as equal, but their capacitances are not ({a:.4e} and {b:.4e} F/m)"
                )));
            }
            let [even, odd] = symmetric_pair_modes(&caps)?;
            let caps = caps.symmetrised(&[1, 0])?;
            let modes = [(ModeKind::Odd, odd), (ModeKind::Even, even)]
                .into_iter()
                .map(|(kind, m)| {
                    let x = &m.voltages;
                    let norm: f64 = x.iter().map(|v| v * v).sum();
                    let per_trace = Lumped {
                        c: caps.c.form(x, x) / norm,
                        c0: caps.c0.form(x, x) / norm,
                        g_over_omega: caps.g_over_omega.form(x, x) / norm,
                    };
                    ModeValues::new(kind, m, per_trace)
                })
                .collect();
            Ok((caps, modes))
        }
        n => Err(TvError::Solver(format!("the planar line has one or two signals, found {n}"))),
    }
}

/// What the check of the domain size watches: Z0 of one trace; of a pair the mean of Z11 and Z22, and Z12. Taking
/// the mean lets the asymmetry of a coarse mesh average out (watched on their own, Z11 and Z22 drove the domain of a
/// pair up without end) without assuming that the traces are equal. For equal traces it is their symmetric matrix.
pub(super) fn domain_watch(caps: &CapMatrices) -> TvResult<SymMatrix> {
    let zc = impedance_matrix(caps)?;
    if zc.n() != 2 {
        return Ok(zc);
    }
    let own = 0.5 * (zc.get(0, 0) + zc.get(1, 1));
    Ok(SymMatrix::from_fn(2, |i, j| if i == j { own } else { zc.get(0, 1) }))
}

/// The potential with the signals at `voltages`, from the potentials with one signal at 1 V each.
pub(super) fn superpose(per_signal: &[Vec<f64>], voltages: &[f64]) -> Vec<f64> {
    let mut out = vec![0.0; per_signal[0].len()];
    for (v, &a) in per_signal.iter().zip(voltages) {
        for (o, x) in out.iter_mut().zip(v) {
            *o += a * x;
        }
    }
    out
}

impl FemSolution {
    /// Switches the values and potentials of this solution to mode `k` of [`FemSolution::modes`].
    pub(super) fn select_mode(&mut self, k: usize) {
        let m = &self.modes[k];
        (self.c, self.c0, self.g_over_omega) = (m.c, m.c0, m.g_over_omega);
        (self.z0, self.eeff, self.l) = (m.z0, m.eeff, m.l);
        self.v = superpose(&self.signal_v, &m.voltages);
        self.v0 = superpose(&self.signal_v0, &m.voltages);
        self.mode = k;
    }

    /// The solution with the values and potentials of mode `k`.
    pub fn in_mode(&self, k: usize) -> Self {
        let mut out = self.clone();
        out.select_mode(k);
        out
    }

    /// The potential (with dielectrics) with the signals at `voltages`, at all degrees of freedom.
    pub fn potential(&self, voltages: &[f64]) -> Vec<f64> {
        superpose(&self.signal_v, voltages)
    }

    /// Zdiff, Zcomm, conversion and coupling of a pair, from its impedance matrix; `None` for one trace.
    pub fn pair_impedances(&self) -> Option<PairImpedances> {
        PairImpedances::new(&impedance_matrix(&self.caps).ok()?).ok()
    }

    /// The impedance a line is designed for [Ohm]: Z0 of a single trace, Zdiff of a pair.
    pub fn target_impedance(&self) -> f64 {
        self.pair_impedances().map_or(self.modes[0].z0, |p| p.differential)
    }

    /// Zcomm of a pair [Ohm]: both traces in parallel against ground.
    pub fn common_impedance(&self) -> Option<f64> {
        Some(self.pair_impedances()?.common)
    }

    /// Coupling coefficient of a pair, `Z12 / sqrt(Z11 Z22)`; of equal traces `(Zeven - Zodd) / (Zeven + Zodd)`.
    pub fn coupling(&self) -> Option<f64> {
        Some(self.pair_impedances()?.coupling)
    }
}
