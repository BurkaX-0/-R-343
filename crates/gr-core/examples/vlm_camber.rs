use gr_core::{airfoil::naca::{naca_with, ThicknessMode}, wing::{vlm::Vlm, Section, Wing}};
fn main() {
    let af = naca_with("4412", 200, false, ThicknessMode::Vertical).unwrap();
    let s = |y: f64| Section { y, chord: 1.0, offset: 0.0, dihedral_deg: 0.0, twist_deg: 0.0, airfoil: Some(af.clone()) };
    let w = Wing::new("c", vec![s(0.0), s(5.0)]).unwrap();
    for nc in [12usize, 24, 48] { let mut v = Vlm::new(&w, nc, 40).unwrap();
    v.x_ref = 0.25;
    let (r1, r2) = (v.solve(-4.0), v.solve(4.0)); let k = (r2.cl - r1.cl) / 8.0; println!("ΓR nc={nc} a0L={:.3} CLa={:.5}/° Cm={:.4}", -4.0 - r1.cl / k, k, r2.cm); }
}
