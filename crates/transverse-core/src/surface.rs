//! Surface impedance of a metal, bare or plated with a stack of thin metal layers (a PCB surface finish).
//!
//! Each layer `k` has a conductivity `sigma_k`, a relative permeability `mu_k` (complex and frequency-dependent
//! for a ferromagnetic metal such as nickel) and a thickness `d_k`; the base metal below is a half space. With
//! the time factor `exp(j w t)`, from the base upwards:
//!
//! ```text
//! eta_k   = sqrt(j w mu0 mu_k / sigma_k)        intrinsic impedance of the metal
//! gamma_k = sqrt(j w mu0 mu_k sigma_k)          propagation constant into it
//! Z_in    = eta_k (Z_below + eta_k tanh(gamma_k d_k)) / (eta_k + Z_below tanh(gamma_k d_k))
//! ```
//!
//! starting with `Z_below = eta_base`. The surface resistance is `Re(Z_in)`; its imaginary part (the internal
//! inductance) is not used by the quasi-static lines. A layer much thicker than its skin depth gives its own
//! metal's value, a layer much thinner gives the base metal's.

use serde::{Deserialize, Serialize};

use crate::MU0;
use crate::error::{TvError, TvResult};

/// A complex number, just enough for the layer recursion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct C64 {
    pub re: f64,
    pub im: f64,
}

impl C64 {
    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    pub const fn real(re: f64) -> Self {
        Self { re, im: 0.0 }
    }

    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }

    /// The principal square root (real part >= 0).
    pub fn sqrt(self) -> Self {
        let r = self.abs();
        if r == 0.0 {
            return self;
        }
        let re = ((r + self.re) / 2.0).sqrt();
        let im = ((r - self.re) / 2.0).sqrt();
        Self { re, im: if self.im < 0.0 { -im } else { im } }
    }

    fn exp(self) -> Self {
        let m = self.re.exp();
        Self { re: m * self.im.cos(), im: m * self.im.sin() }
    }

    /// tanh, written with `exp(-2 z)` so that a large positive real part (a layer many skin depths thick) does
    /// not overflow.
    pub fn tanh(self) -> Self {
        let (z, sign) = if self.re >= 0.0 { (self, 1.0) } else { (self * C64::real(-1.0), -1.0) };
        let e = (z * C64::real(-2.0)).exp();
        let t = (C64::real(1.0) - e) / (C64::real(1.0) + e);
        t * C64::real(sign)
    }
}

impl std::ops::Add for C64 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self { re: self.re + o.re, im: self.im + o.im }
    }
}

impl std::ops::Sub for C64 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self { re: self.re - o.re, im: self.im - o.im }
    }
}

impl std::ops::Mul for C64 {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Self { re: self.re * o.re - self.im * o.im, im: self.re * o.im + self.im * o.re }
    }
}

impl std::ops::Div for C64 {
    type Output = Self;
    fn div(self, o: Self) -> Self {
        let d = o.re * o.re + o.im * o.im;
        Self { re: (self.re * o.re + self.im * o.im) / d, im: (self.im * o.re - self.re * o.im) / d }
    }
}

/// Relative permeability of a metal over frequency.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Permeability {
    /// The same at every frequency (1 for non-magnetic metals).
    Constant(f64),
    /// The Landau-Lifshits model in the form of Y. Shlepnev and S. McMorrow, "Nickel characterization for
    /// interconnect analysis", IEEE EMC 2011, eq. (1):
    /// `mu = mu_h + (mu_l - mu_h) (f0^2 + j f g) / (f0^2 + 2 j f g - f^2)`, with the damping `g = damping * f0`.
    /// Written for `exp(j w t)`: the imaginary part is negative (magnetic loss).
    LandauLifshits {
        /// Permeability well below the resonance.
        mu_l: f64,
        /// Permeability well above it.
        mu_h: f64,
        /// Resonance frequency [Hz].
        f0: f64,
        /// Damping coefficient relative to `f0`.
        damping: f64,
    },
}

impl Default for Permeability {
    fn default() -> Self {
        Self::Constant(1.0)
    }
}

impl Permeability {
    /// Non-magnetic: `mu = 1` at every frequency.
    pub const ONE: Self = Self::Constant(1.0);

    /// The complex relative permeability at `f` [Hz].
    pub fn at(&self, f: f64) -> C64 {
        match *self {
            Self::Constant(mu) => C64::real(mu),
            Self::LandauLifshits { mu_l, mu_h, f0, damping } => {
                let g = damping * f0;
                let num = C64::new(f0 * f0, f * g);
                let den = C64::new(f0 * f0 - f * f, 2.0 * f * g);
                C64::real(mu_h) + C64::real(mu_l - mu_h) * (num / den)
            }
        }
    }

