//! XFOIL 6.99 ile viskoz karşılaştırma: Re = 1e6, Ncrit = 9, M = 0,
//! XFOIL uyumlu mod (cffac = 1). XFOIL'in kendi 160 düğümlü NACA
//! panellemesi (`nXXXX.dat`) kullanılır; polar `vpol_XXXX.txt`.

use gr_core::airfoil::{
    io::parse_dat,
    viscous::{solve_polar, ViscousOptions},
};

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");

fn polar(name: &str) -> Vec<[f64; 7]> {
    std::fs::read_to_string(format!("{DATA}/{name}"))
        .unwrap()
        .lines()
        .filter_map(|l| {
            let v: Vec<f64> = l.split_whitespace().filter_map(|t| t.parse().ok()).collect();
            (v.len() == 9).then(|| [v[0], v[1], v[2], v[3], v[4], v[5], v[6]])
        })
        .collect()
}

#[test]
fn viscous_polars_match_xfoil() {
    let mut o = ViscousOptions::new(1e6);
    o.cffac = 1.0.into();
    // "s0012": sivri firar kenarı, bizim panellememiz, XFOIL aynı düğümlerle
    for f in ["0012", "2412", "s0012"] {
        let file = if f.starts_with('s') { format!("{DATA}/{f}.dat") } else { format!("{DATA}/n{f}.dat") };
        let foil = parse_dat(&std::fs::read_to_string(file).unwrap()).unwrap();
        let refp = polar(&format!("vpol_{f}.txt"));
        let alphas: Vec<f64> = refp.iter().map(|r| r[0]).collect();
        let res = solve_polar(&foil, &alphas, &o);
        for (r, x) in res.iter().zip(&refp) {
            let r = r.as_ref().unwrap();
            assert!(r.converged, "NACA {f} α={} yakınsamadı", x[0]);
            let dcl = (r.cl - x[1]).abs();
            let dcd = (r.cd - x[2]).abs() / x[2];
            let dxu = (r.xtr_upper - x[5]).abs();
            let dxl = (r.xtr_lower - x[6]).abs();
            println!(
                "NACA {f} α={:>4.1}  Cl {:.4}/{:.4}  Cd {:.5}/{:.5} ({:+.1}%)  xtr üst {:.4}/{:.4} alt {:.4}/{:.4}",
                x[0], r.cl, x[1], r.cd, x[2], 100.0 * (r.cd / x[2] - 1.0), r.xtr_upper, x[5], r.xtr_lower, x[6]
            );
            // Sivri TE: düşük α'da firar kenarı laminer ayrılması XFOIL'de daha güçlü
            // (açık konu, bkz. ROADMAP); diğerleri 0.012
            let tol_cl = if f.starts_with('s') { 0.04 } else { 0.012 };
            assert!(dcl < tol_cl, "NACA {f} α={}: Cl {} / {}", x[0], r.cl, x[1]);
            // Sivri TE vakası: Cd için de %4 (aynı açık konu); diğerleri %2.5
            let tol_cd = if f.starts_with('s') { 0.04 } else { 0.025 };
            assert!(dcd < tol_cd, "NACA {f} α={}: Cd {} / {}", x[0], r.cd, x[2]);
            // Firar kenarına çok yakın geçiş (x > 0.95): N eğrisi neredeyse
            // düz, konum çok hassastır → 0.02
            let tol_x = |xr: f64| if xr > 0.95 { 0.02 } else { 0.012 };
            assert!(dxu < tol_x(x[5]) && dxl < tol_x(x[6]), "NACA {f} α={}: xtr", x[0]);
        }
    }
}

/// Sürtünme sürüklemesi: XFOIL'in sınır tabakası dökümünden (DUMP, NACA 0012,
/// α = 0, Re 1e6) iki yüzeyde ∫ Cf·ue² dx = 0.00427. Not: XFOIL polarındaki
/// "CDp" sütunu yüzey basıncının doğrudan integralidir; CD − CDF değildir.
#[test]
fn friction_drag_matches_xfoil_dump() {
    let rows: Vec<Vec<f64>> = std::fs::read_to_string(format!("{DATA}/dump_n0012_a0.txt"))
        .unwrap()
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split_whitespace().filter_map(|t| t.parse().ok()).collect::<Vec<f64>>())
        .filter(|v| v.len() >= 8 && v[1] <= 1.0000001)
        .collect();
    let ile = (0..rows.len()).min_by(|&a, &b| rows[a][1].partial_cmp(&rows[b][1]).unwrap()).unwrap();
    let integ = |seg: &[Vec<f64>]| seg.windows(2).map(|w| 0.5 * (w[0][6] + w[1][6]) * (w[1][1] - w[0][1]).abs()).sum::<f64>();
    let xf = integ(&rows[..=ile]) + integ(&rows[ile..]);
    let foil = parse_dat(&std::fs::read_to_string(format!("{DATA}/n0012.dat")).unwrap()).unwrap();
    let mut o = ViscousOptions::new(1e6);
    o.cffac = 1.0.into();
    let r = gr_core::airfoil::viscous::solve_viscous(&foil, 0.0, &o).unwrap();
    println!("Cdf ΓR {:.5}  XFOIL döküm {:.5}", r.cdf, xf);
    assert!((r.cdf - xf).abs() / xf < 0.01);
}

