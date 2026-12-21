//! Viskoz olmayan, sıkıştırılamaz akış için lineer vorteks panel yöntemi.
//!
//! Kaynak: Katz & Plotkin, *Low-Speed Aerodynamics*, 2. baskı (2001), §11.4
//! "Linear-strength vortex method". Düğümlerde γ bilinmeyenleri, panel orta
//! noktalarında akış teğetliği, firar kenarında Kutta koşulu γ₀ + γₙ = 0.
//! XFOIL (Drela 1989) aynı lineer vorteks dağılımını kullanır.
//!
//! α = 0° ve α = 90° birim çözümleri bir kez hesaplanır, her hücum açısı
//! bunların doğrusal birleşimidir (XFOIL'deki gibi), polar taraması hızlıdır.

use super::Airfoil;
use std::f64::consts::PI;

#[derive(Debug, Clone)]
pub struct InviscidSolution {
    pub alpha_deg: f64,
    pub cl: f64,
    /// Çeyrek veter (0.25, 0) etrafında, burun yukarı pozitif
    pub cm: f64,
    /// Basınç integralinden kaldırma (Cl ile çapraz kontrol)
    pub cl_pressure: f64,
    /// Düğümlerde yüzey hızı (Vt/V∞, yüzey yönüne göre işaretli)
    pub gamma: Vec<f64>,
    /// Düğümlerde Cp = 1 − (Vt/V∞)²
    pub cp: Vec<f64>,
}

/// Panel geometrisi ve viskoz olmayan sistem matrisi (LU ayrıştırılmış).
pub(crate) struct Assembly {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    /// panel sayısı
    pub n: usize,
    pub len: Vec<f64>,
    pub tx: Vec<f64>,
    pub ty: Vec<f64>,
    pub xm: Vec<f64>,
    pub ym: Vec<f64>,
    pub nx: Vec<f64>,
    pub ny: Vec<f64>,
    /// Küt firar kenarı paneli: (SCS, SDS, birim teğet x, y, uzunluk)
    pub te: Option<(f64, f64, f64, f64, f64)>,
    pub lu: Lu,
}

impl Assembly {
    pub fn new(airfoil: &Airfoil) -> Result<Self, SolveError> {
        let x = airfoil.x.clone();
        let y = airfoil.y.clone();
        let n = x.len() - 1;
        let m = n + 1;
        let mut len = vec![0.0; n];
        let mut tx = vec![0.0; n];
        let mut ty = vec![0.0; n];
        let mut xm = vec![0.0; n];
        let mut ym = vec![0.0; n];
        for j in 0..n {
            let dx = x[j + 1] - x[j];
            let dy = y[j + 1] - y[j];
            len[j] = dx.hypot(dy);
            tx[j] = dx / len[j];
            ty[j] = dy / len[j];
            xm[j] = 0.5 * (x[j] + x[j + 1]);
            ym[j] = 0.5 * (y[j] + y[j + 1]);
        }
        // Dış normal: Selig sırası saat yönünde → sağ taraf dışarı
        let nx: Vec<f64> = ty.clone();
        let ny: Vec<f64> = tx.iter().map(|v| -v).collect();

        // Küt firar kenarı paneli (Drela, XFOIL TECALC): düğüm n → düğüm 0.
        // Kaynak σ = ½(γ₀ − γₙ)·SCS, vorteks γ_TE = −½(γ₀ − γₙ)·SDS;
        // SCS/SDS: firar kenarı açıklığının açıortaya dik/paralel izdüşümü.
        let gx = x[0] - x[n];
        let gy = y[0] - y[n];
        let gap = gx.hypot(gy);
        let chord = {
            let xmin = x.iter().cloned().fold(f64::INFINITY, f64::min);
            let xmax = x.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            xmax - xmin
        };
        let te = if gap > 1e-4 * chord {
            let bx = 0.5 * (-tx[0] + tx[n - 1]);
            let by = 0.5 * (-ty[0] + ty[n - 1]);
            Some(((bx * gy - by * gx) / gap, (bx * gx + by * gy) / gap, gx / gap, gy / gap, gap))
        } else {
            None
        };

        let mut asm = Assembly { x, y, n, len, tx, ty, xm, ym, nx, ny, te, lu: Lu { a: vec![], piv: vec![], n: 0 } };
        // Akım fonksiyonu (Dirichlet) formülasyonu, Drela (1989):
        // her düğümde ψ = ψ₀; bilinmeyenler γ₀…γₙ ve ψ₀; Kutta γ₀ + γₙ = 0.
        // Sivri firar kenarında çakışan uç düğümün denklemi yerine ortalama
        // γ'nın düzgünlük (ekstrapolasyon) koşulu konur.
        let m = n + 2;
        let mut a = vec![0.0; m * m];
        for i in 0..=n {
            let row = asm.vortex_unit_psi(asm.x[i], asm.y[i]);
            for (k, v) in row.into_iter().enumerate() {
                a[i * m + k] = v;
            }
            a[i * m + n + 1] = -1.0;
        }
        if asm.is_sharp() {
            let r = n * m;
            for c in 0..m {
                a[r + c] = 0.0;
            }
            // (γ₀ − 2γ₁ + γ₂) − (γₙ − 2γₙ₋₁ + γₙ₋₂) = 0
            a[r] = 1.0;
            a[r + 1] = -2.0;
            a[r + 2] = 1.0;
            a[r + n] = -1.0;
            a[r + n - 1] = 2.0;
            a[r + n - 2] = -1.0;
        }
        // Kutta koşulu
        a[(n + 1) * m] = 1.0;
        a[(n + 1) * m + n] = 1.0;
        asm.lu = Lu::factor(a, m).ok_or(SolveError::Singular)?;
        Ok(asm)
    }

