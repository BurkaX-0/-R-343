//! Dinamik kararlılık: düz uçuş dengesi etrafında doğrusallaştırılmış
//! 6 serbestlik dereceli hareket (Etkin & Reid, *Dynamics of Flight*, §4–6).
//! Gövde eksenleri: x ileri, y sağ, z aşağı; θ₀ = α₀. İtki sabit kuvvet
//! sayılır ve dengede kalan kuvveti karşılar. α̇ (iz gecikmesi) türevleri yok.

use super::plane::{Plane, State};
use std::f64::consts::PI;

const G: f64 = 9.80665;

#[derive(Debug, Clone, Copy)]
pub struct Inertia {
    pub mass: f64,
    pub ixx: f64,
    pub iyy: f64,
    pub izz: f64,
    pub ixz: f64,
}

/// Türevler: açılar 1/rad, hızlar boyutsuz (p·b/2V, q·c/2V, r·b/2V)
#[derive(Debug, Clone, Default)]
pub struct Derivatives {
    pub cl: f64,
    pub cd: f64,
    pub cl_a: f64,
    pub cd_a: f64,
    pub cm_a: f64,
    pub cl_q: f64,
    pub cm_q: f64,
    /// [CY, Cl, Cn] × [β, p, r]
    pub lat: [[f64; 3]; 3],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mode {
    pub name: &'static str,
    pub re: f64,
    pub im: f64,
}

/// `cd(α°, sonuç)`: toplam sürükleme katsayısı (profil dahil edilebilir).
pub fn derivatives(p: &Plane, trim: &State, cd: impl Fn(&super::plane::PlaneResult) -> f64) -> Derivatives {
    let at = |f: &dyn Fn(&mut State)| {
        let mut s = trim.clone();
        f(&mut s);
        p.solve_state(&s)
    };
    let (da, h) = (0.5f64, 0.01);
    let r0 = at(&|_| {});
    let (ap, am) = (at(&|s| s.alpha_deg += da), at(&|s| s.alpha_deg -= da));
    let k = 1.0 / (2.0 * da.to_radians());
    let (qp, qm) = (at(&|s| s.q += h), at(&|s| s.q -= h));
    let mut lat = [[0.0; 3]; 3];
    let hb = 1.0f64;
    let pairs = [
        (at(&|s| s.beta_deg += hb), at(&|s| s.beta_deg -= hb), 1.0 / (2.0 * hb.to_radians())),
        (at(&|s| s.p += h), at(&|s| s.p -= h), 0.5 / h),
        (at(&|s| s.r += h), at(&|s| s.r -= h), 0.5 / h),
    ];
    for (j, (a, b, w)) in pairs.iter().enumerate() {
        lat[0][j] = (a.cy - b.cy) * w;
        lat[1][j] = (a.c_roll - b.c_roll) * w;
        lat[2][j] = (a.cn - b.cn) * w;
    }
    Derivatives {
        cl: r0.cl,
        cd: cd(&r0),
        cl_a: (ap.cl - am.cl) * k,
        cd_a: (cd(&ap) - cd(&am)) * k,
        cm_a: (ap.cm - am.cm) * k,
        cl_q: (qp.cl - qm.cl) * 0.5 / h,
        cm_q: (qp.cm - qm.cm) * 0.5 / h,
        lat,
    }
}

pub type M4 = [[f64; 4]; 4];

/// (boylamsal [u, w, q, θ], yanal [v, p, r, φ]) durum matrisleri
pub fn matrices(d: &Derivatives, i: &Inertia, alpha0: f64, v: f64, rho: f64, s: f64, b: f64, c: f64) -> (M4, M4) {
    let (sa, ca) = alpha0.sin_cos();
    let (u0, w0) = (v * ca, v * sa);
    let qs = 0.5 * rho * s; // × V²
    // Boylamsal: kuvvetleri (u, w, q) cinsinden kapalı biçimde türet
    let force = |u: f64, w: f64, q: f64| {
        let v2 = u * u + w * w;
        let vv = v2.sqrt();
        let al = w.atan2(u);
        let (da, qh) = (al - alpha0, q * c / (2.0 * vv));
        let (cl, cd, cm) = (d.cl + d.cl_a * da + d.cl_q * qh, d.cd + d.cd_a * da, d.cm_a * da + d.cm_q * qh);
        let (s_, c_) = al.sin_cos();
        [qs * v2 * (cl * s_ - cd * c_), qs * v2 * (-cl * c_ - cd * s_), qs * v2 * c * cm]
    };
    let diff = |k: usize| {
        let h = 1e-4 * v * if k == 2 { 1.0 / c } else { 1.0 };
        let mut x = [u0, w0, 0.0];
        x[k] += h;
        let p = force(x[0], x[1], x[2]);
        x[k] -= 2.0 * h;
        let m = force(x[0], x[1], x[2]);
        [(p[0] - m[0]) / (2.0 * h), (p[1] - m[1]) / (2.0 * h), (p[2] - m[2]) / (2.0 * h)]
    };
    let (fu, fw, fq) = (diff(0), diff(1), diff(2));
    let m = i.mass;
    let lon = [
        [fu[0] / m, fw[0] / m, fq[0] / m - w0, -G * ca],
        [fu[1] / m, fw[1] / m, fq[1] / m + u0, -G * sa],
        [fu[2] / i.iyy, fw[2] / i.iyy, fq[2] / i.iyy, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ];
    // Yanal: β ≈ v/V
    let q = qs * v * v;
    let f = [1.0 / v, b / (2.0 * v), b / (2.0 * v)];
    let mut lat = [[0.0; 4]; 4];
    let det = i.ixx * i.izz - i.ixz * i.ixz;
    for j in 0..3 {
        let (y, l, n) = (q * d.lat[0][j] * f[j], q * b * d.lat[1][j] * f[j], q * b * d.lat[2][j] * f[j]);
        lat[0][j] = y / m;
        lat[1][j] = (i.izz * l + i.ixz * n) / det;
        lat[2][j] = (i.ixz * l + i.ixx * n) / det;
    }
    lat[0][1] += w0;
    lat[0][2] -= u0;
    lat[0][3] = G * ca;
    lat[3] = [0.0, 1.0, sa / ca, 0.0];
    (lon, lat)
}

/// 4×4 özdeğerler: Faddeev–LeVerrier + Durand–Kerner
pub fn eigenvalues(a: &M4) -> [(f64, f64); 4] {
    let mul = |x: &M4, y: &M4| {
        let mut r = [[0.0; 4]; 4];
        for i in 0..4 {
            for j in 0..4 {
                r[i][j] = (0..4).map(|k| x[i][k] * y[k][j]).sum();
            }
        }
        r
    };
    // λ⁴ + c0 λ³ + c1 λ² + c2 λ + c3
    let mut c = [0.0; 4];
    let mut m = [[0.0; 4]; 4];
    let mut prev = 1.0;
    for (k, ck) in c.iter_mut().enumerate() {
        for i in 0..4 {
            m[i][i] += prev;
        }
        let am = mul(a, &m);
        *ck = -(0..4).map(|i| am[i][i]).sum::<f64>() / (k + 1) as f64;
        prev = *ck;
        m = am;
    }
    let cm = |x: (f64, f64), y: (f64, f64)| (x.0 * y.0 - x.1 * y.1, x.0 * y.1 + x.1 * y.0);
    let rad = 1e-9 + c.iter().enumerate().map(|(k, v)| v.abs().powf(1.0 / (k + 1) as f64)).fold(0.0, f64::max);
    let mut z: Vec<(f64, f64)> = (0..4).map(|k| (rad * (0.4 + PI * k as f64 / 2.0).cos(), rad * (0.4 + PI * k as f64 / 2.0).sin())).collect();
    for _ in 0..500 {
        let mut step = 0.0f64;
        for i in 0..4 {
            let mut p = (1.0, 0.0);
            for &ck in &c {
                p = cm(p, z[i]);
                p.0 += ck;
            }
            let mut q = (1.0, 0.0);
            for j in 0..4 {
                if j != i {
                    q = cm(q, (z[i].0 - z[j].0, z[i].1 - z[j].1));
                }
            }
            let n = (q.0 * q.0 + q.1 * q.1).max(1e-300);
            let d = ((p.0 * q.0 + p.1 * q.1) / n, (p.1 * q.0 - p.0 * q.1) / n);
            z[i] = (z[i].0 - d.0, z[i].1 - d.1);
            step = step.max(d.0.hypot(d.1));
        }
        if step < 1e-14 * rad {
            break;
        }
    }
    [z[0], z[1], z[2], z[3]].map(|(r, i)| (r, if i.abs() < 1e-7 * rad { 0.0 } else { i }))
}

/// Özdeğerleri modlara ayırır (karmaşık çiftten yalnız Im > 0 olanı).
pub fn modes(a: &M4, longitudinal: bool) -> Vec<Mode> {
    let mut e: Vec<(f64, f64)> = eigenvalues(a).into_iter().filter(|z| z.1 >= 0.0).collect();
    e.sort_by(|x, y| y.0.hypot(y.1).total_cmp(&x.0.hypot(x.1)));
    let osc = e.iter().filter(|z| z.1 > 0.0).count();
    let (mut n_osc, mut n_real) = (0, 0);
    e.iter()
        .map(|&(re, im)| {
            let k = if im > 0.0 { &mut n_osc } else { &mut n_real };
            let i = *k;
            *k += 1;
            let name = match (longitudinal, im > 0.0, osc, i) {
                (true, true, 2, 0) => "short_period",
                (true, true, 2, _) => "phugoid",
                // Tek çift: gerçek kökler çiftten hızlıysa çift fugoiddir
                (true, true, _, _) => if n_real > 0 { "phugoid" } else { "short_period" },
                (false, true, _, 0) => "dutch_roll",
                (false, true, _, _) => "roll_spiral",
                (false, false, 1, 0) => "roll",
                (false, false, 1, _) => "spiral",
                _ => "aperiodic",
            };
            Mode { name, re, im }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::plane::{Control, Kind, Surface};
    use super::super::{Section, Wing};
    use super::*;

    /// Etkin & Reid, Boeing 747, 40 000 ft, M 0.8 durum matrisleri
    #[test]
    fn etkin_747_modes() {
        let lon = [[-0.006868, 0.01395, 0.0, -32.2], [-0.09055, -0.3151, 773.98, 0.0], [0.0001187, -0.001026, -0.4285, 0.0], [0.0, 0.0, 1.0, 0.0]];
        let m = modes(&lon, true);
        assert_eq!((m[0].name, m[1].name), ("short_period", "phugoid"));
        assert!((m[0].re + 0.3719).abs() < 1e-3 && (m[0].im - 0.8875).abs() < 1e-3, "{m:?}");
        assert!((m[1].re + 0.003289).abs() < 3e-5 && (m[1].im - 0.06723).abs() < 1e-4, "{m:?}");
        let lat = [[-0.0558, 0.0, -774.0, 32.2], [-0.003865, -0.4342, 0.4136, 0.0], [0.001086, -0.006112, -0.1458, 0.0], [0.0, 1.0, 0.0, 0.0]];
        let m = modes(&lat, false);
        let get = |n| *m.iter().find(|x: &&Mode| x.name == n).unwrap();
        assert!((get("dutch_roll").re + 0.0330).abs() < 1e-3 && (get("dutch_roll").im - 0.9465).abs() < 2e-3, "{m:?}");
        assert!((get("roll").re + 0.5625).abs() < 2e-3 && (get("spiral").re + 0.0073).abs() < 2e-4, "{m:?}");
    }

    fn rect(semi: f64, c: f64) -> Wing {
        let s = |y| Section { y, chord: c, offset: 0.0, dihedral_deg: 0.0, twist_deg: 0.0, airfoil: None };
        Wing::new("r", vec![s(0.0), s(semi)]).unwrap()
    }

    /// İnce profil kuramı (Glauert): τ = (θ + sin θ)/π, cos θ = 2·x_h − 1
    #[test]
    fn flap_effectiveness_matches_thin_airfoil_theory() {
        for (hinge, nc) in [(0.6, 16), (0.65, 10), (0.7, 10), (0.75, 10), (0.75, 40), (0.8, 10), (0.85, 10)] {
            let mut p = Plane::new(vec![Surface { name: "w".into(), kind: Kind::Symmetric, wing: rect(500.0, 1.0), pos: [0.0; 3], incidence_deg: 0.0 }], nc, 8).unwrap();
            p.add_control(Control { surface: 0, hinge, eta0: 0.0, eta1: 1.0, antisymmetric: false });
            let d = p.solve_state(&State { deflections: vec![1.0], ..Default::default() }).cl;
            let a = p.solve(1.0, 0.0).cl;
            let th = (2.0 * hinge - 1.0f64).acos();
            let tau = (th + th.sin()) / PI;
            assert!((d / a / tau - 1.0).abs() < 0.01, "{hinge} {nc}: {} {tau}", d / a);
        }
    }

    #[test]
    fn control_signs_and_trim() {
        let s = |n: &str, k, w, pos| Surface { name: n.into(), kind: k, wing: w, pos, incidence_deg: 0.0 };
        let mut p = Plane::new(vec![s("w", Kind::Symmetric, rect(1.0, 0.25), [0.0; 3]), s("h", Kind::Symmetric, rect(0.3, 0.15), [0.9, 0.0, 0.1]), s("v", Kind::Fin, rect(0.2, 0.15), [0.9, 0.0, 0.1])], 8, 14).unwrap();
        p.add_control(Control { surface: 1, hinge: 0.7, eta0: 0.0, eta1: 1.0, antisymmetric: false });
        p.add_control(Control { surface: 0, hinge: 0.75, eta0: 0.5, eta1: 0.95, antisymmetric: true });
        p.add_control(Control { surface: 2, hinge: 0.6, eta0: 0.0, eta1: 1.0, antisymmetric: false });
        let r = |d: [f64; 3]| p.solve_state(&State { deflections: d.to_vec(), ..Default::default() });
        assert!(r([5.0, 0.0, 0.0]).cm < 0.0 && r([5.0, 0.0, 0.0]).cl > 0.0);
        assert!(r([0.0, 5.0, 0.0]).c_roll > 0.0);
        let y = r([0.0, 0.0, 5.0]);
        assert!(y.cy > 0.0 && y.cn < 0.0, "{} {}", y.cy, y.cn);
        let (al, de) = p.trim(0.5, 0).unwrap();
        let q = p.solve_state(&State { alpha_deg: al, deflections: vec![de, 0.0, 0.0], ..Default::default() });
        assert!((q.cl - 0.5).abs() < 1e-8 && q.cm.abs() < 1e-8);
    }

    /// AeroSandbox 4.2.10 VLM, moment ve dönme merkezi x = 0 (AeroSandbox
    /// dönmeyi her zaman başlangıç noktası etrafında alır)
    #[test]
    fn rate_derivatives_match_aerosandbox() {
        let s = |k, w, pos, inc| Surface { name: "s".into(), kind: k, wing: w, pos, incidence_deg: inc };
        let mut p = Plane::new(vec![s(Kind::Symmetric, rect(1.0, 0.25), [0.0; 3], 0.0), s(Kind::Symmetric, rect(0.3, 0.15), [0.9, 0.0, 0.1], -2.0), s(Kind::Fin, rect(0.2, 0.15), [0.9, 0.0, 0.1], 0.0)], 12, 30).unwrap();
        p.x_ref = 0.0;
        let d = derivatives(&p, &State { alpha_deg: 4.0, ..Default::default() }, |r| r.cdi);
        let want = [(d.cl_q, 12.4572), (d.cm_q, -21.8372), (d.lat[1][1], -0.531), (d.lat[2][1], -0.062), (d.lat[0][2], 0.1741), (d.lat[1][2], 0.0559), (d.lat[2][2], -0.0817)];
        for (a, b) in want {
            assert!((a / b - 1.0f64).abs() < 0.03, "{a} {b}");
        }
    }

    /// Lanchester: sürüklemesiz fugoid ω = √2·g/V; yunuslama sönümü
    /// Cmα → Cmα + CLα·Cmq·ρSc/4m (manevra payı) ile düzeltir.
    #[test]
    fn phugoid_tends_to_lanchester() {
        for cm_q in [-0.01, -20.0] {
            let d = Derivatives { cl: 0.5, cd: 1e-5, cl_a: 5.0, cm_a: -5.0, cm_q, ..Default::default() };
            let (m, s, rho, c) = (1.5, 0.5, 1.225, 0.25);
            let v = (2.0 * m * G / (rho * s * 0.5f64)).sqrt();
            let i = Inertia { mass: m, ixx: 0.1, iyy: 0.05, izz: 0.14, ixz: 0.0 };
            let (lon, _) = matrices(&d, &i, 0.0, v, rho, s, 2.0, c);
            let md = modes(&lon, true);
            let ph = md.iter().find(|x| x.name == "phugoid").unwrap();
            let man = d.cm_a / (d.cm_a + d.cl_a * cm_q * rho * s * c / (4.0 * m));
            assert!((ph.re.hypot(ph.im) / (2f64.sqrt() * G / v * man.sqrt()) - 1.0).abs() < 0.02, "{md:?}");
        }
    }
}
