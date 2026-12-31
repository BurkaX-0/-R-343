//! Kanat için profil polar tabloları: birkaç Reynolds sayısında yakınsamış
//! viskoz polar noktaları; α'ya ya da (stall öncesi dalda) Cl'ye göre
//! ara değer, Re arasında log-ölçekli doğrusal ara değer.

use crate::airfoil::viscous::{solve_polar, ViscousOptions};
use crate::airfoil::Airfoil;

#[derive(Debug, Clone)]
pub struct PolarTable {
    pub re: f64,
    pub alpha: Vec<f64>,
    pub cl: Vec<f64>,
    pub cd: Vec<f64>,
    pub cm: Vec<f64>,
}

/// Bir sorgunun sonucu; `clipped`: tablo aralığı dışında (uca kenetlendi),
/// `stalled`: istenen Cl, Cl_max'ın üstünde.
#[derive(Debug, Clone, Copy, Default)]
pub struct Coef {
    pub cl: f64,
    pub cd: f64,
    pub cm: f64,
    pub cl_max: f64,
    pub clipped: bool,
    pub stalled: bool,
}

fn lerp(x: &[f64], y: &[f64], v: f64) -> (f64, bool) {
    let n = x.len();
    if v <= x[0] {
        return (y[0], v < x[0] - 1e-9);
    }
    if v >= x[n - 1] {
        return (y[n - 1], v > x[n - 1] + 1e-9);
    }
    let i = x.partition_point(|&q| q <= v).clamp(1, n - 1);
    let t = (v - x[i - 1]) / (x[i] - x[i - 1]);
    (y[i - 1] + t * (y[i] - y[i - 1]), false)
}

impl PolarTable {
    /// Yakınsamış noktalardan tablo (en az 3 nokta gerekir).
    pub fn build(af: &Airfoil, re: f64, base: &ViscousOptions, alphas: &[f64]) -> Option<PolarTable> {
        let foil = af.normalized().repanel(160);
        let opts = ViscousOptions { re, give_up: 2, ..base.clone() };
        let mut t = PolarTable { re, alpha: vec![], cl: vec![], cd: vec![], cm: vec![] };
        for (a, r) in alphas.iter().zip(solve_polar(&foil, alphas, &opts)) {
            if let Ok(r) = r {
                if r.converged && r.cd > 0.0 {
                    t.alpha.push(*a);
                    t.cl.push(r.cl);
                    t.cd.push(r.cd);
                    t.cm.push(r.cm);
                }
            }
        }
        (t.alpha.len() >= 3).then_some(t)
    }

    /// Verilen noktalardan (test ve sentetik polarlar için)
    pub fn from_points(re: f64, pts: &[(f64, f64, f64, f64)]) -> PolarTable {
        let mut p = pts.to_vec();
        p.sort_by(|a, b| a.0.total_cmp(&b.0));
        PolarTable { re, alpha: p.iter().map(|q| q.0).collect(), cl: p.iter().map(|q| q.1).collect(), cd: p.iter().map(|q| q.2).collect(), cm: p.iter().map(|q| q.3).collect() }
    }

    /// Tutunma kaybı noktası: α'nın 0'a en yakın olduğu noktadan yukarı
    /// giderken, sonrasında %5'ten fazla aşılmayan ilk yerel Cl tepesi. Stall
    /// sonrası küçük dalgalanma (1.31, 1.30, 1.33) tepeyi ileri taşımaz;
    /// düşük Re'de kabarcık kaynaklı çukurlar da stall sayılmaz.
    fn i_max(&self) -> usize {
        let n = self.cl.len();
        let i0 = self.i_zero();
        (i0..n)
            .find(|&i| {
                let later = self.cl[i + 1..].iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                (i + 1 == n || self.cl[i + 1] <= self.cl[i]) && later <= self.cl[i] + 0.05 * self.cl[i].abs()
            })
            .unwrap_or(n - 1)
    }

