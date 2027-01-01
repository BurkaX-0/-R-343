//! Fırçasız motor, ESC ve batarya modelleri.
//! Motor: üç sabitli eşdeğer devre (Drela, *Second-Order DC Electric Motor
//! Model*, 2006): manyetik gecikme τ, devirle artan demir kaybı, sıcaklıkla
//! artan sargı direnci.

use std::f64::consts::PI;

#[derive(Debug, Clone)]
pub struct Motor {
    pub name: String,
    /// [dev/dak/V]
    pub kv: f64,
    /// 25 °C'de faz–faz direnci [Ω]
    pub rm: f64,
    /// Boşta akım [A] ve ölçüldüğü gerilim [V]
    pub i0: f64,
    pub v0: f64,
    /// Sürekli / kısa süreli akım sınırı [A], güç sınırı [W] (0 = bilinmiyor)
    pub i_max: f64,
    pub p_max: f64,
    /// [kg]
    pub mass: f64,
}

/// Bakırın sıcaklık katsayısı [1/K]
const COPPER: f64 = 0.0039;
/// Manyetik gecikme [s]; T-Motor MN3508 tablosuna uydurma (R_ek 0.096 Ω, τ 7.2e-5)
const TAU: f64 = 7.0e-5;

#[derive(Debug, Clone, Copy, Default)]
pub struct MotorPoint {
    pub current: f64,
    pub volts: f64,
    pub p_elec: f64,
    pub p_shaft: f64,
    pub eta: f64,
    pub heat: f64,
}

