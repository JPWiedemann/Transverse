//! One half of a structure that is its own mirror image: one or two signals, of which the half holds one.
//!
//! Every field of the whole structure is a sum of an even and an odd one. On the mirror line an even potential has
//! no flux through it (the natural condition: nothing is fixed there) and an odd one is 0 V. With one signal, which
//! the line cuts in two, only the even field exists. With two signals that are each other's image both do: driven
//! together (even) and against each other (odd).
//!
//! With `e` the energy of a solution of the half at 1 V, as a capacitance per metre:
//!
//! * one signal: the whole line holds twice that, `C = 2 e`;
//! * two signals: `e` is the capacitance of one trace in that mode, `e_even = C11 + C12` and
//!   `e_odd = C11 - C12`, so `C11 = (e_even + e_odd) / 2` and `C12 = (e_even - e_odd) / 2`.
//!
//! These are the only places where the halving shows. The same holds in air and for `G / omega`.

use super::adapt::residual_indicators_mirrored;
use super::element::System;
use super::solve::{FemInput, Order, potentials};
use crate::EPS0;
use crate::control::Ctl;
use crate::error::{TvError, TvResult};
use crate::matrix::SymMatrix;
use crate::modes::CapMatrices;

/// How a potential continues beyond the mirror line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parity {
    /// As its mirror image: no flux through the line.
    Even,
    /// As the negative of its mirror image: 0 V on the line.
    Odd,
}

impl Parity {
    pub fn sign(self) -> f64 {
        match self {
            Self::Even => 1.0,
            Self::Odd => -1.0,
        }
    }
}

/// The solutions of one half mesh, one per parity, each with the signal of the half at 1 V.
#[derive(Clone, Debug)]
pub struct HalfSolved {
    /// `[Even]` for one signal, `[Even, Odd]` for two.
    pub parities: Vec<Parity>,
    /// The matrices of the whole structure.
    pub caps: CapMatrices,
    /// With the dielectrics and in air, per parity, at all degrees of freedom of the half mesh.
    pub v: Vec<Vec<f64>>,
    pub v0: Vec<Vec<f64>>,
    pub edges: Vec<[u32; 2]>,
    /// The edges on the mirror line.
    pub cut: Vec<[u32; 2]>,
    /// Energy of every solution of the half, as a capacitance per metre: with the dielectrics and in air.
    energy: Vec<f64>,
    energy0: Vec<f64>,
}

/// Solve one half. `inp` has the one signal of the half as conductor 1; `cut` are the mesh edges on the mirror
/// line; `signals` is the number of signals of the whole structure (1 or 2).
pub fn solve_half(
    inp: &FemInput<'_>,
    cut: &[[u32; 2]],
    signals: usize,
    order: Order,
    ctl: &Ctl,
) -> TvResult<HalfSolved> {
    let (n, nt) = (inp.pts.len(), inp.tris.len());
    if inp.node_cond.len() != n || inp.er.len() != nt || inp.tand.len() != nt {
        return Err(TvError::InvalidParam("fem: inconsistent array sizes".into()));
    }
    if inp.signals()? != 1 || !(1..=2).contains(&signals) || cut.is_empty() {
        return Err(TvError::InvalidParam(
            "fem: a half needs one signal, a mirror line, and stands for one or two signals".into(),
        ));
    }
    let parities = if signals == 1 { vec![Parity::Even] } else { vec![Parity::Even, Parity::Odd] };
    let sys = System::new(inp, order);
    // the degrees of freedom on the line: the nodes, and with quadratic elements the edge midpoints
    let mut on_line: Vec<usize> = cut.iter().flatten().map(|&k| k as usize).collect();
    if order == Order::P2 {
        let index: std::collections::HashMap<(u32, u32), usize> =
            sys.edges.iter().enumerate().map(|(k, e)| ((e[0], e[1]), n + k)).collect();
        for e in cut {
            let key = (e[0].min(e[1]), e[0].max(e[1]));
            let dof = index.get(&key).ok_or_else(|| {
                TvError::InvalidParam("fem: an edge of the mirror line is not in the mesh".into())
            })?;
            on_line.push(*dof);
        }
    }
    let air_only = inp.er.iter().all(|e| *e == 1.0);
    let (mut v, mut v0) = (Vec::new(), Vec::new());
    for &parity in &parities {
        let mut cond = sys.cond.clone();
        if parity == Parity::Odd {
            for &k in &on_line {
                // a conductor on the line keeps its voltage; two signals do not touch it
                match cond[k] {
                    None => cond[k] = Some(0),
                    Some(0) => {}
                    Some(_) => {
                        return Err(TvError::InvalidParam(
                            "fem: the two signals touch each other on the mirror line".into(),
                        ));
                    }
                }
            }
        }
        let solve = |weight: &dyn Fn(usize) -> f64| -> TvResult<Vec<f64>> {
            Ok(potentials(&sys, &cond, 1, weight, ctl)?.swap_remove(0))
        };
        let with = solve(&|k| inp.er[k])?;
        v0.push(if air_only { with.clone() } else { solve(&|_| 1.0)? });
        v.push(with);
    }
    let energies = |u: &[Vec<f64>], weight: &dyn Fn(usize) -> f64| -> Vec<f64> {
        u.iter().map(|u| EPS0 * sys.energy(u, u, weight)).collect()
    };
    let energy = energies(&v, &|k| inp.er[k]);
    let energy0 = energies(&v0, &|_| 1.0);
    let loss = energies(&v, &|k| inp.er[k] * inp.tand[k]);
    let matrix = |e: &[f64]| match e {
        [one] => SymMatrix::from_fn(1, |_, _| 2.0 * one),
        _ => SymMatrix::from_fn(2, |i, j| 0.5 * if i == j { e[0] + e[1] } else { e[0] - e[1] }),
    };
    let caps = CapMatrices { c: matrix(&energy), c0: matrix(&energy0), g_over_omega: matrix(&loss) };
    Ok(HalfSolved { parities, caps, v, v0, edges: sys.edges, cut: cut.to_vec(), energy, energy0 })
}

/// The error indicators of a half, in the way of [`super::error_indicators`]: of every solution (both parities,
/// with dielectrics and in air), each relative to its energy. A triangle here stands for itself and its image, so
/// the total is that of the whole structure. With two signals the whole weighs the solutions per signal and the half
/// per mode, which is not the same triangle by triangle.
pub fn error_indicators_half(inp: &FemInput<'_>, solved: &HalfSolved) -> TvResult<Vec<f64>> {
    let mut sum = vec![0.0; inp.tris.len()];
    for (i, &parity) in solved.parities.iter().enumerate() {
        // where the potential is fixed on the line (odd) the flux through it is no error
        let reflected: &[[u32; 2]] = if parity == Parity::Even { &solved.cut } else { &[] };
        let with = residual_indicators_mirrored(inp, &solved.edges, &solved.v[i], &|k| inp.er[k], reflected)?;
        let air = residual_indicators_mirrored(inp, &solved.edges, &solved.v0[i], &|_| 1.0, reflected)?;
        for (s, (a, b)) in sum.iter_mut().zip(with.iter().zip(&air)) {
            *s += a * EPS0 / solved.energy[i] + b * EPS0 / solved.energy0[i];
        }
    }
    Ok(sum)
}

#[cfg(test)]
#[path = "mirror_tests.rs"]
mod tests;
