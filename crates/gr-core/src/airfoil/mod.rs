//! Profil (airfoil) geometrisi.
//!
//! Nokta sırası Selig düzenidir: firar kenarı (üst) → hücum kenarı →
//! firar kenarı (alt). Profil normalize edildiğinde hücum kenarı (0,0),
//! firar kenarı orta noktası (1,0) olur.

pub mod compressible;
pub mod db;
pub mod dxf;
pub mod edit;
pub mod field;
pub mod io;
pub mod naca;
pub mod panel;
pub mod polar;
pub mod spline;
pub mod viscous;

use spline::Spline;

#[derive(Debug, Clone, PartialEq)]
pub struct Airfoil {
    pub name: String,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GeometryError {
    TooFewPoints(usize),
    DuplicatePoints,
    Parse(String),
    Unsupported(String),
}

impl std::fmt::Display for GeometryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GeometryError::TooFewPoints(n) => write!(f, "too few points: {n}"),
            GeometryError::DuplicatePoints => write!(f, "consecutive duplicate points"),
            GeometryError::Parse(s) => write!(f, "parse error: {s}"),
            GeometryError::Unsupported(s) => write!(f, "unsupported: {s}"),
        }
    }
}

/// Kesit özellikleri
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SectionProps {
    pub max_thickness: f64,
    pub max_thickness_x: f64,
    pub max_camber: f64,
    pub max_camber_x: f64,
    pub te_gap: f64,
}

