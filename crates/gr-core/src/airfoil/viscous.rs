//! Viskoz–viskoz olmayan bağlaşımlı profil çözücüsü.
//!
//! Formülasyon: Drela, "XFOIL: An Analysis and Design System for Low
//! Reynolds Number Airfoils" (1989) ve Drela & Giles (1987).
//! - Sınır tabakasının yer değiştirme etkisi yüzey ve iz boyunca kaynak
//!   panelleriyle (σ = dm/dξ, m = ue·δ*) temsil edilir.
//! - Kenar hızları kütle açığına doğrusal bağlıdır: ue = ue_inv + D·m.
//! - Tüm istasyonlarda (θ, m, N veya √Cτ) bilinmeyenleri, iki yüzey ve iz
//!   için integral denklemlerle birlikte tek bir Newton sisteminde çözülür.
//! Ayrıklaştırma bu projeye özgüdür (yamuk kuralı, logaritmik biçim);
//! XFOIL kodu kullanılmamıştır.

use super::panel::{psi_panel_cut, source_velocity, Assembly, Lu, SolveError};
use super::Airfoil;
use crate::bl::closure::*;

#[derive(Debug, Clone, Copy)]
pub struct ViscousOptions {
    /// Kirişe göre Reynolds sayısı
    pub re: f64,
    pub ncrit: f64,
    /// Zorlanmış geçiş konumu x/c (1.0 = serbest)
    pub xtr_upper: f64,
    pub xtr_lower: f64,
    /// Türbülanslı Cf çarpanı (1.0 = XFOIL uyumlu)
    pub cffac: Cal,
    pub max_iter: usize,
    /// Yedek strateji (kabarcıklı durumlar için; varsayılan kapalı):
    /// laminer ayrılmalı yüzey ilk tahminde ters modda yürütülür ve Newton
    /// adımında δ* ile ue ayrıca sınırlanır (XFOIL UPDATE gibi).
    pub alt_strategy: bool,
    /// Serbest akım Mach sayısı (0 = sıkıştırılamaz). Kármán–Tsien + sıkıştırılabilir
    /// sınır tabakası kapanışları (XFOIL ile aynı model).
    pub mach: f64,
    /// Polar taramasında bir yönde art arda bu kadar açı yakınsamazsa kalanlar
    /// denenmez (0 = hepsi denenir). Kanat polar tabloları için: tutunma kaybı
    /// ötesindeki umutsuz açılar sürenin çoğunu alıyordu.
    pub give_up: usize,
}

impl ViscousOptions {
    pub fn new(re: f64) -> Self {
        ViscousOptions { re, ncrit: 9.0, xtr_upper: 1.0, xtr_lower: 1.0, cffac: CFFAC_CALIBRATED, max_iter: 80, alt_strategy: false, mach: 0.0, give_up: 0 }
    }
}

#[derive(Debug, Clone)]
pub struct SurfaceData {
    pub x: Vec<f64>,
    pub ue: Vec<f64>,
    pub theta: Vec<f64>,
    pub dstar: Vec<f64>,
    pub cf: Vec<f64>,
    pub hk: Vec<f64>,
}

#[derive(Debug, Clone)]
pub struct ViscousResult {
    pub alpha_deg: f64,
    pub cl: f64,
    pub cd: f64,
    pub cdf: f64,
    pub cdp: f64,
    pub cm: f64,
    pub xtr_upper: f64,
    pub xtr_lower: f64,
    pub converged: bool,
    pub iterations: usize,
    /// Düğümlerde viskoz Cp
    pub cp: Vec<f64>,
    pub upper: SurfaceData,
    pub lower: SurfaceData,
    pub wake: SurfaceData,
    pub state: ViscousState,
}