    fn i_zero(&self) -> usize {
        (0..self.alpha.len()).min_by(|&a, &b| self.alpha[a].abs().total_cmp(&self.alpha[b].abs())).unwrap()
    }

    pub fn at_alpha(&self, a: f64) -> Coef {
        let (mut cl, c1) = lerp(&self.alpha, &self.cl, a);
        // Aralık dışında Cl uç eğimiyle doğrusal uzatılır (yineleme türevi
        // sıfır görmesin); sonuç `clipped` ile işaretli kalır.
        let n = self.alpha.len();
        if c1 {
            let (i, j) = if a < self.alpha[0] { (0, 1) } else { (n - 2, n - 1) };
            let k = (self.cl[j] - self.cl[i]) / (self.alpha[j] - self.alpha[i]);
            let e = if a < self.alpha[0] { 0 } else { n - 1 };
            cl = self.cl[e] + k * (a - self.alpha[e]);
        }
        let (cd, _) = lerp(&self.alpha, &self.cd, a);
        let (cm, _) = lerp(&self.alpha, &self.cm, a);
        let im = self.i_max();
        Coef { cl, cd, cm, cl_max: self.cl[im], clipped: c1, stalled: a > self.alpha[im] }
    }

    /// Stall öncesi dalda (Cl_max'a kadar, Cl artan) Cl'ye göre Cd ve Cm.
    pub fn at_cl(&self, cl: f64) -> Coef {
        let im = self.i_max();
        // Kullanılan dal: α ≈ 0'dan iki yana, Cl'yi kesin artıran noktalar
        // (yerel kırık atlanır; dal bütün kalır)
        let z = self.i_zero().min(im);
        let mut k = vec![z];
        for i in (0..z).rev() {
            if self.cl[i] < self.cl[*k.last().unwrap()] {
                k.push(i);
            }
        }
        k.reverse();
        for i in z + 1..=im {
            if self.cl[i] > self.cl[*k.last().unwrap()] {
                k.push(i);
            }
        }
        let pick = |v: &[f64]| k.iter().map(|&i| v[i]).collect::<Vec<f64>>();
        let (xs, ds, ms) = (&pick(&self.cl)[..], &pick(&self.cd)[..], &pick(&self.cm)[..]);
        let (cd, c1) = lerp(xs, ds, cl);
        let (cm, _) = lerp(xs, ms, cl);
        Coef { cl, cd, cm, cl_max: self.cl[im], clipped: c1 && cl < xs[0], stalled: cl > self.cl[im] }
    }
}

/// Bir profilin farklı Re'lerdeki tabloları (Re artan).
#[derive(Debug, Clone)]
pub struct PolarSet {
    pub tables: Vec<PolarTable>,
}

impl PolarSet {
    pub fn new(mut tables: Vec<PolarTable>) -> Option<PolarSet> {
        if tables.is_empty() {
            return None;
        }
        tables.sort_by(|a, b| a.re.total_cmp(&b.re));
        Some(PolarSet { tables })
    }

    fn blend(&self, re: f64, f: impl Fn(&PolarTable) -> Coef) -> Coef {
        let t = &self.tables;
        if t.len() == 1 || re <= t[0].re {
            return f(&t[0]);
        }
        if re >= t[t.len() - 1].re {
            return f(&t[t.len() - 1]);
        }
        let i = t.partition_point(|q| q.re <= re).clamp(1, t.len() - 1);
        let w = (re.ln() - t[i - 1].re.ln()) / (t[i].re.ln() - t[i - 1].re.ln());
        let (a, b) = (f(&t[i - 1]), f(&t[i]));
        Coef {
            cl: a.cl + w * (b.cl - a.cl),
            cd: a.cd + w * (b.cd - a.cd),
            cm: a.cm + w * (b.cm - a.cm),
            cl_max: a.cl_max + w * (b.cl_max - a.cl_max),
            clipped: a.clipped || b.clipped,
            stalled: a.stalled || b.stalled,
        }
    }

