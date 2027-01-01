//! Kanat için profil polar tabloları: birkaç Reynolds sayısında yakınsamış
//! viskoz polar noktaları; α'ya ya da (stall öncesi dalda) Cl'ye göre
//! ara değer, Re arasında log-ölçekli doğrusal ara değer.

use crate::airfoil::viscous::{solve_polar, ViscousOptions};
use crate::airfoil::Airfoil;
use crate::bl::closure::{Cal, GBCON};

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
    /// Negatif taraftaki tutunma kaybı; tabloda görülmüyorsa −∞
    pub cl_min: f64,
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
        let opts = ViscousOptions { re, give_up: 4, ..base.clone() };
        let mut t = PolarTable { re, alpha: vec![], cl: vec![], cd: vec![], cm: vec![] };
        // Simetrik profil: yalnız α ≥ 0 çözülür, negatif taraf aynadan. Kuyruk
        // yüzeyleri çoğunlukla negatif Cl'de çalışır; tutunma kaybı orada da bilinir.
        let p = af.normalized().repanel(160).section_props();
        let symmetric = p.max_camber.abs() < 1e-4 && base.xtr_upper == base.xtr_lower;
        let pos: Vec<f64> = alphas.iter().copied().filter(|a| *a >= 0.0).collect();
        let alphas = if symmetric { &pos[..] } else { alphas };
        let mut pts: Vec<(f64, f64, f64, f64)> = vec![];
        let add = |pts: &mut Vec<_>, n: usize, al: &[f64], opts: &ViscousOptions| {
            for (a, r) in al.iter().zip(solve_polar(&af.normalized().repanel(n), al, opts)) {
                if let Ok(r) = r {
                    if r.converged && r.cd > 0.0 {
                        pts.push((*a, r.cl, r.cd, r.cm));
                    }
                }
            }
        };
        add(&mut pts, 160, alphas, &opts);
        // Yakınsama tekil açılarda panellemeye bağlı takılabilir; art arda
        // takılmalar poları erken keserdi ve son nokta Cl max sanılırdı. Henüz
        // tutunma kaybı görülmediyse kalan açılar başka panellemeyle denenir.
        let rest = |pts: &mut Vec<(f64, f64, f64, f64)>| -> Vec<f64> {
            pts.sort_by(|a, b| a.0.total_cmp(&b.0));
            let top = pts.iter().map(|q| q.1).fold(f64::MIN, f64::max);
            match pts.last() {
                Some(l) if l.1 >= top - 0.02 => alphas.iter().copied().filter(|a| *a > l.0).collect(),
                _ => vec![],
            }
        };
        let left = rest(&mut pts);
        // Son iki noktada eğim düşmüşse tepe zaten bulunmuştur
        let k = pts.len();
        let rising = k >= 2 && (pts[k - 1].1 - pts[k - 2].1) / (pts[k - 1].0 - pts[k - 2].0) > 0.06;
        if k >= 3 && left.len() > 1 && rising {
            // Çözülmüş iki açı geriden başlanır ki ilk çözüm tutsun
            let last = pts[pts.len() - 1].0;
            let from: Vec<f64> = alphas.iter().copied().filter(|a| *a >= last - 2.0).collect();
            let mut more = vec![];
            add(&mut more, 190, &from, &opts);
            pts.extend(more.into_iter().filter(|q| q.0 > last));
        }
        // Yüksek kamberli profilde düşük Re'de patlayan kabarcık kalibre sabitle
        // çözülemeyebilir; XFOIL sabitiyle bulunan tam tablo, hiç tablo
        // olmamasından ya da yarıda kesilmiş olandan iyidir.
        let cut = rest(&mut pts).len() > 1 && pts.last().is_some_and(|l| l.0 < 8.0);
        if (pts.len() < 3 || cut) && opts.cffac.gb > GBCON {
            let x = ViscousOptions { cffac: Cal { gb: GBCON, ..opts.cffac }, ..opts.clone() };
            let mut alt = vec![];
            add(&mut alt, 160, alphas, &x);
            if alt.len() > pts.len() {
                pts = alt;
            }
        }
        t = PolarTable::from_points(t.re, &pts);
        if symmetric {
            let pts: Vec<_> = (0..t.alpha.len())
                .flat_map(|i| {
                    let (a, l, d, m) = (t.alpha[i], t.cl[i], t.cd[i], t.cm[i]);
                    if a == 0.0 { vec![(0.0, 0.0, d, 0.0)] } else { vec![(a, l, d, m), (-a, -l, d, -m)] }
                })
                .collect();
            t = PolarTable::from_points(re, &pts);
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
        self.peak(&(self.i_zero()..self.cl.len()).collect::<Vec<_>>(), 1.0).unwrap_or(self.cl.len() - 1)
    }

    /// Negatif taraftaki aynı nokta; tablo stall'dan önce bitiyorsa None
    fn i_min(&self) -> Option<usize> {
        // Tablo −8°'nin ötesinde bitiyorsa çözücü orada bırakmıştır: uç, sınırdır
        // (pozitif tarafta da öyle); −6°'de biten tarama ise hiçbir şey söylemez.
        self.peak(&(0..=self.i_zero()).rev().collect::<Vec<_>>(), -1.0).or((self.alpha[0] <= -8.0 && self.cl[0] < 0.0).then_some(0))
    }

    /// `path` boyunca sg·Cl'nin tutunma kaybı tepesi (son nokta sayılmaz)
    fn peak(&self, path: &[usize], sg: f64) -> Option<usize> {
        let c: Vec<f64> = path.iter().map(|&i| sg * self.cl[i]).collect();
        (0..c.len().saturating_sub(1)).find(|&i| {
            let later = c[i + 1..].iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            c[i + 1] <= c[i] && c[i] > 0.0 && later <= 1.05 * c[i]
        }).map(|i| path[i])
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
        let lo = self.i_min();
        Coef { cl, cd, cm, cl_max: self.cl[im], cl_min: lo.map_or(f64::NEG_INFINITY, |i| self.cl[i]), clipped: c1, stalled: a > self.alpha[im] || lo.is_some_and(|i| a < self.alpha[i]) }
    }

    /// Stall öncesi dalda (Cl_max'a kadar, Cl artan) Cl'ye göre Cd ve Cm.
    pub fn at_cl(&self, cl: f64) -> Coef {
        let im = self.i_max();
        // Kullanılan dal: α ≈ 0'dan iki yana, Cl'yi kesin artıran noktalar
        // (yerel kırık atlanır; dal bütün kalır)
        let z = self.i_zero().min(im);
        let mut k = vec![z];
        let lo = self.i_min();
        for i in (lo.unwrap_or(0).min(z)..z).rev() {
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
        let cl_min = lo.map_or(f64::NEG_INFINITY, |i| self.cl[i]);
        Coef { cl, cd, cm, cl_max: self.cl[im], cl_min, clipped: c1 && cl < xs[0], stalled: cl > self.cl[im] || cl < cl_min }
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
            cl_min: mix_min(a.cl_min, b.cl_min, w),
            clipped: a.clipped || b.clipped,
            stalled: a.stalled || b.stalled,
        }
    }

    pub fn at_alpha(&self, re: f64, a: f64) -> Coef {
        self.blend(re, |t| t.at_alpha(a))
    }

    pub fn at_cl(&self, re: f64, cl: f64) -> Coef {
        let mut c = self.blend(re, |t| t.at_cl(cl));
        c.stalled = cl > c.cl_max || cl < c.cl_min;
        c
    }
}

