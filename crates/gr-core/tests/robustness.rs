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

/// İnce, sivri firar kenarlı profil (Eppler E387, UIUC koordinatları,
/// `tests/data/e387.dat`). Eskiden Re 2e5'te yakınsamıyordu (TE düğüm
/// hızında sahte tepe, bkz. `panel::Assembly::new`). Düşük Re'de tüm polar
/// yakınsamalı ve fiziksel olarak tutarlı olmalı: Cl doğrusal bölgede
/// artan, Cd makul aralıkta.
#[test]
fn thin_sharp_te_e387_converges_at_low_re() {
    use gr_core::airfoil::io::parse_dat;
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/e387.dat")).unwrap();
    let foil = parse_dat(&src).unwrap().normalized().repanel(160);
    let al: Vec<f64> = (-2..=10).map(|v| v as f64).collect();
    for re in [2e5, 3e5] {
        let r: Vec<_> = solve_polar(&foil, &al, &ViscousOptions::new(re)).into_iter().map(|r| r.unwrap()).collect();
        for v in &r {
            assert!(v.converged, "E387 Re {re} α={} yakınsamadı", v.alpha_deg);
            assert!(v.cd > 0.005 && v.cd < 0.05, "E387 Re {re} α={}: Cd {}", v.alpha_deg, v.cd);
        }
        for w in r.windows(2) {
            assert!(w[1].cl > w[0].cl, "E387 Re {re}: Cl α={} → {} artmıyor", w[0].alpha_deg, w[1].alpha_deg);
        }
        // Viskoz olmayan eğim ~2π/rad; −2…6° arası 0.09–0.12/derece
        let slope = (r[8].cl - r[0].cl) / 8.0;
        assert!(slope > 0.09 && slope < 0.12, "E387 Re {re}: Cl eğimi {slope}");
    }
}
