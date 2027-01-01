//! Uluslararası Standart Atmosfer (ISA).
//!
//! Kaynaklar:
//! - ICAO Doc 7488/3, Manual of the ICAO Standard Atmosphere (1993)
//! - U.S. Standard Atmosphere, 1976 (NOAA/NASA/USAF), 0–86 km katmanları
//!
//! Hesap jeopotansiyel irtifa üzerinden yapılır; geometrik irtifa
//! h = r0·z / (r0 + z) ile dönüştürülür.

/// Standart yerçekimi ivmesi [m/s²]
pub const G0: f64 = 9.806_65;
/// Kuru hava özgül gaz sabiti R = R*/M0 = 8.31432 / 0.028 964 4 [J/(kg·K)]
pub const R_AIR: f64 = 287.052_87;
/// Özgül ısılar oranı
pub const GAMMA: f64 = 1.4;
/// Deniz seviyesi sıcaklığı [K]
pub const T0: f64 = 288.15;
/// Deniz seviyesi basıncı [Pa]
pub const P0: f64 = 101_325.0;
/// Jeopotansiyel dönüşüm için Dünya yarıçapı (US 1976) [m]
pub const R_EARTH: f64 = 6_356_766.0;
/// Sutherland sabitleri (US 1976): μ = β·T^1.5 / (T + S)
const SUTH_BETA: f64 = 1.458e-6;
const SUTH_S: f64 = 110.4;

/// Katman tabanları: (jeopotansiyel irtifa [m], sıcaklık gradyanı [K/m])
const LAYERS: [(f64, f64); 8] = [
    (0.0, -0.0065),
    (11_000.0, 0.0),
    (20_000.0, 0.0010),
    (32_000.0, 0.0028),
    (47_000.0, 0.0),
    (51_000.0, -0.0028),
    (71_000.0, -0.0020),
    (84_852.0, 0.0), // üst sınır
];

/// Modelin geçerli olduğu en yüksek jeopotansiyel irtifa [m]
pub const H_MAX: f64 = 84_852.0;
/// Modelde izin verilen en düşük irtifa (ICAO tablosu −5 km'den başlar) [m]
pub const H_MIN: f64 = -5_000.0;

/// Belirli bir irtifadaki atmosfer durumu (SI birimleri).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtmosphereState {
    /// Sıcaklık [K]
    pub temperature: f64,
    /// Basınç [Pa]
    pub pressure: f64,
    /// Yoğunluk [kg/m³]
    pub density: f64,
    /// Ses hızı [m/s]
    pub speed_of_sound: f64,
    /// Dinamik viskozite [Pa·s]
    pub dynamic_viscosity: f64,
    /// Kinematik viskozite [m²/s]
    pub kinematic_viscosity: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AtmosphereError {
    /// İrtifa model sınırları dışında (değer jeopotansiyel metre)
    OutOfRange(f64),
}

/// Geometrik irtifayı [m] jeopotansiyel irtifaya [m] çevirir.
pub fn geopotential_from_geometric(z: f64) -> f64 {
    R_EARTH * z / (R_EARTH + z)
}

/// Jeopotansiyel irtifadan [m] ISA durumunu hesaplar.
pub fn isa_geopotential(h: f64) -> Result<AtmosphereState, AtmosphereError> {
    if !(H_MIN..=H_MAX).contains(&h) || h.is_nan() {
        return Err(AtmosphereError::OutOfRange(h));
    }
    // Her katmanın taban sıcaklığı ve basıncı aşağıdan yukarı türetilir.
    let mut t_b = T0;
    let mut p_b = P0;
    let mut i = 0;
    while i + 1 < LAYERS.len() - 1 && h > LAYERS[i + 1].0 {
        let (h_b, lapse) = LAYERS[i];
        let h_top = LAYERS[i + 1].0;
        let (t_top, p_top) = layer_step(t_b, p_b, lapse, h_top - h_b);
        t_b = t_top;
        p_b = p_top;
        i += 1;
    }
    let (h_b, lapse) = LAYERS[i];
    let (t, p) = layer_step(t_b, p_b, lapse, h - h_b);
    Ok(state_from_tp(t, p))
}

/// Geometrik irtifadan [m] ISA durumunu hesaplar.
pub fn isa(z: f64) -> Result<AtmosphereState, AtmosphereError> {
    isa_geopotential(geopotential_from_geometric(z))
}

/// ISA'ya sıcaklık sapması (ISA+ΔT) eklenmiş durum.
/// Basınç standart profilden alınır, yoğunluk yeni sıcaklıkla hesaplanır
/// (havacılıkta "ISA+15" gibi sıcak gün analizleri için olağan yöntem).
pub fn isa_with_offset(z: f64, delta_t: f64) -> Result<AtmosphereState, AtmosphereError> {
    let base = isa(z)?;
    // Fiziksel olmayan sapma (mutlak sıfıra yakın ya da altı, NaN) reddedilir
    if !(100.0..=1000.0).contains(&(base.temperature + delta_t)) {
        return Err(AtmosphereError::OutOfRange(z));
    }
    Ok(state_from_tp(base.temperature + delta_t, base.pressure))
}

