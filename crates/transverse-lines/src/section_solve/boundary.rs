//! How much of the return current ends on the grounded box around a section: what the domain check of open
//! structures watches next to the impedances (the box stands in for ground that is not there).

use std::collections::HashSet;

use transverse_core::TvResult;
use transverse_core::fem::boundary_fluxes;
use transverse_geom::{CrossSection, GROUND};

use super::half::HalfSolution;
use super::{InputData, SectionSolution};

/// A solved level whose share of the return current on the domain boundary can be told.
pub trait BoundaryShare {
    /// The largest share (0..1) over the signals of the flux of the air solution into the grounds that ends on
    /// the grounded box of `cs` (the section that was solved); 0 without a grounded box, 1 when it cannot be told
    /// (linear elements).
    fn boundary_share(&self, cs: &CrossSection) -> TvResult<f64>;
}

impl BoundaryShare for SectionSolution {
    fn boundary_share(&self, cs: &CrossSection) -> TvResult<f64> {
        if !cs.box_grounded {
            return Ok(0.0);
        }
        if self.solved.edges.is_empty() {
            return Ok(1.0);
        }
        let key = |a: u32, b: u32| (a.min(b), a.max(b));
        let ground: Vec<[u32; 2]> =
            self.mesh.edges.iter().filter(|e| e.id == GROUND).map(|e| [e.a, e.b]).collect();
        let on_box: HashSet<(u32, u32)> = self
            .mesh
            .edges
            .iter()
            .filter(|e| e.id == GROUND && e.tag == cs.box_tag)
            .map(|e| key(e.a, e.b))
            .collect();
        let data = InputData::new(cs, &self.mesh);
        let inp = data.input(&self.mesh);
        let mut worst: f64 = 0.0;
        for v0 in &self.solved.v0 {
            let (mut all, mut on_boundary) = (0.0, 0.0);
            for f in boundary_fluxes(&inp, &self.solved.edges, v0, &|_| 1.0, &ground)? {
                all += f.flux.abs();
                if on_box.contains(&key(f.a, f.b)) {
                    on_boundary += f.flux.abs();
                }
            }
            if all > 0.0 {
                worst = worst.max(on_boundary / all);
            }
        }
        Ok(worst)
    }
}

impl BoundaryShare for HalfSolution {
    /// Of the whole structure, which the ground split looks at as well.
    fn boundary_share(&self, cs: &CrossSection) -> TvResult<f64> {
        self.mirrored(cs)?.boundary_share(cs)
    }
}
