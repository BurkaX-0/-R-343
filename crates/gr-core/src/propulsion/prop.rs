//! Pervane: pala elemanı–girdap kuramı (Drela, *QPROP Formulation*, 2006).
//! Her kesitte tek bilinmeyen ψ ile sirkülasyon dengesi çözülür; durağan
//! hâl (V = 0) ve rüzgâr değirmeni için de aynı denklem geçerlidir.

use std::f64::consts::PI;

/// Pala kesiti
#[derive(Debug, Clone, Copy)]
pub struct Station {
    /// r/R
    pub r: f64,
    /// c/R
    pub c: f64,
    /// Geometrik kurma açısı [°]
    pub beta: f64,
}

/// Küçük pervane kesitinin basitleştirilmiş poları. Cd, Re ile ölçeklenir.
#[derive(Debug, Clone, Copy)]
pub struct Section {
    pub cl0: f64,
    /// 1/rad
    pub cla: f64,
    pub cl_min: f64,
    pub cl_max: f64,
    /// Re_ref'teki en küçük Cd ve o noktadaki Cl
    pub cd0: f64,
    pub cd2: f64,
    pub cl_cd0: f64,
    pub re_ref: f64,
    pub re_exp: f64,
    /// Dönme kaynaklı stall gecikmesi: Cl max × (1 + delay·(c/r)²) (Snel biçimi)
    pub delay: f64,
    /// Stall sonrası taşıma genliği: Cl = plate·sin α·cos α
    pub plate: f64,
}

impl Section {
    /// (Cl, Cd). Tutunma kaybından sonra düz levha davranışına yumuşak geçiş.
    pub fn coef(&self, alpha: f64, re: f64, mach: f64, c_r: f64) -> (f64, f64) {
        let pg = 1.0 / (1.0 - mach.min(0.85).powi(2)).sqrt();
        // Düşük Re'de Cl max azalır
        let k = (re.max(1e3) / self.re_ref).powf(0.12).clamp(0.6, 1.25);
        let (hi, lo) = (self.cl_max * k * (1.0 + self.delay * (c_r * c_r).min(1.0)), self.cl_min * k);
        let lin = (self.cl0 + self.cla * alpha) * pg;
        // α'yı tutunma kaybı açılarına göre harmanla (sigmoid, ~3° genişlik)
        let (a_hi, a_lo) = ((hi / pg - self.cl0) / self.cla, (lo / pg - self.cl0) / self.cla);
        let w = 0.035;
        let s = 1.0 / (1.0 + (-(alpha - a_hi) / w).exp()) + 1.0 / (1.0 + ((alpha - a_lo) / w).exp());
        let s = s.clamp(0.0, 1.0);
        let (sa, ca) = alpha.sin_cos();
        // Dönen palada tutunma kaybı sonrası (sonlu kanat) düz levha
        let plate = (self.plate * sa * ca, 0.03 + 1.6 * sa * sa);
        let att = lin.clamp(lo * 1.15, hi * 1.15);
        let cd = (self.cd0 + self.cd2 * (att - self.cl_cd0).powi(2)) * (re.max(1e3) / self.re_ref).powf(self.re_exp);
        (att + s * (plate.0 - att), cd + s * (plate.1 - cd).max(0.0))
    }
}

/// Pala ailesi: kiriş ve kurma açısı biçimi + kalibre edilmiş kesit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// İnce elektrik pervanesi (APC E sınıfı)
    Electric,
    /// Geniş palalı yavaş uçuş / multirotor pervanesi (APC SF sınıfı)
    SlowFly,
}

/// Kesit sabitleri UIUC ölçümlerine uydurulmuştur (examples/prop_fit.rs):
/// Electric APC E 10x5 ve 10x7'ye, SlowFly yalnız APC SF 10x4.7'ye. Etkin
/// değerlerdir (düşük Re'de dönen pala), iki boyutlu profil verisi değildir.
pub const ELECTRIC_SECTION: Section = Section { cl0: 0.3242, cla: 6.871, cl_min: -0.7, cl_max: 1.679, cd0: 0.0250, cd2: 0.0486, cl_cd0: 0.467, re_ref: 7.0e4, re_exp: -0.291, delay: 0.0, plate: 4.31 };
pub const SLOWFLY_SECTION: Section = Section { cl0: 0.7375, cla: 6.227, cl_min: -0.7, cl_max: 1.789, cd0: 0.0204, cd2: 0.0413, cl_cd0: 0.525, re_ref: 7.0e4, re_exp: 0.0, delay: 0.0, plate: 1.9 };

