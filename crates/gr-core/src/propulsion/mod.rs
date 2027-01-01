//! Elektrikli itki sistemi: pervane + motor + ESC + batarya eşleştirme.
mod blades;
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
        // Dişli kaybı her iki güç yönünde de enerji harcar
        let eff = if !geared { 1.0 } else if p.torque >= 0.0 { GEAR_EFF } else { 1.0 / GEAR_EFF };
        let q = p.torque / self.gear / eff;
        let m = self.motor.at(rpm * self.gear, q, temp);
        let mut vb = bat.ocv(soc);
        let mut out = None;
        // ESC kaybı gaz oranına, o da uç gerilimine bağlı: birkaç yineleme
        for _ in 0..12 {
            // Motorun gördüğü ortalama gerilim: d·V_bat − I·R_esc
            let v_need = m.volts + m.current * self.esc.r;
            let duty = v_need / vb;
            let loss = self.esc.loss(vb, m.current, duty);
            let pl = m.p_elec + loss;
            let (i, v_new) = bat.at_power(pl * self.count as f64 + extra, soc)?;
            out = Some(Operating { rpm, throttle: v_need / v_new, prop: p, motor: m, p_batt: pl, i_batt_total: i, v_batt: v_new, esc_loss: loss });
            if (v_new - vb).abs() < 1e-9 {
                break;
            }
            vb = v_new;
        }
        out
    }

    /// Verilen gaz (0–1) ve uçuş hızında denge devri
    pub fn at_throttle(&self, v: f64, throttle: f64, air: &Air, bat: &Battery, soc: f64, temp: f64, extra: f64) -> Option<Operating> {
        let idle = self.motor.kv * bat.ocv(soc) / self.gear;
        // throttle(rpm) artan; güç yetmezse "çok yüksek" sayılır
        let f = |rpm: f64| self.at_rpm(v, rpm, air, bat, soc, temp, extra);
        // (rüzgârla dönen pervanede frenleme akımı yüzünden yetmiyorsa "çok düşük")
        let e = |c: f64| match f(c) {
            Some(o) => (o.throttle - throttle).min(1.0),
            None => if self.prop.solve(v, c, air).torque < 0.0 { -1.0 } else { 1.0 },
        };
        // Hızlı uçuşta pervane motoru boşta devrinin üstünde çevirebilir
        let mut hi = idle * 1.2;
        while e(hi) < 0.0 {
            hi *= 1.4;
            if hi > idle * 20.0 {
                return None;
            }
        }
        let r = root(e, idle * 1e-3, hi, idle * 1e-8);
        f(r).or_else(|| f(r * (1.0 - 1e-6)))
    }

    /// Hat başına istenen itkiyi [N] veren çalışma noktası ve motor sıcaklığı;
    /// tam gazla bile ulaşılamazsa None. Devir sıcaklığa bağlı değildir, bir kez bulunur.
    pub fn at_thrust(&self, v: f64, thrust: f64, ambient_c: f64, air: &Air, bat: &Battery, soc: f64, extra: f64) -> Option<(Operating, f64)> {
        let hi = self.motor.kv * bat.ocv(soc) / self.gear * 1.2;
        if self.prop.solve(v, hi, air).thrust < thrust {
            return None;
        }
        let r = root(|c| self.prop.solve(v, c, air).thrust - thrust, hi * 1e-3, hi, hi * 1e-9);
        let p = self.prop.solve(v, r, air);
        self.with_heat(v, ambient_c, air, |t| self.electrical(p, r, bat, soc, t, extra)).filter(|o| o.0.throttle <= 1.0 + 1e-6)
    }

    /// Motor sıcaklığıyla tutarlı çözüm: ısı → sıcaklık → direnç, birkaç tur.
    /// Hava akışı: uçuş hızı + pervane indüklenmiş hızı.
    pub fn with_heat(&self, v: f64, ambient_c: f64, air: &Air, f: impl Fn(f64) -> Option<Operating>) -> Option<(Operating, f64)> {
        let a = std::f64::consts::PI * self.prop.diameter.powi(2) / 4.0;
        let heated = |o: &Operating| {
            let vi = (o.prop.thrust.max(0.0) / (2.0 * air.rho * a)).sqrt();
            self.motor.steady_temp(o.motor.heat, v + vi, ambient_c).min(400.0)
        };
        // Sabit nokta T = g(T), kiriş (sekant) adımıyla
        let mut t = ambient_c + 20.0;
        let mut o = f(t)?;
        let mut g = heated(&o);
        let mut n = g;
        for _ in 0..12 {
            if (g - t).abs() < 0.3 {
                break;
            }
            let Some(q) = f(n) else {
                // Batarya bu sıcaklıkta yetmedi: son geçerli noktaya yaklaş
                if (n - t).abs() < 0.3 {
                    return None;
                }
                n = 0.5 * (n + t);
                continue;
            };
            let gn = heated(&q);
            let s = if (n - t).abs() > 1e-9 { ((gn - g) / (n - t)).clamp(-20.0, 0.9) } else { 0.0 };
            (t, o, g) = (n, q, gn);
            n = (t + (g - t) / (1.0 - s)).clamp(ambient_c.min(400.0), 400.0);
        }
        Some((o, t))
    }
}

