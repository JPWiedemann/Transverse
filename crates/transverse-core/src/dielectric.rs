//! Frequency-dependent dielectrics.
//!
//! Djordjevic-Sarkar (wideband Debye): a continuum of Debye relaxations spread evenly on a log frequency scale
//! between `f1` and `f2`,
//!
//! ```text
//! eps(f) = eps_inf + delta / ln(f2/f1) * ln((f2 + j f) / (f1 + j f)),   eps = eps' - j eps'',   tan d = eps''/eps'
//! ```
//!
//! (A. R. Djordjevic, R. M. Biljic, V. D. Likar-Smiljanic, T. K. Sarkar, "Wideband frequency-domain
//! characterization of FR-4 and time-domain causality", IEEE Trans. EMC 43 (4), 2001.) It is causal, and
//! between f1 and f2 its loss tangent is nearly flat while eps' falls slowly with frequency, as in glass-reinforced
//! laminates. It is usually built from one (Dk, Df) pair at a stated frequency: [`WidebandDebye::from_point`].

use serde::{Deserialize, Serialize};

/// The relaxation band used when only one (Dk, Df) pair is known [Hz]. Tools differ here (1 kHz or 1 MHz up to
/// 1 THz); the band sets how fast Dk changes per decade.
pub const DEFAULT_BAND: (f64, f64) = (1e3, 1e12);

/// Djordjevic-Sarkar model.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WidebandDebye {
    /// Permittivity far above `f2`.
    pub eps_inf: f64,
    /// Permittivity far below `f1` minus `eps_inf`.
    pub delta: f64,
    /// Relaxation band [Hz].
    pub f1: f64,
    pub f2: f64,
}

/// The shape of the model at `f`: ln((f2 + jf)/(f1 + jf)) / ln(f2/f1) = a - jb.
fn shape(f: f64, f1: f64, f2: f64) -> (f64, f64) {
    let span = (f2 / f1).ln();
    let a = 0.5 * ((f2 * f2 + f * f) / (f1 * f1 + f * f)).ln() / span;
    let b = ((f / f1).atan() - (f / f2).atan()) / span;
    (a, b)
}

impl WidebandDebye {
    /// The model through `dk` and `df` at `f0` for the band `f1`..`f2`; `None` if no such model has
    /// eps_inf >= 1 (a loss too high for the band) or the input is invalid.
    pub fn from_point(dk: f64, df: f64, f0: f64, (f1, f2): (f64, f64)) -> Option<Self> {
        if !(dk >= 1.0 && df >= 0.0 && f0 > 0.0 && f1 > 0.0 && f2 > f1) {
            return None;
        }
        let (a, b) = shape(f0, f1, f2);
        let delta = dk * df / b;
        let eps_inf = dk - delta * a;
        (eps_inf >= 1.0 && delta.is_finite()).then_some(Self { eps_inf, delta, f1, f2 })
    }

    /// (er, tan d) at `f` [Hz].
    pub fn at(&self, f: f64) -> (f64, f64) {
        let (a, b) = shape(f, self.f1, self.f2);
        let er = self.eps_inf + self.delta * a;
        (er, self.delta * b / er)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_model_passes_through_its_point_and_has_the_right_limits() {
        let m = WidebandDebye::from_point(3.66, 0.0037, 1e10, DEFAULT_BAND).unwrap();
        let (er, tand) = m.at(1e10);
        assert!((er - 3.66).abs() < 1e-12 && (tand - 0.0037).abs() < 1e-15, "{er} {tand}");
        // below f1 the full static permittivity, above f2 eps_inf; no loss at either end
        let (lo, tlo) = m.at(1e-3);
        let (hi, thi) = m.at(1e18);
        assert!((lo - (m.eps_inf + m.delta)).abs() < 1e-6 && (hi - m.eps_inf).abs() < 1e-6);
        assert!(tlo < 1e-6 && thi < 1e-6);
    }

    #[test]
    fn dk_falls_with_frequency_and_the_loss_is_nearly_flat_inside_the_band() {
        let m = WidebandDebye::from_point(4.3, 0.02, 1e9, DEFAULT_BAND).unwrap();
        let mut last = f64::INFINITY;
        for k in 4..=11 {
            let (er, tand) = m.at(10f64.powi(k));
            assert!(er < last, "Dk rises at 1e{k} Hz");
            last = er;
            if (6..=10).contains(&k) {
                assert!((tand / 0.02 - 1.0).abs() < 0.1, "tan d {tand} at 1e{k} Hz");
            }
        }
        // per decade Dk changes by about delta * ln(10) / ln(f2/f1)
        let (e9, _) = m.at(1e9);
        let (e10, _) = m.at(1e10);
        let expect = m.delta * 10f64.ln() / (DEFAULT_BAND.1 / DEFAULT_BAND.0).ln();
        assert!(((e9 - e10) / expect - 1.0).abs() < 0.05, "{} vs {expect}", e9 - e10);
    }

    #[test]
    fn the_real_and_imaginary_parts_are_linked_like_a_causal_medium() {
        // Kramers-Kronig in the form of the model: d eps'/d ln f = -(2/pi) eps'' far inside the band
        let m = WidebandDebye::from_point(3.5, 0.01, 1e9, DEFAULT_BAND).unwrap();
        let f = 1e8;
        let h: f64 = 1e-3;
        let (ep, _) = m.at(f * h.exp());
        let (em, _) = m.at(f * (-h).exp());
        let (er, tand) = m.at(f);
        let slope = (ep - em) / (2.0 * h);
        assert!((slope / (-2.0 / std::f64::consts::PI * er * tand) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn impossible_points_are_refused() {
        assert!(WidebandDebye::from_point(1.0, 0.1, 1e9, DEFAULT_BAND).is_none());
        assert!(WidebandDebye::from_point(0.5, 0.0, 1e9, DEFAULT_BAND).is_none());
        assert!(WidebandDebye::from_point(3.0, 0.01, 1e9, (1e12, 1e3)).is_none());
        // no loss: a constant
        let m = WidebandDebye::from_point(2.2, 0.0, 1e10, DEFAULT_BAND).unwrap();
        assert_eq!(m.at(1e6), (2.2, 0.0));
    }
}
