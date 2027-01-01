//! Gövde: sürükleme (form çarpanı + ıslak alan) ve Munk yunuslama momenti.

use std::f64::consts::PI;

#[derive(Debug, Clone, Copy)]
pub struct Fuselage {
    pub length: f64,
    pub width: f64,
    pub height: f64,
    /// Kesit köşe biçimi: 1 dairesel/oval … 0 köşeli
    pub roundness: f64,
    /// Laminer oran (0–1)
    pub laminar: f64,
}

impl Fuselage {
    /// Eşdeğer çap (aynı kesit alanı)
    pub fn diameter(&self) -> f64 {
        (4.0 * self.section_area() / PI).sqrt()
    }
    fn section_area(&self) -> f64 {
        let r = self.roundness.clamp(0.0, 1.0);
        self.width * self.height * (r * PI / 4.0 + (1.0 - r))
    }
    pub fn fineness(&self) -> f64 {
        self.length / self.diameter()
    }
    /// Akış çizgili gövde ıslak alanı; köşeli kesitte çevre oranıyla büyütülür
    pub fn wetted(&self) -> f64 {
        let (d, l, f) = (self.diameter(), self.length, self.fineness().max(2.5));
        let r = self.roundness.clamp(0.0, 1.0);
        // Çevre / eşdeğer dairenin çevresi (elips: Ramanujan)
        let (a, b) = (self.width / 2.0, self.height / 2.0);
        let ell = PI * (3.0 * (a + b) - ((3.0 * a + b) * (a + 3.0 * b)).sqrt());
        let per = r * ell + (1.0 - r) * 4.0 * (a + b);
        PI * d * l * (1.0 - 2.0 / f).powf(2.0 / 3.0) * (1.0 + 1.0 / (f * f)) * per / (PI * d)
    }
    /// Götten ve ark. (AIAA J. Aircraft 2021, C036032) form çarpanı
    pub fn form_factor(&self) -> f64 {
        let (f, r) = (self.fineness().max(2.5), self.roundness.clamp(0.0, 1.0));
        (-0.825885 * r.powf(0.411795) + 4.0001) * f.powf(-0.340977 * r.powf(7.54327) - 2.2792) + (-0.013846 * r.powf(1.34253) + 1.11029)
    }
    /// Sürükleme alanı CdA [m²]
    pub fn cda(&self, v: f64, nu: f64) -> f64 {
        let re = (v * self.length / nu).max(1e3);
        let turb = 0.455 / re.log10().powf(2.58);
        let lam = 1.328 / re.sqrt();
        let k = self.laminar.clamp(0.0, 1.0);
        (k * lam + (1.0 - k) * turb) * self.form_factor() * self.wetted()
    }
    pub fn volume(&self) -> f64 {
        // Elipsoid ile silindir arası küçük İHA gövdesi: prizmatik katsayı 0.7
        0.70 * self.section_area() * self.length
    }
    /// Munk görünür kütle farkı k₂ − k₁ (uzun elipsoid, kesin)
    pub fn munk(&self) -> f64 {
        let f = self.fineness().max(1.05);
        let e = (1.0 - 1.0 / (f * f)).sqrt();
        let l = ((1.0 + e) / (1.0 - e)).ln();
        let a = 2.0 * (1.0 - e * e) / e.powi(3) * (0.5 * l - e);
        let b = 1.0 / (e * e) - (1.0 - e * e) / (2.0 * e.powi(3)) * l;
        b / (2.0 - b) - a / (2.0 - a)
    }
    /// (ΔCmα, ΔCnβ) [1/rad]; moment eksenden bağımsız çift
    pub fn moment_slopes(&self, s: f64, c: f64, b: f64) -> (f64, f64) {
        // Görünür kütle, çapraz akışa dik genişliğin karesiyle orantılı: yunuslamada
        // w² (DATCOM: (k₂−k₁)·π/2·∫w²dx), sapmada h². Dairesel kesitte ikisi eşit.
        let m = 2.0 * self.munk() * self.volume() / s;
        (m * self.width / self.height / c, -m * self.height / self.width / b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_values() {
        // Munk 1924 tablosu: f = 4 → 0.778, 6 → 0.873, 10 → 0.939
        for (f, k) in [(4.0, 0.778), (6.0, 0.873), (10.0, 0.939)] {
            let g = Fuselage { length: f, width: 1.0, height: 1.0, roundness: 1.0, laminar: 0.0 };
            assert!((g.munk() - k).abs() < 2e-3, "{f} {}", g.munk());
        }
        let g = Fuselage { length: 1.0, width: 0.125, height: 0.125, roundness: 1.0, laminar: 0.0 };
        assert!((g.form_factor() - 1.110).abs() < 1e-3 && (g.wetted() - 0.3292).abs() < 2e-4);
        assert!((g.cda(15.0, 1.4607e-5) - 0.001626).abs() < 1e-5, "{}", g.cda(15.0, 1.4607e-5));
        // Köşeli gövde daha çok sürükler
        assert!(Fuselage { roundness: 0.0, ..g }.cda(15.0, 1.46e-5) > g.cda(15.0, 1.46e-5));
        let (cma, cnb) = g.moment_slopes(0.4, 0.25, 1.6);
        assert!(cma > 0.0 && cnb < 0.0);
    }

    /// Yassı gövde: yunuslama w², sapma h² ile ölçeklenir (elips kesit)
    #[test]
    fn flat_body_moments_scale_with_facing_width() {
        let g = Fuselage { length: 1.2, width: 0.2, height: 0.1, roundness: 1.0, laminar: 0.0 };
        let (cma, cnb) = g.moment_slopes(0.4, 0.25, 1.6);
        let base = 0.5 * PI * g.munk() * 0.70 * g.length / 0.4;
        assert!((cma - base * 0.2 * 0.2 / 0.25).abs() < 1e-12, "{cma}");
        assert!((cnb + base * 0.1 * 0.1 / 1.6).abs() < 1e-12, "{cnb}");
    }
}
