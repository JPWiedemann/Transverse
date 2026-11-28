//! One half of a symmetric structure: its section has the mirror line x = 0 as its left side
//! ([`CrossSection::mirrored`]) and holds one signal. Meshing, refining and solving act on the half; the finished
//! solution is mirrored to the whole width ([`HalfSolution::mirrored`]), so that everything that looks at a solution
//! (ground split, fields, profiles) sees the whole structure.

use std::collections::{HashMap, HashSet};

use transverse_core::fem::{self, HalfSolved, LevelRun, Order, Parity, Solved, triangle_edges};
use transverse_core::{Ctl, TvError, TvResult};
use transverse_geom::{CrossSection, SIGNAL};
use transverse_mesh::{BoundaryEdge, Mesh};

use super::{InputData, MARK_FRACTION, MIN_MARKED, Refinable, SectionSolution};

/// A half mesh with its solutions.
pub struct HalfSolution {
    pub mesh: Mesh,
    pub solved: HalfSolved,
}

/// Whether a node lies on the mirror line (the mesher puts them there exactly; this allows for rounding).
fn on_line(cs: &CrossSection, mesh: &Mesh, node: u32) -> bool {
    (mesh.pts[node as usize][0] - cs.domain[0]).abs() <= 1e-9 * cs.diag()
}

/// The mesh edges on the mirror line.
fn cut_edges(cs: &CrossSection, mesh: &Mesh) -> Vec<[u32; 2]> {
    triangle_edges(&mesh.tris)
        .into_iter()
        .filter(|e| on_line(cs, mesh, e[0]) && on_line(cs, mesh, e[1]))
        .collect()
}

/// The number of nodes of the whole structure: both halves, with the nodes on the line once.
fn whole_nodes(cs: &CrossSection, mesh: &Mesh) -> usize {
    let shared = (0..mesh.pts.len() as u32).filter(|&k| on_line(cs, mesh, k)).count();
    2 * mesh.pts.len() - shared
}

/// The node limit of a half for a limit of the whole structure.
fn half_limit(max_nodes: usize) -> usize {
    max_nodes.div_ceil(2)
}

/// A node limit that a half ran into, in terms of the whole structure.
fn of_whole(e: TvError, max_nodes: usize) -> TvError {
    match e {
        TvError::MeshTooLarge { nodes, .. } => TvError::MeshTooLarge { nodes: 2 * nodes, max: max_nodes },
        e => e,
    }
}

/// Mesh the half section `cs` for a structure of at most `max_nodes` nodes.
pub fn mesh_half(
    cs: &CrossSection,
    spec: &transverse_geom::SizeSpec,
    max_nodes: usize,
    ctl: &Ctl,
) -> TvResult<Mesh> {
    transverse_mesh::mesh(cs, spec, half_limit(max_nodes), ctl).map_err(|e| of_whole(e, max_nodes))
}

/// Solve on a given mesh of the half section `cs` of a structure with `signals` signals. The node count reported
/// is that of the whole structure.
pub fn solve_half_mesh(
    cs: &CrossSection,
    mesh: Mesh,
    signals: usize,
    order: Order,
    ctl: &Ctl,
) -> TvResult<LevelRun<HalfSolution>> {
    if !cs.mirrored || cs.domain[0] != 0.0 {
        return Err(TvError::InvalidParam("a half section starts at its mirror line x = 0".into()));
    }
    let data = InputData::new(cs, &mesh);
    let solved = fem::solve_half(&data.input(&mesh), &cut_edges(cs, &mesh), signals, order, ctl)?;
    let nodes = whole_nodes(cs, &mesh);
    let caps = solved.caps.clone();
    Ok(LevelRun { caps, nodes, payload: HalfSolution { mesh, solved } })
}

impl Refinable for HalfSolution {
    fn refine(&self, cs: &CrossSection, max_nodes: usize, ctl: &Ctl) -> TvResult<LevelRun<Self>> {
        let data = InputData::new(cs, &self.mesh);
        let eta = fem::error_indicators_half(&data.input(&self.mesh), &self.solved)?;
        let marked = fem::mark(&eta, MARK_FRACTION, MIN_MARKED);
        let mesh = transverse_mesh::refine_marked(&self.mesh, &marked, half_limit(max_nodes))
            .map_err(|e| of_whole(e, max_nodes))?;
        solve_half_mesh(cs, mesh, self.solved.caps.signals(), Order::P2, ctl)
    }
}

