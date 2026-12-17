//! Sağlamlık: arayüzün varsayılan geometrisi (dik kalınlık, 160 düğüm,
//! bizim panellememiz) ile tipik profillerde poların tüm noktaları
//! yakınsamalı. Re = 1e6, Ncrit = 9, α = −4…12°.

use gr_core::airfoil::{naca::naca, viscous::{solve_polar, ViscousOptions}};

#[test]
fn default_polars_converge_everywhere() {
    let o = ViscousOptions::new(1e6);
    let al: Vec<f64> = (-4..=12).map(|v| v as f64).collect();
    for f in ["0012", "2412", "4415", "23012"] {
        let foil = naca(f, 400, false).unwrap().repanel(160);
        let r = solve_polar(&foil, &al, &o);
        let bad: Vec<f64> = r.iter().zip(&al).filter(|(r, _)| !matches!(r, Ok(v) if v.converged)).map(|(_, a)| *a).collect();
        assert!(bad.is_empty(), "NACA {f}: yakınsamayan açılar {bad:?}");
    }
}
