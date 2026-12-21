use gr_core::wing::{vlm::Vlm, Section, Wing};
fn s(y: f64, off: f64, dih: f64) -> Section { Section { y, chord: 1.0, offset: off, dihedral_deg: dih, twist_deg: 0.0, airfoil: None } }
fn main() {
    for (name, secs) in [("dih10", vec![s(0.0, 0.0, 10.0), s(3.0, 0.0, 10.0)]), ("swept", vec![s(0.0, 0.0, 0.0), s(3.0, 3.0 * 30f64.to_radians().tan(), 0.0)])] {
        let w = Wing::new(name, secs).unwrap();
        let mut v = Vlm::new(&w, 12, 40).unwrap();
        v.x_ref = 0.25;
        let r = v.solve_ab(5.0, 5.0);
        let sr = v.reference.area;
        // AeroSandbox s_ref = 6, b_ref = 6 → ölçek
        println!("{name} S={sr:.3} CL={:.5} CY={:.5} Cl={:.5} Cn={:.5}", r.cl * sr / 6.0, r.cy * sr / 6.0, r.c_roll * sr * v.reference.span / 36.0, r.cn * sr * v.reference.span / 36.0);
    }
}
