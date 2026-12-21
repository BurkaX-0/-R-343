//! Kanat + yatay kuyruk (−2°) + dikey kuyruk, AeroSandbox 4.2.10 VLM
//! (spanwise 30, chordwise 12, izler +x) ile karşılaştırma.
use gr_core::wing::plane::{Kind, Plane, Surface};
use gr_core::wing::{Section, Wing};

fn rect(semi: f64, c: f64) -> Wing {
    let s = |y| Section { y, chord: c, offset: 0.0, dihedral_deg: 0.0, twist_deg: 0.0, airfoil: None };
    Wing::new("r", vec![s(0.0), s(semi)]).unwrap()
}

fn plane(fin_chord: f64, fin_x: f64) -> Plane {
    let mut p = Plane::new(
        vec![
            Surface { name: "wing".into(), kind: Kind::Symmetric, wing: rect(1.0, 0.25), pos: [0.0; 3], incidence_deg: 0.0 },
            Surface { name: "htail".into(), kind: Kind::Symmetric, wing: rect(0.3, 0.15), pos: [0.9, 0.0, 0.1], incidence_deg: -2.0 },
            Surface { name: "fin".into(), kind: Kind::Fin, wing: rect(0.2, fin_chord), pos: [fin_x, 0.0, 0.1], incidence_deg: 0.0 },
        ],
        12,
        30,
    )
    .unwrap();
    p.x_ref = 0.1;
    p
}

fn rel(a: f64, b: f64) -> f64 {
    (a / b - 1.0).abs()
}

#[test]
fn wing_tail_fin_matches_aerosandbox() {
    let p = plane(0.15, 0.9);
    // AeroSandbox s_ref 0.5, b_ref 2, c_ref 0.25 = ana kanat referansları
    let r = p.solve(4.0, 0.0);
    assert!(rel(r.cl, 0.33266) < 0.005 && rel(r.cdi, 0.004414) < 0.04 && rel(r.cm, 0.02012) < 0.04, "{r:?}");
    let b = p.solve(4.0, 5.0);
    assert!(rel(b.cy, -0.01448) < 0.03 && rel(b.cn, 0.00620) < 0.04 && rel(b.c_roll, -0.00093) < 0.06, "{b:?}");
    let s = p.stability(4.0);
    assert!(rel(s.cl_alpha, 5.1029) < 0.01 && rel(s.cm_alpha, -0.8342) < 0.04, "{s:?}");
    assert!((s.x_np - 0.14087).abs() < 0.01 * p.reference.mac, "{s:?}");
    assert!(rel(s.cy_beta, -0.1665) < 0.02 && rel(s.cl_beta, -0.01067) < 0.05 && rel(s.cn_beta, 0.07144) < 0.04, "{s:?}");
}

#[test]
fn fin_junction_is_mesh_independent() {
    // Farklı veterli dikey kuyruk (düğümler eşleşmez); yatay kuyruk eğik.
    // AeroSandbox: CY = −0.0128…−0.0130 (n = 16…30)
    let mk = |nh| {
        let h = Surface { name: "h".into(), kind: Kind::Symmetric, wing: rect(0.3, 0.15), pos: [0.9, 0.0, 0.1], incidence_deg: -2.0 };
        let v = Surface { name: "v".into(), kind: Kind::Fin, wing: rect(0.2, 0.11), pos: [0.94, 0.0, 0.1], incidence_deg: 0.0 };
        let p = Plane::new(vec![h, v], 12, nh).unwrap();
        p.solve(4.0, 5.0).cy * p.reference.area / 0.5
    };
    let cys: Vec<f64> = [16, 24, 34].iter().map(|&n| mk(n)).collect();
    for c in &cys {
        assert!(rel(*c, -0.0129) < 0.05, "{cys:?}");
    }
    assert!((cys[0] - cys[2]).abs() < 0.02 * cys[0].abs(), "{cys:?}");
}
