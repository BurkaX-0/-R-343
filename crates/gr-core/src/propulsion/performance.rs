//! Sabit kanat performansı: sürükleme poları + itki sistemi.
//! Düz uçuş, tırmanma, süre/menzil, kalkış, uçuş zarfı
//! (Anderson, *Aircraft Performance and Design*, §5–6).

use super::electric::Battery;
use super::prop::Air;
use super::{Drive, Operating};
use std::f64::consts::PI;

pub const G: f64 = 9.80665;

/// Uçağın sürükleme poları: ölçülmüş/hesaplanmış noktalar ya da CD0 + K·CL²
#[derive(Debug, Clone)]
pub enum DragPolar {
    Parabolic { cd0: f64, k: f64 },
    /// (CL, CD), CL kesin artan
    Table(Vec<(f64, f64)>),
}

impl DragPolar {
    /// Tablo dışına taşınca en küçük kareler paraboluyla uzatır
    pub fn cd(&self, cl: f64) -> f64 {
        match self {
            DragPolar::Parabolic { cd0, k } => cd0 + k * cl * cl,
            DragPolar::Table(t) => {
                let n = t.len();
                if cl < t[0].0 || cl > t[n - 1].0 {
                    // Uçtan başlayan parabol: CD_uç + K(CL² − CL_uç²)
                    let (l, d) = if cl < t[0].0 { t[0] } else { t[n - 1] };
                    return (d + self.k_fit() * (cl * cl - l * l)).max(d * 0.5);
                }
                let i = t.partition_point(|q| q.0 <= cl).clamp(1, n - 1);
                t[i - 1].1 + (cl - t[i - 1].0) / (t[i].0 - t[i - 1].0) * (t[i].1 - t[i - 1].1)
            }
        }
    }
    pub fn k_fit(&self) -> f64 {
        match self {
            DragPolar::Parabolic { k, .. } => *k,
            DragPolar::Table(t) => {
                let n = t.len() as f64;
                let (mx, my) = (t.iter().map(|q| q.0 * q.0).sum::<f64>() / n, t.iter().map(|q| q.1).sum::<f64>() / n);
                let (a, b) = t.iter().fold((0.0, 0.0), |s, q| (s.0 + (q.0 * q.0 - mx) * (q.1 - my), s.1 + (q.0 * q.0 - mx).powi(2)));
                if b > 1e-12 { (a / b).max(0.0) } else { 0.05 }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct Aircraft {
    pub mass: f64,
    pub area: f64,
    pub polar: DragPolar,
    pub cl_max: f64,
    /// Polar dışı sürükleme alanı (gövde, iniş takımı…) [m²]; hızdan bağımsız alınır
    pub cda_extra: f64,
}

impl Aircraft {
    pub fn v_stall(&self, rho: f64) -> f64 {
        (2.0 * self.mass * G / (rho * self.area * self.cl_max)).sqrt()
    }
    /// Düz uçuşta (CL, sürükleme [N])
    pub fn level(&self, v: f64, rho: f64) -> (f64, f64) {
        let q = 0.5 * rho * v * v;
        let cl = self.mass * G / (q * self.area);
        (cl, q * (self.area * self.polar.cd(cl) + self.cda_extra))
    }
}

#[derive(Debug, Clone)]
pub struct Power {
    pub drive: Drive,
    pub battery: Battery,
    pub avionics_w: f64,
    pub reserve: f64,
    pub ambient_c: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct SpeedPoint {
    pub v: f64,
    pub cl: f64,
    pub drag: f64,
    /// Tam gaz toplam itki [N]
    pub t_max: f64,
    /// Tırmanma hızı [m/s] (tam gaz)
    pub climb: f64,
    /// Düz uçuş için kısmi gaz işlem noktası; itki yetmezse None
    pub cruise: Option<(Operating, f64)>,
    pub power: f64,
    pub time_s: f64,
    pub range_m: f64,
}

#[derive(Debug, Clone, Default)]
pub struct Summary {
    pub v_stall: f64,
    pub v_max: Option<f64>,
    pub v_min: Option<f64>,
    pub best_climb: Option<(f64, f64)>,
    pub best_time: Option<(f64, f64)>,
    pub best_range: Option<(f64, f64)>,
    pub ld_max: (f64, f64),
}

impl Power {
    pub fn full(&self, v: f64, air: &Air, soc: f64) -> Option<(Operating, f64)> {
        self.drive.with_heat(v, self.ambient_c, air, |t| self.drive.at_throttle(v, 1.0, air, &self.battery, soc, t, self.avionics_w))
    }
    pub fn thrust(&self, v: f64, air: &Air, soc: f64) -> f64 {
        self.full(v, air, soc).map_or(0.0, |o| o.0.prop.thrust * self.drive.count as f64)
    }
}

pub fn point(ac: &Aircraft, pw: &Power, v: f64, air: &Air) -> SpeedPoint {
    let soc = 0.5 * (1.0 + pw.reserve);
    let (cl, drag) = ac.level(v, air.rho);
    let t_max = pw.thrust(v, air, soc);
    let n = pw.drive.count as f64;
    let cruise = pw.drive.at_thrust(v, drag / n, pw.ambient_c, air, &pw.battery, soc, pw.avionics_w);
    let power = cruise.map_or(f64::NAN, |c| c.0.p_batt * n + pw.avionics_w);
    let time = if cruise.is_some() { pw.battery.endurance(power, 1.0, pw.reserve).0 } else { f64::NAN };
    SpeedPoint { v, cl, drag, t_max, climb: climb_rate(ac, t_max, v, air.rho), cruise, power, time_s: time, range_m: time * v }
}

/// Dik tırmanışı da kapsar: L = W·cosγ, T = D(L) + W·sinγ
pub fn climb_rate(ac: &Aircraft, thrust: f64, v: f64, rho: f64) -> f64 {
    let w = ac.mass * G;
    let q = 0.5 * rho * v * v;
    let mut s = 0.0f64;
    for _ in 0..60 {
        let cl = w * (1.0 - s * s).max(0.0).sqrt() / (q * ac.area);
        let d = q * (ac.area * ac.polar.cd(cl) + ac.cda_extra);
        let n = ((thrust - d) / w).clamp(-1.0, 1.0);
        if (n - s).abs() < 1e-10 {
            break;
        }
        s = 0.5 * (s + n);
    }
    v * s
}

pub fn sweep(ac: &Aircraft, pw: &Power, air: &Air, n: usize) -> (Vec<SpeedPoint>, Summary) {
    let vs = ac.v_stall(air.rho);
    let soc = 0.5 * (1.0 + pw.reserve);
    let ex = |v: f64| pw.thrust(v, air, soc) - ac.level(v, air.rho).1;
    // Üst sınır: itkinin sürüklemenin altına indiği hızı kaba ara. Güç eğrisinin
    // arka yüzünde (V_stall yakını) itki yetmese de daha hızlıda yetebilir.
    let (mut top, mut v, mut seen) = (vs * 1.7, vs, false);
    while v < vs * 25.0 {
        let up = ex(v) >= 0.0;
        if up {
            top = v * 1.12 * 1.05;
        } else if seen || v > vs * 6.0 {
            break;
        }
        seen |= up;
        v *= 1.12;
    }
    let top = top.max(vs * 1.7);
    let pts: Vec<SpeedPoint> = (0..n).map(|k| point(ac, pw, vs + (top - vs) * k as f64 / (n - 1) as f64, air)).collect();
    let cross = |a: f64, b: f64| super::root(&ex, a, b, 1e-4 * vs);
    let fly: Vec<bool> = pts.iter().map(|p| p.t_max >= p.drag).collect();
    let last = fly.iter().rposition(|f| *f);
    let first = fly.iter().position(|f| *f);
    let v_max = last.map(|i| if i + 1 < n { cross(pts[i].v, pts[i + 1].v) } else { pts[i].v });
    let v_min = first.map(|i| if i > 0 { cross(pts[i - 1].v, pts[i].v) } else { pts[i].v });
    // Tepe: en iyi noktanın komşularıyla parabol
    let peak = |f: &dyn Fn(&SpeedPoint) -> f64| -> Option<(f64, f64)> {
        let i = (0..n).filter(|&i| f(&pts[i]).is_finite()).max_by(|&a, &b| f(&pts[a]).total_cmp(&f(&pts[b])))?;
        if i == 0 || i + 1 == n {
            return Some((pts[i].v, f(&pts[i])));
        }
        let (a, b, c) = (f(&pts[i - 1]), f(&pts[i]), f(&pts[i + 1]));
        let den = a - 2.0 * b + c;
        if !(a.is_finite() && c.is_finite()) || den.abs() < 1e-15 {
            return Some((pts[i].v, b));
        }
        let x = 0.5 * (a - c) / den;
        Some((pts[i].v + x * (pts[1].v - pts[0].v), b - 0.25 * (a - c) * x))
    };
    let s = Summary {
        v_stall: vs,
        v_max,
        v_min,
        best_climb: peak(&|p| p.climb).filter(|q| q.1 > 0.0),
        best_time: peak(&|p| p.time_s),
        best_range: peak(&|p| p.range_m),
        ld_max: peak(&|p| ac.mass * G / p.drag).map(|q| (q.0, q.1)).unwrap_or((vs, 0.0)),
    };
    (pts, s)
}

#[derive(Debug, Clone, Copy)]
pub struct Takeoff {
    pub distance: f64,
    pub time: f64,
    pub v_lof: f64,
}

/// Yerde hızlanma, 1.2·V_stall'a dek (RK4). `head`: karşı rüzgâr [m/s].
pub fn takeoff(ac: &Aircraft, thrust: impl Fn(f64) -> f64, rho: f64, mu: f64, cl_ground: f64, head: f64) -> Option<Takeoff> {
    let v_lof = 1.2 * ac.v_stall(rho);
    let w = ac.mass * G;
    let acc = |vg: f64| {
        let v = vg + head;
        let q = 0.5 * rho * v * v;
        let d = q * (ac.area * ac.polar.cd(cl_ground) + ac.cda_extra);
        (thrust(v) - d - mu * (w - q * ac.area * cl_ground).max(0.0)) / ac.mass
    };
    let v1 = (v_lof - head).max(0.0);
    // Hız üzerinden kesin integral: t = ∫dv/a, s = ∫v dv/a (Simpson)
    let n = 200;
    let h = v1 / n as f64;
    let (mut t, mut s) = (0.0, 0.0);
    for i in 0..n {
        let (a, m, b) = (i as f64 * h, (i as f64 + 0.5) * h, (i + 1) as f64 * h);
        let (fa, fm, fb) = (acc(a), acc(m), acc(b));
        if fa <= 1e-3 || fm <= 1e-3 || fb <= 1e-3 {
            return None;
        }
        t += h / 6.0 * (1.0 / fa + 4.0 / fm + 1.0 / fb);
        s += h / 6.0 * (a / fa + 4.0 * m / fm + b / fb);
    }
    Some(Takeoff { distance: s, time: t, v_lof })
}

/// Azami irtifa [m]: tırmanma hızının `rc` altına indiği yükseklik
pub fn ceiling(ac: &Aircraft, pw: &Power, atm: impl Fn(f64) -> Option<Air>, rc: f64) -> Option<f64> {
    let best = |h: f64| -> Option<f64> {
        let air = atm(h)?;
        let vs = ac.v_stall(air.rho);
        Some((0..12).map(|k| {
            let v = vs * 1.05 * 1.15f64.powi(k);
            climb_rate(ac, pw.thrust(v, &air, 0.6), v, air.rho)
        }).fold(f64::NEG_INFINITY, f64::max))
    };
    if best(0.0)? < rc {
        return None;
    }
    let b = 11000.0;
    if best(b)? > rc {
        return Some(b);
    }
    Some(super::root(|h| best(h).map_or(-1.0, |c| c - rc), 0.0, b, 3.0))
}

/// Koordineli dönüş: (yarıçap [m], dönüş hızı [°/s], gereken yük katsayısı) — verilen yatış
pub fn turn(v: f64, bank_deg: f64) -> (f64, f64, f64) {
    let f = bank_deg.to_radians();
    (v * v / (G * f.tan()), (G * f.tan() / v).to_degrees(), 1.0 / f.cos())
}

/// Sert rüzgâr yük artışı (Pratt, insanlı uçak kuralı): Δn
pub fn gust_dn(ac: &Aircraft, cla: f64, mac: f64, rho: f64, v: f64, u: f64) -> f64 {
    let ws = ac.mass * G / ac.area;
    let mu = 2.0 * ws / (rho * mac * cla * G);
    let kg = 0.88 * mu / (5.3 + mu);
    kg * rho * u * v * cla / (2.0 * ws)
}

pub fn parabolic_k(aspect: f64, e: f64) -> f64 {
    1.0 / (PI * aspect * e)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Anderson CP-1 örneği, SI'ye çevrilmiş: 200 ft/s'de CL 0.357, CD 0.0319,
    /// T_R 263 lb; (L/D)max 13.6; en iyi tırmanma ≈ 1500 ft/dk; Vmax ≈ 262 ft/s
    #[test]
    fn anderson_cp1() {
        let (ft, lb) = (0.3048, 0.45359237);
        let ac = Aircraft { mass: 2950.0 * lb, area: 174.0 * ft * ft, polar: DragPolar::Parabolic { cd0: 0.025, k: parabolic_k(35.8f64.powi(2) / 174.0, 0.8) }, cl_max: 1.5, cda_extra: 0.0 };
        let rho = 1.225;
        let (cl, d) = ac.level(200.0 * ft, rho);
        assert!((cl - 0.357).abs() < 0.002 && (d / (263.0 * lb * G) - 1.0).abs() < 0.01, "{cl} {d}");
        let ld = (1..400).map(|k| { let v = 20.0 + 0.2 * k as f64; ac.mass * G / ac.level(v, rho).1 }).fold(0.0, f64::max);
        assert!((ld / 13.61 - 1.0).abs() < 0.005);
        let pa = 230.0 * 745.7 * 0.8;
        let rc = (1..400).map(|k| { let v = 20.0 + 0.2 * k as f64; climb_rate(&ac, pa / v, v, rho) }).fold(0.0, f64::max);
        assert!((rc / (1500.0 * ft / 60.0) - 1.0).abs() < 0.02, "{}", rc / ft * 60.0);
    }

    #[test]
    fn takeoff_regression() {
        let ac = Aircraft { mass: 2.0, area: 0.4, polar: DragPolar::Parabolic { cd0: 0.035, k: 1.0 / (PI * 7.0 * 0.8) }, cl_max: 1.3, cda_extra: 0.0 };
        assert!((ac.v_stall(1.225) - 7.847).abs() < 0.003);
        let t = takeoff(&ac, |v| 9.0 - 0.35 * v, 1.225, 0.04, 0.4, 0.0).unwrap();
        assert!((t.distance - 15.94).abs() < 0.05 && (t.time - 3.06).abs() < 0.01, "{t:?}");
        assert!(takeoff(&ac, |v| 9.0 - 0.35 * v, 1.225, 0.04, 0.4, 3.0).unwrap().distance < 10.0);
        assert!(takeoff(&ac, |_| 0.5, 1.225, 0.04, 0.4, 0.0).is_none());
    }

    #[test]
    fn table_polar_extends_smoothly() {
        let t: Vec<(f64, f64)> = (0..9).map(|k| (0.1 * k as f64, 0.02 + 0.05 * (0.1 * k as f64).powi(2))).collect();
        let p = DragPolar::Table(t);
        for cl in [0.0, 0.33, 0.8, 1.1, 1.4] {
            assert!((p.cd(cl) - 0.02 - 0.05 * cl * cl).abs() < 2e-4, "{cl}");
        }
    }

    /// Sabit ivmede s = (V_lof − V_rüzgâr)²/2a ve t = (V_lof − V_rüzgâr)/a
    #[test]
    fn headwind_uses_ground_speed() {
        let ac = Aircraft { mass: 2.0, area: 0.4, polar: DragPolar::Parabolic { cd0: 0.0, k: 0.0 }, cl_max: 1.3, cda_extra: 0.0 };
        for h in [0.0, 3.0, 6.0] {
            let t = takeoff(&ac, |_| 8.0, 1.225, 0.0, 0.0, h).unwrap();
            let dv = t.v_lof - h;
            assert!((t.distance - dv * dv / 8.0).abs() < 1e-9 && (t.time - dv / 4.0).abs() < 1e-9);
        }
        assert_eq!(takeoff(&ac, |_| 8.0, 1.225, 0.0, 0.0, 30.0).unwrap().distance, 0.0);
    }
}
