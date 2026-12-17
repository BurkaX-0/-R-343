// NACA 0012, Ladson (NASA TM-4074) Tablo VII ile karşılaştırma:
// M = 0.15, Re = 6.00e6, geçiş sabit (No. 60-W sargı kum şeridi, ±0.05c)
use gr_core::airfoil::{naca::naca, viscous::{solve_polar, ViscousOptions}};
use gr_core::bl::closure::{CFFAC_CALIBRATED, CFFAC_XFOIL};
const EXP: [(f64, f64, f64); 9] = [
    (-4.15, -0.4455, 0.01048), (-2.13, -0.2321, 0.00905), (0.0, -0.0043, 0.00895),
    (2.06, 0.2145, 0.00945), (4.06, 0.4296, 0.00976), (6.01, 0.6359, 0.01116),
    (8.03, 0.8354, 0.01406), (10.12, 1.0209, 0.01928), (12.05, 1.1585, 0.02551),
];
fn main() {
    let foil = naca("0012", 400, true).unwrap().repanel(200);
    let al: Vec<f64> = EXP.iter().map(|e| e.0).collect();
    for (name, cffac) in [("kalibre", CFFAC_CALIBRATED), ("XFOIL", CFFAC_XFOIL)] {
        for xtr in [0.0, 0.05] {
            let mut o = ViscousOptions::new(6.0e6);
            o.cffac = cffac;
            o.xtr_upper = xtr;
            o.xtr_lower = xtr;
            let r = solve_polar(&foil, &al, &o);
            let mut ecd = vec![];
            let mut line = String::new();
            for (res, e) in r.iter().zip(EXP.iter()) {
                if let Ok(v) = res {
                    let d = 100.0 * (v.cd / e.2 - 1.0);
                    ecd.push(d);
                    line += &format!(" α{:.0}:Cd{:+.0}%/Cl{:+.3}", e.0, d, v.cl - e.1);
                }
            }
            let mean = ecd.iter().sum::<f64>() / ecd.len() as f64;
            println!("{name:<8} xtr={xtr:.2}: ortalama ΔCd {mean:+.1}%{line}");
        }
    }
}