impl Airfoil {
    pub fn new(name: impl Into<String>, x: Vec<f64>, y: Vec<f64>) -> Result<Self, GeometryError> {
        if x.len() != y.len() || x.len() < 10 {
            return Err(GeometryError::TooFewPoints(x.len().min(y.len())));
        }
        if !x.iter().chain(y.iter()).all(|v| v.is_finite()) {
            return Err(GeometryError::Parse("non-finite coordinate".into()));
        }
        // Art arda tekrar eden noktaları ayıkla
        let mut xs = vec![x[0]];
        let mut ys = vec![y[0]];
        for i in 1..x.len() {
            let (px, py) = (*xs.last().unwrap(), *ys.last().unwrap());
            if (x[i] - px).hypot(y[i] - py) > 1e-12 {
                xs.push(x[i]);
                ys.push(y[i]);
            }
        }
        if xs.len() < 10 {
            return Err(GeometryError::DuplicatePoints);
        }
        // Boyut ve alan denetimi: düz çizgi, üst üste katlanan ya da aşırı
        // büyük/küçük koordinatlar aşağıdaki hesapları (veter, spline) bozar.
        let span = |v: &[f64]| v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min);
        let size = span(&xs).hypot(span(&ys));
        if !(1e-6..=1e9).contains(&size) || xs.iter().chain(&ys).any(|v| v.abs() > 1e9) {
            return Err(GeometryError::Parse("coordinates too large or too small".into()));
        }
        // Yön: Selig düzeni saat yönünün tersidir (işaretli alan > 0).
        // Ters sıralı dosyalar (önce alt yüzey) otomatik çevrilir.
        let n = xs.len();
        let area: f64 = (0..n).map(|i| {
            let j = (i + 1) % n;
            xs[i] * ys[j] - xs[j] * ys[i]
        }).sum();
        if 0.5 * area.abs() < 1e-5 * size * size {
            return Err(GeometryError::Parse("contour encloses no area".into()));
        }
        if area < 0.0 {
            xs.reverse();
            ys.reverse();
        }
        let a = Airfoil { name: name.into(), x: xs, y: ys };
        // Veter tanımlı olmalı: hücum kenarı konturun içinde, firar kenarından uzakta
        let (s, sx, sy) = a.splines();
        let (t, end) = (a.le_param(&s, &sx, &sy), s[a.len() - 1]);
        let (xt, yt) = a.te_midpoint();
        let chord = (sx.eval(t).0 - xt).hypot(sy.eval(t).0 - yt);
        if !(t > 0.02 * end && t < 0.98 * end && chord > 0.05 * size) {
            return Err(GeometryError::Parse("no leading edge found; points must run from trailing edge around the leading edge".into()));
        }
        Ok(a)
    }

    pub fn len(&self) -> usize {
        self.x.len()
    }

    pub fn is_empty(&self) -> bool {
        self.x.is_empty()
    }

    /// Kümülatif yay uzunluğu
    pub fn arc_length(&self) -> Vec<f64> {
        let mut s = vec![0.0; self.len()];
        for i in 1..self.len() {
            s[i] = s[i - 1] + (self.x[i] - self.x[i - 1]).hypot(self.y[i] - self.y[i - 1]);
        }
        s
    }

    fn splines(&self) -> (Vec<f64>, Spline, Spline) {
        let s = self.arc_length();
        let sx = Spline::new(&s, &self.x);
        let sy = Spline::new(&s, &self.y);
        (s, sx, sy)
    }

    pub fn te_midpoint(&self) -> (f64, f64) {
        let n = self.len() - 1;
        (0.5 * (self.x[0] + self.x[n]), 0.5 * (self.y[0] + self.y[n]))
    }

    /// Hücum kenarı spline parametresi: firar kenarı orta noktasına en uzak
    /// nokta, yani (r − r_te)·r′ = 0 (XFOIL LEFIND tanımı).
    fn le_param(&self, s: &[f64], sx: &Spline, sy: &Spline) -> f64 {
        let (xt, yt) = self.te_midpoint();
        let f = |t: f64| {
            let (x, dx) = sx.eval(t);
            let (y, dy) = sy.eval(t);
            (x - xt) * dx + (y - yt) * dy
        };
        // En uzak düğüm civarında işaret değişimini ara, sonra ikiye bölme
        let far = (0..self.len())
            .max_by(|&a, &b| {
                let da = (self.x[a] - xt).hypot(self.y[a] - yt);
                let db = (self.x[b] - xt).hypot(self.y[b] - yt);
                da.total_cmp(&db)
            })
            .unwrap();
        let lo_i = far.saturating_sub(2);
        let hi_i = (far + 2).min(self.len() - 1);
        let (mut a, mut b) = (s[lo_i], s[hi_i]);
        let (mut fa, fb) = (f(a), f(b));
        if fa.signum() == fb.signum() {
            return s[far];
        }
        for _ in 0..80 {
            let m = 0.5 * (a + b);
            let fm = f(m);
            if fm.signum() == fa.signum() {
                a = m;
                fa = fm;
            } else {
                b = m;
            }
        }
        0.5 * (a + b)
    }

    /// Hücum kenarı koordinatları
    pub fn leading_edge(&self) -> (f64, f64) {
        let (s, sx, sy) = self.splines();
        let t = self.le_param(&s, &sx, &sy);
        (sx.eval(t).0, sy.eval(t).0)
    }

    /// Hücum kenarı (0,0), firar kenarı orta noktası (1,0) olacak şekilde
    /// öteleme + döndürme + ölçekleme.
    pub fn normalized(&self) -> Airfoil {
        let (xl, yl) = self.leading_edge();
        let (xt, yt) = self.te_midpoint();
        let (dx, dy) = (xt - xl, yt - yl);
        let c = dx.hypot(dy);
        let (cs, sn) = (dx / c, dy / c);
        let mut x = Vec::with_capacity(self.len());
        let mut y = Vec::with_capacity(self.len());
        for i in 0..self.len() {
            let (px, py) = (self.x[i] - xl, self.y[i] - yl);
            x.push((px * cs + py * sn) / c);
            y.push((-px * sn + py * cs) / c);
        }
        Airfoil { name: self.name.clone(), x, y }
    }

    /// Spline üzerinden `n` düğümle yeniden panelleme. Her yüzeyde
    /// yay uzunluğuna göre kosinüs dağılımı (hücum ve firar kenarında sık).
    pub fn repanel(&self, n: usize) -> Airfoil {
        let n = n.max(20);
        let (s, sx, sy) = self.splines();
        let s_le = self.le_param(&s, &sx, &sy);
        let s_end = *s.last().unwrap();
        // Üst ve alt yüzeye düğümleri yay uzunluğu oranında böl
        let n_up = (((n - 1) as f64 * s_le / s_end).round() as usize).clamp(1, n - 2);
        let n_lo = n - 1 - n_up;
        let mut x = Vec::with_capacity(n);
        let mut y = Vec::with_capacity(n);
        // Hücum kenarından (u=0) firar kenarına (u=1) dağılım: yarım ve tam
        // kosinüs karışımı. Hücum kenarında sık; firar kenarında panel boyu
        // ortalamanın ~0.8'i (çok küçük TE panelleri viskoz kaynak
        // şiddetlerini kararsızlaştırır; XFOIL de TE'de seyrekleştirir).
        let dist = |u: f64| {
            use std::f64::consts::PI;
            0.5 * (1.0 - (0.5 * PI * u).cos()) + 0.25 * (1.0 - (PI * u).cos())
        };
        for k in 0..n_up {
            // üst yüzey: TE'den LE'ye
            let u = 1.0 - k as f64 / n_up as f64;
            let t = s_le * (1.0 - dist(u));
            x.push(sx.eval(t).0);
            y.push(sy.eval(t).0);
        }
        for k in 0..=n_lo {
            let t = s_le + (s_end - s_le) * dist(k as f64 / n_lo as f64);
            x.push(sx.eval(t).0);
            y.push(sy.eval(t).0);
        }
        Airfoil { name: self.name.clone(), x, y }
    }

    /// Kalınlık, kamber ve firar kenarı açıklığı (normalize profil varsayılır).
    /// Üst ve alt yüzey spline'ları aynı x'lerde örneklenir.
    pub fn section_props(&self) -> SectionProps {
        let (s, sx, sy) = self.splines();
        let s_le = self.le_param(&s, &sx, &sy);
        let s_end = *s.last().unwrap();
        let y_at = |x_target: f64, a: f64, b: f64| -> f64 {
            // [a,b] aralığında x(s) = x_target çöz (x monoton varsayılır)
            let (mut lo, mut hi) = (a, b);
            let increasing = sx.eval(b).0 > sx.eval(a).0;
            for _ in 0..60 {
                let m = 0.5 * (lo + hi);
                let xm = sx.eval(m).0;
                if (xm < x_target) == increasing {
                    lo = m
                } else {
                    hi = m
                }
            }
            sy.eval(0.5 * (lo + hi)).0
        };
        let (x_le, _) = (sx.eval(s_le).0, 0.0);
        let x_te = 0.5 * (self.x[0] + self.x[self.len() - 1]);
        let mut p = SectionProps {
            max_thickness: 0.0,
            max_thickness_x: 0.0,
            max_camber: 0.0,
            max_camber_x: 0.0,
            te_gap: (self.x[0] - self.x[self.len() - 1]).hypot(self.y[0] - self.y[self.len() - 1]),
        };
        let m = 400;
        for k in 1..m {
            let xx = x_le + (x_te - x_le) * 0.5 * (1.0 - (std::f64::consts::PI * k as f64 / m as f64).cos());
            let yu = y_at(xx, s_le, 0.0);
            let yl = y_at(xx, s_le, s_end);
            let t = yu - yl;
            let c = 0.5 * (yu + yl);
            if t > p.max_thickness {
                p.max_thickness = t;
                p.max_thickness_x = xx;
            }
            if c.abs() > p.max_camber.abs() {
                p.max_camber = c;
                p.max_camber_x = xx;
            }
        }
        p
    }
}