    pub fn is_sharp(&self) -> bool {
        self.te.is_none()
    }

    /// Düğüm satırları için sağ taraf vektörü (n+2): her düğümde −f(i),
    /// sivri TE ekstrapolasyon satırı ve Kutta satırı sıfır.
    pub fn rhs(&self, f: impl Fn(usize) -> f64) -> Vec<f64> {
        let n = self.n;
        let mut b: Vec<f64> = (0..=n).map(|i| -f(i)).collect();
        if self.is_sharp() {
            b[n] = 0.0;
        }
        b.push(0.0);
        b
    }

    /// (px, py) noktasında, her düğümdeki birim γ'nın akım fonksiyonu (n+1)
    pub fn vortex_unit_psi(&self, px: f64, py: f64) -> Vec<f64> {
        let n = self.n;
        let mut v = vec![0.0; n + 1];
        for j in 0..n {
            let (pa, pb, _) = psi_panel(px - self.x[j], py - self.y[j], self.tx[j], self.ty[j], self.len[j]);
            v[j] += pa;
            v[j + 1] += pb;
        }
        if let Some((scs, sds, ttx, tty, h)) = self.te {
            let (pa, pb, ps) = psi_panel(px - self.x[n], py - self.y[n], ttx, tty, h);
            // düzgün vorteks: pa + pb; düzgün kaynak: ps
            let c = 0.5 * (scs * ps - sds * (pa + pb));
            v[0] += c;
            v[n] -= c;
        }
        v
    }

