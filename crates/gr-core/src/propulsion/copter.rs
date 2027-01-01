//! Multirotor: askı, düz uçuş, azami itki, süre ve menzil.
//! Düz uçuş: Glauert momentum + profil gücü (Leishman, *Principles of
//! Helicopter Aerodynamics*, §5): P = κ·T·v_i + T·V·sinθ + P₀(1 + 4.65μ²).

use super::electric::Battery;
use super::prop::{Air, PropPoint};
use super::{Drive, Operating};
use std::f64::consts::PI;

pub const G: f64 = 9.80665;
/// Düzgün olmayan indüklenmiş akış katsayısı
const KAPPA: f64 = 1.15;

#[derive(Debug, Clone)]
pub struct Copter {
    /// `drive.count` = toplam rotor
    pub drive: Drive,
    pub battery: Battery,
    /// Toplam kalkış kütlesi [kg]
    pub mass: f64,
    /// Eş eksenli çiftlerde rotor aralığı / çap; None = tekli
    pub coaxial: Option<f64>,
    /// Gövde eşdeğer sürükleme alanı CdA [m²]
    pub cda: f64,
    pub avionics_w: f64,
    pub reserve: f64,
    pub ambient_c: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Flight {
    pub v: f64,
    pub tilt_deg: f64,
    pub op: Operating,
    pub motor_temp: f64,
    /// Batarya gücü (aviyonik dahil) [W]
    pub power: f64,
    pub time_s: f64,
    pub range_m: f64,
    pub cutoff: bool,
}

/// Eş eksenli çiftin tek rotorlara göre verimi: z/D ≥ 0.25'te 0.78,
/// 0.05'te 0.73 (ölçüm: Aerospace 2016, 3(4), 32).
pub fn coaxial_eff(z_d: f64) -> f64 {
    0.73 + 0.05 * ((z_d - 0.05) / 0.20).clamp(0.0, 1.0)
}

impl Copter {
    fn drive(&self) -> Drive {
        let mut d = self.drive.clone();
        if let Some(z) = self.coaxial {
            d.prop.k_power /= coaxial_eff(z);
        }
        d
    }
    pub fn disk_area(&self) -> f64 {
        PI * self.drive.prop.diameter.powi(2) / 4.0
    }

    /// Rotorlar toplam `lift` [N] taşırken `v` hızında uçuş; `drag_n` yatay yük.
    /// Batarya durumu `soc`. (işlem noktası, sıcaklık, eğim)
    pub fn rotor_state(&self, lift: f64, drag_n: f64, v: f64, air: &Air, soc: f64, extra: f64) -> Option<(Operating, f64, f64)> {
        let dr = self.drive();
        let eta = self.coaxial.map_or(1.0, coaxial_eff);
        let n = dr.count as f64;
        let t = lift.hypot(drag_n) / n;
        let th = drag_n.atan2(lift);
        // Durağan (askı) çözümü: bu itkiyi veren devir ve mil gücü
        let rpm = static_rpm(&dr, t, air)?;
        let st = dr.prop.solve(0.0, rpm, air);
        let a = self.disk_area();
        let vh = (t / (2.0 * air.rho * a)).sqrt();
        let (vx, vz) = (v * th.cos(), v * th.sin());
        // v_i = v_h²/√(vx² + (vz + v_i)²): tek kök, ikiye bölme
        let (mut lo, mut hi) = (0.0, vh.max(1e-6) * 1.0001);
        for _ in 0..60 {
            let c = 0.5 * (lo + hi);
            if c * vx.hypot(vz + c) < vh * vh { lo = c } else { hi = c }
        }
        let vi = 0.5 * (lo + hi);
        let om = rpm * PI / 30.0;
        let mu = vx / (om * dr.prop.diameter / 2.0);
        // Profil gücü payı negatif olamaz; indüklenmiş payı aşan ölçüm için alt sınır
        // Eş eksenli girişim kaybı indüklenmiştir: P₀ yalıtılmış rotordan alınır
        let iso = st.power * eta;
        let p0 = (iso - KAPPA * t * vh).max(0.15 * iso);
        let ind0 = st.power - p0;
        let p = ind0 * vi / vh.max(1e-9) + t * vz + p0 * (1.0 + 4.65 * mu * mu);
        let pp = PropPoint { power: p, torque: p / om, ..st };
        let (o, tc) = dr.with_heat(v, self.ambient_c, air, |tc| dr.electrical(pp, rpm, &self.battery, soc, tc, extra))?;
        Some((o, tc, th.to_degrees()))
    }

