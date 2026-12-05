use super::*;

const CU: Metal = Metal::new(5.8e7, Permeability::ONE);

fn rel(a: f64, b: f64) -> f64 {
    (a / b - 1.0).abs()
}

fn layer(sigma: f64, mu: Permeability, um: f64) -> Layer {
    Layer { metal: Metal::new(sigma, mu), thickness: um * 1e-6 }
}

/// The nickel of Shlepnev and McMorrow (2011), their final fit.
const NI: Permeability = Permeability::LandauLifshits { mu_l: 5.7, mu_h: 1.4, f0: 2.5e9, damping: 0.22 };

/// The same quantity from the field itself: the 1D diffusion equation `d/dz((1/mu) dE/dz) = j w mu0 sigma E`
/// across the layers, finite volumes on a fine grid, `E = 1` at the surface and 0 deep in the base; the
/// surface impedance is `E / H` with `H = -(1/(j w mu0 mu)) dE/dz`. Nothing of the recursion is used.
fn by_diffusion(stack: &LayerStack, base: &Metal, f: f64) -> C64 {
    let jw = C64::new(0.0, 2.0 * std::f64::consts::PI * f * MU0);
    // cells: every layer cut into pieces of at most a 60th of its skin depth, then 25 skin depths of base
    let mut cells: Vec<(f64, Metal)> = Vec::new();
    for l in stack.layers() {
        let n = ((l.thickness / l.metal.skin_depth(f)) * 60.0).ceil().max(20.0) as usize;
        cells.extend(std::iter::repeat_n((l.thickness / n as f64, l.metal), n));
    }
    let db = base.skin_depth(f);
    cells.extend(std::iter::repeat_n((db / 60.0, *base), 25 * 60));
    let n = cells.len();
    let mu = |k: usize| cells[k].1.mu.at(f);
    // tridiagonal system for the nodes 1..n-1 (node 0: E = 1, node n: E = 0)
    let (mut a, mut b, mut c, mut d) =
        (vec![C64::real(0.0); n], vec![C64::real(0.0); n], vec![C64::real(0.0); n], vec![C64::real(0.0); n]);
    for i in 1..n {
        let (hl, hr) = (cells[i - 1].0, cells[i].0);
        let (wl, wr) =
            (C64::real(1.0) / (mu(i - 1) * C64::real(hl)), C64::real(1.0) / (mu(i) * C64::real(hr)));
        let source = jw * C64::real(0.5 * (cells[i - 1].1.sigma * hl + cells[i].1.sigma * hr));
        a[i] = wl;
        c[i] = wr;
        b[i] = C64::real(0.0) - wl - wr - source;
    }
    d[1] = C64::real(0.0) - a[1];
    // Thomas algorithm on 1..n-1
    for i in 2..n {
        let m = a[i] / b[i - 1];
        b[i] = b[i] - m * c[i - 1];
        d[i] = d[i] - m * d[i - 1];
    }
    let mut e = vec![C64::real(0.0); n + 1];
    e[0] = C64::real(1.0);
    e[n - 1] = d[n - 1] / b[n - 1];
    for i in (1..n - 1).rev() {
        e[i] = (d[i] - c[i] * e[i + 1]) / b[i];
    }
    // the flux (1/mu) dE/dz at the surface from the balance of the first half cell
    let h0 = cells[0].0;
    let flux = (e[1] - e[0]) / (mu(0) * C64::real(h0)) - jw * C64::real(cells[0].1.sigma * h0 / 2.0) * e[0];
    let h = C64::real(0.0) - flux / jw;
    e[0] / h
}

#[test]
fn complex_arithmetic_and_tanh_hold_for_large_arguments() {
    let z = C64::new(3.0, -4.0);
    assert_eq!(z.abs(), 5.0);
    let r = z.sqrt();
    assert!(((r * r) - z).abs() < 1e-14 && r.re > 0.0);
    // tanh of a thick layer: 1, no overflow
    let t = C64::new(800.0, 3.0).tanh();
    assert!((t - C64::real(1.0)).abs() < 1e-15);
    let small = C64::new(1e-3, 2e-3);
    assert!((small.tanh() - small).abs() < 1e-8);
    assert!(((z / z) - C64::real(1.0)).abs() < 1e-15);
}

#[test]
fn the_bare_metal_has_the_textbook_surface_resistance() {
    for f in [1e8, 1e9, 1e10] {
        let rs = (std::f64::consts::PI * f * MU0 / CU.sigma).sqrt();
        let z = CU.impedance(f);
        // a good conductor: R = X
        assert!(rel(z.re, rs) < 1e-12 && rel(z.im, rs) < 1e-12);
        let delta = 1.0 / (std::f64::consts::PI * f * MU0 * CU.sigma).sqrt();
        assert!(rel(CU.skin_depth(f), delta) < 1e-12);
        assert_eq!(LayerStack::new(&[]).unwrap().resistance(&CU, f), z.re);
    }
}