    /// (px, py) noktasında, her düğümdeki birim γ'nın oluşturduğu hız
    /// (n+1 eleman). `on_panel`: nokta o panelin orta noktasıysa.
    /// Firar kenarı panelinin γ₀ ve γₙ'ye bağlı katkısı dahildir.
    pub fn vortex_unit_velocity(&self, px: f64, py: f64, on_panel: Option<usize>) -> Vec<(f64, f64)> {
        let n = self.n;
        let mut v = vec![(0.0, 0.0); n + 1];
        for j in 0..n {
            let (ua, wa, ub, wb) =
                linear_vortex_influence(px - self.x[j], py - self.y[j], self.tx[j], self.ty[j], self.len[j], on_panel == Some(j));
            let (tx, ty) = (self.tx[j], self.ty[j]);
            // yerel (u,w) → küresel; yerel z = sol normal (−ty, tx)
            v[j].0 += ua * tx - wa * ty;
            v[j].1 += ua * ty + wa * tx;
            v[j + 1].0 += ub * tx - wb * ty;
            v[j + 1].1 += ub * ty + wb * tx;
        }
        if let Some((scs, sds, ttx, tty, h)) = self.te {
            let (us, ws) = uniform_panel(px - self.x[n], py - self.y[n], ttx, tty, h, false);
            // birim kaynak (u,w) = k(I0w, I0u); birim vorteks k(I0u, −I0w)
            let src = (us * ttx - ws * tty, us * tty + ws * ttx);
            let (uv, wv) = (ws, -us);
            let vor = (uv * ttx - wv * tty, uv * tty + wv * ttx);
            let cx = 0.5 * (scs * src.0 - sds * vor.0);
            let cy = 0.5 * (scs * src.1 - sds * vor.1);
            v[0].0 += cx;
            v[0].1 += cy;
            v[n].0 -= cx;
            v[n].1 -= cy;
        }
        v
    }
}

/// Panelin akım fonksiyonu etkileri, (px, py) panel başlangıcına göre:
/// (doğrusal vorteks γ_a payı, γ_b payı, birim düzgün kaynak).
/// ψ_γ = (1/2π)∫γ ln r ds,  ψ_σ = (1/2π)∫σ θ ds,  θ = atan2(z, x − s).
/// Panel çizgisi üzerindeki noktalar gövde içi taraftan (z → +0) alınır.
/// Kaynak akım fonksiyonu çok değerlidir; dal kesiği her elemanın dış normali
/// yönündedir, böylece (içbükey yüzeylerde de) başka yüzey düğümlerinden geçmez.
pub(crate) fn psi_panel(dx: f64, dy: f64, tx: f64, ty: f64, l: f64) -> (f64, f64, f64) {
    psi_panel_cut(dx, dy, tx, ty, l, false)
}

/// `forward_cut`: kaynak açısının dal kesiği panelin ileri (+t) ışınında.
/// İz panellerinde kullanılır: geri ışın firar kenarı düğümlerinin arasından
/// geçip üst/alt TE düğümleri arasında sahte ψ sıçraması yaratır.
pub(crate) fn psi_panel_cut(dx: f64, dy: f64, tx: f64, ty: f64, l: f64, forward_cut: bool) -> (f64, f64, f64) {
    let px = dx * tx + dy * ty;
    let mut pz = -dx * ty + dy * tx;
    if pz.abs() < 1e-12 * l {
        pz = 0.0; // +0: iç taraf limiti
    }
    let r1s = px * px + pz * pz;
    let r2s = (px - l) * (px - l) + pz * pz;
    let ln1 = if r1s > 0.0 { 0.5 * r1s.ln() } else { 0.0 };
    let ln2 = if r2s > 0.0 { 0.5 * r2s.ln() } else { 0.0 };
    // Dal kesiği: profil panellerinde dış normal yönünde (z < 0, u = 0):
    // θ = π/2 − atan2(u, z); iz panellerinde ileri (+t) yönde.
    // İki tanım da atan2(z, u) ile aynı türevi verir (hız değişmez).
    let ang = |u: f64| if forward_cut { (-pz).atan2(-u) } else { 0.5 * PI - u.atan2(pz) };
    let th1 = ang(px);
    let th2 = ang(px - l);
    // ∫₀ᴸ ln r ds ve ∫₀ᴸ s ln r ds
    let p0 = px * ln1 - (px - l) * ln2 - l + pz * (th2 - th1);
    let g = |rs: f64, ln: f64, u: f64| 0.5 * rs * ln - 0.25 * u * u;
    let p1 = px * p0 - (g(r1s, ln1, px) - g(r2s, ln2, px - l));
    // ∫₀ᴸ θ ds
    let q0 = px * th1 - (px - l) * th2 + pz * (ln1 - ln2);
    let k = 1.0 / (2.0 * PI);
    (k * (p0 - p1 / l), k * (p1 / l), k * q0)
}

