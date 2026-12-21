use gr_core::wing::{vlm::Vlm, Section, Wing};
use std::f64::consts::PI;
fn main() {
    let (ar, semi) = (12.0, 1.0);
    let c0 = 4.0 * 2.0 * semi / (PI * ar);
    for (nsec, nh, nc) in [(40, 40, 6), (80, 80, 6), (160, 160, 6), (80, 80, 12)] {
        let secs: Vec<Section> = (0..=nsec).map(|k| {
            let t = std::f64::consts::FRAC_PI_2 * k as f64 / nsec as f64;
            let c = (c0 * t.cos()).max(1e-4 * c0);
            Section { y: semi * t.sin(), chord: c, offset: -0.25 * c, dihedral_deg: 0.0, twist_deg: 0.0, airfoil: None }
        }).collect();
        let w = Wing::new("e", secs).unwrap();
        let v = Vlm::new(&w, nc, nh).unwrap();
        let r = v.solve(4.0);
        println!("nh={nh} nc={nc} CLα={:.4} e={:.4} AR={:.3}", r.cl / 4f64.to_radians(), r.e, v.reference.aspect_ratio);
    }
}
