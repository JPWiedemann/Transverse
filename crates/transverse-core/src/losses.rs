//! Frequency-dependent loss from a quasi-static solution.

use serde::{Deserialize, Serialize};

use crate::surface::{LayerStack, Metal, Permeability};
use crate::{ETA0, MU0};

/// Skin depth [m].
pub fn skin_depth(f: f64, sigma: f64) -> f64 {
    1.0 / (std::f64::consts::PI * f * MU0 * sigma).sqrt()
}

/// Surface resistance [Ohm/sq] with Hammerstad roughness factor; returns (Rs, factor).
/// `rq_mm` is the RMS roughness in mm.
pub fn surface_resistance(f: f64, sigma: f64, rq_mm: f64) -> (f64, f64) {
    let rs = (std::f64::consts::PI * f * MU0 / sigma).sqrt();
    let rq = rq_mm * 1e-3;
    let k = if rq > 0.0 {
        1.0 + 2.0 / std::f64::consts::PI * (1.4 * (rq / skin_depth(f, sigma)).powi(2)).atan()
    } else {
        1.0
    };
    (rs * k, k)
}

/// Surface resistance [Ohm/sq] of a metal with the Hammerstad roughness factor of its skin depth, the factor and
/// the skin depth [m]: `(Rs, factor, delta)`. A magnetic metal (complex `mu`) is taken as it is.
pub fn metal_resistance(f: f64, metal: &Metal, rq_mm: f64) -> (f64, f64, f64) {
    let delta = metal.skin_depth(f);
    let rq = rq_mm * 1e-3;
    let k =
        if rq > 0.0 { 1.0 + 2.0 / std::f64::consts::PI * (1.4 * (rq / delta).powi(2)).atan() } else { 1.0 };
    (metal.impedance(f).re * k, k, delta)
}

/// The part of the conductor loss on faces with a surface finish: on them the surface resistance is that of the
/// base metal under the `stack` (with the base metal's roughness factor: the finish follows its profile).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FinishLoss {
    /// The share of [`LossModel::dzdn`] that comes from the finished faces [Ohm/m].
    pub dzdn: f64,
    pub stack: LayerStack,
}

/// Everything needed to evaluate losses at any frequency.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LossModel {
    pub z0: f64,
    pub eeff: f64,
    /// G / omega [F/m].
    pub g_over_omega: f64,
    /// Wheeler: dZ0_air/dn [Ohm/m].
    pub dzdn: f64,
    pub sigma: f64,
    /// RMS roughness [mm].
    pub rq_mm: f64,
    /// Permeability of the conductor metal.
    #[serde(default)]
    pub mu: Permeability,
    /// Faces with a surface finish.
    #[serde(default)]
    pub finish: Option<FinishLoss>,
}

/// Loss values at one frequency (per metre).
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct LossPoint {
    pub z0: f64,
    /// Phase constant [rad/m].
    pub beta: f64,
    /// Conductor attenuation [Np/m].
    pub alpha_c: f64,
    /// Dielectric attenuation [Np/m].
    pub alpha_d: f64,
    /// Series resistance [Ohm/m].
    pub r: f64,
    /// Shunt conductance [S/m].
    pub g: f64,
    /// Surface resistance including roughness [Ohm/sq].
    pub rs: f64,
    pub krough: f64,
    /// Skin depth [m].
    pub delta: f64,
    /// The part of `alpha_c` on faces with a surface finish [Np/m] (0 without one).
    pub alpha_c_finish: f64,
    /// Surface resistance of the finished faces, roughness included [Ohm/sq] (0 without a finish).
    pub rs_finish: f64,
}

impl LossModel {
    pub fn at(&self, f: f64) -> LossPoint {
        let w = 2.0 * std::f64::consts::PI * f;
        let base = Metal::new(self.sigma, self.mu);
        let (rs, krough, delta) = metal_resistance(f, &base, self.rq_mm);
        let per_dzdn = 1.0 / (2.0 * ETA0 * self.z0);
        // the finished faces have their own surface resistance instead of the bare metal's
        let (rs_finish, alpha_c_finish, bare_dzdn) = match &self.finish {
            Some(fin) => {
                let rs_f = fin.stack.resistance(&base, f) * krough;
                (rs_f, rs_f * per_dzdn * fin.dzdn, self.dzdn - fin.dzdn)
            }
            None => (0.0, 0.0, self.dzdn),
        };
        let alpha_c = rs * per_dzdn * bare_dzdn + alpha_c_finish;
        let g = w * self.g_over_omega;
        let alpha_d = g * self.z0 / 2.0;
        LossPoint {
            z0: self.z0,
            beta: w * self.eeff.sqrt() / crate::C_LIGHT,
            alpha_c,
            alpha_d,
            r: 2.0 * self.z0 * alpha_c,
            g,
            rs,
            krough,
            delta,
            alpha_c_finish,
            rs_finish,
        }
    }
}

