//! Profil çevresinde akış alanı (viskoz olmayan) ve yüzeyde taşınımla ısı geçişi.

use super::panel::PanelSolver;
use super::viscous::{SurfaceData, ViscousResult};
use super::Airfoil;
use std::f64::consts::PI;

pub struct Field {
    x: Vec<f64>,
    y: Vec<f64>,
    gamma: Vec<f64>,
    ca: f64,
    sa: f64,
    /// Küt firar kenarını kapatan panel: (kaynak, girdap) şiddeti
    te: Option<(f64, f64)>,
}

/// Doğrusal girdap paneli (saat yönü pozitif); (x, z) panel eksenlerinde
fn linear_vortex(x: f64, z: f64, l: f64, g0: f64, g1: f64) -> (f64, f64) {
    let (r1, r2) = ((x * x + z * z).max(1e-16), ((x - l).powi(2) + z * z).max(1e-16));
    let b = z.atan2(x - l) - z.atan2(x);
    let q = 0.5 * (r1 / r2).ln();
    let k = (g1 - g0) / l;
    let u = g0 * b + k * (x * b - z * q);
    let w = -(g0 * q + k * (x * q - (l - z * b)));
    (u / (2.0 * PI), w / (2.0 * PI))
}

impl Field {
    pub fn new(foil: &Airfoil, alpha_deg: f64) -> Option<Field> {
        let s = PanelSolver::new(foil).ok()?;
        let g = s.solve(alpha_deg).gamma;
        let n = s.x.len() - 1;
        let (sa, ca) = alpha_deg.to_radians().sin_cos();
        // XFOIL: σ_TE = ½(γ₁ − γ_N)|s×t|, γ_TE = −½(γ₁ − γ_N)(s·t)
        let (gx, gy) = (s.x[0] - s.x[n], s.y[0] - s.y[n]);
        let gap = gx.hypot(gy);
        let te = (gap > 1e-9).then(|| {
            let unit = |a: f64, b: f64| {
                let l = a.hypot(b);
                (a / l, b / l)
            };
            let (t1, t2) = (unit(s.x[0] - s.x[1], s.y[0] - s.y[1]), unit(s.x[n] - s.x[n - 1], s.y[n] - s.y[n - 1]));
            let b = unit(t1.0 + t2.0, t1.1 + t2.1);
            let t = (gx / gap, gy / gap);
            let d = 0.5 * (g[0] - g[n]);
            (d * (b.0 * t.1 - b.1 * t.0), -d * (b.0 * t.0 + b.1 * t.1))
        });
        Some(Field { x: s.x.clone(), y: s.y.clone(), gamma: g, ca, sa, te })
    }

    /// Hız / V∞
    pub fn velocity(&self, px: f64, py: f64) -> (f64, f64) {
        let (mut u, mut v) = (self.ca, self.sa);
        let n = self.x.len() - 1;
        let mut add = |x0: f64, y0: f64, x1: f64, y1: f64, g0: f64, g1: f64, sig: f64| {
            let (dx, dy) = (x1 - x0, y1 - y0);
            let l = dx.hypot(dy);
            if l < 1e-12 {
                return;
            }
            let (tx, ty) = (dx / l, dy / l);
            let (a, b) = (px - x0, py - y0);
            let (x, z) = (a * tx + b * ty, -a * ty + b * tx);
            let (mut p, mut q) = linear_vortex(x, z, l, g0, g1);
            if sig != 0.0 {
                // Kaynak = girdabın 90° döndürülmüşü
                let (ug, wg) = linear_vortex(x, z, l, sig, sig);
                p -= wg;
                q += ug;
            }
            u += p * tx - q * ty;
            v += p * ty + q * tx;
        };
        for j in 0..n {
            add(self.x[j], self.y[j], self.x[j + 1], self.y[j + 1], self.gamma[j], self.gamma[j + 1], 0.0);
        }
        if let Some((s, g)) = self.te {
            add(self.x[n], self.y[n], self.x[0], self.y[0], g, g, s);
        }
        (u, v)
    }

    pub fn inside(&self, px: f64, py: f64) -> bool {
        let n = self.x.len();
        let mut c = false;
        let mut j = n - 1;
        for i in 0..n {
            if (self.y[i] > py) != (self.y[j] > py) && px < (self.x[j] - self.x[i]) * (py - self.y[i]) / (self.y[j] - self.y[i]) + self.x[i] {
                c = !c;
            }
            j = i;
        }
        c
    }