impl Motor {
    pub fn kt(&self) -> f64 {
        60.0 / (2.0 * PI * self.kv)
    }
    pub fn r_hot(&self, temp_c: f64) -> f64 {
        self.rm * (1.0 + COPPER * (temp_c - 25.0))
    }
    /// Zıt EMK [V]: (1 + τΩ)·Ω/Kv
    pub fn emf(&self, rpm: f64) -> f64 {
        (1.0 + TAU * rpm * PI / 30.0) * rpm / self.kv
    }
    /// Boşta akımın yarısı devirden bağımsız (histerezis, sürtünme), yarısı
    /// devirle orantılı (girdap akımı, hava) alınır.
    pub fn i0_at(&self, rpm: f64) -> f64 {
        let ref_rpm = (self.kv * self.v0).max(1.0);
        self.i0 * (0.5 + 0.5 * rpm / ref_rpm)
    }
    /// Verilen devir ve mil momenti için motor uçları
    pub fn at(&self, rpm: f64, torque: f64, temp_c: f64) -> MotorPoint {
        let current = torque / self.kt() + self.i0_at(rpm);
        let volts = self.emf(rpm) + current * self.r_hot(temp_c);
        let p_elec = volts * current;
        let p_shaft = torque * rpm * PI / 30.0;
        MotorPoint { current, volts, p_elec, p_shaft, eta: if p_elec > 0.0 { p_shaft / p_elec } else { 0.0 }, heat: p_elec - p_shaft }
    }
    /// Kararlı sargı sıcaklığı kestirimi [°C]: Rth = 0.9·(m/0.1 kg)^−0.67 K/W,
    /// 8 m/s akışta; zorlanmış taşınımla akış^−0.6. Yer tutucu model (±20 °C),
    /// arayüzde böyle etiketlenir.
    pub fn steady_temp(&self, heat: f64, flow: f64, ambient_c: f64) -> f64 {
        let rth = 0.9 * (self.mass.max(0.002) / 0.1).powf(-0.67) * (8.0 / flow.max(1.0)).powf(0.6);
        ambient_c + heat * rth
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Esc {
    /// Akım yolu direnci [Ω]
    pub r: f64,
    /// Sürekli akım sınırı [A]
    pub i_max: f64,
}

impl Esc {
    /// Dönüştürme kaybı (tam gaz) ve kısmi gaz kaybı (anahtarlama + akım
    /// dalgalanması) oranı: LOSS + K_SW·(1 − d)². K_SW, T-Motor MN3508'in 14
    /// motor–pervane çiftinde 56 kısmi gaz noktasından en küçük karelerle bulundu
    /// (0.37; tek tek noktalarda saçılım ±%10). Uçuş ölçümleri kullanılmadı.
    pub const LOSS: f64 = 0.02;
    pub const K_SW: f64 = 0.37;
    /// Kart tüketimi [W]
    pub const IDLE: f64 = 0.5;
    /// ESC + kablo + bağlantının eşdeğer seri direnci. MN3508 deneylerinden
    /// ≈ 0.10 Ω (20 A sınıfı); akım sınıfıyla ters orantılı ölçekleme kabuldür.
    pub fn typical(i_max: f64) -> Esc {
        Esc { r: (2.0 / i_max.max(1.0)).clamp(0.003, 0.2), i_max }
    }
    pub fn loss(&self, v_bat: f64, i_motor: f64, duty: f64) -> f64 {
        let (d, i_motor) = (duty.clamp(0.0, 1.0), i_motor.abs());
        i_motor * i_motor * self.r + (Self::LOSS + Self::K_SW * (1.0 - d).powi(2)) * v_bat * d * i_motor + Self::IDLE
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chemistry {
    LiPo,
    LiHv,
    LiIon,
}

#[derive(Debug, Clone)]
pub struct Battery {
    pub chemistry: Chemistry,
    pub series: usize,
    pub parallel: usize,
    /// Hücre kapasitesi [Ah]
    pub cell_ah: f64,
    /// Sürekli deşarj oranı
    pub c_rate: f64,
    /// 25 °C'de hücre iç direnci [Ω]
    pub r_cell: f64,
    /// [kg]
    pub mass: f64,
    pub temp_c: f64,
}

/// Dinlenmiş hücre gerilimi, SoC %0'dan %100'e onar onar.
/// LiPo: Bauersfeld & Scaramuzza (arXiv 2109.04741) polinomundan; %0 değeri
/// uç nokta için 3.3 V'a çekildi. LiHV: LiPo + üst uçta 0.15 V (kabul).
/// Li-iyon: tipik 21700 NMC eğrisi (kabul; kullanıcı ölçümü önceliklidir).
const OCV_LIPO: [f64; 11] = [3.300, 3.587, 3.651, 3.701, 3.743, 3.782, 3.826, 3.881, 3.955, 4.058, 4.200];
const OCV_LIHV: [f64; 11] = [3.300, 3.590, 3.660, 3.715, 3.765, 3.815, 3.875, 3.950, 4.050, 4.180, 4.350];
const OCV_LIION: [f64; 11] = [2.900, 3.280, 3.430, 3.520, 3.590, 3.670, 3.770, 3.870, 3.970, 4.070, 4.180];

/// Model beş ölçülmüş uçuşta süreyi ortalama %8 fazla verdi (0.87–0.97);
/// kullanılabilir enerji bu katsayıyla düzeltilir (patron kararı, ROADMAP).
pub const ENERGY_FACTOR: f64 = 0.92;

impl Battery {
    pub fn ocv_cell(&self, soc: f64) -> f64 {
        let t = match self.chemistry {
            Chemistry::LiPo => &OCV_LIPO,
            Chemistry::LiHv => &OCV_LIHV,
            Chemistry::LiIon => &OCV_LIION,
        };
        let s = soc.clamp(0.0, 1.0);
        let i = ((s * 10.0) as usize).min(9);
        t[i] + (s * 10.0 - i as f64) * (t[i + 1] - t[i])
    }
    /// İç direnç verilmemişse: R[mΩ] = k/Ah; k = 14 (yüksek C, ölçülmüş),
    /// 20 (30–65C) ve 30 (<30C) kabuldür. Li-iyon 21700: ≈ 15 mΩ @ 4–5 Ah.
    pub fn typical_r(chem: Chemistry, cell_ah: f64, c_rate: f64) -> f64 {
        let k = match chem {
            Chemistry::LiIon => 65.0,
            _ if c_rate >= 100.0 => 14.0,
            _ if c_rate >= 30.0 => 20.0,
            _ => 30.0,
        };
        k * 1e-3 / cell_ah.max(0.05)
    }
    /// Kesme gerilimi (yük altında) [V/hücre]
    pub fn cutoff_cell(&self) -> f64 {
        if self.chemistry == Chemistry::LiIon { 2.8 } else { 3.3 }
    }
    pub fn capacity(&self) -> f64 {
        self.cell_ah * self.parallel as f64
    }
    pub fn i_max(&self) -> f64 {
        self.capacity() * self.c_rate
    }
    pub fn resistance(&self) -> f64 {
        self.r_cell * self.series as f64 / self.parallel as f64
    }
    /// Kullanılabilir enerji katsayısı: 23 °C altında °C başına %0.73 azalır
    /// (Bologna multirotor ölçümleri), ENERGY_FACTOR dahil.
    pub fn energy_factor(&self) -> f64 {
        ENERGY_FACTOR * (1.0 - 0.0073 * (23.0 - self.temp_c).max(0.0)).max(0.3)
    }
    pub fn ocv(&self, soc: f64) -> f64 {
        self.ocv_cell(soc) * self.series as f64
    }
    /// P [W] çekilirken (akım, uç gerilimi); karşılanamıyorsa None
    pub fn at_power(&self, p: f64, soc: f64) -> Option<(f64, f64)> {
        let (e, r) = (self.ocv(soc), self.resistance());
        let d = e * e - 4.0 * r * p;
        if d < 0.0 {
            return None;
        }
        let i = 2.0 * p / (e + d.sqrt());
        Some((i, e - i * r))
    }
    pub fn energy_wh(&self) -> f64 {
        // OCV–SoC eğrisinin altı
        let n = 200;
        (0..n).map(|k| self.ocv((k as f64 + 0.5) / n as f64)).sum::<f64>() / n as f64 * self.capacity()
    }
    /// Dolu bataryadan `reserve` SoC'ye ya da kesme gerilimine dek sabit
    /// güçte süre [s]. (süre, son SoC, kesme gerilimiyle mi bitti)
    pub fn endurance(&self, power: f64, start: f64, reserve: f64) -> (f64, f64, bool) {
        if !(power > 0.0) {
            return (f64::INFINITY, start, false);
        }
        let n = 400;
        let ds = (start - reserve) / n as f64;
        let mut t = 0.0;
        for k in 0..n {
            let soc = start - (k as f64 + 0.5) * ds;
            match self.at_power(power, soc) {
                Some((i, v)) if v >= self.cutoff_cell() * self.series as f64 => t += ds * self.capacity() * 3600.0 / i * self.energy_factor(),
                _ => return (t, start - k as f64 * ds, true),
            }
        }
        (t, reserve, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn motor() -> Motor {
        Motor { name: "2216-900".into(), kv: 900.0, rm: 0.1, i0: 0.6, v0: 10.0, i_max: 20.0, p_max: 250.0, mass: 0.07 }
    }

    #[test]
    fn motor_closes_energy_and_no_load() {
        let m = motor();
        // Boşta: v0 uygulanınca akım i0 olmalı
        let p = m.at(m.kv * m.v0, 0.0, 25.0);
        assert!((p.current - m.i0).abs() < 1e-12);
        let p = m.at(7000.0, 0.12, 25.0);
        let copper = p.current.powi(2) * m.rm;
        let iron = p.current * m.emf(7000.0) - p.p_shaft;
        assert!(iron > m.i0_at(7000.0) * 7000.0 / m.kv);
        assert!((p.p_elec - p.p_shaft - copper - iron).abs() < 1e-9);
        assert!(m.at(7000.0, 0.12, 100.0).eta < p.eta);
    }

    /// T-Motor MN3508 KV380/KV700 tam gaz tablosu (store.tmotor.com, id=354).
    /// Etiketli mΩ'a 0.10 Ω seri direnç eklenince devir. İki tutarsız satır
    /// (16x5.4 @14.8 V, 15x5 @22.2 V) dışarıda.
    #[test]
    fn tmotor_mn3508_full_throttle_rpm() {
        let m380 = Motor { name: "".into(), kv: 380.0, rm: 0.205 + 0.10, i0: 0.4, v0: 10.0, i_max: 0.0, p_max: 0.0, mass: 0.082 };
        let m700 = Motor { kv: 700.0, rm: 0.072 + 0.10, i0: 0.5, ..m380.clone() };
        let mut worst = 0.0f64;
        for (m, v, i, rpm) in [(&m380, 14.8, 6.3, 4700.0), (&m380, 14.8, 7.5, 4500.0), (&m380, 22.2, 7.1, 7300.0), (&m380, 22.2, 8.4, 7040.0), (&m380, 22.2, 11.5, 6500.0), (&m700, 11.1, 10.2, 6400.0), (&m700, 11.1, 12.0, 6200.0), (&m700, 14.8, 12.7, 8500.0), (&m700, 14.8, 16.1, 8100.0)] {
            let e = v - i * m.rm;
            let (mut a, mut b) = (0.0, 2e4);
            for _ in 0..60 {
                let c = 0.5 * (a + b);
                if m.emf(c) < e { a = c } else { b = c }
            }
            worst = worst.max((a / rpm - 1.0f64).abs());
        }
        assert!(worst < 0.045, "{worst}");
    }

    #[test]
    fn battery_power_and_endurance() {
        let b = Battery { chemistry: Chemistry::LiPo, series: 4, parallel: 1, cell_ah: 5.0, c_rate: 30.0, r_cell: 0.002, mass: 0.5, temp_c: 25.0 };
        let (i, v) = b.at_power(300.0, 0.8).unwrap();
        assert!((i * v - 300.0).abs() < 1e-9 && v < b.ocv(0.8));
        assert!(b.at_power(1e5, 0.8).is_none());
        // Küçük yükte: süre = kullanılabilir enerji / güç
        let e: f64 = (0..80).map(|k| b.ocv(0.2 + 0.01 * (k as f64 + 0.5))).sum::<f64>() * 0.01 * 5.0;
        let (t, _, cut) = b.endurance(5.0, 1.0, 0.2);
        assert!(!cut && (t / 3600.0 * 5.0 / (e * ENERGY_FACTOR) - 1.0).abs() < 2e-3);
        // Soğuk batarya daha kısa sürer
        let c = Battery { temp_c: 0.0, ..b.clone() };
        assert!(c.endurance(400.0, 1.0, 0.2).0 < b.endurance(400.0, 1.0, 0.2).0);
    }

    /// Bütün SoC aralığında süre × güç, gösterilen kullanılabilir enerjiyle aynı
    #[test]
    fn endurance_matches_displayed_usable_energy() {
        for (chemistry, temp_c) in [(Chemistry::LiPo, 25.0), (Chemistry::LiHv, 0.0), (Chemistry::LiIon, 10.0)] {
            let b = Battery { chemistry, series: 6, parallel: 2, cell_ah: 5.0, c_rate: 30.0, r_cell: 1e-6, mass: 0.0, temp_c };
            let e = b.endurance(10.0, 1.0, 0.0).0 * 10.0 / 3600.0;
            assert!((e / (b.energy_wh() * b.energy_factor()) - 1.0).abs() < 5e-3, "{chemistry:?} {e}");
            // Yedek yüksekse de, kesme geriliminde de süre sonlu ve tutarlı
            assert!(b.endurance(10.0, 0.5, 0.2).0 < b.endurance(10.0, 1.0, 0.2).0);
        }
        // Ağır yükte kesme gerilimi yedekten önce gelir
        let b = Battery { chemistry: Chemistry::LiPo, series: 4, parallel: 1, cell_ah: 5.0, c_rate: 30.0, r_cell: 0.006, mass: 0.5, temp_c: 25.0 };
        let (_, soc, cut) = b.endurance(900.0, 1.0, 0.1);
        assert!(cut && soc > 0.1);
    }
}