/// (r/R, c/R, ölçülen β − atan(hatve/2πr) [°]); UIUC geometri ölçümlerinden
const ELECTRIC_SHAPE: [(f64, f64, f64); 18] = [(0.15, 0.127, -9.76), (0.2, 0.1475, 0.59), (0.25, 0.17, 1.29), (0.3, 0.1845, 1.06), (0.35, 0.1925, 0.76), (0.4, 0.1955, 0.42), (0.45, 0.1945, 0.36), (0.5, 0.189, 0.4), (0.55, 0.1805, 0.48), (0.6, 0.169, 0.64), (0.65, 0.1555, 0.73), (0.7, 0.1405, 0.87), (0.75, 0.1245, 1.02), (0.8, 0.1085, 1.17), (0.85, 0.093, 1.19), (0.9, 0.079, 0.93), (0.95, 0.057, 0.25), (1.0, 0.035, -0.51)];
const SLOWFLY_SHAPE: [(f64, f64, f64); 18] = [(0.15, 0.109, -23.81), (0.2, 0.132, -12.9), (0.25, 0.156, -6.25), (0.3, 0.176, -2.39), (0.35, 0.193, -0.36), (0.4, 0.206, 0.5), (0.45, 0.216, 0.61), (0.5, 0.223, 0.4), (0.55, 0.226, 0.11), (0.6, 0.225, -0.18), (0.65, 0.219, -0.45), (0.7, 0.21, -0.7), (0.75, 0.197, -1.01), (0.8, 0.179, -1.27), (0.85, 0.157, -1.62), (0.9, 0.13, -2.17), (0.95, 0.087, -2.8), (1.0, 0.042, -3.47)];

