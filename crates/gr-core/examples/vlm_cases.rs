use gr_core::wing::{vlm::Vlm, Section, Wing};
fn s(y: f64, c: f64, off: f64, dih: f64, tw: f64) -> Section { Section { y, chord: c, offset: off, dihedral_deg: dih, twist_deg: tw, airfoil: None } }
fn main() {
    let cases = vec![
        ("rect6", vec![s(0.0, 1.0, 0.0, 0.0, 0.0), s(3.0, 1.0, 0.0, 0.0, 0.0)]),
        ("swept", vec![s(0.0, 1.0, 0.0, 0.0, 0.0), s(3.0, 0.5, 3.0 * 30f64.to_radians().tan(), 0.0, 0.0)]),
        ("twistdih", vec![s(0.0, 1.0, 0.0, 5.0, 0.0), s(3.0, 0.5, 0.25, 5.0, -3.0)]),
    ];
    for (name, secs) in cases {
        let w = Wing::new(name, secs).unwrap();
        for (nc, nh) in [(12, 40), (20, 80)] {
            let v = Vlm::new(&w, nc, nh).unwrap();
            let r = v.solve(5.0);
            println!("{name} nc={nc} nh={nh} S={:.4} CL={:.5} CDi={:.6} e={:.4}", v.reference.area, r.cl, r.cdi, r.e);
        }
    }
}
