//! Birim dönüşümleri. Çekirdek her yerde SI kullanır; dönüşüm yalnızca
//! giriş/çıkışta yapılır. Katsayılar tanım gereği kesindir
//! (NIST SP 811, Ek B).

pub const FOOT: f64 = 0.3048; // m
pub const INCH: f64 = 0.0254; // m
pub const MILE: f64 = 1609.344; // m
pub const NAUTICAL_MILE: f64 = 1852.0; // m
pub const KNOT: f64 = 1852.0 / 3600.0; // m/s
pub const MPH: f64 = 0.447_04; // m/s
pub const KMH: f64 = 1.0 / 3.6; // m/s
pub const POUND_MASS: f64 = 0.453_592_37; // kg
pub const OUNCE_MASS: f64 = 0.028_349_523_125; // kg
pub const POUND_FORCE: f64 = 4.448_221_615_260_5; // N
pub const GRAM_FORCE: f64 = 0.009_806_65; // N (gf, itki verilerinde yaygın)
pub const HORSEPOWER: f64 = 745.699_871_582_270_2; // W (mekanik hp)

/// Celsius → Kelvin
pub fn c_to_k(c: f64) -> f64 {
    c + 273.15
}

/// Kelvin → Celsius
pub fn k_to_c(k: f64) -> f64 {
    k - 273.15
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_definitions() {
        assert!((12.0 * INCH - FOOT).abs() < 1e-15);
        assert!((POUND_FORCE - POUND_MASS * 9.806_65).abs() < 1e-12);
        assert!((GRAM_FORCE - 1e-3 * 9.806_65).abs() < 1e-15);
        assert!((HORSEPOWER - 550.0 * FOOT * POUND_FORCE).abs() < 1e-9);
    }
}