fn layer_step(t_b: f64, p_b: f64, lapse: f64, dh: f64) -> (f64, f64) {
    if lapse == 0.0 {
        let p = p_b * (-G0 * dh / (R_AIR * t_b)).exp();
        (t_b, p)
    } else {
        let t = t_b + lapse * dh;
        let p = p_b * (t / t_b).powf(-G0 / (lapse * R_AIR));
        (t, p)
    }
}

fn state_from_tp(t: f64, p: f64) -> AtmosphereState {
    let rho = p / (R_AIR * t);
    let mu = SUTH_BETA * t.powf(1.5) / (t + SUTH_S);
    AtmosphereState {
        temperature: t,
        pressure: p,
        density: rho,
        speed_of_sound: (GAMMA * R_AIR * t).sqrt(),
        dynamic_viscosity: mu,
        kinematic_viscosity: mu / rho,
    }
}

/// Reynolds sayısı: Re = V·L / ν
pub fn reynolds(velocity: f64, length: f64, state: &AtmosphereState) -> f64 {
    velocity * length / state.kinematic_viscosity
}

/// Mach sayısı: M = V / a
pub fn mach(velocity: f64, state: &AtmosphereState) -> f64 {
    velocity / state.speed_of_sound
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(a: f64, b: f64) -> f64 {
        ((a - b) / b).abs()
    }

    /// Referans: U.S. Standard Atmosphere 1976, Tablo I (jeopotansiyel irtifa).
    /// (H [m], T [K], p [Pa], ρ [kg/m³])
    const US1976: [(f64, f64, f64, f64); 7] = [
        (0.0, 288.150, 101_325.0, 1.2250),
        (5_000.0, 255.650, 54_019.9, 0.736_12),
        (11_000.0, 216.650, 22_632.1, 0.36392),
        (20_000.0, 216.650, 5_474.89, 0.088_035),
        (32_000.0, 228.650, 868.019, 0.013_225),
        (47_000.0, 270.650, 110.906, 0.001_427_6),
        (71_000.0, 214.650, 3.956_42, 6.4211e-5),
    ];

    #[test]
    fn matches_us1976_table() {
        for &(h, t, p, rho) in &US1976 {
            let s = isa_geopotential(h).unwrap();
            assert!((s.temperature - t).abs() < 1e-3, "T @ {h}: {} vs {t}", s.temperature);
            assert!(rel(s.pressure, p) < 1e-4, "p @ {h}: {} vs {p}", s.pressure);
            assert!(rel(s.density, rho) < 2e-4, "rho @ {h}: {} vs {rho}", s.density);
        }
    }

    #[test]
    fn sea_level_derived_quantities() {
        let s = isa(0.0).unwrap();
        // US 1976: a0 = 340.294 m/s, μ0 = 1.7894e-5 Pa·s, ν0 = 1.4607e-5 m²/s
        assert!((s.speed_of_sound - 340.294).abs() < 1e-3);
        assert!(rel(s.dynamic_viscosity, 1.7894e-5) < 1e-4);
        assert!(rel(s.kinematic_viscosity, 1.4607e-5) < 2e-4);
    }

    #[test]
    fn geometric_5000m() {
        // Geometrik 5000 m = jeopotansiyel 4996.07 m → p = 54 048 Pa, ρ = 0.73643
        let s = isa(5_000.0).unwrap();
        assert!(rel(s.pressure, 54_048.3) < 1e-4, "{}", s.pressure);
        assert!(rel(s.density, 0.736_43) < 2e-4, "{}", s.density);
    }

    #[test]
    fn geometric_vs_geopotential() {
        // US 1976: z = 11 019 m geometrik ≈ H = 11 000 m jeopotansiyel
        let h = geopotential_from_geometric(11_019.1);
        assert!((h - 11_000.0).abs() < 0.1, "{h}");
    }

    #[test]
    fn layer_boundaries_are_continuous() {
        for &(hb, _) in &LAYERS[1..LAYERS.len() - 1] {
            let a = isa_geopotential(hb - 1e-6).unwrap();
            let b = isa_geopotential(hb + 1e-6).unwrap();
            assert!(rel(a.pressure, b.pressure) < 1e-9);
            assert!((a.temperature - b.temperature).abs() < 1e-6);
        }
    }

    #[test]
    fn out_of_range_is_rejected() {
        assert!(isa_geopotential(90_000.0).is_err());
        assert!(isa_geopotential(-6_000.0).is_err());
        assert!(isa_geopotential(f64::NAN).is_err());
    }

    #[test]
    fn reynolds_typical_uav() {
        // 15 m/s, 0.25 m kiriş, deniz seviyesi → Re ≈ 2.57e5
        let s = isa(0.0).unwrap();
        let re = reynolds(15.0, 0.25, &s);
        assert!((re - 256_726.0).abs() < 50.0, "{re}");
    }

    #[test]
    fn unphysical_offset_is_rejected() {
        assert!(isa_with_offset(0.0, -300.0).is_err() && isa_with_offset(0.0, f64::NAN).is_err());
        let s = isa_with_offset(0.0, 15.0).unwrap();
        assert!((s.density - 101_325.0 / (R_AIR * 303.15)).abs() < 1e-12);
    }
}