/// Bilinmeyen (−∞) alt sınır karışımda da bilinmez kalır (∞ − ∞ = NaN olmasın)
fn mix_min(a: f64, b: f64, w: f64) -> f64 {
    if a.is_finite() && b.is_finite() { a + w * (b - a) } else { f64::NEG_INFINITY }
}

/// İki bölümün katsayılarını açıklık ağırlığıyla karıştır.
pub fn mix(a: Coef, b: Coef, w: f64) -> Coef {
    Coef {
        cl: a.cl + w * (b.cl - a.cl),
        cd: a.cd + w * (b.cd - a.cd),
        cm: a.cm + w * (b.cm - a.cm),
        cl_max: a.cl_max + w * (b.cl_max - a.cl_max),
        cl_min: mix_min(a.cl_min, b.cl_min, w),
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

    /// Negatif Cl'de çalışan kuyruk: stall orada da görülür, dal stall sonrası
    /// noktalara kaçmaz; tablo stall'dan önce bitiyorsa alt sınır bilinmez.
    #[test]
    fn negative_side_stall() {
        let half = [(0.0, 0.0, 0.010), (4.0, 0.43, 0.012), (8.0, 0.82, 0.020), (10.0, 0.95, 0.030), (12.0, 0.90, 0.070), (14.0, 0.96, 0.120)];
        let pts: Vec<_> = half.iter().flat_map(|&(a, l, d)| [(a, l, d, 0.0), (-a, -l, d, 0.0)]).collect();
        let t = PolarTable::from_points(1e5, &pts);
        let (n, p) = (t.at_cl(-0.8), t.at_cl(0.8));
        assert!(!n.stalled && (n.cd - p.cd).abs() < 1e-12 && (n.cl_min + 0.95).abs() < 1e-12, "{n:?}");
        assert!(t.at_cl(-1.2).stalled && (t.at_cl(-1.2).cd - 0.030).abs() < 1e-12 && t.at_alpha(-13.0).stalled);
        let c = lin(1e6, 0.006).at_cl(-0.3);
        assert!(!c.stalled && c.cl_min == f64::NEG_INFINITY);
        let s = PolarSet::new(vec![lin(1e5, 0.012), lin(1e6, 0.006)]).unwrap();
        assert!(!s.at_cl(3e5, -0.3).cl_min.is_nan());
    }

    /// Olağandışı tablolar: 0 çevresi boş, hep negatif Cl, tek yönlü
    #[test]
    fn odd_tables_stay_finite() {
        let mk = |p: &[(f64, f64)]| PolarTable::from_points(1e5, &p.iter().map(|&(a, l)| (a, l, 0.01 + 0.01 * l * l, 0.0)).collect::<Vec<_>>());
        for t in [
            mk(&[(5.0, 1.4), (6.0, 1.5), (9.0, 1.7), (12.0, 1.6)]),
            mk(&[(-6.0, -1.1), (-5.0, -1.0), (-4.0, -0.9)]),
            mk(&[(-6.0, -0.9), (-2.0, -0.5), (0.0, -0.3), (3.0, -0.05)]),
            mk(&[(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)]),
            mk(&[(-3.0, 0.4), (0.0, 0.7), (3.0, 1.0), (4.0, 0.98), (5.0, 1.2), (8.0, 1.1)]),
        ] {
            for cl in [-2.0, -0.4, 0.0, 0.5, 1.45, 3.0] {
                let c = t.at_cl(cl);
                assert!(c.cd.is_finite() && c.cm.is_finite() && c.cl_max.is_finite(), "{cl} {c:?}");
            }
        }
        // Hep negatif Cl'li kısmî tablo: en yüksek nokta stall değil, uç
        assert!((mk(&[(-6.0, -0.9), (-2.0, -0.5), (0.0, -0.3), (3.0, -0.05)]).at_cl(-0.4).cl_max + 0.05).abs() < 1e-12);
    }

    /// E423, Re 1.5e5: α −2…4° yakınsamıyor; erken vazgeçme bütün poları
    /// siliyordu ("no converged polar points").
    #[test]
    fn give_up_still_finds_a_start() {
        let af = crate::airfoil::db::get("e423").unwrap().airfoil();
        let al: Vec<f64> = (0..=9).map(|a| 2.0 * a as f64 - 2.0).collect();
        let t = PolarTable::build(&af, 1.5e5, &ViscousOptions::new(1.5e5), &al).expect("tablo");
        assert!(t.alpha.len() >= 5 && t.at_cl(1.6).cl_max > 1.75, "{t:?}");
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
