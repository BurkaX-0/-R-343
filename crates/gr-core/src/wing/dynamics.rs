//! Dinamik kararlılık: düz uçuş dengesi etrafında doğrusallaştırılmış
//! 6 serbestlik dereceli hareket (Etkin & Reid, *Dynamics of Flight*, §4–6).
//! Gövde eksenleri: x ileri, y sağ, z aşağı; θ₀ = α₀. İtki sabit kuvvet
//! sayılır ve dengede kalan kuvveti karşılar. α̇ (iz gecikmesi) türevleri yok.

use super::plane::{Plane, State};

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

/// 4×4 özdeğerler: dengeleme, Hessenberg indirgeme, Wilkinson kaydırmalı
/// karmaşık QR (Golub & Van Loan §7.5). Karakteristik polinom kullanılmaz:
/// katsayıları hızlı ve yavaş modlar bir aradayken (10⁶ : 10⁻³) yuvarlamada kayboluyordu.
pub fn eigenvalues(a: &M4) -> [(f64, f64); 4] {
    type C = (f64, f64);
    let mul = |x: C, y: C| (x.0 * y.0 - x.1 * y.1, x.0 * y.1 + x.1 * y.0);
    let sub = |x: C, y: C| (x.0 - y.0, x.1 - y.1);
    let abs = |x: C| x.0.hypot(x.1);
    let mut r = *a;
    if !r.iter().flatten().all(|v| v.is_finite()) {
        return [(f64::NAN, 0.0); 4];
    }
    // Dengeleme: satır ve sütun normlarını 2'nin kuvvetleriyle eşitle
    for _ in 0..50 {
        let mut done = true;
        for i in 0..4 {
            let c: f64 = (0..4).filter(|&j| j != i).map(|j| r[j][i].abs()).sum();
            let w: f64 = (0..4).filter(|&j| j != i).map(|j| r[i][j].abs()).sum();
            if c > 0.0 && w > 0.0 {
                let f = 2f64.powi((0.5 * (w / c).log2()).round().clamp(-60.0, 60.0) as i32);
                if f != 1.0 {
                    done = false;
                    for j in 0..4 {
                        r[j][i] *= f;
                        r[i][j] /= f;
                    }
                }
            }
        }
        if done {
            break;
        }
    }
    // Hessenberg: satır takaslı eleme
    for k in 0..2 {
        let p = if r[k + 1][k].abs() >= (k + 2..4).map(|i| r[i][k].abs()).fold(0.0, f64::max) { k + 1 } else if k == 1 || r[2][k].abs() >= r[3][k].abs() { if k == 1 { 3 } else { 2 } } else { 3 };
        r.swap(p, k + 1);
        for row in r.iter_mut() {
            row.swap(p, k + 1);
        }
        if r[k + 1][k] == 0.0 {
            continue;
        }
        for i in k + 2..4 {
            let f = r[i][k] / r[k + 1][k];
            for j in 0..4 {
                r[i][j] -= f * r[k + 1][j];
            }
            for row in r.iter_mut() {
                row[k + 1] += f * row[i];
            }
            r[i][k] = 0.0;
        }
    }
    let mut h = r.map(|row| row.map(|v| (v, 0.0)));
    let norm = r.iter().flatten().map(|v| v.abs()).fold(0.0, f64::max);
    let mut n = 3;
    let mut it = 0;
    while n > 0 {
        let small = |h: &[[C; 4]; 4], i: usize| {
            let d = abs(h[i][i]) + abs(h[i - 1][i - 1]);
            abs(h[i][i - 1]) <= f64::EPSILON * if d > 0.0 { d } else { norm }
        };
        if small(&h, n) || it > 300 {
            n -= 1;
            it = 0;
            continue;
        }
        it += 1;
        let l = (1..n).rev().find(|&i| small(&h, i)).unwrap_or(0);
        // Sağ alt 2×2'nin h[n][n]'ye yakın özdeğeri
        let (p, q) = (h[n - 1][n - 1], h[n][n]);
        let bc = mul(h[n - 1][n], h[n][n - 1]);
        let d = (0.5 * (p.0 - q.0), 0.5 * (p.1 - q.1));
        let z = { let m = mul(d, d); (m.0 + bc.0, m.1 + bc.1) };
        let m = abs(z);
        let sq = { let re = (0.5 * (m + z.0)).max(0.0).sqrt(); let im = (0.5 * (m - z.0)).max(0.0).sqrt(); (re, if z.1 < 0.0 { -im } else { im }) };
        let mid = (0.5 * (p.0 + q.0), 0.5 * (p.1 + q.1));
        let (e1, e2) = ((mid.0 + sq.0, mid.1 + sq.1), (mid.0 - sq.0, mid.1 - sq.1));
        let mut mu = if abs(sub(e1, q)) < abs(sub(e2, q)) { e1 } else { e2 };
        if it % 11 == 10 {
            mu = (q.0 + abs(h[n][n - 1]), q.1); // tıkanmaya karşı olağandışı kaydırma
        }
        for i in l..=n {
            h[i][i] = sub(h[i][i], mu);
        }
        let mut rot = [(0.0, (0.0, 0.0)); 4];
        for k in l..n {
            // Givens: [c, s; −s̄, c]
            let (x, y) = (h[k][k], h[k + 1][k]);
            let (ax, len) = (abs(x), abs(x).hypot(abs(y)));
            let (c, s) = if len == 0.0 { (1.0, (0.0, 0.0)) } else if ax == 0.0 { (0.0, (y.0 / len, -y.1 / len)) } else {
                let u = (x.0 / ax, x.1 / ax);
                let t = mul(u, (y.0, -y.1));
                (ax / len, (t.0 / len, t.1 / len))
            };
            rot[k] = (c, s);
            for j in k..=n {
                let (u, v) = (h[k][j], h[k + 1][j]);
                let (sv, su) = (mul(s, v), mul((s.0, -s.1), u));
                h[k][j] = (c * u.0 + sv.0, c * u.1 + sv.1);
                h[k + 1][j] = (c * v.0 - su.0, c * v.1 - su.1);
            }
        }
        for k in l..n {
            let (c, s) = rot[k];
            for row in h.iter_mut().take(n.min(k + 2) + 1).skip(l) {
                let (u, v) = (row[k], row[k + 1]);
                let (sv, su) = (mul((s.0, -s.1), v), mul(s, u));
                row[k] = (c * u.0 + sv.0, c * u.1 + sv.1);
                row[k + 1] = (c * v.0 - su.0, c * v.1 - su.1);
            }
        }
        for i in l..=n {
            h[i][i] = (h[i][i].0 + mu.0, h[i][i].1 + mu.1);
        }
    }
    // Katlı gerçek kök yuvarlamayla çok küçük sanal kısım kazanır (ζ > 1 − 5·10⁻⁹)
    [0, 1, 2, 3].map(|i| h[i][i]).map(|z| (z.0, if z.1.abs() <= 1e-4 * abs(z) || z.1.abs() <= 1e-13 * norm { 0.0 } else { z.1 }))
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
    use std::f64::consts::PI;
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

    /// Katlı kökler ve çok ayrık hızlar: hayalî salınım ya da kararsızlık çıkmaz
    #[test]
    fn eigenvalues_of_degenerate_matrices() {
        let check = |m: M4, want: &[(f64, f64)]| {
            // Benzerlik dönüşümü (tam matris): S = I + alt/üst üçgen
            for full in [false, true] {
                let mut a = m;
                if full {
                    for (i, j, f) in [(0, 1, 0.5), (2, 0, -1.0), (3, 2, 0.25), (1, 3, 2.0)] {
                        for k in 0..4 { a[i][k] += f * a[j][k]; }
                        for row in a.iter_mut() { row[j] -= f * row[i]; }
                    }
                }
                let mut e = eigenvalues(&a).to_vec();
                for w in want {
                    let i = (0..e.len()).min_by(|&i, &j| (e[i].0 - w.0).hypot(e[i].1 - w.1).total_cmp(&(e[j].0 - w.0).hypot(e[j].1 - w.1))).unwrap();
                    let z = e.remove(i);
                    let tol = 2e-4 * w.0.hypot(w.1) + 1e-12;
                    assert!((z.0 - w.0).hypot(z.1 - w.1) < tol && (w.1 != 0.0 || z.1 == 0.0), "{full} {z:?} / {w:?}");
                }
            }
        };
        let d = |v: [f64; 4]| { let mut m = [[0.0; 4]; 4]; for i in 0..4 { m[i][i] = v[i]; } m };
        check([[0.0; 4]; 4], &[(0.0, 0.0); 4]);
        check(d([-1.0; 4]), &[(-1.0, 0.0); 4]);
        check(d([-1.0, -1.0, -1.0, -0.01]), &[(-1.0, 0.0), (-1.0, 0.0), (-1.0, 0.0), (-0.01, 0.0)]);
        let mut m = d([-0.1; 4]);
        (m[0][1], m[1][0], m[2][3], m[3][2]) = (1.0, -1.0, 1.0, -1.0);
        check(m, &[(-0.1, 1.0), (-0.1, 1.0), (-0.1, -1.0), (-0.1, -1.0)]);
        // Eski çözüm burada +0.69 ± 1.69i (kararsız salınım) veriyordu
        let mut m = d([-1e6, -1.0, -1e-3, -1e-3]);
        (m[2][3], m[3][2]) = (1.0, -1e-2);
        let e = modes(&m, false);
        assert!(e.iter().all(|z| z.re < 0.0) && e.iter().any(|z| (z.im - 0.1).abs() < 1e-9 && (z.re + 1e-3).abs() < 1e-9), "{e:?}");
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