    /// Verilen noktadan akış yönünde çizgi (RK4, adım ~ `h`); x > `x_end`'de biter
    pub fn streamline(&self, x: f64, y: f64, h: f64, x_end: f64) -> Vec<[f64; 2]> {
        let mut p = [x, y];
        let mut out = vec![p];
        let dir = |q: [f64; 2]| {
            let (u, v) = self.velocity(q[0], q[1]);
            let l = u.hypot(v).max(1e-9);
            [u / l, v / l]
        };
        for _ in 0..4000 {
            let st = |k: [f64; 2], c: f64| [p[0] + c * h * k[0], p[1] + c * h * k[1]];
            let k1 = dir(p);
            let k2 = dir(st(k1, 0.5));
            let k3 = dir(st(k2, 0.5));
            let k4 = dir(st(k3, 1.0));
            let n = [0, 1].map(|i| p[i] + h / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]));
            if self.inside(n[0], n[1]) || !n[0].is_finite() {
                break;
            }
            p = n;
            out.push(p);
            if p[0] > x_end || p[0] < x - 1.0 {
                break;
            }
        }
        out
    }
}

/// Kuru hava özellikleri (film ≈ serbest akım sıcaklığı)
#[derive(Debug, Clone, Copy)]
pub struct Gas {
    pub rho: f64,
    pub nu: f64,
    /// Isı iletkenliği [W/(m·K)]
    pub k: f64,
    pub cp: f64,
    pub pr: f64,
}

impl Gas {
    pub fn air(rho: f64, mu: f64, t: f64) -> Gas {
        // Sutherland biçimli iletkenlik (US Standard Atmosphere 1976)
        let k = 2.64638e-3 * t.powf(1.5) / (t + 245.4 * 10f64.powf(-12.0 / t));
        Gas { rho, nu: mu / rho, k, cp: 1004.7, pr: mu * 1004.7 / k }
    }
}

/// Bir yüzey boyunca yerel ısı taşınım katsayısı h [W/(m²·K)].
/// Laminer: Smith–Spalding integrali (buzlanma kodlarındaki biçimi),
/// türbülanslı: Reynolds–Colburn benzeşimi St = (Cf_e/2)·Pr^(−2/3).
/// `x`, `s` veter birimi; `ue` V∞ birimi; `cf` yerel kenar hızına göre (kapanış bağıntılarının Cf'si).
pub fn heat_transfer(s: &[f64], ue: &[f64], cf: &[f64], turbulent: &[bool], v: f64, chord: f64, g: &Gas) -> Vec<f64> {
    let mut i187 = 0.0;
    let mut out = Vec::with_capacity(s.len());
    for i in 0..s.len() {
        let u = (ue[i].abs() * v).max(1e-6);
        let ds = if i == 0 { s[0] } else { s[i] - s[i - 1] } * chord;
        // ∫ue^1.87 ds: durma noktasında ue ∝ s → tam integral s·ue^1.87/2.87
        i187 += if i == 0 {
            ds * u.powf(1.87) / 2.87
        } else {
            let a = (ue[i - 1].abs() * v).powf(1.87);
            0.5 * ds * (a + u.powf(1.87))
        };
        let lam = 0.296 * g.k * u.powf(1.435) / (g.nu * i187.max(1e-12)).sqrt();
        let h = if turbulent[i] {
            let st = 0.5 * cf[i].max(0.0) * g.pr.powf(-2.0 / 3.0);
            st * g.rho * g.cp * u
        } else {
            lam
        };
        out.push(h);
    }
    out
}

/// (x/c, h) üst ve alt yüzey
pub fn surface_heat(foil: &Airfoil, r: &ViscousResult, v: f64, chord: f64, g: &Gas) -> [Vec<[f64; 2]>; 2] {
    let f = foil.normalized();
    let ile = (0..f.len()).min_by(|&a, &b| f.x[a].total_cmp(&f.x[b])).unwrap_or(0);
    let y_at = |x: f64, up: bool| {
        let rng: Vec<usize> = if up { (0..=ile).rev().collect() } else { (ile..f.len()).collect() };
        for w in rng.windows(2) {
            let (a, b) = (w[0], w[1]);
            if f.x[b] >= x && f.x[b] > f.x[a] {
                return f.y[a] + (x - f.x[a]).max(0.0) / (f.x[b] - f.x[a]) * (f.y[b] - f.y[a]);
            }
        }
        rng.last().map_or(0.0, |&i| f.y[i])
    };
    let one = |d: &SurfaceData, xtr: f64, up: bool| {
        let n = d.x.len();
        let mut s = vec![0.0; n];
        for i in 1..n {
            s[i] = s[i - 1] + (d.x[i] - d.x[i - 1]).hypot(y_at(d.x[i], up) - y_at(d.x[i - 1], up));
        }
        // İlk istasyonun durma noktasına uzaklığı: ue ≈ B·s
        let s0 = if n > 1 && (d.ue[1] - d.ue[0]).abs() > 1e-6 { (d.ue[0] * s[1] / (d.ue[1] - d.ue[0])).clamp(1e-6, 0.05) } else { 1e-4 };
        s.iter_mut().for_each(|q| *q += s0);
        let ihead = (0..n).min_by(|&a, &b| d.x[a].total_cmp(&d.x[b])).unwrap_or(0);
        let turb: Vec<bool> = (0..n).map(|i| i > ihead && d.x[i] > xtr).collect();
        let h = heat_transfer(&s, &d.ue, &d.cf, &turb, v, chord, g);
        d.x.iter().zip(h).map(|(x, h)| [*x, h]).collect::<Vec<_>>()
    };
    [one(&r.upper, r.xtr_upper, true), one(&r.lower, r.xtr_lower, false)]
}

