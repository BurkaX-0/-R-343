//! NACA 4 ve 5 haneli profil üretici.
//!
//! Kaynak: Abbott & von Doenhoff, *Theory of Wing Sections* (1959), §6.4;
//! Jacobs, Ward & Pinkerton, NACA Report 460 (1933); Jacobs & Pinkerton,
//! NACA Report 537 (1935). Kalınlık kamber çizgisine dik uygulanır.

use super::{Airfoil, GeometryError};

/// Kalınlığın kamber çizgisine nasıl ekleneceği.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThicknessMode {
    /// Kamber çizgisine dik (NACA Report 460, Abbott & von Doenhoff). Resmi tanım.
    Perpendicular,
    /// Düşey: y = yc ± yt. XFOIL 6.99 `NACA4/NACA5` ve ondan türeyen araçlarla
    /// birebir aynı geometri için.
    Vertical,
}

/// Kalınlık dağılımı katsayıları. Son katsayı −0.1015 açık firar kenarı
/// (orijinal tanım, t=0.12 için açıklık 0.00252), −0.1036 kapalı firar kenarı.
fn thickness(x: f64, t: f64, closed_te: bool) -> f64 {
    let a4 = if closed_te { -0.1036 } else { -0.1015 };
    5.0 * t * (0.2969 * x.sqrt() - 0.1260 * x - 0.3516 * x * x + 0.2843 * x.powi(3) + a4 * x.powi(4))
}

/// Kamber çizgisi: (yc, dyc/dx)
type Camber = Box<dyn Fn(f64) -> (f64, f64)>;

fn camber4(m: f64, p: f64) -> Camber {
    Box::new(move |x| {
        if m == 0.0 || p == 0.0 {
            (0.0, 0.0)
        } else if x < p {
            (m / (p * p) * (2.0 * p * x - x * x), 2.0 * m / (p * p) * (p - x))
        } else {
            let q = (1.0 - p) * (1.0 - p);
            (m / q * ((1.0 - 2.0 * p) + 2.0 * p * x - x * x), 2.0 * m / q * (p - x))
        }
    })
}

/// 5 haneli standart (refleksiz) kamber çizgisi, tasarım Cl = 0.3 için
/// tablo değerleri (Abbott & von Doenhoff Tablo, NACA Rep. 537):
/// (maksimum kamber konumu p, r, k1)
const FIVE_DIGIT: [(f64, f64, f64); 5] = [
    (0.05, 0.0580, 361.400),
    (0.10, 0.1260, 51.640),
    (0.15, 0.2025, 15.957),
    (0.20, 0.2900, 6.643),
    (0.25, 0.3910, 3.230),
];

fn camber5(r: f64, k1: f64) -> Camber {
    Box::new(move |x| {
        if x < r {
            (
                k1 / 6.0 * (x.powi(3) - 3.0 * r * x * x + r * r * (3.0 - r) * x),
                k1 / 6.0 * (3.0 * x * x - 6.0 * r * x + r * r * (3.0 - r)),
            )
        } else {
            (k1 * r.powi(3) / 6.0 * (1.0 - x), -k1 * r.powi(3) / 6.0)
        }
    })
}

fn build(name: String, camber: Camber, t: f64, n_side: usize, closed_te: bool, mode: ThicknessMode) -> Result<Airfoil, GeometryError> {
    let n_side = n_side.max(10);
    let xs: Vec<f64> = (0..=n_side)
        .map(|k| 0.5 * (1.0 - (std::f64::consts::PI * k as f64 / n_side as f64).cos()))
        .collect();
    let mut x = Vec::with_capacity(2 * n_side + 1);
    let mut y = Vec::with_capacity(2 * n_side + 1);
    // Üst yüzey: firar kenarından hücum kenarına
    for &xc in xs.iter().rev() {
        let (yc, dy) = camber(xc);
        let th = if mode == ThicknessMode::Perpendicular { dy.atan() } else { 0.0 };
        let yt = thickness(xc, t, closed_te);
        x.push(xc - yt * th.sin());
        y.push(yc + yt * th.cos());
    }
    // Alt yüzey: hücum kenarından sonra firar kenarına (LE tekrar edilmez)
    for &xc in xs.iter().skip(1) {
        let (yc, dy) = camber(xc);
        let th = if mode == ThicknessMode::Perpendicular { dy.atan() } else { 0.0 };
        let yt = thickness(xc, t, closed_te);
        x.push(xc + yt * th.sin());
        y.push(yc - yt * th.cos());
    }
    Airfoil::new(name, x, y)
}

