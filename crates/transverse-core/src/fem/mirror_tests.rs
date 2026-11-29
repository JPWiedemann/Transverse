//! The half solve against the solve of the whole structure on a mesh that is exactly the mirrored half mesh: both
//! are the same discrete problem, so they have to agree to rounding.

use std::collections::HashMap;

use super::super::adapt::{error_indicators, residual_indicators};
use super::super::element::triangle_edges;
use super::super::solve::solve_signals;
use super::*;

struct Mesh {
    pts: Vec<[f64; 2]>,
    tris: Vec<[u32; 3]>,
    er: Vec<f64>,
    tand: Vec<f64>,
    cond: Vec<Option<u8>>,
    edge_cond: Vec<([u32; 2], u8)>,
}

impl Mesh {
    fn input(&self) -> FemInput<'_> {
        FemInput {
            pts: &self.pts,
            tris: &self.tris,
            er: &self.er,
            tand: &self.tand,
            node_cond: &self.cond,
            edge_cond: &self.edge_cond,
        }
    }
}

const NX: usize = 9;
const NY: usize = 7;

/// A grid on `[0, 2] x [0, 1.5]` with uneven spacing, two dielectrics, ground at the bottom, top and right, and a
/// strip (signal 1) from node column `first` to column 5 in row 3. The left side is the mirror line.
fn half(first: usize) -> Mesh {
    let x = |i: usize| 2.0 * (i as f64 / (NX - 1) as f64).powf(1.2);
    let y = |j: usize| 1.5 * j as f64 / (NY - 1) as f64;
    let n = |i: usize, j: usize| (j * NX + i) as u32;
    let pts = (0..NY).flat_map(|j| (0..NX).map(move |i| [x(i), y(j)])).collect();
    let (mut tris, mut er, mut tand) = (Vec::new(), Vec::new(), Vec::new());
    for j in 0..NY - 1 {
        for i in 0..NX - 1 {
            tris.push([n(i, j), n(i + 1, j), n(i + 1, j + 1)]);
            tris.push([n(i, j), n(i + 1, j + 1), n(i, j + 1)]);
            er.extend([if j < 3 { 4.2 } else { 2.2 }; 2]);
            tand.extend([if j < 3 { 0.02 } else { 0.004 }; 2]);
        }
    }
    let strip = |i: usize, j: usize| j == 3 && (first..=5).contains(&i);
    let ground = |i: usize, j: usize| j == 0 || j == NY - 1 || i == NX - 1;
    let cond = (0..NY)
        .flat_map(|j| (0..NX).map(move |i| if strip(i, j) { Some(1) } else { ground(i, j).then_some(0) }))
        .collect();
    let mut edge_cond = Vec::new();
    for i in first..5 {
        edge_cond.push(([n(i, 3), n(i + 1, 3)], 1));
    }
    for i in 0..NX - 1 {
        edge_cond.push(([n(i, 0), n(i + 1, 0)], 0));
        edge_cond.push(([n(i, NY - 1), n(i + 1, NY - 1)], 0));
    }
    for j in 0..NY - 1 {
        edge_cond.push(([n(NX - 1, j), n(NX - 1, j + 1)], 0));
    }
    Mesh { pts, tris, er, tand, cond, edge_cond }
}

fn cut() -> Vec<[u32; 2]> {
    (0..NY - 1).map(|j| [(j * NX) as u32, ((j + 1) * NX) as u32]).collect()
}

/// The whole structure: the half and its mirror image, joined on the line. With two signals the image of the strip
/// is signal 1 and the strip of the half signal 2.
fn whole(h: &Mesh, signals: usize) -> Mesh {
    let mut pts = h.pts.clone();
    let image: Vec<u32> = h
        .pts
        .iter()
        .enumerate()
        .map(|(k, p)| {
            if p[0] == 0.0 {
                k as u32
            } else {
                pts.push([-p[0], p[1]]);
                (pts.len() - 1) as u32
            }
        })
        .collect();
    let right = |c: u8| if c == 1 { signals as u8 } else { c };
    let mut tris = h.tris.clone();
    tris.extend(h.tris.iter().map(|t| [image[t[0] as usize], image[t[2] as usize], image[t[1] as usize]]));
    let mut cond: Vec<Option<u8>> = vec![None; pts.len()];
    for (k, c) in h.cond.iter().enumerate() {
        cond[image[k] as usize] = *c;
        cond[k] = c.map(right);
    }
    let mut edge_cond: Vec<([u32; 2], u8)> = h.edge_cond.iter().map(|(e, c)| (*e, right(*c))).collect();
    edge_cond.extend(h.edge_cond.iter().map(|(e, c)| ([image[e[0] as usize], image[e[1] as usize]], *c)));
    let double = |v: &[f64]| [v, v].concat();
    Mesh { pts, tris, er: double(&h.er), tand: double(&h.tand), cond, edge_cond }
}

