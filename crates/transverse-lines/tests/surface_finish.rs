//! Surface finishes on the exposed copper: the finished faces and their part of the conductor loss, against a
//! fine-mesh reference and against measurements (Cullen et al.; Coonrod's trends).

use transverse_core::losses::LossModel;
use transverse_core::{Ctl, NP2DB};
use transverse_lines::planar::{
    Faces, FemOptions, GapMode, PlanarParams, Signals, analyze_fem, corner_radius, finished_dl_dn,
    loss_models_fem, surface_dl_dn, wall_derivative_fem,
};

/// Cullen et al.'s 50 Ohm microstrip: 0.020" RF-35, 1 oz copper plus 1.2 mil plating, no solder mask.
fn cullen(er: f64, tand: f64, w: f64) -> PlanarParams {
    PlanarParams {
        coplanar: false,
        upper: false,
        plane1: false,
        fence1: false,
        fence2: false,
        h2: 0.508,
        er2: er,
        tand2: tand,
        t: 0.065,
        w,
        f: 10e9,
        ..PlanarParams::default()
    }
}

fn outer_cpwg() -> PlanarParams {
    PlanarParams {
        upper: false,
        plane1: false,
        fence1: false,
        w: 0.35,
        s: 0.15,
        g: 0.3,
        ..Default::default()
    }
}

fn with(p: &PlanarParams, finish: &str) -> PlanarParams {
    PlanarParams { finish: finish.into(), ..p.clone() }
}

/// Conductor loss [dB/inch] of the first mode at `f`.
fn db_per_inch(m: &LossModel, f: f64) -> f64 {
    m.at(f).alpha_c * NP2DB * 0.0254
}

#[test]
fn without_a_finish_nothing_changes() {
    let p = outer_cpwg();
    let sol = analyze_fem(&p, &p.fem_options(), &Ctl::new()).unwrap();
    let bare = loss_models_fem(&p, &sol, &Ctl::new()).unwrap();
    assert!(bare[0].finish.is_none());
    // OSP does not conduct: bare copper
    assert_eq!(loss_models_fem(&with(&p, "osp"), &sol, &Ctl::new()).unwrap(), bare);
    // an inner layer or a mask without cutouts leaves no copper exposed: the finish counts as none
    for q in [
        PlanarParams { upper: true, ..with(&p, "enig") },
        PlanarParams { mask: true, mask_open: 0.0, ..with(&p, "enig") },
    ] {
        assert!(q.finish_stack().unwrap().is_none());
    }
    // the finish of a structure is checked
    assert!(with(&p, "gold_plated_unicorn").validate().is_err());
}

#[test]
fn the_finished_faces_agree_with_a_fine_mesh_and_wheeler() {
    let ms = cullen(3.5, 0.0027, 1.1);
    let cases = [
        ("microstrip", ms.clone(), 0.30, 0.40),
        ("CPWG, outer layer", outer_cpwg(), 0.55, 0.65),
        // the filled gap buries the flanks: only the tops are finished
        ("CPWG, filled gap", PlanarParams { gap_mode: GapMode::Lower, ..outer_cpwg() }, 0.2, 0.28),
        // the mask cutout leaves the middle of the trace's top
        ("microstrip, mask cutout", PlanarParams { mask: true, mask_open: 0.3, ..ms.clone() }, 0.01, 0.03),
        (
            "CPWG, mask cutout over the gap",
            PlanarParams { mask: true, mask_open: 0.25, ..outer_cpwg() },
            0.2,
            0.55,
        ),
        (
            "etched microstrip",
            PlanarParams { etch: transverse_lines::planar::EtchMode::Factor, ..ms },
            0.3,
            0.4,
        ),
    ];
    for (name, p, low, high) in cases {
        let sol = analyze_fem(&p, &p.fem_options(), &Ctl::new()).unwrap();
        let walls = wall_derivative_fem(&with(&p, "enig"), &sol, &Ctl::new()).unwrap();
        let (fin, _) = walls.finish.unwrap();
        let all = surface_dl_dn(&p, &sol, Faces::All, corner_radius(&p)).unwrap();
        let fine = PlanarParams { tol: 0.001, ..p.clone() };
        let fsol = analyze_fem(&fine, &fine.fem_options(), &Ctl::new()).unwrap();
        let reference = surface_dl_dn(&p, &fsol, Faces::Finished, 0.5e-3).unwrap().get(0, 0);
        let (k, share) = (walls.dl_dn.get(0, 0) / all.get(0, 0), fin.get(0, 0) / walls.dl_dn.get(0, 0));
        println!(
            "{name:32} share {share:.4}, Wheeler / integral {k:.4}, vs fine {:+.2e}",
            fin.get(0, 0) / reference - 1.0
        );
        // measured: Wheeler and the integral within 1 %, the finished part within 1.4 % of the fine mesh
        assert!((k - 1.0).abs() < 0.02, "{name}: {k}");
        assert!((fin.get(0, 0) / reference - 1.0).abs() < 0.03, "{name}");
        assert!(share > low && share < high, "{name}: {share}");
    }
}