/// Düzgün dağılımlı birim kaynak paneli: yerel (u, w) hızı.
/// Başlangıç noktası orijin, teğet (tx, ty), uzunluk l. `self_mid`: nokta
/// panelin kendi orta noktası (asıl değer: u = 0, w = 0).
pub(crate) fn uniform_panel(dx: f64, dy: f64, tx: f64, ty: f64, l: f64, self_mid: bool) -> (f64, f64) {
    if self_mid {
        return (0.0, 0.0);
    }
    let px = dx * tx + dy * ty;
    let pz = -dx * ty + dy * tx;
    let i0u = pz.atan2(px - l) - pz.atan2(px);
    let i0w = 0.5 * ((px * px + pz * pz) / ((px - l) * (px - l) + pz * pz)).ln();
    let k = 1.0 / (2.0 * PI);
    (k * i0w, k * i0u)
}

/// Birim kaynak panelinin küresel hızı
pub(crate) fn source_velocity(x1: f64, y1: f64, x2: f64, y2: f64, px: f64, py: f64, self_mid: bool) -> (f64, f64) {
    let l = (x2 - x1).hypot(y2 - y1);
    let (tx, ty) = ((x2 - x1) / l, (y2 - y1) / l);
    let (u, w) = uniform_panel(px - x1, py - y1, tx, ty, l, self_mid);
    (u * tx - w * ty, u * ty + w * tx)
}

pub struct PanelSolver {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    gamma0: Vec<f64>,
    gamma90: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SolveError {
    Singular,
}

impl PanelSolver {
    pub fn new(airfoil: &Airfoil) -> Result<Self, SolveError> {
        let asm = Assembly::new(airfoil)?;
        let n = asm.n;
        // serbest akım akım fonksiyonu: ψ∞ = V∞·(y cosα − x sinα)
        let mut gamma0 = asm.lu.solve(asm.rhs(|i| asm.y[i]));
        let mut gamma90 = asm.lu.solve(asm.rhs(|i| -asm.x[i]));
        gamma0.truncate(n + 1);
        gamma90.truncate(n + 1);
        Ok(PanelSolver { x: asm.x, y: asm.y, gamma0, gamma90 })
    }

    /// Mach > 0: Kármán–Tsien düzeltmeli Cp, Cl, Cm (XFOIL gibi). γ sıkıştırılamaz.
    pub fn solve_mach(&self, alpha_deg: f64, mach: f64) -> InviscidSolution {
        let mut s = self.solve(alpha_deg);
        if mach > 0.0 {
            let kt = super::compressible::Kt::new(mach);
            for c in s.cp.iter_mut() {
                *c = kt.cp(*c);
            }
            let (cl, cm) = super::compressible::forces(&self.x, &self.y, &s.gamma, alpha_deg.to_radians(), &kt);
            s.cl = cl;
            s.cl_pressure = cl;
            s.cm = cm;
        }
        s
    }

