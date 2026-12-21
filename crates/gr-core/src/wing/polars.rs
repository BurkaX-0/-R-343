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
        let opts = ViscousOptions { re, ..base.clone() };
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

    fn i_max(&self) -> usize {
        (0..self.cl.len()).max_by(|&a, &b| self.cl[a].total_cmp(&self.cl[b])).unwrap()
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
        // Cl_max'tan geriye doğru Cl azalırken monoton kalan kısım
        let mut i0 = im;
        while i0 > 0 && self.cl[i0 - 1] < self.cl[i0] {
            i0 -= 1;
        }
        let (xs, ds, ms) = (&self.cl[i0..=im], &self.cd[i0..=im], &self.cm[i0..=im]);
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