    pub fn is_one(&self) -> bool {
        *self == Self::ONE
    }

    pub fn check(&self) -> TvResult<()> {
        let ok = match *self {
            Self::Constant(mu) => mu.is_finite() && mu >= 1.0,
            Self::LandauLifshits { mu_l, mu_h, f0, damping } => {
                [mu_l, mu_h, f0, damping].iter().all(|v| v.is_finite())
                    && mu_h >= 1.0
                    && mu_l >= mu_h
                    && f0 > 0.0
                    && damping > 0.0
            }
        };
        if ok {
            Ok(())
        } else {
            Err(TvError::InvalidParam(
                "permeability: need mu >= 1 (Landau-Lifshits: mu_l >= mu_h >= 1, f0 > 0, damping > 0)".into(),
            ))
        }
    }
}

/// A metal: conductivity [S/m] and permeability.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Metal {
    pub sigma: f64,
    #[serde(default)]
    pub mu: Permeability,
}

impl Metal {
    pub const fn new(sigma: f64, mu: Permeability) -> Self {
        Self { sigma, mu }
    }

    /// Intrinsic impedance `sqrt(j w mu0 mu / sigma)` and propagation constant `sqrt(j w mu0 mu sigma)` at `f`.
    fn eta_gamma(&self, f: f64) -> (C64, C64) {
        let jwmu = C64::new(0.0, 2.0 * std::f64::consts::PI * f * MU0) * self.mu.at(f);
        ((jwmu / C64::real(self.sigma)).sqrt(), (jwmu * C64::real(self.sigma)).sqrt())
    }

    /// Surface impedance of the metal as a half space [Ohm].
    pub fn impedance(&self, f: f64) -> C64 {
        self.eta_gamma(f).0
    }

    /// Skin depth [m]: the depth where the field has fallen to 1/e.
    pub fn skin_depth(&self, f: f64) -> f64 {
        1.0 / self.eta_gamma(f).1.re
    }
}

/// A metal layer of a surface finish.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub metal: Metal,
    /// Thickness [m].
    pub thickness: f64,
}

/// Most layers of a finish (ENEPIG: gold, palladium, nickel).
pub const MAX_LAYERS: usize = 3;

/// The layers of a finish over the base metal, outermost first. Of fixed size so that the loss models stay
/// `Copy`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerStack {
    layers: [Layer; MAX_LAYERS],
    len: usize,
}

impl LayerStack {
    /// `layers` outermost first, at most [`MAX_LAYERS`], each with a positive conductivity and thickness.
    pub fn new(layers: &[Layer]) -> TvResult<Self> {
        if layers.len() > MAX_LAYERS {
            return Err(TvError::InvalidParam(format!("a finish has at most {MAX_LAYERS} layers")));
        }
        for l in layers {
            if !(l.metal.sigma.is_finite()
                && l.metal.sigma > 0.0
                && l.thickness.is_finite()
                && l.thickness > 0.0)
            {
                return Err(TvError::InvalidParam("finish layer: need sigma > 0 and thickness > 0".into()));
            }
            l.metal.mu.check()?;
        }
        let empty = Layer { metal: Metal::new(1.0, Permeability::ONE), thickness: 0.0 };
        let mut out = [empty; MAX_LAYERS];
        out[..layers.len()].copy_from_slice(layers);
        Ok(Self { layers: out, len: layers.len() })
    }

    pub fn layers(&self) -> &[Layer] {
        &self.layers[..self.len]
    }

    /// Surface impedance of `base` covered by the layers [Ohm].
    pub fn impedance(&self, base: &Metal, f: f64) -> C64 {
        let mut z = base.impedance(f);
        // from the base outwards: the innermost layer is the last one
        for layer in self.layers().iter().rev() {
            let (eta, gamma) = layer.metal.eta_gamma(f);
            let t = (gamma * C64::real(layer.thickness)).tanh();
            z = eta * (z + eta * t) / (eta + z * t);
        }
        z
    }

    /// Surface resistance of `base` covered by the layers [Ohm/sq], without roughness.
    pub fn resistance(&self, base: &Metal, f: f64) -> f64 {
        self.impedance(base, f).re
    }
}

#[cfg(test)]
#[path = "surface_tests.rs"]
mod tests;
