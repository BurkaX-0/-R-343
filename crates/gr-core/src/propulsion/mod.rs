//! Elektrikli itki sistemi: pervane + motor + ESC + batarya eşleştirme.
pub mod copter;
pub mod electric;
pub mod mission;
pub mod performance;
pub mod prop;

use electric::{Battery, Esc, Motor, MotorPoint};
use prop::{Air, PropPoint, Propeller};

/// f(a)·f(b) ≤ 0 iken kök: yanlış konum ve ikiye bölme dönüşümlü (aralık her
/// iki adımda en az yarılanır; sürekli olmayan f'de de güvenli).
pub(crate) fn root(mut f: impl FnMut(f64) -> f64, mut a: f64, mut b: f64, tol: f64) -> f64 {
    let (mut fa, mut fb) = (f(a), f(b));
    if fa * fb > 0.0 {
        return if fa.abs() < fb.abs() { a } else { b };
    }
    for i in 0..100 {
        if (b - a).abs() <= tol || fa == 0.0 || fb == 0.0 {
            break;
        }
        let c = if i % 3 == 2 { 0.5 * (a + b) } else { (a * fb - b * fa) / (fb - fa) };
        // Uca yapışmayı önle: aralığın en az binde biri kadar içeride
        let e = 1e-3 * (b - a);
        let c = if i % 3 == 1 { c + if fa.abs() < fb.abs() { 4.0 * e } else { -4.0 * e } } else { c };
        let c = c.clamp((a + 1e-4 * (b - a)).min(b), (b - 1e-4 * (b - a)).max(a));
        let fc = f(c);
        if fc * fa > 0.0 {
            (a, fa) = (c, fc);
        } else {
            (b, fb) = (c, fc);
        }
    }
    if fa.abs() < fb.abs() { a } else { b }
}

/// Bir itki hattı (motor + ESC + pervane); `count` özdeş hat bataryayı paylaşır.
#[derive(Debug, Clone)]
pub struct Drive {
    pub motor: Motor,
    pub esc: Esc,
    pub prop: Propeller,
    pub count: usize,
    /// Dişli oranı: motor devri / pervane devri
    pub gear: f64,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Operating {
    pub rpm: f64,
    pub throttle: f64,
    pub prop: PropPoint,
    pub motor: MotorPoint,
    /// Hat başına batarya gücü (ESC kaybı dahil) [W]
    pub p_batt: f64,
    pub i_batt_total: f64,
    pub v_batt: f64,
    pub esc_loss: f64,
}

pub const GEAR_EFF: f64 = 0.96;

impl Drive {
    /// Pervane devrinden (moment dengesi) motor ve batarya tarafı.
    /// Batarya bu gücü veremiyorsa None. `extra`: aviyonik yükü [W].
    fn at_rpm(&self, v: f64, rpm: f64, air: &Air, bat: &Battery, soc: f64, temp: f64, extra: f64) -> Option<Operating> {
        self.electrical(self.prop.solve(v, rpm, air), rpm, bat, soc, temp, extra)
    }

    /// Bilinen pervane momentinden elektrik tarafı
    pub fn electrical(&self, p: PropPoint, rpm: f64, bat: &Battery, soc: f64, temp: f64, extra: f64) -> Option<Operating> {
        let geared = (self.gear - 1.0).abs() > 1e-9;
        let q = p.torque / self.gear / if geared { GEAR_EFF } else { 1.0 };
        let m = self.motor.at(rpm * self.gear, q, temp);
        let mut vb = bat.ocv(soc);
        let mut out = None;
        // ESC kaybı gaz oranına, o da uç gerilimine bağlı: birkaç yineleme
        for _ in 0..12 {
            let duty = m.volts / vb;
            let loss = self.esc.loss(vb, m.current, duty);
            let pl = m.p_elec + loss;
            let (i, v_new) = bat.at_power(pl * self.count as f64 + extra, soc)?;
            out = Some(Operating { rpm, throttle: m.volts / v_new, prop: p, motor: m, p_batt: pl, i_batt_total: i, v_batt: v_new, esc_loss: loss });
            if (v_new - vb).abs() < 1e-9 {
                break;
            }
            vb = v_new;
        }
        out
    }

    /// Verilen gaz (0–1) ve uçuş hızında denge devri
    pub fn at_throttle(&self, v: f64, throttle: f64, air: &Air, bat: &Battery, soc: f64, temp: f64, extra: f64) -> Option<Operating> {
        let hi = self.motor.kv * bat.ocv(soc) / self.gear;
        // throttle(rpm) artan; güç yetmezse "çok yüksek" sayılır
        let f = |rpm: f64| self.at_rpm(v, rpm, air, bat, soc, temp, extra);
        let r = root(|c| f(c).map_or(1.0, |o| (o.throttle - throttle).min(1.0)), hi * 1e-3, hi * 1.2, hi * 1e-8);
        f(r).or_else(|| f(r * (1.0 - 1e-6)))
    }

    /// Hat başına istenen itki [N]; tam gazla bile ulaşılamazsa None
    pub fn at_thrust(&self, v: f64, thrust: f64, air: &Air, bat: &Battery, soc: f64, temp: f64, extra: f64) -> Option<Operating> {
        let hi = self.motor.kv * bat.ocv(soc) / self.gear * 1.2;
        if self.prop.solve(v, hi, air).thrust < thrust {
            return None;
        }
        let r = root(|c| self.prop.solve(v, c, air).thrust - thrust, hi * 1e-3, hi, hi * 1e-9);
        self.at_rpm(v, r, air, bat, soc, temp, extra).filter(|o| o.throttle <= 1.0 + 1e-6)
    }
}

impl Drive {
    /// Motor sıcaklığıyla tutarlı çözüm: ısı → sıcaklık → direnç, birkaç tur.
    /// Hava akışı: uçuş hızı + pervane indüklenmiş hızı.
    pub fn with_heat(&self, v: f64, ambient_c: f64, air: &Air, f: impl Fn(f64) -> Option<Operating>) -> Option<(Operating, f64)> {
        let mut t = ambient_c + 20.0;
        let mut o = f(t)?;
        for _ in 0..8 {
            let a = std::f64::consts::PI * self.prop.diameter.powi(2) / 4.0;
            let vi = (o.prop.thrust.max(0.0) / (2.0 * air.rho * a)).sqrt();
            let n = self.motor.steady_temp(o.motor.heat, v + vi, ambient_c).min(400.0);
            o = f(n)?;
            if (n - t).abs() < 0.3 {
                t = n;
                break;
            }
            t = 0.5 * (t + n);
        }
        Some((o, t))
    }
}