#[derive(Debug, Clone)]
pub struct Propeller {
    pub name: String,
    /// [m]
    pub diameter: f64,
    /// Nominal hatve [m]
    pub pitch: f64,
    pub blades: usize,
    pub stations: Vec<Station>,
    pub section: Section,
    /// Ölçülmüş (J, CT, CP) tablosu; varsa pala elemanı yerine kullanılır
    pub table: Option<Vec<[f64; 3]>>,
    /// Durağan ölçümle kalibrasyon: güç çarpanı
    pub k_power: f64,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PropPoint {
    /// [N], [N·m], [W]
    pub thrust: f64,
    pub torque: f64,
    pub power: f64,
    pub ct: f64,
    pub cp: f64,
    pub j: f64,
    pub eta: f64,
    /// 0.75R'de Re ve uçta Mach
    pub re75: f64,
    pub tip_mach: f64,
    /// Tutunma kaybındaki pala alanı oranı
    pub stalled: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Air {
    pub rho: f64,
    pub mu: f64,
    pub a: f64,
}

impl Propeller {
    /// Yalnız çap × hatveden pala; `width` kiriş dağılımını ölçekler.
    pub fn generic(name: &str, diameter: f64, pitch: f64, blades: usize, family: Family, width: f64) -> Propeller {
        let (shape, section) = match family {
            Family::Electric => (&ELECTRIC_SHAPE, ELECTRIC_SECTION),
            Family::SlowFly => (&SLOWFLY_SHAPE, SLOWFLY_SECTION),
        };
        let stations = shape
            .iter()
            .map(|&(r, c, d)| Station { r, c: c * width, beta: (pitch / (PI * r * diameter)).atan().to_degrees() + d })
            .collect();
        Propeller { name: name.into(), diameter, pitch, blades, stations, section, table: None, k_power: 1.0 }
    }

    /// Bir durağan ölçüme (devir, itki N, mil gücü W) uydur: kurma açısı
    /// kaydırılıp itki, güç çarpanıyla CP eşitlenir. Kayma (derece) döner.
    pub fn calibrate(&mut self, rpm: f64, thrust: f64, power: f64, air: &Air) -> Option<f64> {
        let base = self.stations.clone();
        let mut shifted = |d: f64| {
            self.stations = base.iter().map(|s| Station { beta: s.beta + d, ..*s }).collect();
            self.k_power = 1.0;
            self.solve(0.0, rpm, air)
        };
        // Durağan itki, stall'a dek kurma açısıyla artar: aralıkta ilk kesişim
        let mut lo = -8.0;
        let mut hi = f64::NAN;
        for i in 0..=64 {
            let d = -8.0 + 0.25 * i as f64;
            if shifted(d).thrust >= thrust {
                hi = d;
                break;
            }
            lo = d;
        }
        if !hi.is_finite() || hi == -8.0 {
            self.stations = base;
            self.k_power = 1.0;
            return None;
        }
        for _ in 0..40 {
            let c = 0.5 * (lo + hi);
            if shifted(c).thrust < thrust { lo = c } else { hi = c }
        }
        let r = shifted(hi);
        // Momentum kuramının alt sınırından az güç ölçüm/birim hatasıdır
        let ideal = thrust.powf(1.5) / (2.0 * air.rho * PI * self.diameter.powi(2) / 4.0).sqrt();
        if power > 0.0 && (power < ideal || r.power <= 0.0) {
            self.stations = base;
            self.k_power = 1.0;
            return None;
        }
        if power > 0.0 {
            self.k_power = power / r.power;
        }
        Some(hi)
    }

    fn at(&self, r: f64) -> (f64, f64) {
        let s = &self.stations;
        let i = s.partition_point(|q| q.r <= r).clamp(1, s.len() - 1);
        let t = ((r - s[i - 1].r) / (s[i].r - s[i - 1].r)).clamp(0.0, 1.0);
        (s[i - 1].c + t * (s[i].c - s[i - 1].c), (s[i - 1].beta + t * (s[i].beta - s[i - 1].beta)).to_radians())
    }

    /// `v` eksenel hız [m/s], `rpm` devir
    pub fn solve(&self, v: f64, rpm: f64, air: &Air) -> PropPoint {
        let n = rpm / 60.0;
        if !(n > 1e-6) {
            return PropPoint::default();
        }
        if let Some(t) = &self.table {
            return self.from_table(t, v, n, air);
        }
        let om = 2.0 * PI * n;
        let rt = self.diameter / 2.0;
        let b = self.blades as f64;
        let (r0, m) = (self.stations[0].r, 28);
        let (mut t, mut q, mut st, mut ar) = (0.0, 0.0, 0.0, 0.0);
        let mut re75 = 0.0;
        for k in 0..m {
            // Uca sıklaşan kosinüs istasyonları
            let e = |i: usize| r0 + (1.0 - r0) * (0.5 * PI * i as f64 / m as f64).sin();
            let (x0, x1) = (e(k), e(k + 1));
            let x = 0.5 * (x0 + x1);
            let (c, beta) = self.at(x);
            let (r, c, dr) = (x * rt, c * rt, (x1 - x0) * rt);
            let (ua, ut) = (v, om * r);
            let u = ua.hypot(ut);
            let eval = |psi: f64| {
                let (s, co) = psi.sin_cos();
                let (wa, wt) = (0.5 * (ua + u * s), 0.5 * (ut + u * co));
                let (vt, w) = (ut - wt, wa.hypot(wt));
                let lam = (x * wa / wt.max(1e-9)).max(1e-4);
                let f = 0.5 * b * (1.0 - x) / lam;
                let tip = 2.0 / PI * (-f).exp().min(1.0).acos();
                let g = vt * 4.0 * PI * r / b * tip * (1.0 + (4.0 * lam / (PI * b * x)).powi(2)).sqrt();
                let al = beta - wa.atan2(wt);
                let re = air.rho * w * c / air.mu;
                let (cl, cd) = self.section.coef(al, re, w / air.a, c / r);
                (g - 0.5 * w * c * cl, wa, wt, w, cl, cd, g, re)
            };
            // ψ₀: indüklenmiş hız yok. Akış açısı φ = (ψ + ψ₀)/2 olduğundan taşımanın
            // sıfırlandığı ψ bellidir ve kök bu ikisinin arasındadır. Stall yakınında
            // birden çok kök olabilir: sıfır taşımadan başlayıp ilk kök (en küçük
            // hücum açısı, tutunmuş akış) alınır; böylece dal J ile sıçramaz.
            let p0 = ua.atan2(ut);
            let dp = 2.0 * (beta + self.section.cl0 / self.section.cla - p0);
            let dp = dp + 0.04 * dp.signum();
            let (mut a, mut z) = (p0 + dp, p0 + dp);
            let f0 = eval(z).0;
            let mut ok = false;
            for i in 1..=14 {
                z = p0 + dp * (1.0 - i as f64 / 14.0);
                if eval(z).0 * f0 <= 0.0 {
                    ok = true;
                    break;
                }
                a = z;
            }
            let psi = if ok { super::root(|q| eval(q).0, a.min(z), a.max(z), 1e-10) } else { p0 };
            let (_, wa, wt, w, cl, cd, _, re) = eval(psi);
            let (sp, cp) = (wa / w, wt / w);
            let dl = 0.5 * air.rho * w * w * c * dr * b;
            t += dl * (cl * cp - cd * sp);
            q += dl * (cl * sp + cd * cp) * r;
            ar += c * dr;
            if beta - wa.atan2(wt) > (self.section.cl_max - self.section.cl0) / self.section.cla {
                st += c * dr;
            }
            if x0 <= 0.75 && x1 > 0.75 {
                re75 = re;
            }
        }
        let d = self.diameter;
        let q = q * self.k_power;
        let power = q * om;
        PropPoint {
            thrust: t,
            torque: q,
            power,
            ct: t / (air.rho * n * n * d.powi(4)),
            cp: power / (air.rho * n.powi(3) * d.powi(5)),
            j: v / (n * d),
            eta: if power > 1e-12 && t > 0.0 { t * v / power } else { 0.0 },
            re75,
            tip_mach: (om * rt).hypot(v) / air.a,
            stalled: st / ar,
        }
    }

    /// J aralığı dışında uç eğimiyle uzatılmaz: J_max üstünde son iki noktanın
    /// doğrusu (rüzgâr değirmenine geçiş için), altında ilk satır.
    fn from_table(&self, t: &[[f64; 3]], v: f64, n: f64, air: &Air) -> PropPoint {
        let d = self.diameter;
        let j = v / (n * d);
        let m = t.len();
        let i = t.partition_point(|q| q[0] <= j).clamp(1, m - 1);
        let f = ((j - t[i - 1][0]) / (t[i][0] - t[i - 1][0])).max(if i == 1 { 0.0 } else { f64::NEG_INFINITY });
        // Tablo sonunun ötesinde CT artamaz (son satırların ölçüm gürültüsü)
        let dct = t[i][1] - t[i - 1][1];
        let ct = if f > 1.0 { t[i][1] + (f - 1.0) * dct.min(0.0) } else { t[i - 1][1] + f * dct };
        let cp = (t[i - 1][2] + f * (t[i][2] - t[i - 1][2])).max(0.0) * self.k_power;
        let power = cp * air.rho * n.powi(3) * d.powi(5);
        let thrust = ct * air.rho * n * n * d.powi(4);
        let om = 2.0 * PI * n;
        PropPoint { thrust, torque: power / om, power, ct, cp, j, eta: if ct > 0.0 && cp > 1e-9 { j * ct / cp } else { 0.0 }, re75: 0.0, tip_mach: (om * d / 2.0).hypot(v) / air.a, stalled: 0.0 }
    }

    /// UIUC (J CT CP eta) ya da benzeri sütunlu metin, tek devir; en az 3 satır.
    /// Başlıkta J, CT ve CP adları varsa sütunlar ona göre seçilir (APC
    /// dosyalarında V ilk sütundur). Birden çok başlık = çok devirli dosya: None.
    pub fn parse_table(text: &str) -> Option<Vec<[f64; 3]>> {
        let mut col = [0, 1, 2];
        let mut heads = 0;
        for l in text.lines() {
            let w: Vec<String> = l.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|s| !s.is_empty()).map(|s| s.to_lowercase()).collect();
            let at = |k: &str| w.iter().position(|s| s == k);
            if let (Some(j), Some(t), Some(p)) = (at("j"), at("ct"), at("cp")) {
                col = [j, t, p];
                heads += 1;
            }
        }
        if heads > 1 {
            return None;
        }
        let mut t: Vec<[f64; 3]> = number_rows(text)
            .into_iter()
            .filter_map(|v| {
                let r = [*v.get(col[0])?, *v.get(col[1])?, *v.get(col[2])?];
                (r.iter().all(|x| x.is_finite()) && (0.0..3.0).contains(&r[0]) && r[1].abs() < 1.0 && (0.0..1.0).contains(&r[2])).then_some(r)
            })
            .collect();
        t.sort_by(|a, b| a[0].total_cmp(&b[0]));
        t.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-6);
        (t.len() >= 3).then_some(t)
    }
}

/// Metnin sayıyla başlayan satırları. Hiç nokta yokken sayılar boşluk ya da ';'
/// ile ayrılmışsa virgül ondalık ayırıcıdır (Türkçe Excel).
pub fn number_rows(text: &str) -> Vec<Vec<f64>> {
    let dec = !text.contains('.') && text.lines().any(|l| l.contains(',') && l.trim().contains([' ', '\t', ';']) && !l.contains(", "));
    text.lines()
        .map(|l| {
            let l = if dec { l.replace(',', ".") } else { l.to_string() };
            l.split([' ', '\t', ',', ';']).filter(|s| !s.is_empty()).map_while(|s| s.parse().ok()).collect::<Vec<f64>>()
        })
        .filter(|v| !v.is_empty())
        .collect()
}