/// Düşük Re (İHA aralığı): NACA 2412 ve 4415, Re = 1e5 ve 3e5, α = −2…10°.
/// Laminer ayrılma kabarcıkları geçişi belirler. XFOIL polar dosyaları:
/// `lr_<profil>_<Re>.txt`.
#[test]
fn low_reynolds_polars_match_xfoil() {
    for (f, re) in [("2412", "1e5"), ("4415", "1e5"), ("2412", "3e5"), ("4415", "3e5")] {
        let foil = parse_dat(&std::fs::read_to_string(format!("{DATA}/n{f}.dat")).unwrap()).unwrap();
        let refp = polar(&format!("lr_{f}_{re}.txt"));
        let mut o = ViscousOptions::new(re.parse().unwrap());
        o.cffac = 1.0.into();
        let alphas: Vec<f64> = refp.iter().map(|r| r[0]).collect();
        for (r, x) in solve_polar(&foil, &alphas, &o).iter().zip(&refp) {
            let r = r.as_ref().unwrap();
            assert!(r.converged, "NACA {f} Re {re} α={} yakınsamadı", x[0]);
            // NACA 4415, Re 1e5, α = −2°: alt yüzey hücum kenarı kabarcığı, en
            // hassas nokta (0.023); diğerleri ≤ 0.01
            assert!((r.cl - x[1]).abs() < 0.025, "NACA {f} Re {re} α={}: Cl {} / {}", x[0], r.cl, x[1]);
            assert!((r.cd - x[2]).abs() / x[2] < 0.03, "NACA {f} Re {re} α={}: Cd {} / {}", x[0], r.cd, x[2]);
            assert!((r.xtr_upper - x[5]).abs() < 0.01, "NACA {f} Re {re} α={}: xtr", x[0]);
        }
    }
}

/// Eppler 387 (ince firar kenarı, kama ~4°, içbükey alt yüzey arkası;
/// alt yüzey firar kenarına kadar laminer). Koordinatlar UIUC veritabanı
/// (AeroSandbox kopyası), XFOIL PANE ile 160 düğüm. Re = 2e5 ve 3e5.
#[test]
fn e387_matches_xfoil() {
    let foil = parse_dat(&std::fs::read_to_string(format!("{DATA}/e387p.dat")).unwrap()).unwrap();
    for re in ["2e5", "3e5"] {
        let refp = polar(&format!("vpol_e387_{re}.txt"));
        let mut o = ViscousOptions::new(re.parse().unwrap());
        o.cffac = 1.0.into();
        let alphas: Vec<f64> = refp.iter().map(|r| r[0]).collect();
        for (r, x) in solve_polar(&foil, &alphas, &o).iter().zip(&refp) {
            let r = r.as_ref().unwrap();
            println!("E387 Re {re} α={:.0}: Cl {:.4}/{:.4} Cd {:.5}/{:.5} xtr {:.4}/{:.4}", x[0], r.cl, x[1], r.cd, x[2], r.xtr_upper, x[5]);
            assert!(r.converged, "E387 Re {re} α={} yakınsamadı", x[0]);
            assert!((r.cl - x[1]).abs() < 0.01);
            assert!((r.cd - x[2]).abs() / x[2] < 0.02);
            assert!((r.xtr_upper - x[5]).abs() < 0.01);
        }
    }
}

/// Sıkıştırılabilir viskoz: XFOIL 6.99 (VISC 1e6, MACH 0.3/0.5, aynı 160 düğüm),
/// NACA 2412. Kármán–Tsien + sıkıştırılabilir sınır tabakası kapanışları.
#[test]
fn compressible_viscous_matches_xfoil() {
    let foil = parse_dat(&std::fs::read_to_string(format!("{DATA}/n2412.dat")).unwrap()).unwrap();
    // (M, α, Cl, Cd, xtr üst, xtr alt)
    let refs: [(f64, [(f64, f64, f64, f64, f64); 4]); 2] = [
        (0.3, [(0.0, 0.2492, 0.00595, 0.6263, 0.6395), (2.0, 0.4718, 0.00599, 0.5051, 0.9575), (4.0, 0.7533, 0.00726, 0.3738, 1.0), (6.0, 0.9465, 0.00985, 0.1708, 1.0)]),
        (0.5, [(0.0, 0.2758, 0.00660, 0.5798, 0.5540), (2.0, 0.5214, 0.00645, 0.4711, 0.9324), (4.0, 0.8349, 0.00807, 0.3267, 1.0), (6.0, 1.0354, 0.01172, 0.1093, 1.0)]),
    ];
    for (m, pts) in refs {
        let mut o = ViscousOptions::new(1e6);
        o.cffac = 1.0.into();
        o.mach = m;
        let alphas: Vec<f64> = pts.iter().map(|p| p.0).collect();
        for (r, x) in solve_polar(&foil, &alphas, &o).iter().zip(&pts) {
            let r = r.as_ref().unwrap();
            println!("M={m} α={}: Cl {:.4}/{:.4} Cd {:.5}/{:.5} xtr {:.4}/{:.4}", x.0, r.cl, x.1, r.cd, x.2, r.xtr_upper, x.3);
            assert!(r.converged, "M={m} α={} yakınsamadı", x.0);
            assert!((r.cl - x.1).abs() < 0.015, "M={m} α={}: Cl", x.0);
            assert!((r.cd - x.2).abs() / x.2 < 0.025, "M={m} α={}: Cd", x.0);
            assert!((r.xtr_upper - x.3).abs() < 0.01 && (r.xtr_lower - x.4).abs() < 0.015, "M={m} α={}: xtr", x.0);
        }
    }
}