#[test]
fn thick_and_thin_layers_and_copper_on_copper_are_their_limits() {
    let f = 1e10;
    let gold = Metal::new(4.1e7, Permeability::ONE);
    // 20 skin depths of gold: gold's own value
    let thick =
        LayerStack::new(&[layer(gold.sigma, Permeability::ONE, 20.0 * gold.skin_depth(f) * 1e6)]).unwrap();
    assert!(rel(thick.resistance(&CU, f), gold.impedance(f).re) < 1e-12);
    // a nanometre of anything: copper's
    let thin = LayerStack::new(&[layer(1e6, NI, 1e-3)]).unwrap();
    assert!(rel(thin.resistance(&CU, f), CU.impedance(f).re) < 1e-3);
    // copper on copper is copper, at any thickness
    for um in [0.05, 0.7, 5.0] {
        let same = LayerStack::new(&[layer(CU.sigma, Permeability::ONE, um)]).unwrap();
        let z = same.impedance(&CU, f);
        assert!((z - CU.impedance(f)).abs() < 1e-12 * z.abs(), "{um}");
    }
}

#[test]
fn the_recursion_agrees_with_the_diffusion_equation_across_the_layers() {
    let gold = |um| layer(4.1e7, Permeability::ONE, um);
    let nickel = |um| layer(1.55e7, NI, um);
    let pd = |um| layer(9.5e6, Permeability::ONE, um);
    let stacks = [
        ("ENIG, 5 um Ni", vec![gold(0.05), nickel(5.0)]),
        ("ENIG, 1 um Ni", vec![gold(0.1), nickel(1.0)]),
        ("ENEPIG", vec![gold(0.05), pd(0.1), nickel(5.0)]),
        ("immersion silver", vec![layer(6.3e7, Permeability::ONE, 0.2)]),
        ("constant mu 3", vec![layer(1.4e6, Permeability::Constant(3.0), 2.0)]),
    ];
    for (name, layers) in stacks {
        let stack = LayerStack::new(&layers).unwrap();
        for f in [1e8, 1e9, 2.5e9, 1e10, 4e10] {
            let (z, reference) = (stack.impedance(&CU, f), by_diffusion(&stack, &CU, f));
            let off = (z - reference).abs() / reference.abs();
            assert!(off < 2e-3, "{name} at {f:e}: {z:?} vs {reference:?}");
        }
    }
}

#[test]
fn enig_rises_above_copper_as_the_current_moves_into_the_nickel() {
    let enig = LayerStack::new(&[layer(4.1e7, Permeability::ONE, 0.05), layer(1.55e7, NI, 5.0)]).unwrap();
    let ratio = |f: f64| enig.resistance(&CU, f) / CU.impedance(f).re;
    // at 10 MHz the skin depth of copper (21 um) is much larger than the plating: little change
    assert!(ratio(1e7) < 1.3, "{}", ratio(1e7));
    // in the GHz range the nickel carries the current: several times copper
    assert!(ratio(3e9) > 2.5 && ratio(1e10) > 2.0, "{} {}", ratio(3e9), ratio(1e10));
}

#[test]
fn the_landau_lifshits_permeability_has_its_limits_and_is_lossy() {
    assert!((NI.at(1.0) - C64::real(5.7)).abs() < 1e-8);
    assert!((NI.at(1e15) - C64::real(1.4)).abs() < 1e-4);
    // at the resonance: (mu_l + mu_h) / 2 - j (mu_l - mu_h) / (2 * damping)
    let r = NI.at(2.5e9);
    assert!((r.re - 3.55).abs() < 1e-12 && (r.im + 4.3 / 0.44).abs() < 1e-12, "{r:?}");
    // magnetic loss: the imaginary part is never positive
    for k in 0..200 {
        let f = 1e6 * 10f64.powf(k as f64 / 40.0);
        assert!(NI.at(f).im <= 0.0, "{f}");
    }
    NI.check().unwrap();
    assert!(Permeability::Constant(0.5).check().is_err());
    assert!(Permeability::LandauLifshits { mu_l: 1.0, mu_h: 2.0, f0: 1e9, damping: 0.2 }.check().is_err());
    assert!(LayerStack::new(&[layer(1e6, NI, 0.0)]).is_err());
    assert!(LayerStack::new(&[layer(1e6, NI, 1.0); 4]).is_err());
}
