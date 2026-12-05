//! Multi-pole Debye: a sum of single relaxations,
//!
//! ```text
//! eps(f) = eps_inf + sum_k delta_k / (1 + j f / f_k)
//! ```
//!
//! with the relaxation frequency `f_k = 1 / (2 pi tau_k)`. Causal by construction; each pole adds a step of
//! `delta_k` in eps' around `f_k` and a loss peak there. Fitted models of other tools come in this form.

use serde::{Deserialize, Serialize};

/// One relaxation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pole {
    /// Height of the step in eps'.
    pub delta: f64,
    /// Relaxation frequency [Hz].
    pub f: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MultiDebye {
    /// Permittivity far above every pole.
    pub eps_inf: f64,
    pub poles: Vec<Pole>,
}

impl MultiDebye {
    /// Why the model is not physical, if it is not: eps_inf >= 1, at least one pole, every step > 0 and every
    /// frequency > 0.
    pub fn check(&self) -> Result<(), String> {
        if !(self.eps_inf >= 1.0 && self.eps_inf.is_finite()) {
            return Err("eps_inf must be at least 1".into());
        }
        if self.poles.is_empty() {
            return Err("the model needs at least one pole".into());
        }
        for (k, p) in self.poles.iter().enumerate() {
            if !(p.delta > 0.0 && p.delta.is_finite()) {
                return Err(format!("pole {}: the step must be above 0", k + 1));
            }
            if !(p.f > 0.0 && p.f.is_finite()) {
                return Err(format!("pole {}: the frequency must be above 0", k + 1));
            }
        }
        Ok(())
    }

    /// (er, tan d) at `f` [Hz].
    pub fn at(&self, f: f64) -> (f64, f64) {
        let (mut re, mut im) = (self.eps_inf, 0.0);
        for p in &self.poles {
            let x = f / p.f;
            let d = 1.0 + x * x;
            re += p.delta / d;
            im += p.delta * x / d;
        }
        (re, im / re)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_pole_has_its_step_and_its_loss_peak_at_the_relaxation_frequency() {
        let m = MultiDebye { eps_inf: 3.0, poles: vec![Pole { delta: 1.0, f: 1e9 }] };
        let (lo, tlo) = m.at(1.0);
        let (hi, thi) = m.at(1e18);
        assert!((lo - 4.0).abs() < 1e-9 && (hi - 3.0).abs() < 1e-9 && tlo < 1e-8 && thi < 1e-8);
        // at f_k: eps' halfway, eps'' = delta / 2, the largest
        let (er, tand) = m.at(1e9);
        assert!((er - 3.5).abs() < 1e-12 && (tand * er - 0.5).abs() < 1e-12);
        for f in [3e8, 3e9] {
            let (e, t) = m.at(f);
            assert!(t * e < 0.5);
        }
    }

    #[test]
    fn poles_add_and_bad_models_are_refused() {
        let a = MultiDebye {
            eps_inf: 2.0,
            poles: vec![Pole { delta: 0.5, f: 1e8 }, Pole { delta: 0.3, f: 1e10 }],
        };
        let (er, _) = a.at(1e9);
        let expect = 2.0 + 0.5 / (1.0 + 100.0) + 0.3 / (1.0 + 0.01);
        assert!((er - expect).abs() < 1e-12);
        assert!(a.check().is_ok());
        assert!(MultiDebye { eps_inf: 0.9, ..a.clone() }.check().unwrap_err().contains("eps_inf"));
        assert!(MultiDebye { poles: vec![], ..a.clone() }.check().is_err());
        let bad = MultiDebye { poles: vec![Pole { delta: 0.5, f: 0.0 }], ..a };
        assert!(bad.check().unwrap_err().starts_with("pole 1"));
    }
}
