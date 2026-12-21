use gr_core::airfoil::{naca, viscous::ViscousOptions};
use gr_core::wing::polars::PolarTable;
fn main() {
    let al: Vec<f64> = (-6..=18).map(|a| a as f64).collect();
    for (n, re) in [("0009", 9.8e4), ("0009", 1.4e5), ("0009", 1.6e5), ("2412", 1.4e5), ("2412", 2.0e5), ("2412", 2.7e5)] {
        let af = naca::naca_with(n, 200, false, naca::ThicknessMode::Vertical).unwrap();
        let t = PolarTable::build(&af, re, &ViscousOptions::new(1e6), &al).unwrap();
        println!("{n} {re:.0} {}", t.alpha.iter().zip(&t.cl).zip(&t.cd).map(|((a, l), d)| format!("{a:.0}:{l:.2}/{d:.4}")).collect::<Vec<_>>().join(" "));
    }
}
