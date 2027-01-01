//! Profil çözücüsü (kalibre mod) ↔ rüzgâr tüneli.
//! UIUC LSAT Vol. 3 (Lyon, Broeren, Giguère, Gopalarathnam, Selig, 1997), Ek C:
//! Clark-Y (B) ve E387 (C). NACA TR 824 (Abbott, von Doenhoff, Stivers), Re 9·10⁶.
use gr_core::airfoil::{db, naca::{naca_with, ThicknessMode}, viscous::*};
use gr_core::wing::polars::PolarTable;

#[test]
fn low_reynolds_lift_and_drag() {
    // (profil, Re, [α, Cl, Cd])
    let d: [(&str, f64, &[[f64; 3]]); 3] = [
        ("clarky", 200000.0, &[[-2.92, 0.038, 0.0156], [0.10, 0.338, 0.0105], [3.11, 0.654, 0.0115], [6.24, 0.944, 0.0147], [9.30, 1.197, 0.0192], [12.35, 1.309, 0.0349]]),
        ("clarky", 299800.0, &[[-2.97, 0.032, 0.0124], [0.14, 0.348, 0.0088], [3.28, 0.694, 0.0097], [6.28, 0.963, 0.0125], [9.26, 1.219, 0.0168], [12.32, 1.334, 0.0316]]),
        ("e387", 299856.0, &[[-2.04, 0.138, 0.0114], [0.11, 0.360, 0.0086], [3.11, 0.689, 0.0105], [6.23, 1.023, 0.0119], [9.32, 1.233, 0.0248], [10.32, 1.251, 0.0319]]),
    ];
    for (id, re, m) in d {
        let af = db::get(id).unwrap().airfoil().normalized().repanel(160);
        let r = solve_polar(&af, &m.iter().map(|q| q[0]).collect::<Vec<_>>(), &ViscousOptions::new(re));
        let (mut dl, mut dd) = (0.0, 0.0);
        for (r, m) in r.iter().zip(m) {
            let r = r.as_ref().unwrap();
            assert!(r.converged, "{id} {re} {}", m[0]);
            dl += (r.cl - m[1]).abs() / 6.0;
            dd += (r.cd / m[2] - 1.0).abs() / 6.0;
        }
        let top = r.last().unwrap().as_ref().unwrap().cl / m.last().unwrap()[1] - 1.0;
        println!("{id} {re}: |ΔCl| {dl:.3} |ΔCd| %{:.0} tutunma kaybına yakın Cl {:+.1}%", dd * 100.0, top * 100.0);
        assert!(dl < 0.07 && dd < 0.11 && top.abs() < 0.06, "{id} {re} {dl} {dd} {top}");
    }
}

/// Cl max: kalibrasyondan önce bu üçünde +%13…+%22 idi
#[test]
fn maximum_lift_at_high_reynolds() {
    for (n, clm) in [("2415", 1.63), ("4415", 1.64), ("23015", 1.72)] {
        let af = naca_with(n, 200, false, ThicknessMode::Vertical).unwrap();
        let t = PolarTable::build(&af, 9e6, &ViscousOptions::new(9e6), &(0..=20).map(|a| a as f64).collect::<Vec<_>>()).unwrap();
        let m = t.cl.iter().cloned().fold(f64::MIN, f64::max);
        println!("NACA {n}: {m:.3} ({:+.1}%)", (m / clm - 1.0) * 100.0);
        assert!((m / clm - 1.0).abs() < 0.08);
    }
}
