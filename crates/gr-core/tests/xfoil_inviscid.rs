//! XFOIL 6.99 ile karşılaştırma (viskoz olmayan, M = 0).
//!
//! Referans veriler `tests/data/` altında XFOIL tarafından üretildi:
//! `NACA xxxx` → `SAVE nxxxx.dat` (XFOIL'in 160 düğümlü panellemesi) →
//! `OPER, ASEQ -4 10 2` (pol_xxxx.txt) ve `ALFA 4, CPWR` (cp_xxxx.txt).
//! Çözücüye XFOIL'in kendi düğümleri verilir; böylece yalnızca çözücü
//! karşılaştırılır. Geometri üreticisi ayrıca test edilir.

use gr_core::airfoil::{
    io::parse_dat,
    naca::{naca_with, ThicknessMode},
    panel::PanelSolver,
};

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");

fn read(name: &str) -> String {
    std::fs::read_to_string(format!("{DATA}/{name}")).unwrap()
}

/// XFOIL polar dosyası: (alpha, CL, CM)
fn polar(name: &str) -> Vec<(f64, f64, f64)> {
    read(name)
        .lines()
        .filter_map(|l| {
            let v: Vec<f64> = l.split_whitespace().filter_map(|t| t.parse().ok()).collect();
            (v.len() == 9).then(|| (v[0], v[1], v[4]))
        })
        .collect()
}

fn cp_file(name: &str) -> Vec<(f64, f64)> {
    read(name)
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let v: Vec<f64> = l.split_whitespace().filter_map(|t| t.parse().ok()).collect();
            (v.len() == 2).then(|| (v[0], v[1]))
        })
        .collect()
}

const FOILS: [&str; 4] = ["0012", "2412", "4415", "23012"];

#[test]
fn lift_and_moment_match_xfoil() {
    let mut worst_cl: f64 = 0.0;
    let mut worst_cm: f64 = 0.0;
    for f in FOILS {
        let foil = parse_dat(&read(&format!("n{f}.dat"))).unwrap();
        let s = PanelSolver::new(&foil).unwrap();
        for (alpha, cl_x, cm_x) in polar(&format!("pol_{f}.txt")) {
            let r = s.solve(alpha);
            let dcl = (r.cl - cl_x).abs();
            let dcm = (r.cm - cm_x).abs();
            println!("NACA {f:>5} α={alpha:>5.1}  Cl {:.4} / XFOIL {cl_x:.4}   Cm {:.4} / XFOIL {cm_x:.4}", r.cl, r.cm);
            worst_cl = worst_cl.max(dcl);
            worst_cm = worst_cm.max(dcm);
        }
    }
    println!("en kötü ΔCl = {worst_cl:.5}, ΔCm = {worst_cm:.5}");
    // Tolerans: ΔCl < 0.0015, ΔCm < 0.0005 (XFOIL çıktısı 4 basamaklı)
    assert!(worst_cl < 0.0015 && worst_cm < 0.0005);
}

#[test]
fn pressure_distribution_matches_xfoil() {
    for f in FOILS {
        let foil = parse_dat(&read(&format!("n{f}.dat"))).unwrap();
        let r = PanelSolver::new(&foil).unwrap().solve(4.0);
        let xf = cp_file(&format!("cp_{f}.txt"));
        assert_eq!(xf.len(), r.cp.len());
        // Firar kenarı düğümleri hariç (XFOIL küt firar kenarını ayrıca modeller)
        let mut worst: f64 = 0.0;
        for k in 2..xf.len() - 2 {
            worst = worst.max((r.cp[k] - xf[k].1).abs());
        }
        println!("NACA {f}: en büyük |ΔCp| (α=4°) = {worst:.4}");
        assert!(worst < 0.01, "NACA {f}: ΔCp {worst}");
    }
}

/// XFOIL uyumlu modda (düşey kalınlık) NACA üreticimiz XFOIL'in yüzeyini
/// vermeli: XFOIL düğümlerinin yoğun örneklenmiş profilimize uzaklığı.
/// Kalan fark XFOIL'in 123 noktalı tampon profili spline'la yeniden
/// panellemesinden gelir.
#[test]
fn naca_geometry_matches_xfoil() {
    for f in FOILS {
        let xf = parse_dat(&read(&format!("n{f}.dat"))).unwrap();
        let ours = naca_with(f, 2000, false, ThicknessMode::Vertical).unwrap();
        let mut worst: f64 = 0.0;
        for k in 0..xf.len() {
            let (px, py) = (xf.x[k], xf.y[k]);
            let mut best = f64::INFINITY;
            for j in 0..ours.len() - 1 {
                let (ax, ay, bx, by) = (ours.x[j], ours.y[j], ours.x[j + 1], ours.y[j + 1]);
                let (dx, dy) = (bx - ax, by - ay);
                let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                best = best.min((px - ax - t * dx).hypot(py - ay - t * dy));
            }
            worst = worst.max(best);
        }
        println!("NACA {f}: XFOIL düğümlerinin yüzeyimize en büyük uzaklığı = {worst:.2e} c");
        assert!(worst < 1e-6, "NACA {f}: {worst}");
    }
}

/// Uçtan uca: kendi üreticimiz (XFOIL uyumlu) + kendi yeniden panellememiz +
/// çözücü, XFOIL'in tüm zinciriyle karşılaştırılır. Panel dağılımları farklı
/// olduğundan tolerans biraz daha geniştir.
#[test]
fn full_pipeline_matches_xfoil() {
    for f in FOILS {
        let foil = naca_with(f, 400, false, ThicknessMode::Vertical).unwrap().repanel(200);
        let s = PanelSolver::new(&foil).unwrap();
        for (alpha, cl_x, cm_x) in polar(&format!("pol_{f}.txt")) {
            let r = s.solve(alpha);
            println!("NACA {f:>5} α={alpha:>5.1}  ΔCl {:+.4}  ΔCm {:+.4}", r.cl - cl_x, r.cm - cm_x);
            assert!((r.cl - cl_x).abs() < 0.004, "NACA {f} α={alpha}");
            assert!((r.cm - cm_x).abs() < 0.001, "NACA {f} α={alpha}");
        }
    }
}

/// Kármán–Tsien (XFOIL 6.99 OPER MACH, aynı 160 düğüm): NACA 2412.
#[test]
fn karman_tsien_matches_xfoil() {
    let f = gr_core::airfoil::io::parse_dat(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/n2412.dat")).unwrap()).unwrap();
    let ps = gr_core::airfoil::panel::PanelSolver::new(&f).unwrap();
    // (M, α, Cl, Cm)
    let refs = [
        (0.3, 0.0, 0.2709, -0.0587), (0.3, 4.0, 0.7858, -0.0644),
        (0.5, 0.0, 0.3066, -0.0654), (0.5, 4.0, 0.8990, -0.0703),
        (0.6, 2.0, 0.6682, -0.0743), (0.6, 4.0, 1.0097, -0.0752),
    ];
    for (m, a, cl, cm) in refs {
        let s = ps.solve_mach(a, m);
        assert!((s.cl - cl).abs() < 3e-4, "M={m} α={a}: Cl {} / {cl}", s.cl);
        assert!((s.cm - cm).abs() < 3e-4, "M={m} α={a}: Cm {} / {cm}", s.cm);
    }
}