/// Frequency-dependent values of one mode. A trait so line types with dispersion can supply
/// their own model; `sample` is what crosses a language boundary (e.g. to the web frontend).
pub trait FreqResponse: Send + Sync {
    fn at(&self, f_hz: f64) -> LossPoint;

    fn sample(&self, freqs: &[f64]) -> Vec<LossPoint> {
        freqs.iter().map(|&f| self.at(f)).collect()
    }
}

impl FreqResponse for LossModel {
    fn at(&self, f_hz: f64) -> LossPoint {
        LossModel::at(self, f_hz)
    }
}

/// `n` frequencies from `fmax / n` to `fmax`.
pub fn sweep(fmax_hz: f64, n: usize) -> Vec<f64> {
    (1..=n).map(|k| fmax_hz * k as f64 / n as f64).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dielectric_loss_is_linear_and_conductor_loss_goes_with_sqrt_f() {
        let m = LossModel {
            z0: 50.0,
            eeff: 4.0,
            g_over_omega: 1e-12,
            dzdn: 1e6,
            sigma: 5.8e7,
            rq_mm: 0.0,
            mu: Permeability::ONE,
            finish: None,
        };
        let (a, b) = (m.at(1e9), m.at(4e9));
        assert!((b.alpha_d / a.alpha_d - 4.0).abs() < 1e-12);
        assert!((b.alpha_c / a.alpha_c - 2.0).abs() < 1e-12);
        assert!((a.beta - 2.0 * std::f64::consts::PI * 1e9 * 2.0 / crate::C_LIGHT).abs() < 1e-6);
        assert_eq!(sweep(20e9, 400).len(), 400);
        assert_eq!(*sweep(20e9, 400).last().unwrap(), 20e9);
    }

    #[test]
    fn finished_faces_take_the_surface_resistance_of_the_stack() {
        use crate::surface::Layer;
        let bare = LossModel {
            z0: 50.0,
            eeff: 4.0,
            g_over_omega: 1e-12,
            dzdn: 1e6,
            sigma: 5.8e7,
            rq_mm: 0.001,
            mu: Permeability::ONE,
            finish: None,
        };
        let stack = |sigma: f64, um: f64| {
            LayerStack::new(&[Layer { metal: Metal::new(sigma, Permeability::ONE), thickness: um * 1e-6 }])
                .unwrap()
        };
        for f in [1e8, 1e9, 1e10] {
            let a = bare.at(f);
            assert_eq!((a.alpha_c_finish, a.rs_finish), (0.0, 0.0));
            // a finish of copper changes nothing
            let cu = LossModel { finish: Some(FinishLoss { dzdn: 4e5, stack: stack(5.8e7, 1.0) }), ..bare };
            assert!((cu.at(f).alpha_c / a.alpha_c - 1.0).abs() < 1e-12);
            // everything finished with thick gold: a gold conductor with copper's roughness factor
            let gold =
                LossModel { finish: Some(FinishLoss { dzdn: 1e6, stack: stack(4.1e7, 300.0) }), ..bare };
            let as_gold = LossModel { sigma: 4.1e7, ..bare }.at(f);
            let g = gold.at(f);
            assert!((g.alpha_c / (as_gold.alpha_c / as_gold.krough * a.krough) - 1.0).abs() < 1e-9, "{f}");
            assert_eq!(g.alpha_c, g.alpha_c_finish);
            // a share of the faces: in proportion
            let part =
                LossModel { finish: Some(FinishLoss { dzdn: 2.5e5, stack: stack(4.1e7, 300.0) }), ..bare };
            let p = part.at(f);
            let want = 0.75 * a.alpha_c + 0.25 * g.alpha_c;
            assert!(
                (p.alpha_c / want - 1.0).abs() < 1e-12
                    && (p.alpha_c_finish / (0.25 * g.alpha_c) - 1.0).abs() < 1e-12
            );
        }
    }
}
