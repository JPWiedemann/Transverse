//! Losses of a line in dispersive dielectrics: solutions at a few frequencies, interpolated in between.
//!
//! With dielectrics that change with frequency, C, Z0, eps_eff and G change too, and with more than one
//! dielectric they cannot be scaled from one solution. The dielectric problem is solved again at the
//! frequencies [`sample_frequencies`] picks from the material curves, and [`DispersiveLoss`] interpolates the
//! results linearly in log f. The conductor loss keeps the wall derivative of the analysis (it comes from the
//! air solution, which does not depend on the materials).

use serde::{Deserialize, Serialize};

use crate::losses::{FreqResponse, LossModel, LossPoint};

/// The values of a mode at one frequency.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModeSample {
    /// Frequency [Hz].
    pub f: f64,
    pub z0: f64,
    pub eeff: f64,
    /// G / omega [F/m].
    pub g_over_omega: f64,
}

/// A mode's losses from samples at several frequencies.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DispersiveLoss {
    /// Conductor data (wall derivative, sigma, roughness); its z0, eeff and G/omega are replaced.
    pub base: LossModel,
    /// Sorted by frequency, at least one.
    samples: Vec<ModeSample>,
}

impl DispersiveLoss {
    /// `samples` in any order; at least one.
    pub fn new(base: LossModel, mut samples: Vec<ModeSample>) -> Self {
        samples.sort_by(|a, b| a.f.total_cmp(&b.f));
        assert!(!samples.is_empty(), "a dispersive loss needs a sample");
        Self { base, samples }
    }

    pub fn samples(&self) -> &[ModeSample] {
        &self.samples
    }

    /// The mode's values at `f`: linear in log f between samples, the end values outside.
    pub fn sample_at(&self, f: f64) -> ModeSample {
        let s = &self.samples;
        if f <= s[0].f {
            return ModeSample { f, ..s[0] };
        }
        let last = s[s.len() - 1];
        if f >= last.f {
            return ModeSample { f, ..last };
        }
        let k = s.partition_point(|x| x.f <= f);
        let (a, b) = (&s[k - 1], &s[k]);
        let t = (f / a.f).ln() / (b.f / a.f).ln();
        let lerp = |x: f64, y: f64| x + t * (y - x);
        ModeSample {
            f,
            z0: lerp(a.z0, b.z0),
            eeff: lerp(a.eeff, b.eeff),
            g_over_omega: lerp(a.g_over_omega, b.g_over_omega),
        }
    }
}

impl FreqResponse for DispersiveLoss {
    fn at(&self, f_hz: f64) -> LossPoint {
        let s = self.sample_at(f_hz);
        LossModel { z0: s.z0, eeff: s.eeff, g_over_omega: s.g_over_omega, ..self.base }.at(f_hz)
    }
}