    pub fn at_alpha(&self, re: f64, a: f64) -> Coef {
        self.blend(re, |t| t.at_alpha(a))
    }

    pub fn at_cl(&self, re: f64, cl: f64) -> Coef {
        let mut c = self.blend(re, |t| t.at_cl(cl));
        c.stalled = cl > c.cl_max;
        c
    }
}

/// İki bölümün katsayılarını açıklık ağırlığıyla karıştır.
pub fn mix(a: Coef, b: Coef, w: f64) -> Coef {
    Coef {
        cl: a.cl + w * (b.cl - a.cl),
        cd: a.cd + w * (b.cd - a.cd),
        cm: a.cm + w * (b.cm - a.cm),
        cl_max: a.cl_max + w * (b.cl_max - a.cl_max),
        clipped: a.clipped || b.clipped,
        stalled: a.stalled || b.stalled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// NACA 2412, Re 2.7e5: stall sonrası 1.31/1.30/1.33 dalgalanması eskiden
    /// bütün Cl'leri 16°'nin Cd'sine (0.073) kenetliyordu.
    #[test]
    fn post_stall_wiggle_does_not_hijack_drag_branch() {
        let p = [(-2.0, 0.02, 0.0094), (0.0, 0.24, 0.0083), (2.0, 0.52, 0.0090), (4.0, 0.71, 0.0103), (8.0, 1.04, 0.0167), (12.0, 1.24, 0.0337), (14.0, 1.31, 0.0472), (15.0, 1.308, 0.0585), (16.0, 1.30, 0.0728), (17.0, 1.33, 0.0801), (18.0, 1.25, 0.1078)];
        let t = PolarTable::from_points(2.7e5, &p.map(|(a, l, d)| (a, l, d, -0.05)));
        let c = t.at_cl(0.4);
        assert!(c.cd > 0.008 && c.cd < 0.0092 && !c.clipped, "{c:?}");
        assert!((c.cl_max - 1.31).abs() < 1e-9);
        // Doğrusal bölgedeki küçük kırık dalı kesmez
        let q = [(-2.0, -0.2, 0.012), (0.0, 0.0, 0.010), (2.0, 0.3, 0.011), (3.0, 0.29, 0.012), (4.0, 0.5, 0.013), (9.0, 1.0, 0.03), (10.0, 0.8, 0.08)];
        let t = PolarTable::from_points(1e5, &q.map(|(a, l, d)| (a, l, d, 0.0)));
        assert!((t.at_cl(0.0).cd - 0.010).abs() < 1e-12 && (t.at_cl(0.0).cl_max - 1.0).abs() < 1e-12);
    }

    fn lin(re: f64, cd0: f64) -> PolarTable {
        // Cl = 0.1(α+2) 10°'ye kadar, sonra düşüş; Cd = cd0 + 0.01Cl²
        let pts: Vec<(f64, f64, f64, f64)> = (-6..=16)
            .map(|a| {
                let a = a as f64;
                let cl = if a <= 10.0 { 0.1 * (a + 2.0) } else { 1.2 - 0.05 * (a - 10.0) };
                (a, cl, cd0 + 0.01 * cl * cl, -0.05)
            })
            .collect();
        PolarTable::from_points(re, &pts)
    }

    #[test]
    fn interpolation_and_stall() {
        let t = lin(1e6, 0.006);
        let c = t.at_cl(0.5);
        assert!((c.cd - 0.0085).abs() < 1e-12 && !c.stalled);
        assert!(t.at_cl(1.3).stalled);
        let c = t.at_alpha(12.0);
        assert!(c.stalled && (c.cl - 1.1).abs() < 1e-12);
        let s = PolarSet::new(vec![lin(1e5, 0.012), lin(1e6, 0.006)]).unwrap();
        // log-ortası Re (√1e11): Cd0 ortalama
        let c = s.at_cl(3.162_277_66e5, 0.0);
        assert!((c.cd - 0.009).abs() < 1e-6, "{}", c.cd);
    }
}
