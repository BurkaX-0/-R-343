use gr_core::airfoil::{naca::naca, viscous::ViscousOptions};
use gr_core::wing::polars::{PolarSet, PolarTable};
fn main() {
    let af = naca("2412", 200, false).unwrap();
    let al: Vec<f64> = (-4..=8).map(|a| a as f64).collect();
    let base = ViscousOptions::new(1e6);
    let set = PolarSet::new([2e5, 4e5].iter().filter_map(|&re| PolarTable::build(&af, re, &base, &al)).collect()).unwrap();
    let re = 20.0 * 0.25 / 1.4607e-5;
    for a in [-2.0, 0.0, 2.0, 4.0, 6.0] { println!("Re {re:.0} α={a} Cl={:.4}", set.at_alpha(re, a).cl); }
}
