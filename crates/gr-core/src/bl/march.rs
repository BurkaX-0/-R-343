//! Verilen kenar hızı dağılımı ue(x) için integral sınır tabakası yürütücüsü
//! ("direct mode"). Ayrılma noktasında (Goldstein tekilliği) durur; ayrılmalı
//! akışlar ve profil analizi viskoz–viskoz olmayan etkileşimli çözücüde
//! (Newton bağlaşımı) çözülür. Bu modül kapanışları ve geçişi doğrular ve
//! bağlaşımlı çözücüye başlangıç tahmini üretir.
//!
//! Denklemler (sıkıştırılamaz, ' = d/dx):
//!   θ'  = Cf/2 − (H + 2)·θ·ue'/ue
//!   θ·H*' = 2CD − H*·Cf/2 − H*(1 − H)·θ·ue'/ue
//!   N'  = dN/dx(Hk, θ, Re_θ)                         (laminer)
//!   S'  = S·[ K(Cτ_EQ½ − S)/(2δ) + UQ − ue'/ue ]      (türbülanslı, S = √Cτ)
//! Ayrıklaştırma: kapalı yamuk kuralı + Newton (3×3).

use super::closure::*;

#[derive(Debug, Clone, Copy)]
pub struct BlParams {
    /// Kinematik viskozite [m²/s]
    pub nu: f64,
    /// Kritik amplifikasyon üssü (XFOIL varsayılanı 9)
    pub ncrit: f64,
    /// Türbülanslı Cf çarpanı (1.0 = XFOIL uyumlu)
    pub cffac: Cal,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Station {
    pub x: f64,
    pub ue: f64,
    pub theta: f64,
    pub hk: f64,
    pub dstar: f64,
    pub cf: f64,
    /// laminerde N, türbülanslıda √Cτ
    pub z: f64,
    pub turbulent: bool,
}

#[derive(Debug, Clone)]
pub struct MarchResult {
    pub stations: Vec<Station>,
    pub x_transition: Option<f64>,
    pub x_separation: Option<f64>,
}

#[derive(Debug, Clone, Copy)]
pub enum Start {
    /// θ, Hk, N
    Laminar { theta: f64, hk: f64, n: f64 },
    /// θ, Hk; √Cτ dengede başlatılır
    Turbulent { theta: f64, hk: f64 },
}

type V3 = [f64; 3];

fn rhs(turb: bool, y: V3, ue: f64, due: f64, p: &BlParams) -> V3 {
    let [th, hk, z] = y;
    let hk = hk.max(1.02);
    let rt = (ue * th / p.nu).max(1.0);
    let h = hk;
    let (cf, hs, two_cd, hs_h, hs_r) = if !turb {
        let hs = hs_lam(hk);
        let d = 1e-6;
        let hs_h = (hs_lam(hk + d) - hs_lam(hk - d)) / (2.0 * d);
        (cf_lam(hk, rt), hs, di_lam(hk, rt) * hs, hs_h, 0.0)
    } else {
        let hs = hs_turb(hk, rt);
        let d = 1e-6;
        let hs_h = (hs_turb(hk + d, rt) - hs_turb(hk - d, rt)) / (2.0 * d);
        let dr = rt * 1e-6;
        let hs_r = (hs_turb(hk, rt + dr) - hs_turb(hk, rt - dr)) / (2.0 * dr);
        (cf_turb_f(hk, rt, p.cffac), hs, di_turb(hk, rt, hs, h, z, p.cffac) * hs, hs_h, hs_r)
    };
    let g = due / ue;
    let dth = 0.5 * cf - (h + 2.0) * th * g;
    let dhs = (two_cd - hs * 0.5 * cf - hs * (1.0 - h) * th * g) / th;
    let drt = (due * th + ue * dth) / p.nu;
    let dhk = (dhs - hs_r * drt) / hs_h;
    let dz = if !turb {
        dn_dx(hk, th, rt)
    } else {
        let s = z.max(1e-6);
        let dstar = h * th;
        let del = delta(th, hk, dstar);
        let u = us(hs, hk, h, p.cffac.gb).min(0.98);
        let scc = SCCON * 1.333 / (1.0 + u);
        let hkc = (hk - 1.0 - 18.0 / rt).max(0.01);
        let hr = hkc / (GACON * hk);
        let uq = (0.5 * cf - hr * hr) / (p.cffac.gb * dstar);
        s * (scc * (cq(hs, hk, h, rt, false, p.cffac.gb) - s) / (2.0 * del) + uq - g)
    };
    [dth, dhk, dz]
}

fn solve3(a: [[f64; 3]; 3], b: V3) -> Option<V3> {
    let det = a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
    if det.abs() < 1e-300 {
        return None;
    }
    let mut x = [0.0; 3];
    for c in 0..3 {
        let mut m = a;
        for r in 0..3 {
            m[r][c] = b[r];
        }
        let d = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
        x[c] = d / det;
    }
    Some(x)
}

/// Bir adım: y1 (x1) → y2 (x2), kapalı yamuk + Newton
/// Adım tutmazsa aralığı yarıya bölerek yeniden dener (durma noktası
/// yakınında denklemler katıdır; başarısız Newton ayrılma demek değildir).
#[allow(clippy::too_many_arguments)]
fn step_adaptive(
    turb: bool,
    y: V3,
    x1: f64,
    x2: f64,
    interp: &dyn Fn(f64, &[f64]) -> f64,
    ue: &[f64],
    due: &[f64],
    p: &BlParams,
    depth: u32,
) -> Option<V3> {
    let (u1, u2, d1, d2) = (interp(x1, ue), interp(x2, ue), interp(x1, due), interp(x2, due));
    if let Some(v) = step(turb, y, x1, x2, u1, u2, d1, d2, p) {
        return Some(v);
    }
    if depth == 0 {
        return None;
    }
    let xm = 0.5 * (x1 + x2);
    let ym = step_adaptive(turb, y, x1, xm, interp, ue, due, p, depth - 1)?;
    step_adaptive(turb, ym, xm, x2, interp, ue, due, p, depth - 1)
}

fn step(turb: bool, y1: V3, x1: f64, x2: f64, u1: f64, u2: f64, du1: f64, du2: f64, p: &BlParams) -> Option<V3> {
    let f1 = rhs(turb, y1, u1, du1, p);
    let dx = x2 - x1;
    let res = |y: V3| {
        let f2 = rhs(turb, y, u2, du2, p);
        [
            y[0] - y1[0] - 0.5 * dx * (f1[0] + f2[0]),
            y[1] - y1[1] - 0.5 * dx * (f1[1] + f2[1]),
            y[2] - y1[2] - 0.5 * dx * (f1[2] + f2[2]),
        ]
    };
    // açık Euler ile başlangıç tahmini
    let mut y = [y1[0] + dx * f1[0], y1[1] + dx * f1[1], y1[2] + dx * f1[2]];
    for _ in 0..30 {
        let r = res(y);
        let scale = [y[0].abs().max(1e-12), 1.0, y[2].abs().max(1e-3)];
        if (0..3).all(|k| r[k].abs() < 1e-10 * scale[k]) {
            return Some(y);
        }
        let mut j = [[0.0; 3]; 3];
        for c in 0..3 {
            let h = 1e-7 * scale[c];
            let mut yp = y;
            yp[c] += h;
            let rp = res(yp);
            for row in 0..3 {
                j[row][c] = (rp[row] - r[row]) / h;
            }
        }
        let d = solve3(j, [-r[0], -r[1], -r[2]])?;
        // sönümleme: θ ve S pozitif kalsın, Hk adımı sınırlı
        let mut lam: f64 = 1.0;
        if y[0] + d[0] <= 0.0 {
            lam = lam.min(0.5 * y[0] / -d[0]);
        }
        if d[1].abs() > 0.5 {
            lam = lam.min(0.5 / d[1].abs());
        }
        for k in 0..3 {
            y[k] += lam * d[k];
        }
    }
    None
}

/// Ters mod adımı (Drela'nın MRCHUE yaklaşımının sadeleştirilmiş hâli):
/// Hk sabit tutulur, θ momentum denkleminden, z (N veya √Cτ) kendi
/// denkleminden açık yamukla yürütülür. Ayrılmış bölgede başlangıç tahmini
/// üretmek içindir.
fn step_inverse(turb: bool, y1: V3, hk: f64, x1: f64, x2: f64, u1: f64, u2: f64, du1: f64, du2: f64, p: &BlParams) -> V3 {
    let f = |y: V3, u: f64, du: f64| rhs(turb, [y[0], hk, y[2]], u, du, p);
    let y1 = [y1[0], hk, y1[2]];
    let dx = x2 - x1;
    let f1 = f(y1, u1, du1);
    let yp = [y1[0] + dx * f1[0], hk, y1[2] + dx * f1[2]];
    let f2 = f(yp, u2, du2);
    let th = (y1[0] + 0.5 * dx * (f1[0] + f2[0])).max(1e-12);
    let z = (y1[2] + 0.5 * dx * (f1[2] + f2[2])).max(if turb { 1e-4 } else { 0.0 });
    [th, hk, z]
}

/// Ters adım: Hk₂ verilir; θ₂, ue₂ ve z₂ (N veya √Cτ) birlikte çözülür.
/// ue gradyanı adımın kendisinden gelir: du/dx = (ue₂ − ue₁)/Δx.
#[allow(clippy::too_many_arguments)]
fn step_inverse_u(turb: bool, y1: V3, u1: f64, hk2: f64, x1: f64, x2: f64, p: &BlParams) -> Option<(V3, f64)> {
    let dx = x2 - x1;
    let res = |q: V3| {
        let du = (q[1] - u1) / dx;
        let f1 = rhs(turb, y1, u1, du, p);
        let f2 = rhs(turb, [q[0], hk2, q[2]], q[1], du, p);
        [
            q[0] - y1[0] - 0.5 * dx * (f1[0] + f2[0]),
            hk2 - y1[1] - 0.5 * dx * (f1[1] + f2[1]),
            q[2] - y1[2] - 0.5 * dx * (f1[2] + f2[2]),
        ]
    };
    let mut q = [y1[0], u1, y1[2]];
    for _ in 0..40 {
        let r = res(q);
        if !r.iter().all(|v| v.is_finite()) {
            return None;
        }
        let scale = [q[0].abs().max(1e-12), q[1].abs().max(1e-6), q[2].abs().max(1e-3)];
        let rs = [r[0] / scale[0], r[1], r[2] / scale[2]];
        if rs.iter().all(|v| v.abs() < 1e-10) {
            return Some(([q[0], hk2, q[2]], q[1]));
        }
        let mut j = [[0.0; 3]; 3];
        for c in 0..3 {
            let h = 1e-7 * scale[c];
            let mut qp = q;
            qp[c] += h;
            let rp = res(qp);
            for row in 0..3 {
                j[row][c] = (rp[row] - r[row]) / h;
            }
        }
        let d = solve3(j, [-r[0], -r[1], -r[2]])?;
        // θ ve ue pozitif kalsın, ue adımı %20 ile sınırlı
        let mut lam: f64 = 1.0;
        if q[0] + d[0] <= 0.0 {
            lam = lam.min(0.5 * q[0] / -d[0]);
        }
        if d[1].abs() > 0.2 * q[1] {
            lam = lam.min(0.2 * q[1] / d[1].abs());
        }
        for k in 0..3 {
            q[k] += lam * d[k];
        }
        if turb {
            q[2] = q[2].max(1e-4);
        }
    }
    None
}

/// `x`, `ue`: istasyonlar (x artan). Ara adımlar `max_dx` ile bölünür.
pub fn march(x: &[f64], ue: &[f64], start: Start, p: &BlParams, max_dx: f64) -> MarchResult {
    march_opt(x, ue, start, p, max_dx, false)
}

/// `inverse`: ayrılmada durmak yerine Hk'yi sınırda tutarak devam et
/// (laminer 3.8, türbülanslı 2.8); laminerde N büyümeye devam eder ve
/// geçişten sonra türbülanslı akış doğrudan modda yeniden bağlanabilir.
pub fn march_opt(x: &[f64], ue: &[f64], start: Start, p: &BlParams, max_dx: f64, inverse: bool) -> MarchResult {
    let n = x.len();
    assert!(n >= 2 && ue.len() == n);
    let due: Vec<f64> = (0..n)
        .map(|i| {
            let (a, b) = if i == 0 { (0, 1) } else if i == n - 1 { (n - 2, n - 1) } else { (i - 1, i + 1) };
            (ue[b] - ue[a]) / (x[b] - x[a])
        })
        .collect();
    let interp = |xx: f64, v: &[f64]| -> f64 {
        let i = x.partition_point(|&q| q <= xx).clamp(1, n - 1);
        let t = (xx - x[i - 1]) / (x[i] - x[i - 1]);
        v[i - 1] + t * (v[i] - v[i - 1])
    };

    let (mut turb, mut y) = match start {
        Start::Laminar { theta, hk, n } => (false, [theta, hk, n]),
        Start::Turbulent { theta, hk } => {
            let rt = ue[0] * theta / p.nu;
            (true, [theta, hk, cq(hs_turb(hk, rt), hk, hk, rt, false, p.cffac.gb)])
        }
    };
    let mk = |xx: f64, u: f64, y: V3, turb: bool| {
        let rt = u * y[0] / p.nu;
        Station {
            x: xx,
            ue: u,
            theta: y[0],
            hk: y[1],
            dstar: y[0] * y[1],
            cf: if turb { cf_turb_f(y[1], rt, p.cffac) } else { cf_lam(y[1], rt) },
            z: y[2],
            turbulent: turb,
        }
    };
    let mut out = MarchResult { stations: vec![mk(x[0], ue[0], y, turb)], x_transition: None, x_separation: None };

    let mut xc = x[0];
    // Ayrılmış bölgede ters modda kal: doğrudan adım ayrılma tekilliği
    // yüzünden fiziksel olmayan "tutunmuş" köke atlayabilir.
    let mut separated = false;
    // Ters modda çözülen ue (viskozsuz değerden ayrılır); doğrudan modda None
    let mut ucur: Option<f64> = None;
    for i in 1..n {
        let sub = (((x[i] - x[i - 1]) / max_dx).ceil() as usize).max(1);
        for k in 1..=sub {
            let xn = x[i - 1] + (x[i] - x[i - 1]) * k as f64 / sub as f64;
            let (u1, u2) = (ucur.unwrap_or_else(|| interp(xc, ue)), interp(xn, ue));
            let (d1, d2) = (interp(xc, &due), interp(xn, &due));
            // Doğrudan çözümün geçerli olduğu üst Hk sınırı (laminer 3,8, türbülanslı 2,5)
            let sep_lim = if turb { 2.5 } else { 3.8 };
            let direct = if inverse && separated {
                None
            } else {
                step_adaptive(turb, y, xc, xn, &interp, &ue, &due, p, if inverse { 6 } else { 0 })
                    .filter(|v| !inverse || (v[1] >= 1.02 && v[1] <= sep_lim && v[0] > 0.0))
            };
            let mut yn = match direct {
                Some(v) => {
                    ucur = None;
                    v
                }
                None if inverse => {
                    // Hızlanan akışta başarısız adım ayrılma değildir: H'yi koru.
                    // Yavaşlayan akışta ayrılma: H sınırda tutulur.
                    // Ayrılmış bölgede hedef Hk: laminerde yavaşça artar (kabarcık
                    // büyür, N hızla yükselir), türbülansta hızla düşer (yeniden tutunma).
                    let accelerating = d2 > 0.0;
                    let g = (xn - xc) / y[0].max(1e-12);
                    let hk_t = if accelerating {
                        y[1].clamp(1.5, sep_lim)
                    } else if turb {
                        (y[1] - 0.15 * g).max(sep_lim)
                    } else {
                        (y[1] + 0.03 * g).max(sep_lim)
                    };
                    if !accelerating && out.x_separation.is_none() {
                        out.x_separation = Some(xc);
                    }
                    // Türbülanslı tabaka sınıra (2,5) inince doğrudan moda dönülür.
                    separated = !accelerating && !(turb && hk_t <= sep_lim + 1e-9);
                    match step_inverse_u(turb, y, u1, hk_t, xc, xn, p) {
                        Some((v, u)) if !accelerating => {
                            ucur = Some(u);
                            v
                        }
                        _ => {
                            ucur = None;
                            step_inverse(turb, y, hk_t, xc, xn, u1, u2, d1, d2, p)
                        }
                    }
                }
                None => {
                    if std::env::var("GR_DEBUG").is_ok() {
                        eprintln!("    adım başarısız: x {xc:.5}→{xn:.5} ue {u1:.4}→{u2:.4} due {d1:.1}→{d2:.1} y={y:?} turb={turb}");
                    }
                    out.x_separation = Some(xc);
                    return out;
                }
            };
            if !turb && yn[2] >= p.ncrit {
                // Geçiş: N doğrusal varsayımıyla x_tr, oraya laminer yürü
                let xt = xc + (xn - xc) * (p.ncrit - y[2]) / (yn[2] - y[2]);
                let ut = interp(xt, ue);
                let dt = interp(xt, &due);
                let w = (xt - xc) / (xn - xc);
                let lin = [y[0] + w * (yn[0] - y[0]), y[1] + w * (yn[1] - y[1]), p.ncrit];
                let ut = if let Some(u) = ucur { u1 + w * (u - u1) } else { ut };
                let yt = if inverse && separated { lin } else { step(false, y, xc, xt, u1, ut, d1, dt, p).unwrap_or(lin) };
                out.x_transition = Some(xt);
                let rt = ut * yt[0] / p.nu;
                let s0 = CTRCON * (-CTRCEX / (yt[1] - 1.0)).exp() * cq(hs_turb(yt[1], rt), yt[1], yt[1], rt, false, p.cffac.gb);
                turb = true;
                let yt_turb = [yt[0], yt[1], s0];
                let direct_t = if inverse && separated { None } else { step(true, yt_turb, xt, xn, ut, u2, dt, d2, p) };
                let inv_t = || {
                    let hk_t = (yt[1] - 0.15 * (xn - xt) / yt[0]).max(2.5);
                    step_inverse_u(true, yt_turb, ut, hk_t, xt, xn, p)
                };
                match direct_t.map(|v| (v, None)).or_else(|| if inverse { inv_t().map(|(v, u)| (v, Some(u))) } else { None }) {
                    Some((v, u)) => {
                        yn = v;
                        if u.is_some() {
                            ucur = u;
                        }
                    }
                    None => {
                        out.x_separation = Some(xt);
                        return out;
                    }
                }
            }
            let sep_limit = if turb { 3.0 } else { 3.8 };
            y = yn;
            xc = xn;
            if !inverse && y[1] > sep_limit {
                out.x_separation = Some(xc);
                out.stations.push(mk(xc, u2, y, turb));
                return out;
            }
        }
        out.stations.push(mk(x[i], ucur.unwrap_or(ue[i]), y, turb));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(x0: f64, x1: f64, n: usize) -> Vec<f64> {
        // geometrik ızgara
        (0..n).map(|i| x0 * (x1 / x0).powf(i as f64 / (n - 1) as f64)).collect()
    }

    /// Blasius düz levha: θ = 0.664·x/√Re_x, H = 2.591 (tam benzerlik çözümü)
    #[test]
    fn blasius_flat_plate() {
        let p = BlParams { nu: 1e-5, ncrit: 1e9, cffac: CFFAC_XFOIL };
        let x = grid(1e-3, 1.0, 200);
        let ue = vec![1.0; x.len()];
        let th0 = 0.664 * x[0] / (x[0] / p.nu).sqrt();
        let r = march(&x, &ue, Start::Laminar { theta: th0, hk: 2.591, n: 0.0 }, &p, 0.01);
        let last = r.stations.last().unwrap();
        let exact = 0.664 * 1.0 / (1.0 / p.nu).sqrt();
        let e = (last.theta - exact).abs() / exact;
        assert!(e < 0.01, "θ={} tam={} hata={e}", last.theta, exact);
        // Kapanış bağıntılarının kendi denge değeri Hk ≈ 2.568 (tam: 2.591, %0.9)
        assert!((last.hk - 2.591).abs() < 0.03, "Hk={}", last.hk);
        // Cf = 0.664/√Re_x
        let cf_exact = 0.664 / (1.0 / p.nu).sqrt();
        assert!((last.cf - cf_exact).abs() / cf_exact < 0.02, "Cf={} tam={cf_exact}", last.cf);
    }

    /// Hiemenz durma noktası akışı ue = a·x: θ = 0.2923·√(ν/a), H = 2.216
    #[test]
    fn hiemenz_stagnation() {
        let p = BlParams { nu: 1e-4, ncrit: 1e9, cffac: CFFAC_XFOIL };
        let x = grid(1e-3, 0.5, 100);
        let ue = x.clone(); // a = 1
        let th0 = 0.2923 * p.nu.sqrt();
        let r = march(&x, &ue, Start::Laminar { theta: th0, hk: 2.216, n: 0.0 }, &p, 0.01);
        let last = r.stations.last().unwrap();
        assert!((last.theta - th0).abs() / th0 < 0.02, "θ={} tam={th0}", last.theta);
        assert!((last.hk - 2.216).abs() < 0.03, "Hk={}", last.hk);
    }

    /// Türbülanslı düz levha (kalibre model): yerel Cf White (2006)
    /// Cf = 0.455/ln²(0.06·Re_x) ile, toplam sürükleme Kármán–Schoenherr
    /// 1/√C_F = 4.13·log10(Re_L·C_F) ile, %5 içinde (yerel Cf %6).
    #[test]
    fn turbulent_flat_plate() {
        let p = BlParams { nu: 1e-7, ncrit: 9.0, cffac: CFFAC_CALIBRATED };
        let x: Vec<f64> = (0..500).map(|i| 1e-3 * (1e3f64).powf(i as f64 / 499.0)).collect();
        let ue = vec![1.0; x.len()];
        let rex0 = x[0] / p.nu;
        let th0 = 0.036 * x[0] * rex0.powf(-0.2);
        let r = march(&x, &ue, Start::Turbulent { theta: th0, hk: 1.4 }, &p, 0.005);
        assert!(r.x_separation.is_none());
        for s in r.stations.iter().filter(|s| s.x / p.nu > 1e6) {
            let rex = s.x / p.nu;
            let white = 0.455 / (0.06 * rex).ln().powi(2);
            let e = (s.cf - white).abs() / white;
            assert!(e < 0.06, "Re_x={rex:.2e}: Cf={:.5} White={white:.5} hata={e:.3}", s.cf);
        }
        let cd = 2.0 * r.stations.last().unwrap().theta;
        let mut ks: f64 = 0.003;
        for _ in 0..60 {
            ks = (1.0 / (4.13 * (1e7 * ks).log10())).powi(2);
        }
        assert!((cd - ks).abs() / ks < 0.05, "C_F={cd:.5} K–S={ks:.5}");
        let h = r.stations.last().unwrap().hk;
        assert!(h > 1.25 && h < 1.40, "Hk={h}");
    }

    /// Doğal geçiş, düz levha, Ncrit = 9 (düşük türbülanslı rüzgâr tüneli).
    /// Düşük türbülanslı ölçümlerde düz levha geçişi Re_x ≈ 3–4·10⁶;
    /// asıl doğrulama profillerde XFOIL'in geçiş noktasıyla yapılır.
    #[test]
    fn flat_plate_natural_transition() {
        let p = BlParams { nu: 1e-6, ncrit: 9.0, cffac: CFFAC_XFOIL };
        let x = grid(1e-3, 6.0, 400);
        let ue = vec![1.0; x.len()];
        let th0 = 0.664 * x[0] / (x[0] / p.nu).sqrt();
        let r = march(&x, &ue, Start::Laminar { theta: th0, hk: 2.591, n: 0.0 }, &p, 0.01);
        let xt = r.x_transition.expect("geçiş bekleniyordu");
        let rext = xt / p.nu;
        println!("Re_x,tr = {rext:.3e}");
        assert!(rext > 2.5e6 && rext < 5.0e6, "Re_x,tr = {rext:.3e}");
        assert!(r.stations.last().unwrap().turbulent);
    }

    /// Ters basınç gradyanı: Howarth lineer yavaşlayan akış ue = 1 − x/8,
    /// laminer ayrılma x_s = 0.1199·8 = 0.959 (Howarth 1938, tam çözüm).
    /// İntegral yöntemler ~%5 içinde verir; yürütücü tekillikte durur.
    #[test]
    fn howarth_separation() {
        let p = BlParams { nu: 1e-5, ncrit: 1e9, cffac: CFFAC_XFOIL };
        let x = grid(1e-3, 1.2, 300);
        let ue: Vec<f64> = x.iter().map(|v| 1.0 - v / 8.0).collect();
        let th0 = 0.664 * x[0] / (x[0] / p.nu).sqrt();
        let r = march(&x, &ue, Start::Laminar { theta: th0, hk: 2.591, n: 0.0 }, &p, 0.002);
        let xs = r.x_separation.expect("ayrılma bekleniyordu");
        println!("x_sep = {xs:.4} (Howarth 0.959)");
        assert!((xs - 0.959).abs() / 0.959 < 0.08, "x_sep={xs}");
    }
}

#[cfg(test)]
mod xfoil_flat_plate {
    use super::*;
    use crate::bl::closure::CFFAC_XFOIL;

    /// XFOIL 6.99, NACA 0001 (≈ düz levha), Re = 1e7, α = 0, geçiş x/c = 0.001'de
    /// zorlanmış: Cd = 0.00580. Aynı durum yürütücüyle: Squire–Young (ue = 1
    /// firar kenarında) iki yüz için Cd = 2·2θ_TE. XFOIL'de %1 kalınlık az da
    /// olsa basınç sürüklemesi ekler; fark %3'ün altında olmalı.
    #[test]
    fn tripped_plate_drag_matches_xfoil() {
        let p = BlParams { nu: 1e-7, ncrit: 9.0, cffac: CFFAC_XFOIL };
        let x: Vec<f64> = (0..400).map(|i| 1e-3 * (1.0f64 / 1e-3).powf(i as f64 / 399.0)).collect();
        let ue = vec![1.0; x.len()];
        let rex0 = x[0] / p.nu;
        let th0 = 0.036 * x[0] * rex0.powf(-0.2);
        let r = march(&x, &ue, Start::Turbulent { theta: th0, hk: 1.4 }, &p, 0.005);
        let cd = 4.0 * r.stations.last().unwrap().theta;
        println!("Cd = {cd:.5} (XFOIL 0.00580)");
        assert!((cd - 0.00580).abs() / 0.00580 < 0.03, "Cd={cd}");
    }
}