#[cfg(test)]
mod tests {
    use super::super::naca::naca;
    use super::*;

    #[test]
    fn field_is_tangent_outside_and_still_inside() {
        for closed in [true, false] {
            let f = naca("2412", 200, closed).unwrap().repanel(160);
            let q = Field::new(&f, 5.0).unwrap();
            // İçeride hız 0 (Dirichlet akım fonksiyonu)
            for (x, y) in [(0.3, 0.02), (0.6, 0.01), (0.1, 0.015)] {
                let (u, v) = q.velocity(x, y);
                assert!(u.hypot(v) < 0.01, "{closed} {x} {u} {v}");
            }
            // Yüzeyin hemen dışında |V| = |γ| ve teğet
            for i in [20, 45, 110, 140] {
                let (tx, ty) = (f.x[i + 1] - f.x[i], f.y[i + 1] - f.y[i]);
                let l = tx.hypot(ty);
                let (nx, ny) = (ty / l, -tx / l);
                let (mx, my) = (0.5 * (f.x[i] + f.x[i + 1]), 0.5 * (f.y[i] + f.y[i + 1]));
                let s = if q.inside(mx + 1e-4 * nx, my + 1e-4 * ny) { -1.0 } else { 1.0 };
                let (u, v) = q.velocity(mx + s * 1e-4 * nx, my + s * 1e-4 * ny);
                let g = 0.5 * (q.gamma[i] + q.gamma[i + 1]).abs();
                assert!((u.hypot(v) / g - 1.0).abs() < 0.02, "{i} {} {g}", u.hypot(v));
                assert!((u * nx + v * ny).abs() < 0.02 * g);
            }
            let (u, v) = q.velocity(-300.0, 0.0);
            assert!((u - q.ca).abs() < 2e-3 && (v - q.sa).abs() < 2e-3);
        }
    }

    #[test]
    fn heat_transfer_matches_flat_plate() {
        let g = Gas::air(1.225, 1.7894e-5, 288.15);
        assert!((g.k - 0.02533).abs() < 2e-4 && (g.pr - 0.71).abs() < 0.01, "{g:?}");
        let n = 400;
        let s: Vec<f64> = (1..=n).map(|i| i as f64 / n as f64).collect();
        let ue = vec![1.0; n];
        let v = 10.0;
        let re = |x: f64| v * x / g.nu;
        // Laminer levha: Nu = 0.332 Re^½ Pr^⅓
        let h = heat_transfer(&s, &ue, &vec![0.0; n], &vec![false; n], v, 1.0, &g);
        let e = 0.332 * re(1.0).sqrt() * g.pr.powf(1.0 / 3.0) * g.k;
        assert!((h[n - 1] / e - 1.0).abs() < 0.02, "{} {e}", h[n - 1]);
        // Türbülanslı: Cf = 0.0592 Re^−0.2 → Nu = 0.0296 Re^0.8 Pr^⅓
        let cf: Vec<f64> = s.iter().map(|x| 0.0592 * re(*x).powf(-0.2)).collect();
        let h = heat_transfer(&s, &ue, &cf, &vec![true; n], v, 1.0, &g);
        let e = 0.0296 * re(1.0).powf(0.8) * g.pr.powf(1.0 / 3.0) * g.k;
        assert!((h[n - 1] / e - 1.0).abs() < 0.01, "{} {e}", h[n - 1]);
        // Durma noktası ue = B·s: Nu = 0.57·Pr^0.4·√(B/ν)
        let ue: Vec<f64> = s.iter().map(|x| 2.0 * x).collect();
        let h = heat_transfer(&s, &ue, &vec![0.0; n], &vec![false; n], v, 1.0, &g);
        let e = 0.57 * g.pr.powf(0.4) * g.k * (2.0 * v / g.nu).sqrt();
        assert!((h[2] / e - 1.0).abs() < 0.03, "{} {e}", h[2]);
    }
}