#[test]
fn half_and_whole_solutions_and_both_modes_of_a_pair_see_the_same_finish() {
    let pair = PlanarParams { signals: Signals::Pair, w: 0.2, s: 0.2, d: 0.15, ..outer_cpwg() };
    for p in [with(&outer_cpwg(), "enig"), with(&pair, "enig")] {
        let half = analyze_fem(&p, &p.fem_options(), &Ctl::new()).unwrap();
        assert!(half.half.is_some());
        let whole = analyze_fem(&p, &FemOptions { symmetry: false, ..p.fem_options() }, &Ctl::new()).unwrap();
        let [a, b] = [&half, &whole].map(|s| {
            let w = wall_derivative_fem(&p, s, &Ctl::new()).unwrap();
            finished_dl_dn(&p, s, &w.dl_dn).unwrap()
        });
        // the coupling term is small: measured against the diagonal
        for (i, j) in a.upper() {
            let scale = (a.get(i, i) * a.get(j, j)).sqrt();
            assert!(
                (a.get(i, j) - b.get(i, j)).abs() < 0.02 * scale,
                "{i}{j}: {} {}",
                a.get(i, j),
                b.get(i, j)
            );
        }
        // every mode loses more with ENIG than bare, and the matrices follow the modes
        let bare = loss_models_fem(&with(&p, "none"), &half, &Ctl::new()).unwrap();
        let enig = loss_models_fem(&p, &half, &Ctl::new()).unwrap();
        for (x, y) in bare.iter().zip(&enig) {
            assert!(y.at(1e10).alpha_c > 1.2 * x.at(1e10).alpha_c);
            assert!(y.at(1e10).alpha_c_finish > 0.0 && y.at(1e10).alpha_c_finish < y.at(1e10).alpha_c);
        }
    }
}

/// Cullen et al., "Effects of surface finish on high frequency signal loss using various substrate materials":
/// all finishes within 0.1 dB/inch at 10 GHz; on RF-35 the spread between them was 0.020 dB/inch (High ENIG the
/// highest, OSP the lowest), at 0.06 GHz 0.0072 dB/inch at most (on any substrate).
#[test]
fn enig_against_bare_copper_matches_cullen_et_al() {
    for (name, p, spread) in
        [("RF-35", cullen(3.5, 0.0027, 1.1), 0.020), ("FR-4", cullen(4.8, 0.02, 0.9), 0.086)]
    {
        let sol = analyze_fem(&p, &p.fem_options(), &Ctl::new()).unwrap();
        let loss = |finish: &str| loss_models_fem(&with(&p, finish), &sol, &Ctl::new()).unwrap()[0];
        let bare = loss("none");
        for finish in ["enig", "enepig", "silver", "tin", "hasl_free", "hasl_snpb"] {
            let m = loss(finish);
            let (d10, d006) = (
                db_per_inch(&m, 1e10) - db_per_inch(&bare, 1e10),
                db_per_inch(&m, 6e7) - db_per_inch(&bare, 6e7),
            );
            println!("{name} {finish:10}: +{d10:.4} dB/in at 10 GHz, +{d006:.5} at 60 MHz");
            // silver conducts a little better than copper
            assert!((-0.002..0.1).contains(&d10) && (-1e-4..0.0072).contains(&d006), "{name} {finish}");
        }
        // ENIG (5 um nickel, as Cullen's High ENIG) near the measured spread: within a factor of two
        let d = db_per_inch(&loss("enig"), 1e10) - db_per_inch(&bare, 1e10);
        assert!(d > 0.01 && d < 2.0 * spread, "{name}: {d}");
    }
}