    pub fn solve(&self, alpha_deg: f64) -> InviscidSolution {
        let a = alpha_deg.to_radians();
        let (ca, sa) = (a.cos(), a.sin());
        let n = self.x.len() - 1;
        let gamma: Vec<f64> = (0..=n).map(|k| ca * self.gamma0[k] + sa * self.gamma90[k]).collect();
        let cp: Vec<f64> = gamma.iter().map(|g| 1.0 - g * g).collect();

        // Sirkülasyon → Kutta–Joukowski: Cl = 2Γ/(V∞ c), c = 1
        let mut circ = 0.0;
        let (mut fx, mut fy, mut mz) = (0.0, 0.0, 0.0);
        for j in 0..n {
            let dx = self.x[j + 1] - self.x[j];
            let dy = self.y[j + 1] - self.y[j];
            let l = dx.hypot(dy);
            circ += 0.5 * (gamma[j] + gamma[j + 1]) * l;
            // Basınç kuvveti: dF = −Cp·n·dl, n dış normal = (dy, −dx)/l
            // Cp panel üzerinde doğrusal değil (γ² ikinci derece); Simpson ile
            let gm = 0.5 * (gamma[j] + gamma[j + 1]);
            let cp_avg = (cp[j] + 4.0 * (1.0 - gm * gm) + cp[j + 1]) / 6.0;
            let px = -cp_avg * dy;
            let py = cp_avg * dx;
            fx += px;
            fy += py;
            let xm = 0.5 * (self.x[j] + self.x[j + 1]) - 0.25;
            let ym = 0.5 * (self.y[j] + self.y[j + 1]);
            mz += xm * py - ym * px;
        }
        let cl_pressure = fy * ca - fx * sa;
        InviscidSolution {
            alpha_deg,
            cl: 2.0 * circ,
            cm: -mz,
            cl_pressure,
            gamma,
            cp,
        }
    }
}

/// Yerel koordinatlarda (panel başlangıcı orijin, x panel boyunca, z sol
/// normal) (px, pz) noktasında, uzunluğu L olan panel üzerindeki lineer
/// vortisitenin hız etkisi. γ_a (başlangıç düğümü) ve γ_b (bitiş düğümü)
/// için ayrı ayrı (u_a, w_a, u_b, w_b). Pozitif γ saat yönündedir.
fn linear_vortex_influence(dx: f64, dy: f64, tx: f64, ty: f64, l: f64, self_panel: bool) -> (f64, f64, f64, f64) {
    let px = dx * tx + dy * ty;
    let pz = -dx * ty + dy * tx;
    let (i0u, i0w) = if self_panel {
        // Panelin kendi orta noktası: normal hız terimi sürekli (I0w = 0),
        // teğet terim normal koşula girmez; sınır değeri π alınır.
        (PI, 0.0)
    } else {
        let th1 = pz.atan2(px);
        let th2 = pz.atan2(px - l);
        let r1s = px * px + pz * pz;
        let r2s = (px - l) * (px - l) + pz * pz;
        (th2 - th1, 0.5 * (r1s / r2s).ln())
    };
    let i1u = px * i0u - pz * i0w;
    let i1w = px * i0w - l + pz * i0u;
    let k = 1.0 / (2.0 * PI);
    let ua = k * (i0u - i1u / l);
    let ub = k * (i1u / l);
    let wa = -k * (i0w - i1w / l);
    let wb = -k * (i1w / l);
    (ua, wa, ub, wb)
}

/// Kısmi pivotlamalı LU ayrıştırması (yoğun, küçük sistemler).
pub(crate) struct Lu {
    a: Vec<f64>,
    piv: Vec<usize>,
    n: usize,
}

impl Lu {
    pub(crate) fn factor(mut a: Vec<f64>, n: usize) -> Option<Lu> {
        let mut piv: Vec<usize> = (0..n).collect();
        for k in 0..n {
            let p = (k..n).max_by(|&i, &j| a[i * n + k].abs().total_cmp(&a[j * n + k].abs()))?;
            if !(a[p * n + k].abs() >= 1e-14) {
                return None;
            }
            if p != k {
                for c in 0..n {
                    a.swap(k * n + c, p * n + c);
                }
                piv.swap(k, p);
            }
            let d = a[k * n + k];
            // Pivot satırını ayır; alt satırlar sınır kontrolsüz, vektörleşebilir döngüyle
            let (top, bottom) = a.split_at_mut((k + 1) * n);
            let prow = &top[k * n + k + 1..k * n + n];
            for row in bottom.chunks_exact_mut(n) {
                let f = row[k] / d;
                row[k] = f;
                if f != 0.0 {
                    let tail = &mut row[k + 1..n];
                    for (t, &pv) in tail.iter_mut().zip(prow) {
                        *t -= f * pv;
                    }
                }
            }
        }
        Some(Lu { a, piv, n })
    }

