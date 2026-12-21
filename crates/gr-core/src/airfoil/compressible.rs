//! Sıkıştırılabilirlik: Kármán–Tsien düzeltmesi (XFOIL ile aynı model).
//! Viskoz olmayan çözüm sıkıştırılamaz kalır; Cp ve yüzey hızı dönüştürülür.

/// β = √(1−M²) ve Kármán–Tsien katsayıları.
#[derive(Debug, Clone, Copy)]
pub struct Kt {
    pub mach: f64,
    pub beta: f64,
    /// Cp dönüşümü: Cp = Cp_i / (β + bfac·Cp_i)
    pub bfac: f64,
    /// Hız dönüşümü: u = q(1−λ)/(1−λ(q/V∞)²), λ = M²/(1+β)²
    pub lambda: f64,
}

impl Kt {
    pub fn new(mach: f64) -> Self {
        let m = mach.clamp(0.0, 0.99);
        let beta = (1.0 - m * m).sqrt();
        Kt { mach: m, beta, bfac: 0.5 * m * m / (1.0 + beta), lambda: m * m / ((1.0 + beta) * (1.0 + beta)) }
    }
    /// Sıkıştırılamaz Cp → sıkıştırılabilir Cp
    pub fn cp(&self, cp_inc: f64) -> f64 {
        cp_inc / (self.beta + self.bfac * cp_inc)
    }
    /// Sıkıştırılamaz yüzey hızı q/V∞ → sıkıştırılabilir hız / V∞
    pub fn speed(&self, q: f64) -> f64 {
        q * (1.0 - self.lambda) / (1.0 - self.lambda * q * q)
    }
    /// Kritik basınç katsayısı (yerel ses hızı): Cp* (M → 0'da −∞)
    pub fn cp_critical(&self) -> f64 {
        let m2 = self.mach * self.mach;
        if m2 <= 0.0 {
            return f64::NEG_INFINITY;
        }
        let g = 1.4;
        2.0 / (g * m2) * (((2.0 + (g - 1.0) * m2) / (g + 1.0)).powf(g / (g - 1.0)) - 1.0)
    }
}

/// Düzeltilmiş Cp ile kuvvetler (kapalı kontur, firar kenarı paneli dahil):
/// trapez integral; momentte panel içi doğrusal Cp terimi. (Cl, Cm c/4)
pub fn forces(x: &[f64], y: &[f64], gamma: &[f64], alpha_rad: f64, kt: &Kt) -> (f64, f64) {
    let (ca, sa) = (alpha_rad.cos(), alpha_rad.sin());
    let n = x.len();
    let cpc = |g: f64| kt.cp(1.0 - g * g);
    let (mut cl, mut cm) = (0.0, 0.0);
    for i in 0..n {
        let ip = (i + 1) % n;
        let (c1, c2) = (cpc(gamma[i]), cpc(gamma[ip]));
        let dx = (x[ip] - x[i]) * ca + (y[ip] - y[i]) * sa;
        let dy = (y[ip] - y[i]) * ca - (x[ip] - x[i]) * sa;
        let (xm, ym) = (0.5 * (x[ip] + x[i]) - 0.25, 0.5 * (y[ip] + y[i]));
        let ax = xm * ca + ym * sa;
        let ay = ym * ca - xm * sa;
        let (ag, dg) = (0.5 * (c1 + c2), c2 - c1);
        cl += dx * ag;
        cm -= dx * (ag * ax + dg * dx / 12.0) + dy * (ag * ay + dg * dy / 12.0);
    }
    (cl, cm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn karman_tsien_limits() {
        let k = Kt::new(0.0);
        assert_eq!(k.cp(-0.7), -0.7);
        assert_eq!(k.speed(1.3), 1.3);
        // Küçük Cp'de Prandtl–Glauert'e yaklaşır: Cp ≈ Cp_i/β
        let k = Kt::new(0.5);
        assert!((k.cp(-0.01) / (-0.01 / k.beta) - 1.0).abs() < 0.01);
        // M=0.7 için Cp* = −0.7794 (NACA TR 1135)
        assert!((Kt::new(0.7).cp_critical() + 0.7794).abs() < 1e-3, "{}", Kt::new(0.7).cp_critical());
        // Serbest akım hızı korunur
        assert!((Kt::new(0.6).speed(1.0) - 1.0).abs() < 1e-12);
    }
}
