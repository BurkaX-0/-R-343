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

fn taper(semi: f64, c: f64, off: f64, t: f64) -> Wing {
    let s = |y, chord, offset| Section { y, chord, offset, dihedral_deg: 0.0, twist_deg: 0.0, airfoil: None };
    Wing::new("t", vec![s(0.0, c, 0.0), s(semi, c * t, off)]).unwrap()
}

fn crossing(nh: usize, ht_z: f64, inc: f64, fin: bool) -> Plane {
    let mut v = vec![
        Surface { name: "w".into(), kind: Kind::Symmetric, wing: taper(1.0, 0.28, 0.028, 0.6), pos: [0.0; 3], incidence_deg: 0.0 },
        Surface { name: "h".into(), kind: Kind::Symmetric, wing: taper(0.33, 0.17, 0.0085, 0.8), pos: [0.95, 0.0, ht_z], incidence_deg: inc },
    ];
    if fin {
        v.push(Surface { name: "v".into(), kind: Kind::Fin, wing: taper(0.22, 0.18, 0.018, 0.6), pos: [0.93, 0.0, 0.0], incidence_deg: 0.0 });
    }
    let mut p = Plane::new(v, 8, nh).unwrap();
    p.x_ref = 0.07;
    p
}

/// Yatay kuyruk dikey kuyruğu içeriden kesiyor. AeroSandbox VLM (dikey kuyruk
/// kesişim yüksekliğinde bölünmüş, 8 × 14): CYβ −0.1658, Clβ −0.00464,
/// Cnβ 0.07523. Ağ oturtulmadan CYβ −1.24 … +0.53 arasında zıplıyordu.
#[test]
fn tailplane_crossing_the_fin_matches_aerosandbox() {
    for nh in [14, 20] {
        let s = crossing(nh, 0.05, 0.0, true).stability(2.0);
        assert!(rel(s.cy_beta, -0.1658) < 0.05 && rel(s.cl_beta, -0.00464) < 0.05 && rel(s.cn_beta, 0.07523) < 0.05, "{nh} {s:?}");
    }
    for inc in [-10.0, -6.0, -5.0, -3.0, 3.0, 6.0] {
        for z in [0.03, 0.05, 0.12] {
            let c = crossing(14, z, inc, true).stability(2.0).cy_beta;
            assert!(c < -0.14 && c > -0.21, "i {inc} z {z}: {c}");
        }
    }
}

/// Kuyruk kanat iziyle aynı düzlemde: nötr nokta ve indüklenmiş sürükleme ağa
/// göre zıplamamalı (çekirdeksiz statik pay 0.36–0.42, CDi 0.0036–0.0051 idi)
#[test]
fn tail_in_wing_wake_plane_is_mesh_independent() {
    let r: Vec<(f64, f64)> = [14, 20, 26].iter().map(|&n| { let p = crossing(n, 0.0, 0.0, false); (p.stability(2.0).static_margin, p.solve(4.0, 0.0).cdi) }).collect();
    for q in &r {
        assert!((q.0 - r[2].0).abs() < 0.012 && rel(q.1, r[2].1) < 0.06, "{r:?}");
    }
}

/// Oklu, sivrilen, burulmuş, kırık dihedralli kanat + sivrilen kuyruk + oklu
/// dikey kuyruk: AeroSandbox 4.2.10 VLM (16 × 10)
#[test]
fn swept_twisted_dihedral_aircraft_matches_aerosandbox() {
    let s = |y, chord, offset, dihedral_deg, twist_deg| Section { y, chord, offset, dihedral_deg, twist_deg, airfoil: None };
    let w = Wing::new("w", vec![s(0.0, 0.32, 0.0, 4.0, 2.0), s(0.6, 0.24, 0.12, 9.0, 0.5), s(1.1, 0.13, 0.33, 0.0, -2.5)]).unwrap();
    let mut p = Plane::new(
        vec![
            Surface { name: "w".into(), kind: Kind::Symmetric, wing: w, pos: [0.0; 3], incidence_deg: 0.0 },
            Surface { name: "h".into(), kind: Kind::Symmetric, wing: taper(0.35, 0.18, 0.06, 0.11 / 0.18), pos: [1.1, 0.0, 0.12], incidence_deg: -1.5 },
            Surface { name: "v".into(), kind: Kind::Fin, wing: taper(0.28, 0.2, 0.12, 0.5), pos: [1.08, 0.0, 0.12], incidence_deg: 0.0 },
        ],
        10,
        24,
    )
    .unwrap();
    p.x_ref = 0.2;
    let r = p.solve(5.0, 0.0);
    assert!(rel(r.cl, 0.49047) < 0.01 && rel(r.cdi, 0.00889) < 0.03 && (r.cm - 0.00092).abs() < 0.006, "{r:?}");
    let r = p.solve(5.0, 6.0);
    assert!(rel(r.cl, 0.48741) < 0.01 && rel(r.cy, -0.03051) < 0.03 && rel(r.c_roll, -0.01678) < 0.02 && rel(r.cn, 0.01019) < 0.04, "{r:?}");
    let r = p.solve(-3.0, -8.0);
    assert!(rel(r.cl, -0.25563) < 0.01 && rel(r.cy, 0.04202) < 0.02 && rel(r.c_roll, 0.01636) < 0.02 && rel(r.cn, -0.01679) < 0.03, "{r:?}");
}