    pub(crate) fn solve(&self, b: Vec<f64>) -> Vec<f64> {
        let n = self.n;
        let mut x: Vec<f64> = self.piv.iter().map(|&p| b[p]).collect();
        for i in 0..n {
            for k in 0..i {
                x[i] -= self.a[i * n + k] * x[k];
            }
        }
        for i in (0..n).rev() {
            for k in i + 1..n {
                x[i] -= self.a[i * n + k] * x[k];
            }
            x[i] /= self.a[i * n + i];
        }
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::airfoil::naca::naca;

    /// Joukowski profili: tam analitik çözüm.
    /// ζ düzleminde merkez (−ε, μ), yarıçap a = |1 − ζ₀| olan çember,
    /// z = ζ + 1/ζ dönüşümü. Γ = 4πV∞a·sin(α + β), β = asin(μ/a).
    /// Cl = 8πa·sin(α + β) / c.
    #[test]
    fn joukowski_exact_lift() {
        let (eps, mu): (f64, f64) = (0.08, 0.06);
        let a = ((1.0 + eps) * (1.0 + eps) + mu * mu).sqrt();
        let beta = (mu / a).asin();
        let n = 400;
        let (mut x, mut y) = (Vec::new(), Vec::new());
        for k in 0..=n {
            // θ = β'den başlayıp saat yönünde: firar kenarı (ζ = 1) → üst → hücum → alt
            // ζ = 1 noktası çemberde θ = −β açısına karşılık gelir
            let th = -beta + 2.0 * PI * (1.0 - 0.5 * (1.0 - (PI * k as f64 / n as f64).cos()));
            let zr = -eps + a * th.cos();
            let zi = mu + a * th.sin();
            let r2 = zr * zr + zi * zi;
            x.push(zr + zr / r2);
            y.push(zi - zi / r2);
        }
        let xmin = x.iter().cloned().fold(f64::INFINITY, f64::min);
        let xmax = x.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let c = xmax - xmin;
        let xs: Vec<f64> = x.iter().map(|v| (v - xmin) / c).collect();
        let ys: Vec<f64> = y.iter().map(|v| v / c).collect();
        // Sivri firar kenarı çakışan nokta olarak tekrar eder; son noktayı ilkine eşitle
        // Noktalar alt yüzeyden başlıyor (saat yönü); Airfoil::new Selig
        // düzenine çevirir.
        let foil = Airfoil::new("Joukowski", xs, ys).unwrap();
        let s = PanelSolver::new(&foil).unwrap();
        for alpha in [0.0_f64, 4.0, 8.0] {
            // Kiriş ekseni x'e paralel olmalı: firar kenarı (2,0), hücum kenarı ön noktası
            let exact = 8.0 * PI * a * (alpha.to_radians() + beta).sin() / c;
            let r = s.solve(alpha);
            let err = (r.cl - exact).abs() / exact;
            assert!(err < 0.005, "α={alpha}: Cl={} tam={} hata={:.4}", r.cl, exact, err);
        }
    }

    #[test]
    fn symmetric_airfoil_zero_lift_at_zero_alpha() {
        let a = naca("0012", 80, true).unwrap();
        let s = PanelSolver::new(&a).unwrap();
        let r = s.solve(0.0);
        assert!(r.cl.abs() < 1e-10 && r.cm.abs() < 1e-10);
    }

    #[test]
    fn circulation_and_pressure_lift_agree() {
        let a = naca("2412", 100, true).unwrap();
        let s = PanelSolver::new(&a).unwrap();
        let r = s.solve(6.0);
        assert!((r.cl - r.cl_pressure).abs() < 5e-3 * r.cl, "{} {}", r.cl, r.cl_pressure);
    }
}
