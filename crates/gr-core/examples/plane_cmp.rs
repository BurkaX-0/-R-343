use gr_core::wing::{plane::{Kind, Plane, Surface}, Section, Wing};
fn rect(semi: f64, c: f64, off_tip: f64) -> Wing {
    Wing::new("r", vec![Section { y: 0.0, chord: c, offset: 0.0, dihedral_deg: 0.0, twist_deg: 0.0, airfoil: None }, Section { y: semi, chord: c, offset: off_tip, dihedral_deg: 0.0, twist_deg: 0.0, airfoil: None }]).unwrap()
}
fn main() {
    let w = Surface { name: "w".into(), kind: Kind::Symmetric, wing: rect(1.0, 0.25, 0.0), pos: [0.0; 3], incidence_deg: 0.0 };
    let h = Surface { name: "h".into(), kind: Kind::Symmetric, wing: rect(0.3, 0.15, 0.0), pos: [0.9, 0.0, 0.1], incidence_deg: -2.0 };
    let v = Surface { name: "v".into(), kind: Kind::Fin, wing: rect(0.2, 0.15, 0.0), pos: [0.9, 0.0, 0.1], incidence_deg: 0.0 };
    let mut p = Plane::new(vec![w, h, v], 12, 30).unwrap();
    p.x_ref = 0.1;
    for (a, b) in [(4.0, 0.0), (4.0, 5.0)] {
        let r = p.solve(a, b);
        println!("a={a} b={b} CL={:.5} CDi={:.6} Cm={:.5} CY={:.5} Cl={:.5} Cn={:.5} surf={:?}", r.cl, r.cdi, r.cm, r.cy, r.c_roll, r.cn, r.surface_cl);
    }
    println!("{:?}", p.stability(4.0));
}
