//! Profil çözücüsü ↔ NACA TR 824 (Re 9·10⁶, pürüzsüz): taşıma eğimi ve Cl max
use gr_core::airfoil::{naca::{naca_with, ThicknessMode}, viscous::*};
use gr_core::bl::closure::{CFFAC_CALIBRATED, CFFAC_XFOIL};
use gr_core::wing::polars::PolarTable;
fn main() {
    let d = [("0009", 0.109, 1.32), ("2412", 0.105, 1.68), ("2415", 0.106, 1.63), ("2418", 0.103, 1.47), ("2421", 0.103, 1.47), ("4412", 0.105, 1.67), ("4415", 0.105, 1.64), ("4418", 0.105, 1.53), ("4421", 0.103, 1.47), ("4424", 0.100, 1.38), ("23012", 0.107, 1.79), ("23015", 0.107, 1.72), ("23018", 0.104, 1.60), ("23021", 0.103, 1.50)];
    for (n, s, c) in d {
        for nc in [9.0] {
            let t0 = std::time::Instant::now();
            let af = naca_with(n, 200, false, ThicknessMode::Vertical).unwrap();
            let mut o = ViscousOptions::new(9e6);
            o.ncrit = nc;
            o.cffac = if std::env::var("XFOIL").is_ok() { CFFAC_XFOIL } else { CFFAC_CALIBRATED };
            let Some(t) = PolarTable::build(&af, 9e6, &o, &(-4..=22).map(|a| a as f64).collect::<Vec<_>>()) else { println!("{n} yok"); continue };
            let at = |a: f64| t.alpha.iter().position(|q| (q - a).abs() < 0.01).map_or(f64::NAN, |i| t.cl[i]);
            let m = t.cl.iter().cloned().fold(f64::MIN, f64::max);
            let am = t.alpha[t.cl.iter().position(|q| *q == m).unwrap()];
            let sl = (at(4.0) - at(-2.0)) / 6.0;
            println!("{n:5} eğim {sl:.4} ({:+.1}%) Clmax {m:.3}@{am} ({:+.1}%) son α {} {:.1}s", (sl / s - 1.0) * 100.0, (m / c - 1.0) * 100.0, t.alpha.last().unwrap(), t0.elapsed().as_secs_f64());
        }
    }
}