    pub fn flight(&self, v: f64, air: &Air) -> Option<Flight> {
        let drag = 0.5 * air.rho * v * v * self.cda;
        // Süre için ortalama batarya durumu
        let soc = 0.5 * (1.0 + self.reserve);
        let (op, tc, tilt) = self.rotor_state(self.mass * G, drag, v, air, soc, self.avionics_w)?;
        if op.throttle > 1.0 {
            return None;
        }
        let power = op.p_batt * self.drive.count as f64 + self.avionics_w;
        let (t, _, cutoff) = self.battery.endurance(power, 1.0, self.reserve);
        Some(Flight { v, tilt_deg: tilt, op, motor_temp: tc, power, time_s: t, range_m: t * v, cutoff })
    }

    /// Tam gaz, durağan: (işlem noktası, sıcaklık, toplam itki [N])
    pub fn full_throttle(&self, air: &Air, soc: f64) -> Option<(Operating, f64, f64)> {
        let d = self.drive();
        let (o, t) = d.with_heat(0.0, self.ambient_c, air, |tc| d.at_throttle(0.0, 1.0, air, &self.battery, soc, tc, self.avionics_w))?;
        Some((o, t, o.prop.thrust * d.count as f64))
    }

    /// Tek rotorun durağan gaz tablosu
    pub fn throttle_table(&self, air: &Air, soc: f64) -> Vec<(f64, Operating, f64)> {
        let d = self.drive();
        (2..=20)
            .filter_map(|k| {
                let th = k as f64 * 0.05;
                d.with_heat(0.0, self.ambient_c, air, |tc| d.at_throttle(0.0, th, air, &self.battery, soc, tc, self.avionics_w)).map(|(o, t)| (th, o, t))
            })
            .collect()
    }
}

/// Durağan itkiden devir (itki devirle artar)
pub fn static_rpm(d: &Drive, thrust: f64, air: &Air) -> Option<f64> {
    if thrust <= 0.0 {
        return Some(1.0);
    }
    let (mut a, mut b) = (1.0, 60.0);
    while d.prop.solve(0.0, b, air).thrust < thrust {
        a = b;
        b *= 1.6;
        if b > 2e5 {
            return None;
        }
    }
    Some(super::root(|c| d.prop.solve(0.0, c, air).thrust - thrust, a, b, b * 1e-9))
}

#[cfg(test)]
mod tests {
    use super::super::electric::*;
    use super::super::prop::*;
    use super::*;

    fn air() -> Air {
        Air { rho: 1.18, mu: 1.84e-5, a: 346.0 }
    }

    pub fn copter(mass: f64, n: usize, prop: (f64, f64), kv: f64, rm: f64, i0: f64, mm: f64, s: usize, ah: f64, amax: f64) -> Copter {
        Copter {
            drive: Drive {
                motor: Motor { name: "".into(), kv, rm, i0, v0: 10.0, i_max: amax, p_max: 0.0, mass: mm },
                esc: Esc::typical(amax),
                prop: Propeller::generic("", prop.0 * 0.0254, prop.1 * 0.0254, 2, Family::SlowFly, 1.0),
                count: n,
                gear: 1.0,
            },
            battery: Battery { chemistry: Chemistry::LiPo, series: s, parallel: 1, cell_ah: ah, c_rate: 30.0, r_cell: Battery::typical_r(Chemistry::LiPo, ah, 30.0), mass: 0.0, temp_c: 26.0 },
            mass,
            coaxial: None,
            cda: 0.02,
            avionics_w: 5.0,
            reserve: 0.4,
            ambient_c: 26.0,
        }
    }