/// Sınır tabakası durumu: bir sonraki hücum açısında başlangıç olarak kullanılır
#[derive(Debug, Clone)]
pub struct ViscousState {
    k: usize,
    th: Vec<f64>,
    mm: Vec<f64>,
    zz: Vec<f64>,
    regime: Vec<Regime>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ViscousError {
    Singular,
    Geometry,
    /// Aynı yönde önceki açılar yakınsamadığı için denenmedi
    NotAttempted,
}

impl From<SolveError> for ViscousError {
    fn from(_: SolveError) -> Self {
        ViscousError::Singular
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Regime {
    Laminar,
    Turbulent,
    Wake,
}

/// Bir istasyonun yerel değişkenleri
#[derive(Clone, Copy)]
struct St {
    th: f64,
    m: f64,
    z: f64,
    ue: f64,
    xi: f64,
    x: f64,
}

struct Closure {
    h: f64,
    hk: f64,
    rt: f64,
    cf: f64,
    hs: f64,
    di: f64,
    cq: f64,
    de: f64,
    us: f64,
    uq: f64,
    ax: f64,
    /// sıkıştırılabilir kenar hızı, yerel M², yoğunluk oranı, H**
    u: f64,
    msq: f64,
    rho: f64,
    hc: f64,
}

/// Akış bağlamı: Reynolds ve sıkıştırılabilirlik (XFOIL BLPRV/BLKIN ile aynı).
/// Sutherland oranı XFOIL'de fiilen 0 (HVRAT atanmaz): μ ∝ T^½·(ρ-ölçek).
#[derive(Clone, Copy)]
struct Flow {
    /// 1/Re (sıkıştırılamaz kullanım: Thwaites başlangıcı vb.)
    nu: f64,
    kt: crate::airfoil::compressible::Kt,
    hstinv: f64,
    rstbl: f64,
    reybl: f64,
}

const GM1: f64 = 0.4;

impl Flow {
    fn new(re: f64, mach: f64) -> Self {
        let kt = crate::airfoil::compressible::Kt::new(mach);
        let m = kt.mach;
        let hstinv = GM1 * m * m / (1.0 + 0.5 * GM1 * m * m);
        let rstbl = (1.0 + 0.5 * GM1 * m * m).powf(1.0 / GM1);
        let herat = 1.0 - 0.5 * hstinv;
        Flow { nu: 1.0 / re, kt, hstinv, rstbl, reybl: re * herat.sqrt() }
    }
}

fn closure(s: &St, reg: Regime, fl: &Flow, cffac: Cal) -> Closure {
    let ue = s.ue.abs().max(1e-6);
    let th = s.th.max(1e-12);
    let dstar = s.m / ue;
    let h = dstar / th;
    // Sıkıştırılabilir kenar hızı, yerel Mach², yoğunluk ve viskozite
    let u = fl.kt.speed(ue).max(1e-6);
    let u2h = u * u * fl.hstinv;
    let msq = u2h / (GM1 * (1.0 - 0.5 * u2h));
    let herat = 1.0 - 0.5 * u2h;
    let rho = fl.rstbl * (1.0 + 0.5 * GM1 * msq).powf(-1.0 / GM1);
    let visc = herat.sqrt() / fl.reybl;
    let hk0 = (h - 0.29 * msq) / (1.0 + 0.113 * msq);
    let hk = if reg == Regime::Wake { hk0.max(1.00005) } else { hk0.max(1.05) };
    let rt = (rho * u * th / visc).max(1.0);
    let hcv = hc(hk, msq);
    match reg {
        Regime::Laminar => {
            let hs = hs_lam(hk);
            Closure {
                h,
                hk,
                rt,
                cf: cf_lam(hk, rt),
                hs,
                di: di_lam(hk, rt),
                cq: 0.0,
                de: delta(th, hk, dstar),
                us: 0.0,
                uq: 0.0,
                ax: dn_dx(hk, th, rt),
                u,
                msq,
                rho,
                hc: hcv,
            }
        }
        Regime::Turbulent | Regime::Wake => {
            let wake = reg == Regime::Wake;
            let hs = hs_turb_m(hk, rt, msq);
            let us = us(hs, hk, h, cffac.gb).min(if wake { 0.99995 } else { 0.98 });
            let sq = s.z.max(1e-7);
            let (cf, di) = if wake {
                let d = sq * sq * (0.995 - us) * 2.0 / hs + 0.15 * (0.995 - us).powi(2) / rt * 2.0 / hs;
                (0.0, 2.0 * d)
            } else {
                (cf_turb_m(hk, rt, msq, cffac), di_turb_m(hk, rt, hs, h, sq, cffac, msq))
            };
            let ald = if wake { DLCON } else { 1.0 };
            let hkc = if wake { hk - 1.0 } else { (hk - 1.0 - 18.0 / rt).max(0.01) };
            let hr = hkc / (GACON * ald * hk);
            let uq = (0.5 * cf - hr * hr) / (cffac.gb * dstar.max(1e-12));
            Closure { h, hk, rt, cf, hs, di, cq: cq(hs, hk, h, rt, wake, cffac.gb), de: delta(th, hk, dstar), us, uq, ax: 0.0, u, msq, rho, hc: hcv }
        }
    }
}

/// Akış yönünde ağırlık (Drela): Hk iki istasyon arasında hızlı değişirse
/// yamuk kuralından (0.5) geri Euler'e (1.0) kayar; durma noktası
/// civarında tek-çift salınımı önler.
fn upw(ca: &Closure, cb: &Closure, wake: bool) -> f64 {
    let hl = ((cb.hk - 1.0) / (ca.hk - 1.0)).abs().max(1e-12).ln();
    let hdcon = if wake { 1.0 } else { 5.0 } / (cb.hk * cb.hk);
    1.0 - 0.5 * (-(hl * hl).min(15.0) * hdcon).exp()
}

/// İki istasyon arası momentum + şekil denklemleri (log biçimi).
/// `w`: b istasyonunun ağırlığı (0.5 yamuk, 1 geri Euler)
fn mom_shape_w(a: &St, b: &St, ca: &Closure, cb: &Closure, w: f64) -> (f64, f64) {
    let dx = b.xi - a.xi;
    // sıkıştırılabilir kenar hızı oranı (M=0'da ue oranı)
    let ul = (cb.u / ca.u).ln();
    let av = |p: f64, q: f64| (1.0 - w) * p + w * q;
    let ha = av(ca.h, cb.h);
    let ma = av(ca.msq, cb.msq);
    let hca = av(ca.hc, cb.hc);
    let hsa = av(ca.hs, cb.hs);
    let cfx = av(ca.cf / a.th, cb.cf / b.th);
    let dix = av(ca.di / a.th, cb.di / b.th);
    let r1 = (b.th / a.th).ln() + (ha + 2.0 - ma) * ul - dx * 0.5 * cfx;
    let r2 = (cb.hs / ca.hs).ln() + (2.0 * hca / hsa + 1.0 - ha) * ul - dx * (dix - 0.5 * cfx);
    (r1, r2)
}

fn mom_shape(a: &St, b: &St, ca: &Closure, cb: &Closure, wake: bool) -> (f64, f64) {
    mom_shape_w(a, b, ca, cb, upw(ca, cb, wake))
}

/// Gecikme denklemi (türbülanslı/iz), √Cτ için
fn lag(a: &St, b: &St, ca: &Closure, cb: &Closure, sa: f64, sb: f64, wake: bool) -> f64 {
    let dx = b.xi - a.xi;
    let ul = (cb.u / ca.u).ln();
    let ald = if wake { DLCON } else { 1.0 };
    let w = upw(ca, cb, wake);
    let de = 0.5 * (ca.de + cb.de);
    let usa = 0.5 * (ca.us + cb.us);
    let scc = SCCON * 1.333 / (1.0 + usa);
    let cqa = (1.0 - w) * ca.cq + w * cb.cq;
    let s = (1.0 - w) * sa + w * sb;
    let uqa = 0.5 * (ca.uq + cb.uq);
    scc * (cqa - s * ald) * dx - 2.0 * de * (sb.max(1e-7) / sa.max(1e-7)).ln() + 2.0 * de * (uqa * dx - ul)
}

/// Geçiş aralığındaki ara durum: θ, δ*, ue, ξ, x doğrusal ara değer
fn interp_st(a: &St, b: &St, f: f64) -> St {
    let da = a.m / a.ue.abs().max(1e-6);
    let db = b.m / b.ue.abs().max(1e-6);
    let ue = a.ue + f * (b.ue - a.ue);
    let dstar = da + f * (db - da);
    St { th: a.th + f * (b.th - a.th), m: dstar * ue, z: 0.0, ue, xi: a.xi + f * (b.xi - a.xi), x: a.x + f * (b.x - a.x) }
}

/// Başlangıç tahmininde ters mod yürütme (deneysel)
const INVERSE_INIT: bool = false;

/// Durma noktasından sonra geri Euler kullanılan aralık sayısı
const NEAR_STAG_BACKWARD: usize = 6;

/// Durma noktası paneli histerezisi: yalnızca durma noktası ortak düğüme
/// panel boyunun %1'inden yakınsa (simetrik profil, α = 0'da düğüm üstü)
const STAG_HYSTERESIS: bool = true;

#[derive(Clone, Copy)]
enum Block {
    /// Durma noktasından sonraki ilk istasyon
    Stag(usize),
    /// Durma noktasına çok yakın düğüm (i), komşusuna (j) bağlanır:
    /// θ_i = θ_j, m_i = m_j·ξ_i/ξ_j (durma noktasında m → 0 doğrusal)
    Tie(usize, usize),
    /// Aralık (önceki, bu), bölge bilgisiyle
    Interval(usize, usize),
    /// İzin ilk istasyonu: üst firar kenarı, alt firar kenarı, iz
    WakeStart(usize, usize, usize),
}

struct Problem {
    flow: Flow,
    opts: ViscousOptions,
    /// düğüm sayısı (profil n+1 + iz nw)
    nn: usize,
    regime: Vec<Regime>,
    xi: Vec<f64>,
    xc: Vec<f64>,
    blocks: Vec<Block>,
    /// zorlanmış geçiş x/c, düğüm bazında (üst/alt)
    xforce: Vec<f64>,
    /// düğümün kendi yüzeyindeki sırası (durma noktasından itibaren)
    rank: Vec<usize>,
    gap: f64,
}

/// Aralık büyütme oranı: uç oranların aritmetik ortalaması. (XFOIL AXSET'teki
/// karesel ortalama + DAX denendi: MH121'deki geçiş farkını gidermedi, NACA 4415
/// Re 3e5'te yakınsamayı bozdu.)
fn ax_interval(ax1: f64, ax2: f64, _n1: f64, _n2: f64, _t1: f64, _t2: f64, _ncrit: f64) -> f64 {
    0.5 * (ax1 + ax2)
}

impl Problem {
    /// Geçiş oranı f ∈ [0,1]: aralık (a laminer, b türbülanslı) içinde
    fn transition_fraction(&self, a: &St, b: &St, ia: usize) -> f64 {
        let ca = closure(a, Regime::Laminar, &self.flow, CFFAC_XFOIL);
        let cbl = closure(&St { z: 0.0, ..*b }, Regime::Laminar, &self.flow, CFFAC_XFOIL);
        let n2 = a.z + (b.xi - a.xi) * ax_interval(ca.ax, cbl.ax, a.z, self.opts.ncrit, a.th, b.th, self.opts.ncrit);
        let mut f: f64 = if n2 > a.z + 1e-12 { ((self.opts.ncrit - a.z) / (n2 - a.z)).clamp(0.0, 1.0) } else { 1.0 };
        let xf = self.xforce[ia];
        if xf < 1.0 && b.x > a.x {
            let ff = ((xf - a.x) / (b.x - a.x)).clamp(0.0, 1.0);
            if xf <= b.x {
                f = f.min(ff);
            }
        }
        f
    }

    fn residual(&self, blk: Block, s: &[St]) -> [f64; 3] {
        let nu = &self.flow;
        let cf = self.opts.cffac;
        match blk {
            Block::Stag(i) => {
                let a = &s[i];
                let c = closure(a, Regime::Laminar, nu, cf);
                let t0 = (0.075 * nu.nu * a.xi.max(1e-12) / a.ue.abs().max(1e-9)).sqrt();
                [(a.th / t0).ln(), c.h - 2.216, a.z]
            }
            Block::Tie(i, j) => {
                let (a, b) = (&s[i], &s[j]);
                [a.th / b.th - 1.0, (a.m - b.m * a.xi / b.xi) / b.m.abs().max(1e-12), a.z]
            }
            Block::WakeStart(u, l, w) => {
                let (su, sl, sw) = (&s[u], &s[l], &s[w]);
                let du = su.m / su.ue.abs().max(1e-6);
                let dl = sl.m / sl.ue.abs().max(1e-6);
                let dw = sw.m / sw.ue.abs().max(1e-6);
                let tt = su.th + sl.th;
                let ct = (su.z * su.z * su.th + sl.z * sl.z * sl.th) / tt;
                [sw.th / tt - 1.0, (dw - (du + dl)) / tt, sw.z * sw.z - ct]
            }
            Block::Interval(ia, ib) => {
                let (a, b) = (&s[ia], &s[ib]);
                let (ra, rb) = (self.regime[ia], self.regime[ib]);
                if ra == Regime::Laminar && rb == Regime::Turbulent {
                    // Geçiş aralığı: laminer 1→t, türbülanslı t→2
                    let f = self.transition_fraction(a, b, ia);
                    let t = interp_st(a, b, f);
                    let cal = closure(a, Regime::Laminar, nu, cf);
                    let ctl = closure(&t, Regime::Laminar, nu, cf);
                    let (r1a, r2a) = mom_shape(a, &t, &cal, &ctl, false);
                    // türbülanslı başlangıç √Cτ: Drela, CTR·Cτ_EQ½
                    let mut tt = t;
                    let ct0 = closure(&St { z: 0.01, ..t }, Regime::Turbulent, nu, cf);
                    let hk_t = ct0.hk;
                    tt.z = CTRCON * (-CTRCEX / (hk_t - 1.0)).exp() * ct0.cq;
                    let ctt = closure(&tt, Regime::Turbulent, nu, cf);
                    let cb = closure(b, Regime::Turbulent, nu, cf);
                    let (r1b, r2b) = mom_shape(&tt, b, &ctt, &cb, false);
                    let r3 = lag(&tt, b, &ctt, &cb, tt.z, b.z, false);
                    [r1a + r1b, r2a + r2b, r3]
                } else {
                    let ca = closure(a, ra, nu, cf);
                    let cb = closure(b, rb, nu, cf);
                    // Durma noktası yakınında şekil denklemi katıdır: ilk
                    // aralıklarda geri Euler (L-kararlı) salınımı söndürür
                    let (r1, r2) = if self.rank[ib] <= NEAR_STAG_BACKWARD {
                        mom_shape_w(a, b, &ca, &cb, 1.0)
                    } else {
                        mom_shape(a, b, &ca, &cb, rb == Regime::Wake)
                    };
                    let r3 = match rb {
                        Regime::Laminar => b.z - a.z - (b.xi - a.xi) * ax_interval(ca.ax, cb.ax, a.z, b.z, a.th, b.th, self.opts.ncrit),
                        Regime::Turbulent => lag(a, b, &ca, &cb, a.z, b.z, false),
                        Regime::Wake => lag(a, b, &ca, &cb, a.z, b.z, true),
                    };
                    [r1, r2, r3]
                }
            }
        }
    }

    /// Bloğun bağlı olduğu düğümler
    fn deps(blk: Block) -> Vec<usize> {
        match blk {
            Block::Stag(i) => vec![i],
            Block::Tie(i, j) => vec![i, j],
            Block::Interval(a, b) => vec![a, b],
            Block::WakeStart(u, l, w) => vec![u, l, w],
        }
    }

    fn owner(blk: Block) -> usize {
        match blk {
            Block::Stag(i) => i,
            Block::Tie(i, _) => i,
            Block::Interval(_, b) => b,
            Block::WakeStart(_, _, w) => w,
        }
    }
}

/// Viskoz analiz. Profil normalize olmalı (kiriş 1).
pub fn solve_viscous(airfoil: &Airfoil, alpha_deg: f64, opts: &ViscousOptions) -> Result<ViscousResult, ViscousError> {
    solve_viscous_from(airfoil, alpha_deg, opts, None)
}

/// Tek açı, yakınsamazsa sürekli başlatma stratejileriyle
pub fn solve_viscous_robust(airfoil: &Airfoil, alpha_deg: f64, opts: &ViscousOptions) -> Result<ViscousResult, ViscousError> {
    // Komşu açılarla birlikte çöz: düzgünlük denetimi yanlış çözüm dalını
    // yakalayabilsin (tek nokta tek başına doğrulanamaz).
    let al = [alpha_deg - 1.0, alpha_deg, alpha_deg + 1.0];
    solve_polar(airfoil, &al, opts).swap_remove(1)
}

/// Polar taraması: α = 0'a en yakın açıdan başlayıp iki yöne ilerler; her
/// açı bir öncekinin yakınsamış çözümünden başlar (XFOIL ASEQ gibi).
/// Yakınsamayan noktalar da döner (`converged = false`).
pub fn solve_polar(airfoil: &Airfoil, alphas: &[f64], opts: &ViscousOptions) -> Vec<Result<ViscousResult, ViscousError>> {
    let mut idx: Vec<usize> = (0..alphas.len()).collect();
    if alphas.is_empty() {
        return vec![];
    }
    idx.sort_by(|&a, &b| alphas[a].total_cmp(&alphas[b]));
    let nearest = |target: f64| (0..idx.len()).min_by(|&a, &b| (alphas[idx[a]] - target).abs().total_cmp(&(alphas[idx[b]] - target).abs())).unwrap_or(0);
    let mut start = nearest(0.0);
    let mut out: Vec<Option<Result<ViscousResult, ViscousError>>> = (0..alphas.len()).map(|_| None).collect();
    // Bir açıyı çöz; yakınsamazsa: (1) soğuk başlangıç, (2) son yakınsamış
    // açıdan ara adımlarla (yarıya bölerek) ilerle.
    let solve_robust = |alpha: f64, warm: Option<&(f64, ViscousState)>, quick: bool| -> Result<ViscousResult, ViscousError> {
        // Komşu açıdan başlayan çözüm ya ~30 adımda yakınsar ya da hiç; tablo
        // kurarken umutsuz açıda bekleme
        let short = ViscousOptions { max_iter: if quick { 40.min(opts.max_iter) } else { opts.max_iter }, ..opts.clone() };
        let first = solve_viscous_from(airfoil, alpha, &short, warm.map(|w| &w.1));
        if matches!(&first, Ok(r) if r.converged) {
            return first;
        }
        // (Re > 2·10⁶'da soğuk çözüm daha çok adım ister)
        let trial = ViscousOptions { max_iter: if quick && opts.re < 2e6 { 60.min(opts.max_iter) } else { opts.max_iter }, ..opts.clone() };
        let cold = solve_viscous_from(airfoil, alpha, &trial, None);
        if matches!(&cold, Ok(r) if r.converged) {
            return cold;
        }
        // Laminer kabarcıklı durumlar: ters modlu ilk tahminle soğuk başlangıç
        let alt = ViscousOptions { alt_strategy: true, ..opts.clone() };
        let cold_alt = solve_viscous_from(airfoil, alpha, &ViscousOptions { alt_strategy: true, ..trial }, None);
        if matches!(&cold_alt, Ok(r) if r.converged) {
            return cold_alt;
        }
        // Tablo kurarken (`give_up`) boş açı ara değerle dolar: uzun kurtarma
        // denemeleri (açı başına saniyeler) yalnız vazgeçmeden önceki son açıda yapılır
        if quick {
            return first;
        }
        // Geçiş sürekliliği: geçişi zorlayarak çöz (laminer kabarcık yok,
        // kolay), bu çözümden serbest geçişe dön; geçiş Newton'da kayar.
        for xf in [0.3, 0.1, 0.6] {
            let forced = ViscousOptions { xtr_upper: opts.xtr_upper.min(xf), xtr_lower: opts.xtr_lower.min(xf), ..opts.clone() };
            let Ok(rf) = solve_viscous_from(airfoil, alpha, &forced, None) else { continue };
            if !rf.converged {
                continue;
            }
            for o in [opts, &alt] {
                if let Ok(r) = solve_viscous_from(airfoil, alpha, o, Some(&rf.state)) {
                    if r.converged {
                        return Ok(r);
                    }
                }
            }
        }
        // Sürekli başlatma: kolay bir açıdan hedefe ≤1° adımlarla yürü
        if warm.is_none() {
            for (a0, o) in [0.0_f64, 2.0, -2.0, 4.0].into_iter().flat_map(|a| [(a, opts), (a, &alt)]) {
                if (a0 - alpha).abs() < 1e-9 {
                    continue;
                }
                let Ok(r0) = solve_viscous_from(airfoil, a0, o, None) else { continue };
                if !r0.converged {
                    continue;
                }
                let n = ((alpha - a0).abs().ceil() as usize).max(1);
                let mut st = r0.state;
                let mut ok = true;
                for k in 1..=n {
                    let a = a0 + (alpha - a0) * k as f64 / n as f64;
                    match solve_viscous_from(airfoil, a, opts, Some(&st)) {
                        Ok(r) if r.converged => {
                            if k == n {
                                return Ok(r);
                            }
                            st = r.state;
                        }
                        _ => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    break;
                }
            }
        }
        if let Some((a0, st0)) = warm {
            let mut a_ok = *a0;
            let mut st = st0.clone();
            let mut step = (alpha - a_ok) / 2.0;
            for _ in 0..8 {
                let a_try = if (alpha - a_ok).abs() <= step.abs() { alpha } else { a_ok + step };
                match solve_viscous_from(airfoil, a_try, opts, Some(&st)) {
                    Ok(r) if r.converged => {
                        if a_try == alpha {
                            return Ok(r);
                        }
                        a_ok = a_try;
                        st = r.state;
                    }
                    _ => step /= 2.0,
                }
            }
        }
        first
    };
    let run = |order: Vec<usize>, seed: Option<(f64, ViscousState)>, out: &mut Vec<Option<Result<ViscousResult, ViscousError>>>| {
        let mut warm = seed;
        let mut fails = 0;
        for q in order {
            let i = idx[q];
            if out[i].is_some() {
                fails += 1; // başlangıç aranırken denendi, yakınsamadı
                continue;
            }
            // Negatif taraf yalnız kuyrukta ve dalışta kullanılır: iki denemede bırak
            let down = opts.give_up > 2 && warm.as_ref().is_some_and(|w| alphas[i] < w.0.min(0.0));
            let limit = if down { 2 } else { opts.give_up };
            if opts.give_up > 0 && fails >= limit {
                out[i] = Some(Err(ViscousError::NotAttempted));
                continue;
            }
            let r = solve_robust(alphas[i], warm.as_ref(), opts.give_up > 0 && warm.is_some() && (down || fails + 1 < limit));
            if let Ok(v) = &r {
                if v.converged {
                    warm = Some((alphas[i], v.state.clone()));
                }
            }
            fails = if matches!(&r, Ok(v) if v.converged) { 0 } else { fails + 1 };
            out[i] = Some(r);
        }
        warm
    };
    let mut first = run(vec![start], None, &mut out);
    // `give_up` iki yönü hemen kapatır: α ≈ 0 yakınsamıyorsa (yüksek kamber,
    // düşük Re) tutunan bir başlangıç açısı aranır; yoksa bütün polar kaybolurdu.
    if opts.give_up > 0 && first.is_none() {
        for target in [6.0, 10.0, 3.0] {
            let q = nearest(target);
            if out[idx[q]].is_some() {
                continue;
            }
            first = run(vec![q], None, &mut out);
            if first.is_some() {
                start = q;
                break;
            }
        }
        if first.is_none() {
            if let Some((q, r)) = start_from_other_re(airfoil, alphas, &idx, opts) {
                first = Some((alphas[idx[q]], r.state.clone()));
                out[idx[q]] = Some(Ok(r));
                start = q;
                for (p, &i) in idx.iter().enumerate() {
                    if p != q {
                        out[i] = None; // soğuk denenip kalanlar yeni başlangıçtan tekrar
                    }
                }
            }
        }
        if first.is_none() {
            return out.into_iter().map(|r| r.unwrap_or(Err(ViscousError::NotAttempted))).collect();
        }
    }
    run((start + 1..idx.len()).collect(), first.clone(), &mut out);
    run((0..start).rev().collect(), first, &mut out);
    let mut out: Vec<Result<ViscousResult, ViscousError>> = out.into_iter().map(|r| r.unwrap()).collect();

    // Düzgünlük denetimi: yakınsamış ama komşularından belirgin sapan nokta
    // (farklı çözüm dalı) komşusunun çözümünden yeniden başlatılır.
    for _pass in 0..2 {
        for q in 1..idx.len().saturating_sub(1) {
            // En yakın yakınsamış komşular (araya yakınsamamış nokta düşebilir)
            let conv = |j: usize| matches!(&out[idx[j]], Ok(r) if r.converged);
            let Some(qa) = (0..q).rev().find(|&j| conv(j)) else { continue };
            let Some(qb) = (q + 1..idx.len()).find(|&j| conv(j)) else { continue };
            let (a, i, b) = (idx[qa], idx[q], idx[qb]);
            let (Ok(ra), Ok(ri), Ok(rb)) = (&out[a], &out[i], &out[b]) else { continue };
            let w = (alphas[i] - alphas[a]) / (alphas[b] - alphas[a]);
            let pred = ra.cl + w * (rb.cl - ra.cl);
            if ri.converged && (ri.cl - pred).abs() < 0.06 {
                continue;
            }
            let mut best: Option<ViscousResult> = None;
            for nb in [&out[a], &out[b]] {
                let Ok(nbr) = nb else { continue };
                if let Ok(r) = solve_viscous_from(airfoil, alphas[i], opts, Some(&nbr.state)) {
                    if r.converged && best.as_ref().is_none_or(|bb| (r.cl - pred).abs() < (bb.cl - pred).abs()) {
                        best = Some(r);
                    }
                }
            }
            if let Some(bst) = best {
                let cur = (ri.cl - pred).abs();
                if !ri.converged || (bst.cl - pred).abs() < cur {
                    out[i] = Ok(bst);
                }
            }
        }
    }
    out
}

/// Hiçbir açıda soğuk başlangıç tutmuyorsa (yüksek kamber, düşük Re): çözümün
/// kolay olduğu bir Re'den istenen Re'ye en çok %20'lik adımlarla yürünür.
fn start_from_other_re(airfoil: &Airfoil, alphas: &[f64], idx: &[usize], opts: &ViscousOptions) -> Option<(usize, ViscousResult)> {
    let alt = ViscousOptions { alt_strategy: true, ..opts.clone() };
    for target in [7.0, 4.0] {
        let q = (0..idx.len()).min_by(|&a, &b| (alphas[idx[a]] - target).abs().total_cmp(&(alphas[idx[b]] - target).abs()))?;
        let al = alphas[idx[q]];
        for f in [1.5_f64, 0.67, 2.25, 0.45, 3.4, 5.0] {
            let re0 = opts.re * f;
            let Some(mut st) = [opts, &alt].into_iter().find_map(|o| {
                let o = ViscousOptions { re: re0, ..o.clone() };
                solve_viscous_from(airfoil, al, &o, None).ok().filter(|r| r.converged).map(|r| r.state)
            }) else {
                continue;
            };
            let n = (f.ln().abs() / 1.2f64.ln()).ceil() as i32;
            for k in 1..=n {
                let o = ViscousOptions { re: re0 * f.powf(-(k as f64) / n as f64), ..opts.clone() };
                match solve_viscous_from(airfoil, al, &o, Some(&st)) {
                    Ok(r) if r.converged => {
                        if k == n {
                            return Some((q, r));
                        }
                        st = r.state;
                    }
                    _ => break,
                }
            }
        }
    }
    None
}

pub fn solve_viscous_from(
    airfoil: &Airfoil,
    alpha_deg: f64,
    opts: &ViscousOptions,
    warm: Option<&ViscousState>,
) -> Result<ViscousResult, ViscousError> {
    let asm = Assembly::new(airfoil)?;
    let n = asm.n; // panel
    let np = n + 1; // profil düğümü
    let a = alpha_deg.to_radians();
    let (ca, sa) = (a.cos(), a.sin());
    let nu = 1.0 / opts.re;
    let flow = Flow::new(opts.re, opts.mach);

    // Viskoz olmayan γ (akım fonksiyonu formülasyonu)
    let g_inv: Vec<f64> = {
        let mut g = asm.lu.solve(asm.rhs(|i| ca * asm.y[i] - sa * asm.x[i]));
        g.truncate(n + 1);
        g
    };

    // ---- İz geometrisi: firar kenarından akım çizgisi takibi ----
    let nw = (n / 8 + 2).max(10);
    let chord = 1.0;
    let ds0 = 0.5 * (asm.len[0] + asm.len[n - 1]);
    let mut r: f64 = 1.1;
    for _ in 0..100 {
        // ds0·(rᴺ⁻¹ − 1)/(r − 1) = chord
        let f = |r: f64| ds0 * (r.powi(nw as i32 - 1) - 1.0) / (r - 1.0) - chord;
        let d = (f(r + 1e-7) - f(r)) / 1e-7;
        r -= f(r) / d;
    }
    let vel_inv = |px: f64, py: f64| {
        let v = asm.vortex_unit_velocity(px, py, None);
        let mut vx = ca;
        let mut vy = sa;
        for k in 0..np {
            vx += g_inv[k] * v[k].0;
            vy += g_inv[k] * v[k].1;
        }
        (vx, vy)
    };
    let mut wx = vec![0.5 * (asm.x[0] + asm.x[n])];
    let mut wy = vec![0.5 * (asm.y[0] + asm.y[n])];
    let (mut dirx, mut diry) = {
        let bx = -asm.tx[0] + asm.tx[n - 1];
        let by = -asm.ty[0] + asm.ty[n - 1];
        let l = bx.hypot(by);
        (bx / l, by / l)
    };
    let mut ds = ds0;
    for k in 1..nw {
        let (px, py) = (wx[k - 1], wy[k - 1]);
        if k > 1 {
            let (vx, vy) = vel_inv(px + 0.5 * ds * dirx, py + 0.5 * ds * diry);
            let l = vx.hypot(vy);
            dirx = vx / l;
            diry = vy / l;
        }
        wx.push(px + ds * dirx);
        wy.push(py + ds * diry);
        ds *= r;
    }
    let nwp = nw - 1; // iz paneli
    let ns = n + nwp; // toplam kaynak paneli
    let nn = np + nw; // toplam düğüm (bilinmeyen grubu)

    // Kaynak paneli uç noktaları
    let panel_ends = |j: usize| -> (f64, f64, f64, f64) {
        if j < n {
            (asm.x[j], asm.y[j], asm.x[j + 1], asm.y[j + 1])
        } else {
            let w = j - n;
            (wx[w], wy[w], wx[w + 1], wy[w + 1])
        }
    };

    // ---- G: dγ/dσ — her kaynak panelinin düğümlerdeki akım fonksiyonu ----
    let mut gmat = vec![0.0; np * ns]; // satır: düğüm, sütun: panel
    for j in 0..ns {
        let (x1, y1, x2, y2) = panel_ends(j);
        let l = (x2 - x1).hypot(y2 - y1);
        let (tx, ty) = ((x2 - x1) / l, (y2 - y1) / l);
        let g = asm.lu.solve(asm.rhs(|i| psi_panel_cut(asm.x[i] - x1, asm.y[i] - y1, tx, ty, l, j >= n).2));
        for k in 0..np {
            gmat[k * ns + j] = g[k];
        }
    }
    if std::env::var("GR_GCHECK").is_ok() {
        // Eski (normal hız) formülasyonuyla karşılaştır: σ'nın γ'ya etkisi
        // Neumann: A_n γ = −(Bs − ½I)σ; A_n eski matris yok, bunun yerine
        // fiziksel kontrol: birim σ panel j'de → γ değişimi (ψ yöntemi)
        for &j in &[n / 4, n / 2, 3 * n / 4, n + 2] {
            let col: Vec<f64> = (0..np).map(|k| gmat[k * ns + j]).collect();
            let near: Vec<String> = (j.saturating_sub(2)..(j + 3).min(np)).map(|k| format!("{:+.3}", col[k])).collect();
            eprintln!("  G sütun {j}: max|G| = {:.3e}, j civarı {:?}, Σ = {:+.3e}", col.iter().fold(0.0f64, |m, v| m.max(v.abs())), near, col.iter().sum::<f64>());
        }
    }
    // ---- İz paneli orta noktalarında teğet hız: c_w + Wm·σ ----
    let mut wc = vec![0.0; nwp];
    let mut wm = vec![0.0; nwp * ns];
    for w in 0..nwp {
        let px = 0.5 * (wx[w] + wx[w + 1]);
        let py = 0.5 * (wy[w] + wy[w + 1]);
        let l = (wx[w + 1] - wx[w]).hypot(wy[w + 1] - wy[w]);
        let (tx, ty) = ((wx[w + 1] - wx[w]) / l, (wy[w + 1] - wy[w]) / l);
        let vg = asm.vortex_unit_velocity(px, py, None);
        let vgt: Vec<f64> = vg.iter().map(|(vx, vy)| vx * tx + vy * ty).collect();
        wc[w] = ca * tx + sa * ty + (0..np).map(|k| vgt[k] * g_inv[k]).sum::<f64>();
        for j in 0..ns {
            let (x1, y1, x2, y2) = panel_ends(j);
            let (vx, vy) = source_velocity(x1, y1, x2, y2, px, py, j == n + w);
            let mut v = vx * tx + vy * ty;
            for k in 0..np {
                v += vgt[k] * gmat[k * ns + j];
            }
            wm[w * ns + j] = v;
        }
    }

    // ---- İz DÜĞÜMLERİNDE teğet hız (w ≥ 1) ----
    // İz kaynağı XFOIL gibi yarım panellerde doğrusal: düğümde merkezi fark
    // dm/ds, panel ortasında panel farkı. Hız doğrudan düğümde hesaplanır;
    // sürekli şiddette komşu yarım panellerin ln r tekillikleri birbirini
    // götürür (ikisi de düşürülür). Ortalama almak testere dişi m'yi
    // "görünmez" yapıyordu (sahte çözüm dalları).
    let wn = wake_node_matrices(&asm, &gmat, &g_inv, &wx, &wy, n, nw, ns, ca, sa, &panel_ends);

    // Yay uzunluğu (profil)
    let mut sarc = vec![0.0; np];
    for i in 1..np {
        sarc[i] = sarc[i - 1] + asm.len[i - 1];
    }
    let mut warc = vec![0.0; nw];
    for w in 1..nw {
        warc[w] = warc[w - 1] + (wx[w] - wx[w - 1]).hypot(wy[w] - wy[w - 1]);
    }
    let gap = asm.te.map(|t| t.4).unwrap_or(0.0);

    // ---- Durum ----
    // Düğüm bazlı bilinmeyenler: θ, m, z (profil 0..np, iz np..nn)
    let mut th = vec![0.0; nn];
    let mut mm = vec![0.0; nn];
    let mut zz = vec![0.0; nn];
    let mut regime = vec![Regime::Laminar; nn];
    for w in 0..nw {
        regime[np + w] = Regime::Wake;
    }

    // ue = ue_inv + D·m kurulumu (durma noktası paneli k'ya bağlı)
    let gamma_of = |mm: &[f64], k: usize| -> Vec<f64> {
        let sig = sigma(mm, k, &asm, n, nwp, &warc);
        (0..np).map(|i| g_inv[i] + (0..ns).map(|j| gmat[i * ns + j] * sig[j]).sum::<f64>()).collect()
    };
    let find_stag = |g: &[f64]| -> (usize, f64) {
        // γ'nın + → − geçtiği paneller içinde hücum kenarına (en küçük x)
        // en yakını; sivri firar kenarındaki sıfır hız geçişleri elenir
        let ile = (0..np).min_by(|&a, &b| asm.x[a].total_cmp(&asm.x[b])).unwrap();
        let mut k = ile.min(n - 2).max(1);
        let mut best = usize::MAX;
        for i in 1..n - 1 {
            if g[i] >= 0.0 && g[i + 1] < 0.0 {
                let d = i.abs_diff(ile);
                if d < best {
                    best = d;
                    k = i;
                }
            }
        }
        let s = sarc[k] + (sarc[k + 1] - sarc[k]) * g[k] / (g[k] - g[k + 1]);
        (k, s)
    };

    let (mut k, mut sst) = find_stag(&g_inv);
    let mut xi = vec![0.0; nn];
    let mut xc = vec![0.0; nn];
    let set_xi = |k: usize, sst: f64, xi: &mut Vec<f64>, xc: &mut Vec<f64>| {
        for i in 0..np {
            xi[i] = if i <= k { (sst - sarc[i]).max(1e-6) } else { (sarc[i] - sst).max(1e-6) };
            xc[i] = asm.x[i];
        }
        let xte = xi[n].max(xi[0]);
        for w in 0..nw {
            xi[np + w] = xte + warc[w];
            xc[np + w] = wx[w];
        }
    };
    set_xi(k, sst, &mut xi, &mut xc);

    let ue_of = |mm: &[f64], k: usize| -> Vec<f64> {
        let g = gamma_of(mm, k);
        let sig = sigma(mm, k, &asm, n, nwp, &warc);
        let mut ue = vec![0.0; nn];
        for i in 0..np {
            ue[i] = if i <= k { g[i] } else { -g[i] };
        }
        let mid: Vec<f64> = (0..nwp).map(|w| wc[w] + (0..ns).map(|j| wm[w * ns + j] * sig[j]).sum::<f64>()).collect();
        if std::env::var("GR_WCHECK").is_ok() {
            for w in 1..nw.min(8) {
                let old = if w == nw - 1 { mid[nwp - 1] } else { 0.5 * (mid[w - 1] + mid[w]) };
                let newv = wn.c[w] + (0..ns).map(|j| wn.s[w * ns + j] * sig[j]).sum::<f64>() + (0..nw).map(|q| wn.l[w * nw + q] * mm[np + q]).sum::<f64>();
                eprintln!("  iz {w}: eski {old:.5} yeni {newv:.5} m={:.3e}", mm[np + w]);
            }
        }
        for w in 0..nw {
            // İz başlangıcı firar kenarı hızını paylaşır (iki yüzeyin ortalaması)
            ue[np + w] = if w == 0 {
                0.5 * (ue[0] + ue[n])
            } else if w == 1 {
                // Firar kenarına en yakın düğüm: profil γ'sı iz panellerini sabit
                // şiddetli görür; tutarlılık için burada panel ortası ortalaması.
                0.5 * (mid[0] + mid[1])
            } else {
                wn.c[w] + (0..ns).map(|j| wn.s[w * ns + j] * sig[j]).sum::<f64>() + (0..nw).map(|q| wn.l[w * nw + q] * mm[np + q]).sum::<f64>()
            };
        }
        ue
    };

    // ---- Başlangıç tahmini: viskoz olmayan ue ile doğrudan yürütme ----
    {
        let ue0 = ue_of(&vec![0.0; nn], k);
        let p = crate::bl::march::BlParams { nu, ncrit: opts.ncrit, cffac: opts.cffac };
        let sides: [Vec<usize>; 2] = [(0..=k).rev().collect(), (k + 1..np).collect()];
        for side in &sides {
            let xs: Vec<f64> = side.iter().map(|&i| xi[i]).collect();
            let us: Vec<f64> = side.iter().map(|&i| ue0[i].abs().max(1e-4)).collect();
            let t0 = (0.075 * nu * xs[0] / us[0]).sqrt();
            let start = crate::bl::march::Start::Laminar { theta: t0, hk: 2.216, n: 0.0 };
            let mut r = crate::bl::march::march_opt(&xs, &us, start, &p, 0.002, INVERSE_INIT);
            // Doğrudan yürütme laminer ayrılmada yarıda kaldıysa bu yüzeyi ters modla
            // yeniden yürüt (laminer kabarcık → geçiş → yeniden tutunma).
            let laminar_sep = r.stations.last().is_some_and(|s| !s.turbulent);
            if r.stations.len() < side.len() && laminar_sep && opts.alt_strategy {
                let ri = crate::bl::march::march_opt(&xs, &us, start, &p, 0.002, true);
                if ri.stations.len() == side.len() && ri.stations.iter().all(|s| s.theta.is_finite() && s.hk.is_finite()) {
                    r = ri;
                }
            }
            if std::env::var("GR_DEBUG").is_ok() {
                let ns_ = r.stations.len();
                eprintln!("  yürütme: {} istasyon / {} düğüm, ayrılma {:?}, geçiş {:?}", ns_, side.len(), r.x_separation, r.x_transition);
                let every = std::env::var("GR_DEBUG_ALL").is_ok();
                for st in r.stations.iter().rev().take(if every { 999 } else { 3 }).collect::<Vec<_>>().into_iter().rev() {
                    eprintln!("    x={:.4} θ={:.3e} δ*={:.3e} Hk={:.3} z={:.3e} turb={}", st.x, st.theta, st.dstar, st.hk, st.z, st.turbulent);
                }
            }
            for (q, &i) in side.iter().enumerate() {
                if let Some(st) = r.stations.get(q) {
                    th[i] = st.theta;
                    mm[i] = st.dstar * st.ue;
                    zz[i] = st.z;
                    regime[i] = if st.turbulent { Regime::Turbulent } else { Regime::Laminar };
                } else {
                    // ayrılmadan sonra kaba devam
                    let prev = side[q - 1];
                    th[i] = th[prev] * 1.02;
                    let hk: f64 = 2.5;
                    mm[i] = hk * th[i] * us[q];
                    zz[i] = 0.03;
                    regime[i] = Regime::Turbulent;
                }
            }
            // Ayrılma bölgesinde doğrudan yürütme H'yi aşırı büyütür; başlangıç
            // tahmininde H'yi sınırla (XFOIL ters mod yürütmesinin karşılığı):
            // firar kenarında sahte kaynak şiddeti / hız sıçraması oluşmasın
            for (q, &i) in side.iter().enumerate() {
                let hcap = if regime[i] == Regime::Laminar { 3.5 } else { 2.0 };
                mm[i] = mm[i].min(hcap * th[i] * us[q]);
            }
            // firar kenarında türbülanslı olmalı
            let last = *side.last().unwrap();
            if regime[last] == Regime::Laminar {
                regime[last] = Regime::Turbulent;
                zz[last] = 0.03;
            }
        }
        let tt = th[0] + th[n];
        for w in 0..nw {
            th[np + w] = tt;
            mm[np + w] = (mm[0] / ue0[0].abs().max(1e-4) + mm[n] / ue0[n].abs().max(1e-4)) * ue0[np + w].abs().max(0.1);
            zz[np + w] = 0.03;
        }
    }

    if let Some(w) = warm {
        if w.th.len() == nn {
            k = w.k;
            th = w.th.clone();
            mm = w.mm.clone();
            zz = w.zz.clone();
            regime = w.regime.clone();
            set_xi(k, sst, &mut xi, &mut xc);
        }
    }

    let mut prob = Problem {
        flow,
        opts: *opts,
        nn,
        regime: regime.clone(),
        xi: xi.clone(),
        xc: xc.clone(),
        blocks: vec![],
        xforce: (0..nn).map(|i| if i <= k { opts.xtr_upper } else { opts.xtr_lower }).collect(),
        rank: vec![usize::MAX; nn],
        gap,
    };

    let mut converged = false;
    let mut iters = 0;
    // "durma noktasına çok yakın" kararı, histerezisli (yüzey başına)
    let mut near_flag = [false, false];
    for it in 0..opts.max_iter {
        iters = it + 1;
        // Durma noktası ve istasyon düzeni
        let g = gamma_of(&mm, k);
        let (mut k_new, mut s_new) = find_stag(&g);
        // Histerezis (bkz. STAG_HYSTERESIS): düğüm üzerinde salınımı önler
        if STAG_HYSTERESIS && it > 0 && k_new.abs_diff(k) == 1 {
            let shared = if k_new > k { sarc[k + 1] } else { sarc[k] };
            if (s_new - shared).abs() < 0.01 * asm.len[k] {
                k_new = k;
                s_new = s_new.clamp(sarc[k] + 1e-3 * asm.len[k], sarc[k + 1] - 1e-3 * asm.len[k]);
            }
        }
        if k_new != k {
            // taraf değiştiren düğümü durma noktası değerleriyle başlat
            let moved: Vec<usize> = if k_new > k { (k + 1..=k_new).collect() } else { (k_new + 1..=k).collect() };
            for i in moved {
                regime[i] = Regime::Laminar;
                zz[i] = 0.0;
            }
        }
        let k_old = k;
        k = k_new;
        sst = s_new;
        set_xi(k, sst, &mut xi, &mut xc);
        if k != k_old {
            // Taraf değiştiren düğümler ve iki yüzeyin ilk iki istasyonu:
            // durma noktası benzerlik çözümü (Hiemenz/Thwaites)
            let ue_now = ue_of(&mm, k);
            let lo_i = k.min(k_old).saturating_sub(1);
            let hi_i = (k.max(k_old) + 2).min(n);
            for i in lo_i..=hi_i {
                let u = ue_now[i].abs().max(1e-4);
                th[i] = (0.075 * nu * xi[i] / u).sqrt();
                mm[i] = 2.216 * th[i] * u;
                zz[i] = 0.0;
                regime[i] = Regime::Laminar;
            }
        }
        prob.xi = xi.clone();
        prob.xc = xc.clone();
        for i in 0..np {
            prob.xforce[i] = if i <= k { opts.xtr_upper } else { opts.xtr_lower };
        }
        let ue = ue_of(&mm, k);

        // Bölgeler: laminer → (N ≥ Ncrit veya zorlanmış) türbülanslı, firar kenarında zorunlu
        let sides: [Vec<usize>; 2] = [(0..=k).rev().collect(), (k + 1..np).collect()];
        for (q, side) in sides.iter().enumerate() {
            let r = xi[side[0]] / (xi[side[1]] - xi[side[0]]);
            near_flag[q] = if near_flag[q] { r < 0.4 } else { r < 0.2 };
        }
        for (sidx, side) in sides.iter().enumerate() {
            let mut turb = false;
            for q in 0..side.len() {
                let i = side[q];
                let near = near_flag[sidx];
                if q == 0 || (q == 1 && near) {
                    regime[i] = Regime::Laminar;
                    if q == 1 {
                        zz[i] = 0.0;
                    }
                    continue;
                }
                let ip = side[q - 1];
                if !turb {
                    let sa_ = St { th: th[ip], m: mm[ip], z: zz[ip], ue: ue[ip], xi: xi[ip], x: xc[ip] };
                    let sb_ = St { th: th[i], m: mm[i], z: zz[i], ue: ue[i], xi: xi[i], x: xc[i] };
                    let ca_ = closure(&sa_, Regime::Laminar, &flow, CFFAC_XFOIL);
                    let cb_ = closure(&sb_, Regime::Laminar, &flow, CFFAC_XFOIL);
                    let n2 = zz[ip] + (xi[i] - xi[ip]) * ax_interval(ca_.ax, cb_.ax, zz[ip], zz[i], th[ip], th[i], opts.ncrit);
                    let forced = prob.xforce[i] < 1.0 && xc[i] >= prob.xforce[i];
                    if n2 >= opts.ncrit || forced || q == side.len() - 1 {
                        turb = true;
                        if regime[i] != Regime::Turbulent {
                            // geçiş anında √Cτ başlangıcı
                            let c = closure(&St { z: 0.01, ..sb_ }, Regime::Turbulent, &flow, opts.cffac);
                            zz[i] = (CTRCON * (-CTRCEX / (c.hk - 1.0)).exp() * c.cq).max(1e-4);
                        }
                        regime[i] = Regime::Turbulent;
                    } else {
                        if regime[i] != Regime::Laminar {
                            zz[i] = n2;
                        }
                        regime[i] = Regime::Laminar;
                    }
                } else {
                    if regime[i] != Regime::Turbulent {
                        zz[i] = zz[ip].max(1e-4);
                    }
                    regime[i] = Regime::Turbulent;
                }
            }
        }
        if std::env::var("GR_DEBUG").is_ok() {
            let first_turb = |side: &Vec<usize>| side.iter().position(|&i| regime[i] == Regime::Turbulent).map(|q| side[q]);
            eprintln!("    geçiş düğümü üst={:?} alt={:?}", first_turb(&sides[0]), first_turb(&sides[1]));
        }
        prob.regime = regime.clone();

        // Bloklar. İlk düğüm durma noktasına çok yakınsa (komşu aralığın
        // %30'undan az) zincir ikinci düğümden başlar; ilk düğüm kendi
        // benzerlik koşuluyla ayrık çözülür (ue ≈ 0 civarında işaret
        // değişiminin denklemi pürüzlü yapmasını önler).
        for side in &sides {
            for (q, &i) in side.iter().enumerate() {
                prob.rank[i] = q;
            }
        }
        let mut blocks = vec![];
        for (sidx, side) in sides.iter().enumerate() {
            let near = near_flag[sidx];
            let q0 = usize::from(near);
            if near {
                blocks.push(Block::Tie(side[0], side[1]));
            }
            blocks.push(Block::Stag(side[q0]));
            for q in q0 + 1..side.len() {
                blocks.push(Block::Interval(side[q - 1], side[q]));
            }
        }
        blocks.push(Block::WakeStart(0, n, np));
        for w in 1..nw {
            blocks.push(Block::Interval(np + w - 1, np + w));
        }
        if std::env::var("GR_DEBUG").is_ok() {
            let mut cnt = vec![0; nn];
            for &b in &blocks {
                cnt[Problem::owner(b)] += 1;
            }
            let bad: Vec<(usize, i32)> = cnt.iter().enumerate().filter(|(_, c)| **c != 1).map(|(i, c)| (i, *c)).collect();
            if !bad.is_empty() {
                eprintln!("  blok sahipliği hatalı: {:?} (k={k}, ξ0={:.2e}/{:.2e})", bad, xi[k], xi[k + 1]);
            }
        }
        prob.blocks = blocks;

        let t_a = std::time::Instant::now();
        // D matrisi (ue_i'nin m_j'ye duyarlılığı) — sütun sütun
        let dmat = build_d(&asm, &gmat, &wm, &wn, k, n, nw, nwp, ns, &warc);

        // Artıklar ve Jacobian
        let stations: Vec<St> = (0..nn).map(|i| St { th: th[i], m: mm[i], z: zz[i], ue: ue[i], xi: xi[i], x: xc[i] }).collect();
        let nv = 3 * nn;
        // Sütun sırası: önce seyrek yerel değişkenler (θ, z), sonra yoğun m'ler
        // (LU'da dolgu oluşmaz; yoğun kısım nn×nn'ye iner)
        let col = |d: usize, v: usize| if v == 1 { 2 * nn + d } else { 2 * d + v / 2 };
        let mut jac = vec![0.0; nv * nv];
        let mut res = vec![0.0; nv];
        for &blk in &prob.blocks {
            let row = 3 * Problem::owner(blk);
            let r0 = prob.residual(blk, &stations);
            res[row..row + 3].copy_from_slice(&r0);
            for &d in &Problem::deps(blk) {
                // yerel: θ, m, z (ue sabit)
                for v in 0..3 {
                    let mut st = stations.clone();
                    let base = match v {
                        0 => st[d].th,
                        1 => st[d].m,
                        _ => st[d].z,
                    };
                    let h = 1e-6 * base.abs().max(if v == 2 { 1e-4 } else { 1e-10 });
                    match v {
                        0 => st[d].th += h,
                        1 => st[d].m += h,
                        _ => st[d].z += h,
                    }
                    let r1 = prob.residual(blk, &st);
                    for e in 0..3 {
                        jac[(row + e) * nv + col(d, v)] += (r1[e] - r0[e]) / h;
                    }
                }
                // ue üzerinden: ∂R/∂ue_d · D[d][j] → m_j sütunlarına
                let mut st = stations.clone();
                let h = 1e-7 * st[d].ue.abs().max(1e-4);
                st[d].ue += h;
                let r1 = prob.residual(blk, &st);
                for e in 0..3 {
                    let dr = (r1[e] - r0[e]) / h;
                    if dr != 0.0 {
                        let jrow = &mut jac[(row + e) * nv..(row + e + 1) * nv];
                        for j in 0..nn {
                            jrow[2 * nn + j] += dr * dmat[d * nn + j];
                        }
                    }
                }
            }
        }
        if std::env::var("GR_JACCHECK").is_ok() && it == 0 {
            let full = |th: &[f64], mm: &[f64], zz: &[f64]| -> Vec<f64> {
                let ue = ue_of(mm, k);
                let st: Vec<St> = (0..nn).map(|i| St { th: th[i], m: mm[i], z: zz[i], ue: ue[i], xi: xi[i], x: xc[i] }).collect();
                let mut r = vec![0.0; nv];
                for &blk in &prob.blocks {
                    let row = 3 * Problem::owner(blk);
                    r[row..row + 3].copy_from_slice(&prob.residual(blk, &st));
                }
                r
            };
            let r0 = full(&th, &mm, &zz);
            for &j in &[1usize, 40, k, k + 1, 120, n, np, np + 5, nn - 1] {
                let mut m2 = mm.clone();
                let h = 1e-6 * mm[j].abs().max(1e-10);
                m2[j] += h;
                let r1 = full(&th, &m2, &zz);
                let mut worst: (f64, usize, f64, f64) = (0.0, 0, 0.0, 0.0);
                for q in 0..nv {
                    let fd = (r1[q] - r0[q]) / h;
                    let an = jac[q * nv + 2 * nn + j];
                    let e = (fd - an).abs() / (fd.abs().max(an.abs()).max(1e-3));
                    if e > worst.0 {
                        worst = (e, q, fd, an);
                    }
                }
                eprintln!("  dR/dm[{j}]: en kötü bağıl fark {:.2e} satır {}/{} fd={:.4e} jac={:.4e}", worst.0, worst.1 / 3, worst.1 % 3, worst.2, worst.3);
            }
        }
        if std::env::var("GR_DEBUG").is_ok() {
            let bad_r: Vec<usize> = (0..nv).filter(|&q| !res[q].is_finite()).map(|q| q / 3).collect();
            let bad_j = jac.iter().filter(|v| !v.is_finite()).count();
            let bad_d = dmat.iter().filter(|v| !v.is_finite()).count();
            if !bad_r.is_empty() || bad_j > 0 || bad_d > 0 {
                eprintln!("  NaN: artık düğümleri {:?} jac {} D {}", &bad_r[..bad_r.len().min(8)], bad_j, bad_d);
            }
        }
        let t_b = std::time::Instant::now();
        let jac_dbg = if std::env::var("GR_DEBUG").is_ok() { jac.clone() } else { vec![] };
        let Some(lu) = Lu::factor(jac, nv) else {
            if std::env::var("GR_DEBUG").is_ok() {
                eprintln!("  LU tekil (it={it})");
            let zr: Vec<usize> = (0..nv).filter(|&q| (0..nv).all(|c| jac_dbg[q * nv + c] == 0.0)).collect();
            let zc: Vec<usize> = (0..nv).filter(|&c| (0..nv).all(|q| jac_dbg[q * nv + c] == 0.0)).collect(); // (permütasyonlu sütun)
            eprintln!("  sıfır satır {:?} sıfır sütun {:?}", zr.iter().map(|q| (q / 3, q % 3)).collect::<Vec<_>>(), zc.iter().map(|q| (q / 3, q % 3)).collect::<Vec<_>>());
            for &i in &[0usize, 1, n - 1, n, np] {
                eprintln!("  node {i} reg={:?} ue={:+.4e} th={:.3e} m={:.3e} z={:.3e} xi={:.4e}", regime[i], ue[i], th[i], mm[i], zz[i], xi[i]);
            }
            }
            break;
        };
        let dxp = lu.solve(res.iter().map(|v| -v).collect());
        // sütun sırasından düğüm sırasına (θ, m, z)
        let mut dx = vec![0.0; nv];
        for d in 0..nn {
            for v in 0..3 {
                dx[3 * d + v] = dxp[col(d, v)];
            }
        }
        if std::env::var("GR_TIME").is_ok() { eprintln!("jac {:.3}s lu {:.3}s", (t_b - t_a).as_secs_f64(), t_b.elapsed().as_secs_f64()); }

        // Sönümleme (XFOIL'deki gibi bağıl değişim sınırları)
        let mut rlx: f64 = 1.0;
        let mut dmax: f64 = 0.0;
        let mut dmax_at = (0usize, 0usize);
        // ue değişimi Δue = D·Δm; δ* değişimi buradan: Δδ* = (Δm − δ*·Δue)/ue.
        // XFOIL gibi δ* ve ue ayrı sınırlanır (m sınırı tek başına yetmez:
        // kabarcıkta ue büyük değişirken m küçük değişebilir, H uçar).
        let due_step: Vec<f64> = (0..nn).map(|i| (0..nn).map(|j| dmat[i * nn + j] * dx[3 * j + 1]).sum()).collect();
        for i in (0..nn).filter(|_| opts.alt_strategy) {
            let uei = ue[i].abs().max(1e-6);
            let ds = mm[i] / uei;
            let dds = (dx[3 * i + 1] - ds * due_step[i]) / uei / ds.max(1e-12);
            if dds < -0.5 {
                rlx = rlx.min(-0.5 / dds);
            }
            if dds > 1.5 {
                rlx = rlx.min(1.5 / dds);
            }
            let du = due_step[i].abs() / 0.25;
            if du > 1.5 {
                rlx = rlx.min(1.5 / du);
            }
        }
        for i in 0..nn {
            let dth = dx[3 * i] / th[i];
            let dm = dx[3 * i + 1] / mm[i].abs().max(1e-10);
            if dth.abs() > dmax {
                dmax_at = (i, 0);
            }
            if dm.abs() > dmax.max(dth.abs()) {
                dmax_at = (i, 1);
            }
            dmax = dmax.max(dth.abs()).max(dm.abs());
            if dth < -0.5 {
                rlx = rlx.min(-0.5 / dth);
            }
            if dth > 1.5 {
                rlx = rlx.min(1.5 / dth);
            }
            if dm < -0.5 {
                rlx = rlx.min(-0.5 / dm);
            }
            if dm > 1.5 {
                rlx = rlx.min(1.5 / dm);
            }
            if regime[i] == Regime::Laminar {
                if dx[3 * i + 2].abs() > 2.0 {
                    rlx = rlx.min(2.0 / dx[3 * i + 2].abs());
                }
            } else {
                let ds = dx[3 * i + 2] / zz[i].max(1e-5);
                if ds < -0.5 {
                    rlx = rlx.min(-0.5 / ds);
                }
                if ds > 1.5 {
                    rlx = rlx.min(1.5 / ds);
                }
            }
        }
        if std::env::var("GR_DEBUG").is_ok() && it == 4 {
            let v: Vec<String> = (np..nn).map(|i| format!("{:+.2}", dx[3 * i + 1] / mm[i])).collect();
            eprintln!("    iz Δm/m: {}", v.join(" "));
            let v: Vec<String> = (0..6).map(|i| format!("{:+.2}", dx[3 * i + 1] / mm[i])).collect();
            eprintln!("    TE üst Δm/m (0..5): {}", v.join(" "));
        }
        for i in 0..nn {
            th[i] += rlx * dx[3 * i];
            mm[i] += rlx * dx[3 * i + 1];
            zz[i] += rlx * dx[3 * i + 2];
            th[i] = th[i].max(1e-10);
            // δ* sınırı (XFOIL DSLIM benzeri): Hk alt sınırın altına düşmesin
            let hmin = if regime[i] == Regime::Wake { 1.00105 } else { 1.02 };
            let uei = ue[i].abs().max(1e-6);
            mm[i] = mm[i].max(hmin * th[i] * uei);
            if regime[i] != Regime::Laminar {
                zz[i] = zz[i].max(1e-6);
            } else {
                zz[i] = zz[i].max(0.0);
            }
        }
        if std::env::var("GR_DEBUG").is_ok() {
            let rn = (res.iter().map(|v| v * v).sum::<f64>() / nv as f64).sqrt();
            let (mut wr, mut wi) = (0.0f64, 0);
            for (q, v) in res.iter().enumerate() {
                if v.abs() > wr {
                    wr = v.abs();
                    wi = q;
                }
            }
            eprintln!("it={it:>2} k={k} rms={rn:.3e} maxres={wr:.3e}@{}/{} dmax={dmax:.3e}@{:?} rlx={rlx:.3}", wi / 3, wi % 3, dmax_at);
            if it == 0 {
                for i in [0usize, 1, k - 1, k, k + 1, k + 2, n - 1, n, np, np + 1, nn - 1] {
                    eprintln!("  node {i:>3} reg={:?} xi={:.4e} ue={:+.4} th={:.3e} m={:.3e} H={:.3} z={:.3e}", regime[i], xi[i], ue[i], th[i], mm[i], mm[i] / ue[i].abs().max(1e-9) / th[i], zz[i]);
                }
            }
        }
        if std::env::var("GR_DEBUG2").is_ok() && it + 1 == opts.max_iter {
            let mut idx: Vec<usize> = (0..nv).collect();
            idx.sort_by(|&a, &b| res[b].abs().total_cmp(&res[a].abs()));
            for &q in idx.iter().take(6) {
                let i = q / 3;
                eprintln!("  artık {:+.3e} düğüm {i} bileşen {} reg={:?} x={:.4} ue={:+.4} θ={:.3e} H={:.3} z={:.3e} rank={}", res[q], q % 3, regime[i], xc[i], ue[i], th[i], mm[i] / ue[i].abs().max(1e-9) / th[i], zz[i], prob.rank[i]);
            }
        }
        // Yakınsama: sönümlenmemiş Newton adımı küçük VE artıklar küçük.
        // (Sönümlenmiş adıma bakmak, rlx çok küçükken sahte yakınsama verir.)
        let rmax = res.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        if dmax < 1e-4 && rmax < 1e-6 {
            converged = true;
            break;
        }
    }

    // ---- Sonuçlar ----
    let g = gamma_of(&mm, k);
    let ue = ue_of(&mm, k);
    let kt = flow.kt;
    let cp: Vec<f64> = g.iter().map(|v| kt.cp(1.0 - v * v)).collect();
    let (cl, cm) = if opts.mach > 0.0 { crate::airfoil::compressible::forces(&asm.x, &asm.y, &g, a, &kt) } else { forces(&asm.x, &asm.y, &g, a) };
    let last = nn - 1;
    let hw = mm[last] / ue[last] / th[last];
    // Squire–Young; iz sonu hızı sıkıştırılabilir (Kármán–Tsien)
    let cd = 2.0 * th[last] * kt.speed(ue[last].abs()).powf(0.5 * (hw + 5.0));
    // sürtünme sürüklemesi: τ_w akış yönünde
    let mut cdf = 0.0;
    for i in 0..n {
        let ci = |j: usize| {
            let s = St { th: th[j], m: mm[j], z: zz[j], ue: ue[j], xi: xi[j], x: xc[j] };
            let c = closure(&s, regime[j], &flow, opts.cffac);
            // τ_w = ½ρu²Cf (sıkıştırılabilir)
            c.cf * c.rho * c.u * c.u
        };
        let (dxp, dyp) = (asm.x[i + 1] - asm.x[i], asm.y[i + 1] - asm.y[i]);
        // yüzey yönü: üstte akış düğüm azalan yönde
        let along = if i < k { -(dxp * ca + dyp * sa) } else if i > k { dxp * ca + dyp * sa } else { 0.0 };
        cdf += 0.5 * (ci(i) + ci(i + 1)) * along.abs() * along.signum();
    }
    let xtr = |side: &[usize]| -> f64 {
        for q in 1..side.len() {
            let (ia, ib) = (side[q - 1], side[q]);
            if regime[ia] == Regime::Laminar && regime[ib] == Regime::Turbulent {
                let sa_ = St { th: th[ia], m: mm[ia], z: zz[ia], ue: ue[ia], xi: xi[ia], x: xc[ia] };
                let sb_ = St { th: th[ib], m: mm[ib], z: zz[ib], ue: ue[ib], xi: xi[ib], x: xc[ib] };
                let f = prob.transition_fraction(&sa_, &sb_, ia);
                return xc[ia] + f * (xc[ib] - xc[ia]);
            }
        }
        1.0
    };
    let up: Vec<usize> = (0..=k).rev().collect();
    let lo: Vec<usize> = (k + 1..np).collect();
    let wk: Vec<usize> = (np..nn).collect();
    let surf = |ids: &[usize]| SurfaceData {
        x: ids.iter().map(|&i| xc[i]).collect(),
        ue: ids.iter().map(|&i| ue[i]).collect(),
        theta: ids.iter().map(|&i| th[i]).collect(),
        dstar: ids.iter().map(|&i| mm[i] / ue[i].abs().max(1e-9)).collect(),
        cf: ids
            .iter()
            .map(|&i| closure(&St { th: th[i], m: mm[i], z: zz[i], ue: ue[i], xi: xi[i], x: xc[i] }, regime[i], &flow, opts.cffac).cf)
            .collect(),
        hk: ids.iter().map(|&i| mm[i] / ue[i].abs().max(1e-9) / th[i]).collect(),
    };
    // Fiziksel tutarlılık: iz başında ue testere dişi (Δue işaret değiştirerek
    // salınıyor) ise bu ayrık denklemlerin sahte bir çözümüdür (dama tahtası
    // modu); yakınsamış sayılmaz, böylece yedek stratejiler denenir.
    let sawtooth = {
        let w: Vec<f64> = (np..(np + 8).min(nn)).map(|i| ue[i]).collect();
        let d: Vec<f64> = w.windows(2).map(|p| p[1] - p[0]).filter(|v| v.abs() > 0.01).collect();
        d.windows(2).filter(|p| p[0] * p[1] < 0.0).count() >= 2
    };
    if sawtooth && std::env::var("GR_DEBUG").is_ok() {
        eprintln!("  iz başında testere dişi ue: sahte çözüm");
    }
    let converged = converged && !sawtooth;
    Ok(ViscousResult {
        alpha_deg,
        cl,
        cd,
        cdf,
        cdp: cd - cdf,
        cm,
        xtr_upper: xtr(&up),
        xtr_lower: xtr(&lo),
        converged,
        iterations: iters,
        cp,
        upper: surf(&up),
        lower: surf(&lo),
        wake: surf(&wk),
        state: ViscousState { k, th: th.clone(), mm: mm.clone(), zz: zz.clone(), regime: regime.clone() },
    })
}

/// Panel kaynak şiddetleri σ (profil n + iz nwp), kütle açığından
fn sigma(mm: &[f64], k: usize, asm: &Assembly, n: usize, nwp: usize, warc: &[f64]) -> Vec<f64> {
    let np = n + 1;
    let mut s = vec![0.0; n + nwp];
    for j in 0..n {
        s[j] = if j < k {
            (mm[j] - mm[j + 1]) / asm.len[j]
        } else if j == k {
            (mm[j] + mm[j + 1]) / asm.len[j]
        } else {
            (mm[j + 1] - mm[j]) / asm.len[j]
        };
    }
    for w in 0..nwp {
        s[n + w] = (mm[np + w + 1] - mm[np + w]) / (warc[w + 1] - warc[w]);
    }
    s
}

/// D[i][j] = ∂ue_i/∂m_j
#[allow(clippy::too_many_arguments)]
fn build_d(asm: &Assembly, gmat: &[f64], wm: &[f64], wn: &WakeNodes, k: usize, n: usize, nw: usize, nwp: usize, ns: usize, warc: &[f64]) -> Vec<f64> {
    let np = n + 1;
    let nn = np + nw;
    let mut d = vec![0.0; nn * nn];
    let mut unit = vec![0.0; nn];
    for j in 0..nn {
        unit[j] = 1.0;
        let sig = sigma(&unit, k, asm, n, nwp, warc);
        unit[j] = 0.0;
        // σ seyrek: sıfır olmayanlar
        let nz: Vec<(usize, f64)> = sig.iter().enumerate().filter(|(_, v)| **v != 0.0).map(|(i, v)| (i, *v)).collect();
        for i in 0..np {
            let dg: f64 = nz.iter().map(|&(p, v)| gmat[i * ns + p] * v).sum();
            d[i * nn + j] = if i <= k { dg } else { -dg };
        }
        for w in 0..nw {
            d[(np + w) * nn + j] = if w == 0 {
                0.5 * (d[j] + d[n * nn + j])
            } else if w == 1 {
                0.5 * nz.iter().map(|&(p, v)| (wm[p] + wm[ns + p]) * v).sum::<f64>()
            } else {
                let direct = if j >= np { wn.l[w * nw + (j - np)] } else { 0.0 };
                nz.iter().map(|&(p, v)| wn.s[w * ns + p] * v).sum::<f64>() + direct
            };
        }
    }
    d
}

/// İz düğümü hız katsayıları: ue_w = c_w + Σ s_wj σ_j + Σ l_wq m_q (w ≥ 1).
/// `s`: profil kaynak panellerinin doğrudan etkisi + tüm panellerin γ
/// üzerinden etkisi; `l`: iz kaynaklarının (doğrusal yarım paneller) doğrudan
/// etkisi, iz kütle açıkları m_q cinsinden.
struct WakeNodes {
    c: Vec<f64>,
    s: Vec<f64>,
    l: Vec<f64>,
}

/// Doğrusal şiddetli kaynak parçası (yerel x ekseni boyunca 0..h, σ = a + bξ)
/// için yerel hız katsayıları: (u_a, u_b, w_a, w_b), u = u_a·a + u_b·b.
/// Uç noktada (r = 0) ln r düşürülür (komşu parçayla tekillik götürülür).
fn lin_source_coef(x: f64, z: f64, h: f64) -> (f64, f64, f64, f64) {
    let r1 = x.hypot(z);
    let r2 = (x - h).hypot(z);
    let tiny = 1e-12 * h.max(1e-12);
    let ln1 = if r1 > tiny { r1.ln() } else { 0.0 };
    let ln2 = if r2 > tiny { r2.ln() } else { 0.0 };
    let lr = ln1 - ln2;
    let phi = if z.abs() > tiny { (x / z).atan() - ((x - h) / z).atan() } else { 0.0 };
    let k = 0.5 / std::f64::consts::PI;
    (k * lr, k * (x * lr - h + z * phi), k * phi, k * (x * phi - z * lr))
}

#[allow(clippy::too_many_arguments)]
fn wake_node_matrices(
    asm: &Assembly,
    gmat: &[f64],
    g_inv: &[f64],
    wx: &[f64],
    wy: &[f64],
    n: usize,
    nw: usize,
    ns: usize,
    ca: f64,
    sa: f64,
    panel_ends: &dyn Fn(usize) -> (f64, f64, f64, f64),
) -> WakeNodes {
    let np = n + 1;
    let nwp = nw - 1;
    let seg = |p: usize| {
        let l = (wx[p + 1] - wx[p]).hypot(wy[p + 1] - wy[p]);
        (l, (wx[p + 1] - wx[p]) / l, (wy[p + 1] - wy[p]) / l)
    };
    // Düğüm teğeti: komşu panel teğetlerinin ortalaması
    let tan = |w: usize| {
        let (_, ax, ay) = seg(w.saturating_sub(1).min(nwp - 1));
        let (_, bx, by) = seg(w.min(nwp - 1));
        let (tx, ty) = (ax + bx, ay + by);
        let l = tx.hypot(ty);
        (tx / l, ty / l)
    };
    // Düğüm ve panel ortası kaynak şiddetlerinin m cinsinden katsayıları
    // (iz düğüm indeksleri q üzerinde seyrek vektörler)
    let node_sig = |i: usize| -> Vec<(usize, f64)> {
        let (a, b) = if i == 0 { (0, 1) } else if i == nw - 1 { (nw - 2, nw - 1) } else { (i - 1, i + 1) };
        let d = (wx[b] - wx[a]).hypot(wy[b] - wy[a]);
        vec![(b, 1.0 / d), (a, -1.0 / d)]
    };
    let mid_sig = |p: usize| -> Vec<(usize, f64)> {
        let (l, _, _) = seg(p);
        vec![(p + 1, 1.0 / l), (p, -1.0 / l)]
    };
    let mut c = vec![0.0; nw];
    let mut s = vec![0.0; nw * ns];
    let mut lm = vec![0.0; nw * nw];
    for w in 1..nw {
        let (px, py) = (wx[w], wy[w]);
        let (tx, ty) = tan(w);
        let vg = asm.vortex_unit_velocity(px, py, None);
        let vgt: Vec<f64> = vg.iter().map(|(vx, vy)| vx * tx + vy * ty).collect();
        c[w] = ca * tx + sa * ty + (0..np).map(|k| vgt[k] * g_inv[k]).sum::<f64>();
        for j in 0..ns {
            let mut v: f64 = (0..np).map(|k| vgt[k] * gmat[k * ns + j]).sum();
            if j < n {
                let (x1, y1, x2, y2) = panel_ends(j);
                let (vx, vy) = source_velocity(x1, y1, x2, y2, px, py, false);
                v += vx * tx + vy * ty;
            }
            s[w * ns + j] = v;
        }
        // İz kaynakları: her panel iki doğrusal yarım parça
        for p in 0..nwp {
            let (l, ptx, pty) = seg(p);
            let h = 0.5 * l;
            let (nx, ny) = (-pty, ptx);
            let pieces = [((wx[p], wy[p]), node_sig(p), mid_sig(p)), ((wx[p] + h * ptx, wy[p] + h * pty), mid_sig(p), node_sig(p + 1))];
            for ((sx, sy), sa_, sb_) in pieces {
                let (dx, dy) = (px - sx, py - sy);
                let (x, z) = (dx * ptx + dy * pty, dx * nx + dy * ny);
                let (ua, ub, wa, wb) = lin_source_coef(x, z, h);
                // global hız katsayıları → düğüm teğetine izdüşüm
                let ka = (ua * ptx + wa * nx) * tx + (ua * pty + wa * ny) * ty;
                let kb = (ub * ptx + wb * nx) * tx + (ub * pty + wb * ny) * ty;
                // σ = σ_start + (σ_end − σ_start)/h · ξ
                for &(q, v) in &sa_ {
                    lm[w * nw + q] += v * (ka - kb / h);
                }
                for &(q, v) in &sb_ {
                    lm[w * nw + q] += v * kb / h;
                }
            }
        }
    }
    WakeNodes { c, s, l: lm }
}

/// Basınç integrali: (Cl, Cm c/4)
fn forces(x: &[f64], y: &[f64], gamma: &[f64], a: f64) -> (f64, f64) {
    let n = x.len() - 1;
    let (mut fx, mut fy, mut mz) = (0.0, 0.0, 0.0);
    for j in 0..n {
        let dx = x[j + 1] - x[j];
        let dy = y[j + 1] - y[j];
        let gm = 0.5 * (gamma[j] + gamma[j + 1]);
        let cp_avg = ((1.0 - gamma[j] * gamma[j]) + 4.0 * (1.0 - gm * gm) + (1.0 - gamma[j + 1] * gamma[j + 1])) / 6.0;
        let px = -cp_avg * dy;
        let py = cp_avg * dx;
        fx += px;
        fy += py;
        let xm = 0.5 * (x[j] + x[j + 1]) - 0.25;
        let ym = 0.5 * (y[j] + y[j + 1]);
        mz += xm * py - ym * px;
    }
    (fy * a.cos() - fx * a.sin(), -mz)
}

#[cfg(test)]
mod tests {
    use super::lin_source_coef;

    /// Doğrusal kaynak katsayıları sayısal integralle (orta nokta kuralı, 2e5 parça)
    #[test]
    fn linear_source_matches_quadrature() {
        let (h, a, b) = (0.3, 0.7, -1.9);
        for (x, z) in [(0.1, 0.05), (-0.2, 0.1), (0.5, -0.07), (0.45, 0.0), (-0.1, 0.0), (0.15, -0.3)] {
            let nq = 200_000;
            let (mut u, mut w) = (0.0, 0.0);
            for i in 0..nq {
                let xi = (i as f64 + 0.5) * h / nq as f64;
                let sig = a + b * xi;
                let r2 = (x - xi) * (x - xi) + z * z;
                u += sig * (x - xi) / r2;
                w += sig * z / r2;
            }
            let k = h / nq as f64 / (2.0 * std::f64::consts::PI);
            let (ua, ub, wa, wb) = lin_source_coef(x, z, h);
            let (uc, wc) = (ua * a + ub * b, wa * a + wb * b);
            assert!((uc - u * k).abs() < 1e-6, "u ({x},{z}): {uc} / {}", u * k);
            assert!((wc - w * k).abs() < 1e-6, "w ({x},{z}): {wc} / {}", w * k);
        }
    }
}
