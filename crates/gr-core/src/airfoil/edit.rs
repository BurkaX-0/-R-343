//! Profil düzenleme: kalınlık / kamber ölçekleme ve firar kenarı flapı.
//! Normalize profil varsayılır (hücum kenarı x≈0, firar kenarı x≈1).

use super::{Airfoil, GeometryError};

/// Hücum kenarından firar kenarına sıralı (x artan) üst ve alt yüzey.
fn surfaces(a: &Airfoil) -> (Vec<(f64, f64)>, Vec<(f64, f64)>) {
    let ile = (0..a.len()).min_by(|&i, &j| a.x[i].total_cmp(&a.x[j])).unwrap();
    let upper: Vec<(f64, f64)> = (0..=ile).rev().map(|i| (a.x[i], a.y[i])).collect();
    let lower: Vec<(f64, f64)> = (ile..a.len()).map(|i| (a.x[i], a.y[i])).collect();
    (upper, lower)
}

/// Yüzey üzerinde x'e göre doğrusal ara değer (uçlarda sabit).
fn interp(s: &[(f64, f64)], x: f64) -> f64 {
    if x <= s[0].0 {
        return s[0].1;
    }
    for w in s.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        if x <= x1 && x1 > x0 {
            return y0 + (x - x0) / (x1 - x0) * (y1 - y0);
        }
    }
    s[s.len() - 1].1
}

/// Kalınlığı `ft`, kamberi `fc` katıyla ölçekler (XFOIL GDES TFAC gibi):
/// her noktada aynı x'teki karşı yüzeyle kamber = (yü+ya)/2,
/// yarı kalınlık = (yü−ya)/2 ayrıştırılır.
pub fn scale_thickness_camber(a: &Airfoil, ft: f64, fc: f64) -> Result<Airfoil, GeometryError> {
    let (up, lo) = surfaces(a);
    let ile = up.len() - 1;
    let mut y = a.y.clone();
    for i in 0..a.len() {
        let x = a.x[i];
        let (yu, yl) = if i <= ile { (a.y[i], interp(&lo, x)) } else { (interp(&up, x), a.y[i]) };
        let (c, t) = (0.5 * (yu + yl), 0.5 * (yu - yl));
        y[i] = if i <= ile { fc * c + ft * t } else { fc * c - ft * t };
    }
    Airfoil::new(a.name.clone(), a.x.clone(), y)
}

/// Firar kenarı flapı: `hinge_x` (x/c) noktasından arkası `deg` derece
/// döndürülür (pozitif = aşağı). Mafsal yüksekliği yerel kalınlığın
/// `hinge_y_frac` oranı (0 alt yüzey, 0.5 kamber çizgisi, 1 üst yüzey).
/// Sıkışan taraftaki geriye dönen noktalar atılır (yeniden panelleme
/// köşeyi düzgünleştirir). Veter ve hücum açısı referansı değişmez.
pub fn flap(a: &Airfoil, hinge_x: f64, hinge_y_frac: f64, deg: f64) -> Result<Airfoil, GeometryError> {
    if !(0.05..0.98).contains(&hinge_x) {
        return Err(GeometryError::Parse("hinge x/c must be between 0.05 and 0.98".into()));
    }
    let (up, lo) = surfaces(a);
    let (yu, yl) = (interp(&up, hinge_x), interp(&lo, hinge_x));
    let yh = yl + hinge_y_frac.clamp(0.0, 1.0) * (yu - yl);
    let d = -deg.to_radians();
    let (cs, sn) = (d.cos(), d.sin());
    let rot = |(x, y): (f64, f64)| {
        if x <= hinge_x {
            (x, y)
        } else {
            let (dx, dy) = (x - hinge_x, y - yh);
            (hinge_x + dx * cs - dy * sn, yh + dx * sn + dy * cs)
        }
    };
    // Her yüzeyde LE→TE yönünde x geri giden (katlanan) noktaları at
    let clean = |s: &[(f64, f64)]| -> Vec<(f64, f64)> {
        let mut out: Vec<(f64, f64)> = Vec::with_capacity(s.len());
        for &p in s {
            let q = rot(p);
            if out.last().is_none_or(|l| q.0 > l.0 + 1e-9) {
                out.push(q);
            }
        }
        out
    };
    let (u2, l2) = (clean(&up), clean(&lo));
    let mut x: Vec<f64> = u2.iter().rev().map(|p| p.0).collect();
    let mut y: Vec<f64> = u2.iter().rev().map(|p| p.1).collect();
    for &(px, py) in l2.iter().skip(1) {
        x.push(px);
        y.push(py);
    }
    let name = format!("{} flap {:+.1}°@{:.2}", a.name, deg, hinge_x);
    Airfoil::new(name, x, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::airfoil::naca::{naca_with, ThicknessMode};
    use crate::airfoil::panel::PanelSolver;

    #[test]
    fn thickness_and_camber_scaling() {
        let a = naca_with("0012", 200, false, ThicknessMode::Vertical).unwrap();
        let b = scale_thickness_camber(&a, 1.5, 1.0).unwrap();
        let r = naca_with("0018", 200, false, ThicknessMode::Vertical).unwrap();
        for i in 0..a.len() {
            assert!((b.y[i] - r.y[i]).abs() < 2e-4, "i={i}: {} / {}", b.y[i], r.y[i]);
        }
        let c = naca_with("2412", 200, false, ThicknessMode::Vertical).unwrap();
        let p = scale_thickness_camber(&c, 1.0, 2.0).unwrap().section_props();
        assert!((p.max_camber - 0.04).abs() < 5e-4, "m={}", p.max_camber);
        assert!((p.max_thickness - 0.12).abs() < 1e-3, "t={}", p.max_thickness);
    }

    /// Flap: XFOIL 6.99 GDES FLAP (mafsal x=0.75, y/t=0.5), PANE 160, viskoz
    /// olmayan, α=0: δ=5° → Cl 0.3715, δ=10° → Cl 0.7413.
    #[test]
    fn flap_increases_lift_like_theory() {
        let a = naca_with("0012", 200, false, ThicknessMode::Vertical).unwrap();
        let f = flap(&a, 0.75, 0.5, 5.0).unwrap().repanel(160);
        let cl = PanelSolver::new(&f).unwrap().solve(0.0).cl;
        // İnce profil kuramı: ΔCl = 2[(π−θh)+sin θh]·δ, cos θh = 1−2·0.75 → 0.334
        assert!(cl > 0.28 && cl < 0.40, "Cl={cl}");
        assert!((cl - 0.3715).abs() < 0.003, "XFOIL 0.3715, Cl={cl}");
        let f10 = flap(&a, 0.75, 0.5, 10.0).unwrap().repanel(160);
        let cl10 = PanelSolver::new(&f10).unwrap().solve(0.0).cl;
        assert!((cl10 - 0.7413).abs() < 0.005, "XFOIL 0.7413, Cl={cl10}");
        let up = flap(&a, 0.75, 0.5, -5.0).unwrap().repanel(160);
        let cl2 = PanelSolver::new(&up).unwrap().solve(0.0).cl;
        assert!((cl + cl2).abs() < 0.01, "simetri {cl} {cl2}");
    }
}

/// Kamber çizgisi z/c, verilen x/c noktalarında (normalize profil;
/// aynı x'teki üst ve alt yüzeyin ortalaması).
pub fn camber_line(a: &Airfoil, xs: &[f64]) -> Vec<f64> {
    let n = a.normalized();
    let (up, lo) = surfaces(&n);
    xs.iter().map(|&x| 0.5 * (interp(&up, x) + interp(&lo, x))).collect()
}