#[cfg(test)]
mod tests {
    use super::electric::*;
    use super::prop::*;
    use super::*;

    fn air() -> Air {
        Air { rho: 1.225, mu: 1.79e-5, a: 340.3 }
    }
    fn setup(esc_a: f64, s: usize) -> (Drive, Battery) {
        let motor = Motor { name: "".into(), kv: 900.0, rm: 0.08, i0: 0.7, v0: 10.0, i_max: 35.0, p_max: 0.0, mass: 0.09 };
        let prop = Propeller::generic("", 0.254, 0.127, 2, Family::Electric, 1.0);
        let bat = Battery { chemistry: Chemistry::LiPo, series: s, parallel: 1, cell_ah: 5.0, c_rate: 45.0, r_cell: 0.004, mass: 0.0, temp_c: 25.0 };
        (Drive { motor, esc: Esc::typical(esc_a), prop, count: 1, gear: 1.0 }, bat)
    }

    /// Tam gazda motor uçları = batarya − I·R_esc; akımlar eşit, güçler kapanır
    #[test]
    fn full_throttle_includes_esc_drop() {
        let (d, b) = setup(20.0, 4);
        let o = d.at_throttle(0.0, 1.0, &air(), &b, 1.0, 40.0, 0.0).unwrap();
        assert!((o.motor.volts + o.motor.current * d.esc.r - o.v_batt).abs() < 1e-4, "{o:?}");
        let ideal = o.v_batt * o.motor.current * (1.0 + Esc::LOSS) + Esc::IDLE;
        assert!((o.p_batt / ideal - 1.0).abs() < 1e-5);
        assert!((o.p_batt - o.motor.p_elec - o.esc_loss).abs() < 1e-9 && (o.i_batt_total * o.v_batt - o.p_batt).abs() < 1e-6);
        // Bağımsız: emk(rpm) + I(R_m + R_esc) = V_bat, I = Q/kt + I0
        let e = d.motor.emf(o.rpm) + o.motor.current * (d.motor.r_hot(40.0) + d.esc.r);
        assert!((e / o.v_batt - 1.0).abs() < 1e-5);
    }

    /// Pervane motoru boşta devrinin üstünde çevirirken de istenen gaz bulunur;
    /// ESC kaybı hiçbir zaman eksi olmaz
    #[test]
    fn windmilling_throttle_is_honoured() {
        let (mut d, b) = setup(10.0, 2);
        d.motor.kv = 500.0;
        d.motor.rm = 0.3;
        for v in [0.0, 20.0, 45.0, 60.0, 90.0] {
            for th in [0.1, 0.5, 1.0] {
                let o = d.at_throttle(v, th, &air(), &b, 0.6, 40.0, 5.0).unwrap();
                assert!((o.throttle - th).abs() < 1e-5 && o.esc_loss > 0.0, "{v} {th} {o:?}");
            }
        }
    }

    #[test]
    fn thrust_and_throttle_solutions_agree() {
        let (mut d, b) = setup(40.0, 4);
        for gear in [1.0, 2.0] {
            d.gear = gear;
            d.motor.kv = 900.0 * gear;
            for v in [0.0, 15.0] {
                let (o, t) = d.with_heat(v, 15.0, &air(), |t| d.at_throttle(v, 0.6, &air(), &b, 0.6, t, 5.0)).unwrap();
                let (q, u) = d.at_thrust(v, o.prop.thrust, 15.0, &air(), &b, 0.6, 5.0).unwrap();
                assert!((q.rpm / o.rpm - 1.0).abs() < 1e-5 && (q.throttle - 0.6).abs() < 1e-3 && (t - u).abs() < 1.0, "{t} {u} {q:?}");
            }
        }
    }

    #[test]
    fn root_handles_jumps_and_steep_functions() {
        for (r, f) in [(0.3, Box::new(|x: f64| if x < 0.3 { -1.0 } else { 2.0 }) as Box<dyn Fn(f64) -> f64>), (0.999, Box::new(|x: f64| (x / 0.999f64).powi(60) - 1.0)), (1e-3, Box::new(|x: f64| (x / 1e-3).ln()))] {
            assert!((root(f, 1e-6, 1.0, 1e-9) - r).abs() < 1e-8);
        }
    }
}