/// "2412", "0012", "23012" gibi tanımlardan profil üretir.
/// `n_side`: her yüzeydeki panel sayısı.
pub fn naca(designation: &str, n_side: usize, closed_te: bool) -> Result<Airfoil, GeometryError> {
    naca_with(designation, n_side, closed_te, ThicknessMode::Perpendicular)
}

pub fn naca_with(designation: &str, n_side: usize, closed_te: bool, mode: ThicknessMode) -> Result<Airfoil, GeometryError> {
    let d = designation.trim();
    if !d.chars().all(|c| c.is_ascii_digit()) {
        return Err(GeometryError::Parse(format!("NACA {d}")));
    }
    let dig = |i: usize| d.as_bytes()[i] as f64 - b'0' as f64;
    let name = format!("NACA {d}");
    match d.len() {
        4 => {
            let m = dig(0) / 100.0;
            let p = dig(1) / 10.0;
            let t = (dig(2) * 10.0 + dig(3)) / 100.0;
            if t <= 0.0 || (m > 0.0 && p == 0.0) {
                return Err(GeometryError::Parse(name));
            }
            build(name, camber4(m, p), t, n_side, closed_te, mode)
        }
        5 => {
            let l = dig(0); // tasarım Cl = 0.15·L
            let pp = dig(1) as usize;
            let reflex = dig(2);
            let t = (dig(3) * 10.0 + dig(4)) / 100.0;
            if reflex != 0.0 {
                return Err(GeometryError::Unsupported(format!("{name}: reflexed 5-digit camber")));
            }
            if !(1..=5).contains(&pp) || t <= 0.0 {
                return Err(GeometryError::Parse(name));
            }
            let (_, r, k1) = FIVE_DIGIT[pp - 1];
            // k1 tasarım Cl ile doğru orantılı (tablo Cl = 0.3 için)
            let k1 = k1 * (0.15 * l) / 0.3;
            build(name, camber5(r, k1), t, n_side, closed_te, mode)
        }
        _ => Err(GeometryError::Parse(name)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn naca0012_props() {
        let a = naca("0012", 200, false).unwrap();
        let p = a.section_props();
        assert!((p.max_thickness - 0.12).abs() < 2e-4, "{}", p.max_thickness);
        assert!((p.max_thickness_x - 0.30).abs() < 0.01);
        assert!(p.max_camber.abs() < 1e-9);
        // Açık firar kenarı: 2·5·0.12·(0.2969−0.126−0.3516+0.2843−0.1015) = 0.00252
        assert!((p.te_gap - 0.00252).abs() < 1e-5, "{}", p.te_gap);
    }

    #[test]
    fn naca0012_closed_te() {
        let a = naca("0012", 100, true).unwrap();
        assert!(a.section_props().te_gap < 1e-6);
    }

    #[test]
    fn naca2412_camber() {
        let a = naca("2412", 200, false).unwrap();
        let p = a.section_props();
        assert!((p.max_camber - 0.02).abs() < 1e-4, "{}", p.max_camber);
        assert!((p.max_camber_x - 0.40).abs() < 0.01, "{}", p.max_camber_x);
    }

    #[test]
    fn naca23012_camber_location() {
        // 230xx: maksimum kamber %15 kirişte (tanım gereği p = 0.15)
        let a = naca("23012", 200, false).unwrap();
        let p = a.section_props();
        assert!((p.max_camber_x - 0.15).abs() < 0.01, "{}", p.max_camber_x);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(naca("12", 50, false).is_err());
        assert!(naca("2x12", 50, false).is_err());
        assert!(naca("23112", 50, false).is_err());
    }
}