    /// Ölçülmüş askı uçuşları: Biczyski ve ark. (Bologna), DJI F550 + MDV-X4;
    /// ROADMAP'teki kaynak listesi. Pervane yalnız çap × hatveden kestirilir;
    /// motor sabitleri üretici sınıf değerleri, aviyonik 5 W kabulüdür. Modelin hiçbir
    /// katsayısı bu uçuşların gücüne göre seçilmedi (yalnız ENERGY_FACTOR süreye göre).
    #[test]
    fn measured_hover_flights() {
        let f550 = |w: f64, d: f64| copter(w / G + 0.810, 6, (d, 4.5), 920.0, 0.142, 0.5, 0.056, 4, 9.0, 30.0);
        for (n, c, watt, min) in [("MR6", f550(18.51, 8.0), 459.3, 9.83), ("MR7", f550(13.24, 8.0), 352.3, 13.05), ("MR8", f550(18.86, 10.0), 426.0, 10.77), ("MR9", f550(13.59, 10.0), 342.2, 14.13),
            ("MDV", Copter { reserve: 0.2, ..copter(9.263, 4, (29.0, 9.5), 135.0, 0.061, 0.8, 0.24, 6, 44.0, 60.0) }, 703.7, 60.4)] {
            let f = c.flight(0.0, &air()).unwrap();
            println!("{n}: P {:.0}/{watt} W ({:+.1}%)  t {:.1}/{min} dk ({:+.1}%) gaz {:.2} T {:.0}°C rpm {:.0} fm {:.2}", f.power, (f.power / watt - 1.0) * 100.0, f.time_s / 60.0, (f.time_s / 60.0 / min - 1.0) * 100.0, f.op.throttle, f.motor_temp, f.op.rpm, f.op.prop.ct.powf(1.5) / ((PI / 2.0).sqrt() * f.op.prop.cp));
            assert!((f.power / watt - 1.0).abs() < 0.20, "{n}");
            assert!((f.time_s / 60.0 / min - 1.0).abs() < 0.19, "{n}");
        }
    }

    #[test]
    fn forward_flight_bucket_and_coaxial() {
        let c = copter(2.0, 4, (10.0, 4.5), 920.0, 0.142, 0.5, 0.056, 4, 5.0, 30.0);
        let p = |v| c.flight(v, &air()).unwrap().power;
        // Güç çukuru: orta hızda askıdan az, yüksek hızda çok
        assert!(p(8.0) < p(0.0) && p(20.0) > p(8.0));
        // V → 0 süreklilik
        assert!((p(0.05) / p(0.0) - 1.0).abs() < 1e-2);
        let x = Copter { coaxial: Some(0.3), ..c.clone() };
        let (a, b) = (c.flight(0.0, &air()).unwrap(), x.flight(0.0, &air()).unwrap());
        assert!((b.op.motor.p_shaft / a.op.motor.p_shaft * 0.78 - 1.0).abs() < 1e-6);
        assert!(x.full_throttle(&air(), 0.9).unwrap().2 < c.full_throttle(&air(), 0.9).unwrap().2);
    }

    /// Bağımsız hesap (Python): 1.8 kg, 4 × 10x4.7, 10 m/s. Pervane CT/CP'si
    /// askıdan alınır; momentum, motor, ESC ve batarya denklemleri ayrı yazıldı.
    #[test]
    fn hand_calculated_quad() {
        let c = Copter { reserve: 0.2, ambient_c: 15.0, ..copter(1.8, 4, (10.0, 4.7), 900.0, 0.08, 0.7, 0.09, 4, 5.0, 40.0) };
        let a = Air { rho: 1.225, mu: 1.79e-5, a: 340.3 };
        for (v, watt, sec, tilt) in [(0.0, 235.9, 852.8, 0.0), (10.0, 179.3, 1126.5, 3.97), (15.0, 199.6, 1010.5, 8.87)] {
            let f = c.flight(v, &a).unwrap();
            assert!((f.power / watt - 1.0).abs() < 0.003 && (f.time_s / sec - 1.0).abs() < 0.003 && (f.tilt_deg - tilt).abs() < 0.01, "{v} {} {} {}", f.power, f.time_s, f.tilt_deg);
        }
    }

    /// Eş eksenli girişim indüklenmiş güçtür; ileri uçuşta onunla birlikte azalır
    #[test]
    fn coaxial_penalty_fades_with_speed() {
        let c = copter(8.0, 8, (15.0, 5.0), 400.0, 0.06, 0.7, 0.09, 6, 16.0, 40.0);
        let x = Copter { coaxial: Some(0.25), ..c.clone() };
        let r = |v: f64| x.flight(v, &air()).unwrap().op.motor.p_shaft / c.flight(v, &air()).unwrap().op.motor.p_shaft;
        assert!((r(0.0) - 1.0 / 0.78).abs() < 1e-3 && r(12.0) < 1.22 && r(12.0) > 1.0, "{} {}", r(0.0), r(12.0));
    }
}