/// One signal (the strip crosses the line) and two (it ends short of it), linear and quadratic elements.
#[test]
fn the_half_gives_the_matrices_potentials_and_indicators_of_the_whole() {
    for (signals, first) in [(1, 0), (2, 2)] {
        for order in [Order::P1, Order::P2] {
            let h = half(first);
            let w = whole(&h, signals);
            let part = solve_half(&h.input(), &cut(), signals, order, &Ctl::new()).unwrap();
            let full = solve_signals(&w.input(), order, &Ctl::new()).unwrap();
            for (a, b) in [
                (&part.caps.c, &full.caps.c),
                (&part.caps.c0, &full.caps.c0),
                (&part.caps.g_over_omega, &full.caps.g_over_omega),
            ] {
                assert_eq!(a.n(), signals);
                for (i, j) in a.upper() {
                    assert!(
                        (a.get(i, j) - b.get(i, j)).abs() < 1e-11 * b.get(0, 0),
                        "{signals} signals {order:?} ({i}, {j}): {} {}",
                        a.get(i, j),
                        b.get(i, j)
                    );
                }
            }
            // the potentials at the nodes of the half: of the signals together (even) and apart (odd)
            for (p, parity) in part.parities.iter().enumerate() {
                for k in 0..h.pts.len() {
                    // signal `signals` is the strip of the half, signal 1 of two its image
                    let want = match (signals, parity) {
                        (1, _) => full.v[0][k],
                        (_, Parity::Even) => full.v[1][k] + full.v[0][k],
                        (_, Parity::Odd) => full.v[1][k] - full.v[0][k],
                    };
                    assert!((part.v[p][k] - want).abs() < 1e-10, "{parity:?} node {k}");
                }
            }
            if order == Order::P2 {
                // with one signal a triangle of the half stands for itself and its image: twice the indicator of
                // either in the whole, and the same total
                let eta = error_indicators_half(&h.input(), &part).unwrap();
                if signals == 1 {
                    let all = error_indicators(&w.input(), &full).unwrap();
                    let largest = all.iter().fold(0.0f64, |m, e| m.max(*e));
                    for (k, e) in eta.iter().enumerate() {
                        assert!((e - 2.0 * all[k]).abs() < 1e-8 * largest, "triangle {k}: {e} {}", all[k]);
                        assert!((all[k] - all[k + h.tris.len()]).abs() < 1e-8 * largest);
                    }
                    let (a, b): (f64, f64) = (eta.iter().sum(), all.iter().sum());
                    assert!((a - b).abs() < 1e-8 * b, "{a} {b}");
                }
                assert!(eta.iter().all(|e| e.is_finite() && *e >= 0.0));
            }
        }
    }
}

/// The indicator of an even solution of two signals on the half, triangle by triangle, is that of the whole mesh
/// with both driven: the edges on the mirror line count as they would between a triangle and its image.
#[test]
fn edges_on_the_mirror_line_count_like_inner_edges_of_the_whole() {
    let h = half(2);
    let w = whole(&h, 2);
    let part = solve_half(&h.input(), &cut(), 2, Order::P2, &Ctl::new()).unwrap();
    let full = solve_signals(&w.input(), Order::P2, &Ctl::new()).unwrap();
    assert_eq!(full.edges, triangle_edges(&w.tris));
    for (p, sign) in [(0, 1.0), (1, -1.0)] {
        let together: Vec<f64> = full.v[1].iter().zip(&full.v[0]).map(|(r, l)| r + sign * l).collect();
        let all = residual_indicators(&w.input(), &full.edges, &together, &|k| w.er[k]).unwrap();
        let reflected = if p == 0 { cut() } else { Vec::new() };
        let some =
            residual_indicators_mirrored(&h.input(), &part.edges, &part.v[p], &|k| h.er[k], &reflected)
                .unwrap();
        let largest = all.iter().fold(0.0f64, |m, e| m.max(*e));
        for (k, e) in some.iter().enumerate() {
            assert!((e - all[k]).abs() < 1e-8 * largest, "parity {p}, triangle {k}: {e} {}", all[k]);
        }
        // without the term of the mirror line the even solution would be judged too well next to it
        if p == 0 {
            let without = residual_indicators(&h.input(), &part.edges, &part.v[0], &|k| h.er[k]).unwrap();
            let by_line: HashMap<usize, f64> = (0..h.tris.len())
                .filter(|&k| h.tris[k].iter().filter(|&&n| h.pts[n as usize][0] == 0.0).count() == 2)
                .map(|k| (k, some[k] - without[k]))
                .collect();
            assert!(by_line.values().all(|d| *d >= 0.0) && by_line.values().any(|d| *d > 1e-6 * largest));
        }
    }
}

#[test]
fn wrong_halves_are_refused() {
    let h = half(0);
    let ctl = Ctl::new();
    assert!(solve_half(&h.input(), &[], 1, Order::P2, &ctl).is_err(), "no mirror line");
    assert!(solve_half(&h.input(), &cut(), 3, Order::P2, &ctl).is_err());
    // two signals whose strip reaches the line would be one conductor
    let err = solve_half(&h.input(), &cut(), 2, Order::P2, &ctl).err().unwrap().to_string();
    assert!(err.contains("touch"), "{err}");
    assert!(solve_half(&h.input(), &[[0, 40]], 1, Order::P2, &ctl).is_err(), "not an edge of the mesh");
}
