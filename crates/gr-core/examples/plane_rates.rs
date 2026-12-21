use gr_core::wing::{dynamics, plane::{Kind, Plane, State, Surface}, Section, Wing};
fn rect(semi: f64, c: f64) -> Wing {
    let s = |y| Section { y, chord: c, offset: 0.0, dihedral_deg: 0.0, twist_deg: 0.0, airfoil: None };
    Wing::new("r", vec![s(0.0), s(semi)]).unwrap()
}
fn main() {
    let s = |k, w, pos, inc| Surface { name: "s".into(), kind: k, wing: w, pos, incidence_deg: inc };
    let mut p = Plane::new(vec![s(Kind::Symmetric, rect(1.0, 0.25), [0.0; 3], 0.0), s(Kind::Symmetric, rect(0.3, 0.15), [0.9, 0.0, 0.1], -2.0), s(Kind::Fin, rect(0.2, 0.15), [0.9, 0.0, 0.1], 0.0)], 12, 30).unwrap();
    p.x_ref = 0.0;
    println!("{:#?}", dynamics::derivatives(&p, &State { alpha_deg: 4.0, ..Default::default() }, |r| r.cdi));
}