/// Coonrod (Rogers), "PCB surface finishes and their effect on insertion loss" (IPC): on 10 mil material with
/// Dk 3.66, ENIG adds more loss to a tightly coupled GCPW (w 18 mil, s 6 mil) than to a loosely coupled one (w 21,
/// s 12), and more to both than to a microstrip, whose finish only sees the fringing field. His figures give no
/// frequency for the numbers in the text, so only the order is checked.
#[test]
fn enig_hurts_tight_coplanar_lines_most_as_coonrod_shows() {
    let base = PlanarParams {
        upper: false,
        plane1: false,
        fence1: false,
        h2: 0.254,
        er2: 3.66,
        tand2: 0.0037,
        t: 0.0254,
        g: 0.5,
        f: 2e10,
        ..PlanarParams::default()
    };
    let mil = 0.0254;
    let lines = [
        ("tight GCPW", PlanarParams { w: 18.0 * mil, s: 6.0 * mil, ..base.clone() }),
        ("loose GCPW", PlanarParams { w: 21.0 * mil, s: 12.0 * mil, ..base.clone() }),
        ("microstrip", PlanarParams { coplanar: false, fence2: false, w: 22.0 * mil, ..base }),
    ];
    let added: Vec<f64> = lines
        .iter()
        .map(|(name, p)| {
            let sol = analyze_fem(p, &p.fem_options(), &Ctl::new()).unwrap();
            let loss = |f: &str| loss_models_fem(&with(p, f), &sol, &Ctl::new()).unwrap()[0];
            let d = db_per_inch(&loss("enig"), 3e10) - db_per_inch(&loss("none"), 3e10);
            println!("{name:12} Z0 {:.1}: ENIG adds {d:.3} dB/in at 30 GHz", sol.z0);
            d
        })
        .collect();
    assert!(added[0] > added[1] && added[1] > added[2], "{added:?}");
}

/// Plated before the mask, the finish lies under it too: the same faces as without a mask (the mask is no metal,
/// so the air solution sees the same structure), and a cutout changes nothing.
#[test]
fn a_finish_plated_before_the_mask_lies_under_it_too() {
    let share = |p: &PlanarParams| {
        let sol = analyze_fem(p, &p.fem_options(), &Ctl::new()).unwrap();
        let walls = wall_derivative_fem(p, &sol, &Ctl::new()).unwrap();
        walls.finish.map_or(0.0, |(fin, _)| fin.get(0, 0) / walls.dl_dn.get(0, 0))
    };
    let bare = with(&outer_cpwg(), "enig");
    let masked = PlanarParams { mask: true, ..bare.clone() };
    let under = PlanarParams { finish_under_mask: true, ..masked.clone() };
    // solder mask over bare copper without cutout: no finish at all
    assert!(masked.finish_stack().unwrap().is_none());
    let (open, below, below_cut) =
        (share(&bare), share(&under), share(&PlanarParams { mask_open: 0.25, ..under.clone() }));
    println!("finish share: no mask {open:.4}, under the mask {below:.4}, with a cutout {below_cut:.4}");
    assert!((below / open - 1.0).abs() < 0.02 && (below_cut / open - 1.0).abs() < 0.02);
    // the switch means nothing without a mask
    assert!(!PlanarParams { finish_under_mask: true, ..bare }.effective().finish_under_mask);
}

#[test]
fn copper_without_thickness_takes_the_top_side() {
    let p = PlanarParams { t: 0.0, ..with(&outer_cpwg(), "enig") };
    let sol = analyze_fem(&p, &p.fem_options(), &Ctl::new()).unwrap();
    let walls = wall_derivative_fem(&p, &sol, &Ctl::new()).unwrap();
    let share = walls.finish.unwrap().0.get(0, 0) / walls.dl_dn.get(0, 0);
    // the top side of a strip over a ground plane carries less than the bottom; the edges diverge and are shared
    assert!(share > 0.3 && share < 0.5, "{share}");
}
