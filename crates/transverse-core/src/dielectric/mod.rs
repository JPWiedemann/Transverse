//! Frequency-dependent dielectrics: the models a material can follow, as plain maths.
//!
//! - [`WidebandDebye`]: Djordjevic-Sarkar, a continuum of relaxations (glass-reinforced laminates).
//! - [`MultiDebye`]: a sum of single Debye relaxations (fitted models from other tools).
//! - [`Table`]: measured (f, er, tan d) points, interpolated.
//!
//! All give (er, tan d) at a frequency with `eps = eps' - j eps''` and `tan d = eps'' / eps'`.

mod debye;
mod table;
mod wideband;

use serde::{Deserialize, Serialize};

pub use debye::{MultiDebye, Pole};
pub use table::{Table, TableRow};
pub use wideband::{DEFAULT_BAND, WidebandDebye};

/// A dielectric whose values change with frequency.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Dispersion {
    Wideband(WidebandDebye),
    Debye(MultiDebye),
    Table(Table),
}

impl Dispersion {
    /// (er, tan d) at `f` [Hz].
    pub fn at(&self, f: f64) -> (f64, f64) {
        match self {
            Dispersion::Wideband(m) => m.at(f),
            Dispersion::Debye(m) => m.at(f),
            Dispersion::Table(t) => t.at(f),
        }
    }

    /// The frequencies at which the values change their slope abruptly (the rows of a table): samples of a
    /// sweep belong there.
    pub fn breakpoints(&self) -> Vec<f64> {
        match self {
            Dispersion::Table(t) => t.rows().iter().map(|r| r.f).collect(),
            _ => Vec::new(),
        }
    }

    /// The frequencies with measured values, if the model only holds between them (a table).
    pub fn valid_range(&self) -> Option<(f64, f64)> {
        match self {
            Dispersion::Table(t) => Some(t.range()),
            _ => None,
        }
    }
}
