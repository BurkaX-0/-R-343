use gr_core::wing::{llt, polars::{PolarSet, PolarTable}, vlm::Vlm, Section, Wing};
use std::f64::consts::PI;
fn main() {
    let pts: Vec<(f64, f64, f64, f64)> = (-10..=10).map(|a| (a as f64, 2.0 * PI * (a as f64).to_radians(), 0.01, 0.0)).collect();
    let set = PolarSet::new(vec![PolarTable::from_points(1e6, &pts)]).unwrap();
    let s = |y: f64| Section { y, chord: 0.25, offset: 0.0, dihedral_deg: 0.0, twist_deg: 0.0, airfoil: None };
    let w = Wing::new("r", vec![s(0.0), s(1.0)]).unwrap();
    for nh in [10, 30, 60] {
        let o = llt::LltOptions { n_half: nh, ..Default::default() };
        let r = llt::solve(&w, &[set.clone(), set.clone()], 1.0, 1e-6, 4.0, 0.0, &o, None);
        println!("LLT nh={nh} CLα={:.3}/rad e={:.4} conv={}", r.cl / 4f64.to_radians(), r.cl * r.cl / (PI * 8.0 * r.cdi), r.converged);
    }
    let v = Vlm::new(&w, 1, 40).unwrap();
    println!("VLM nc=1 CLα={:.3}/rad", v.solve(4.0).cl / 4f64.to_radians());
}