/// Frequencies to solve at in `range` (and `f0`, the analysis frequency, which is solved already): every decade,
/// the `breakpoints` of the material curves (table rows), and more wherever linear interpolation in log f of any
/// of the `curves` (e.g. er and er tan d of every dielectric) is off by more than its tolerance of that curve's
/// largest value: curve `i` has `rel_tol[i % rel_tol.len()]`. At most `max` frequencies.
pub fn sample_frequencies(
    curves: &dyn Fn(f64) -> Vec<f64>,
    breakpoints: &[f64],
    f0: f64,
    (lo, hi): (f64, f64),
    rel_tol: &[f64],
    max: usize,
) -> Vec<f64> {
    let mut fs: Vec<f64> = Vec::new();
    let mut f = lo;
    while f < hi * (1.0 + 1e-9) {
        fs.push(f);
        f *= 10.0;
    }
    fs.push(hi);
    fs.push(f0);
    fs.extend(breakpoints.iter().copied().filter(|b| (lo..=hi).contains(b)));
    fs.sort_by(f64::total_cmp);
    fs.dedup_by(|a, b| (*a / *b - 1.0).abs() < 1e-9);
    let mut values: Vec<Vec<f64>> = fs.iter().map(|&f| curves(f)).collect();
    loop {
        let n = values[0].len();
        let scale: Vec<f64> = (0..n).map(|i| values.iter().map(|v| v[i].abs()).fold(0.0, f64::max)).collect();
        // the midpoint (in log f) of every interval whose interpolation misses
        let mut inserts = Vec::new();
        for k in 0..fs.len() - 1 {
            let m = (fs[k] * fs[k + 1]).sqrt();
            let exact = curves(m);
            let off = (0..n).any(|i| {
                let interp = 0.5 * (values[k][i] + values[k + 1][i]);
                scale[i] > 0.0 && (interp - exact[i]).abs() > rel_tol[i % rel_tol.len()] * scale[i]
            });
            if off {
                inserts.push((k + 1, m, exact));
            }
        }
        if inserts.is_empty() || fs.len() + inserts.len() > max {
            break;
        }
        for (k, m, v) in inserts.into_iter().rev() {
            fs.insert(k, m);
            values.insert(k, v);
        }
    }
    fs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dielectric::{MultiDebye, Pole};

    fn base() -> LossModel {
        LossModel {
            z0: 50.0,
            eeff: 3.0,
            g_over_omega: 1e-12,
            dzdn: 1e6,
            sigma: 5.8e7,
            rq_mm: 0.0,
            mu: crate::surface::Permeability::ONE,
            finish: None,
        }
    }

    #[test]
    fn samples_are_interpolated_in_log_f_and_held_outside() {
        let s = |f: f64, z0: f64| ModeSample { f, z0, eeff: 3.0, g_over_omega: 1e-12 };
        let d = DispersiveLoss::new(base(), vec![s(1e10, 48.0), s(1e8, 50.0)]);
        assert_eq!(d.sample_at(1e9).z0, 49.0);
        assert_eq!(d.sample_at(1e6).z0, 50.0);
        assert_eq!(d.sample_at(1e12).z0, 48.0);
        // the conductor loss follows the sampled Z0
        let (a, b) = (d.at(1e9), LossModel { z0: 49.0, ..base() }.at(1e9));
        assert_eq!(a.alpha_c, b.alpha_c);
        assert_eq!(a.z0, 49.0);
    }

    #[test]
    fn constant_curves_need_only_the_decades_and_a_pole_gets_more_samples() {
        let constant = sample_frequencies(&|_| vec![3.0, 0.01], &[], 2.4e9, (1e6, 1e12), &[1e-3], 60);
        assert_eq!(constant.len(), 8, "{constant:?}");
        assert!(constant.contains(&2.4e9));
        let m = MultiDebye { eps_inf: 3.0, poles: vec![Pole { delta: 1.0, f: 1e9 }] };
        let curve = |f: f64| {
            let (er, tand) = m.at(f);
            vec![er, er * tand]
        };
        let fs = sample_frequencies(&curve, &[], 2.4e9, (1e6, 1e12), &[1e-3], 60);
        assert!(fs.len() > 12 && fs.len() <= 60, "{}", fs.len());
        // between samples, interpolation holds to the tolerance (checked at many points)
        for w in fs.windows(2) {
            for t in [0.25, 0.5, 0.75] {
                let f = w[0] * (w[1] / w[0]).powf(t);
                let (a, b) = (curve(w[0]), curve(w[1]));
                let interp = a[0] + t * (b[0] - a[0]);
                assert!((interp - curve(f)[0]).abs() < 4.0 * 1e-3 * 4.0, "{f}");
            }
        }
        // a table's rows are always samples
        let fs = sample_frequencies(&|_| vec![1.0], &[3.3e7, 5e13], 1e9, (1e6, 1e12), &[1e-3], 60);
        assert!(fs.contains(&3.3e7) && !fs.contains(&5e13));
    }
}