impl HalfSolution {
    /// The whole structure: this half, its mirror image, and the potentials with one signal at 1 V each. With two
    /// signals the image holds signal 1 (it is left of the line) and this half signal 2.
    pub fn mirrored(&self, cs: &CrossSection) -> TvResult<SectionSolution> {
        let half = &self.mesh;
        let signals = self.solved.caps.signals();
        let n = half.pts.len();

        // nodes: those of the half as they are, then the images of those off the line
        let mut pts = half.pts.clone();
        let mut source: Vec<(usize, bool)> = (0..n).map(|k| (k, false)).collect();
        let mut image = vec![0u32; n];
        for k in 0..n {
            image[k] = if on_line(cs, half, k as u32) {
                pts[k][0] = 0.0;
                k as u32
            } else {
                pts.push([-half.pts[k][0], half.pts[k][1]]);
                source.push((k, true));
                (pts.len() - 1) as u32
            };
        }
        let im = |k: u32| image[k as usize];

        // conductors: the signal of this half is the last one, its image the first
        let here = |c: u8| if c == SIGNAL { signals as u8 } else { c };
        let mut node_cond: Vec<_> = half.node_cond.iter().map(|c| c.map(here)).collect();
        for &(k, mirrored) in &source[n..] {
            debug_assert!(mirrored);
            node_cond.push(half.node_cond[k]);
        }
        // a node on the line belongs to a trace that crosses it (one signal) or to ground
        let mut edges: Vec<BoundaryEdge> =
            half.edges.iter().map(|e| BoundaryEdge { id: here(e.id), ..*e }).collect();
        edges.extend(half.edges.iter().map(|e| BoundaryEdge { a: im(e.a), b: im(e.b), ..*e }));

        // triangles: the images turn the other way round, so two corners change places
        let mut tris = half.tris.clone();
        tris.extend(half.tris.iter().map(|t| [im(t[0]), im(t[2]), im(t[1])]));
        let tri_mat = [half.tri_mat.as_slice(), half.tri_mat.as_slice()].concat();
        let mesh = Mesh { pts, tris, tri_mat, node_cond, edges };

        // degrees of freedom: every one of the whole is one of the half, or the image of one
        let full_edges = triangle_edges(&mesh.tris);
        let half_edge: HashMap<(u32, u32), usize> =
            self.solved.edges.iter().enumerate().map(|(k, e)| ((e[0], e[1]), n + k)).collect();
        let on_cut: HashSet<(u32, u32)> =
            self.solved.cut.iter().map(|e| (e[0].min(e[1]), e[0].max(e[1]))).collect();
        let mut dofs = source;
        if !self.solved.edges.is_empty() {
            for e in &full_edges {
                let ((a, am), (b, bm)) = (dofs[e[0] as usize], dofs[e[1] as usize]);
                let key = (a.min(b) as u32, a.max(b) as u32);
                let dof = half_edge
                    .get(&key)
                    .ok_or_else(|| TvError::Solver("mirroring: an edge has no counterpart".into()))?;
                // a node on the line is its own image: the other end tells which side the edge is on
                dofs.push((*dof, (am || bm) && !on_cut.contains(&key)));
            }
        }
        let potentials = |per_parity: &[Vec<f64>]| -> Vec<Vec<f64>> {
            let at = |dof: usize, mirrored: bool, signal: usize| match self.solved.parities.as_slice() {
                [_] => per_parity[0][dof],
                parities => {
                    // even and odd: their half sum is the signal of this half, their half difference the other one
                    let (even, odd) = (per_parity[0][dof], per_parity[1][dof]);
                    debug_assert_eq!(parities, [Parity::Even, Parity::Odd]);
                    let own = (signal == signals - 1) != mirrored;
                    // beyond the line the odd part changes its sign
                    0.5 * (even + if own { odd } else { -odd })
                }
            };
            (0..signals).map(|s| dofs.iter().map(|&(dof, m)| at(dof, m, s)).collect()).collect()
        };
        let solved = Solved {
            caps: self.solved.caps.clone(),
            v: potentials(&self.solved.v),
            v0: potentials(&self.solved.v0),
            edges: if self.solved.edges.is_empty() { Vec::new() } else { full_edges },
        };
        Ok(SectionSolution { mesh, solved })
    }
}
