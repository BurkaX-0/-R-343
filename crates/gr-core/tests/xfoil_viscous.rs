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
    o.cffac = 1.0;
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
            assert!(dcd < 0.025, "NACA {f} α={}: Cd {} / {}", x[0], r.cd, x[2]);
            assert!(dxu < 0.012 && dxl < 0.012, "NACA {f} α={}: xtr", x[0]);
        }
    }
}
