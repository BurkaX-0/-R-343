//! İntegral sınır tabakası kapanış bağıntıları (sıkıştırılamaz).
//!
//! Kaynaklar:
//! - Drela & Giles, "Viscous-Inviscid Analysis of Transonic and Low Reynolds
//!   Number Airfoils", AIAA J. 25(10), 1987.
//! - Drela, "XFOIL: An Analysis and Design System for Low Reynolds Number
//!   Airfoils", Low Reynolds Number Aerodynamics, Springer LNE 54, 1989.
//! - Sabitler XFOIL 6.99 ile karşılaştırılarak doğrulandı (laminer H*
//!   bağıntısının 6.99 sürümündeki güncel hâli kullanılır).
//!
//! Notasyon: hk kinematik şekil faktörü (sıkıştırılamazda H), rt = Re_θ,
//! hs = H* (kinetik enerji şekil faktörü), di = 2·CD/H*.

/// Gecikme denklemi ve denge kayma gerilmesi sabitleri (Green / Drela)
pub const SCCON: f64 = 5.6;
pub const GACON: f64 = 6.70;
pub const GBCON: f64 = 0.75;
pub const DLCON: f64 = 0.9;
pub const CTRCON: f64 = 1.8;
pub const CTRCEX: f64 = 3.3;

/// Kalibre edilebilen türbülans sabitleri
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cal {
    /// Cf çarpanı (XFOIL'deki CFFAC)
    pub cf: f64,
    /// G–β eğrisi G = 6.7·√(1 + gb·β): yalnız basınç gradyanında etkili;
    /// büyüdükçe türbülanslı ayrılma öne gelir ve Cl max düşer
    pub gb: f64,
}
impl From<f64> for Cal {
    fn from(cf: f64) -> Cal {
        Cal { cf, gb: GBCON }
    }
}
/// Deneye kalibre. `cf`: düz levhada yerel Cf White (2006) bağıntısına
/// %−5.5…−1.9, toplam sürükleme Kármán–Schoenherr'e %+1.2. `gb`: NACA TR 824
/// (Re 9·10⁶) ve UIUC LSAT (E387, Clark-Y, Re 1–3·10⁵) Cl max değerleriyle
/// birlikte seçildi; 0.75'te Cl max ortalama %18 (TR 824) yüksekti.
pub const CFFAC_CALIBRATED: Cal = Cal { cf: 1.10, gb: 0.90 };
/// XFOIL 6.99 ile aynı sonuç için
pub const CFFAC_XFOIL: Cal = Cal { cf: 1.0, gb: GBCON };

/// Laminer H*(Hk)
pub fn hs_lam(hk: f64) -> f64 {
    if hk < 4.35 {
        let t = hk - 4.35;
        0.0111 * t * t / (hk + 1.0) - 0.0278 * t * t * t / (hk + 1.0) + 1.528 - 0.0002 * (t * hk).powi(2)
    } else {
        0.015 * (hk - 4.35).powi(2) / hk + 1.528
    }
}

/// Laminer Cf(Hk, Re_θ)
pub fn cf_lam(hk: f64, rt: f64) -> f64 {
    if hk < 5.5 {
        (0.0727 * (5.5 - hk).powi(3) / (hk + 1.0) - 0.07) / rt
    } else {
        (0.015 * (1.0 - 1.0 / (hk - 4.5)).powi(2) - 0.07) / rt
    }
}

/// Laminer 2CD/H*
pub fn di_lam(hk: f64, rt: f64) -> f64 {
    if hk < 4.0 {
        (0.00205 * (4.0 - hk).powf(5.5) + 0.207) / rt
    } else {
        let b = hk - 4.0;
        (-0.0016 * b * b / (1.0 + 0.02 * b * b) + 0.207) / rt
    }
}

/// Türbülanslı H*, sıkıştırılabilir (Whitfield düzeltmesi; M=0'da hs_turb)
pub fn hs_turb_m(hk: f64, rt: f64, msq: f64) -> f64 {
    (hs_turb(hk, rt) + 0.028 * msq) / (1.0 + 0.014 * msq)
}

/// Yoğunluk şekil parametresi H** (sıkıştırılabilir; M=0'da 0)
pub fn hc(hk: f64, msq: f64) -> f64 {
    msq * (0.064 / (hk - 0.8) + 0.251)
}

/// Türbülanslı H*(Hk, Re_θ)
pub fn hs_turb(hk: f64, rt: f64) -> f64 {
    const HSMIN: f64 = 1.5;
    const DHSINF: f64 = 0.015;
    let ho = if rt > 400.0 { 3.0 + 400.0 / rt } else { 4.0 };
    let rtz = rt.max(200.0);
    if hk < ho {
        let hr = (ho - hk) / (ho - 1.0);
        (2.0 - HSMIN - 4.0 / rtz) * hr * hr * 1.5 / (hk + 0.5) + HSMIN + 4.0 / rtz
    } else {
        let grt = rtz.ln();
        let hdif = hk - ho;
        let rtmp = hk - ho + 4.0 / grt;
        hdif * hdif * (0.007 * grt / (rtmp * rtmp) + DHSINF / hk) + HSMIN + 4.0 / rtz
    }
}

/// Türbülanslı Cf(Hk, Re_θ) — Swafford profillerine uydurulmuş bağıntı
pub fn cf_turb(hk: f64, rt: f64) -> f64 {
    cf_turb_f(hk, rt, CFFAC_XFOIL)
}

/// `cffac`: kalibrasyon çarpanı (XFOIL'deki CFFAC; 1.0 = XFOIL uyumlu)
pub fn cf_turb_f(hk: f64, rt: f64, cffac: Cal) -> f64 {
    cf_turb_m(hk, rt, 0.0, cffac)
}

/// Sıkıştırılabilir türbülanslı Cf: Fc = √(1+0.2M²) ile (Coles bağıntısı)
pub fn cf_turb_m(hk: f64, rt: f64, msq: f64, cffac: Cal) -> f64 {
    let fc = (1.0 + 0.2 * msq).sqrt();
    let grt = (rt / fc).ln().max(3.0);
    let gex = -1.74 - 0.31 * hk;
    let arg = (-1.33 * hk).max(-20.0);
    let thk = (4.0 - hk / 0.875).tanh();
    (cffac.cf * 0.3 * arg.exp() * (grt / std::f64::consts::LN_10).powf(gex) + 1.1e-4 * (thk - 1.0)) / fc
}

/// Normalize duvar kayma hızı Us
pub fn us(hs: f64, hk: f64, h: f64, gb: f64) -> f64 {
    0.5 * hs * (1.0 - (hk - 1.0) / (gb * h))
}

/// Denge √Cτ (Cτ_EQ^½); `wake` için GCC düzeltmesi yok
pub fn cq(hs: f64, hk: f64, h: f64, rt: f64, wake: bool, gb: f64) -> f64 {
    let u = us(hs, hk, h, gb).min(if wake { 0.99995 } else { 0.98 });
    let hkb = hk - 1.0;
    let hkc = if wake { hk - 1.0 } else { (hk - 1.0 - 18.0 / rt).max(0.01) };
    (0.5 / (GACON * GACON * gb) * hs * hkb * hkc * hkc / ((1.0 - u) * h * hk * hk)).sqrt()
}

/// Türbülanslı 2CD/H*: duvar + dış tabaka + laminer gerilme katkısı.
/// `s` = √Cτ.
pub fn di_turb(hk: f64, rt: f64, hs: f64, h: f64, s: f64, cffac: Cal) -> f64 {
    di_turb_m(hk, rt, hs, h, s, cffac, 0.0)
}

/// `di_turb`, sıkıştırılabilir Cf ile
pub fn di_turb_m(hk: f64, rt: f64, hs: f64, h: f64, s: f64, cffac: Cal, msq: f64) -> f64 {
    let u = us(hs, hk, h, cffac.gb).min(0.98);
    let cf = cf_turb_m(hk, rt, msq, cffac);
    // duvar katkısı, düşük Hk'de yumuşatılmış
    let hmin = 1.0 + 2.1 / rt.ln();
    let dfac = 0.5 + 0.5 * ((hk - 1.0) / (hmin - 1.0)).tanh();
    let mut di = (0.5 * cf * u) * 2.0 / hs * dfac;
    di += s * s * (0.995 - u) * 2.0 / hs;
    di += 0.15 * (0.995 - u).powi(2) / rt * 2.0 / hs;
    di.max(di_lam(hk, rt))
}

/// Sınır tabakası kalınlığı δ ≈ θ(3.15 + 1.72/(Hk−1)) + δ*
pub fn delta(theta: f64, hk: f64, dstar: f64) -> f64 {
    ((3.15 + 1.72 / (hk - 1.0)) * theta + dstar).min(12.0 * theta)
}

/// eᴺ zarf yöntemi: dN/dx [1/m] (Drela & Giles 1987, XFOIL 6.99 biçimi;
/// kritik Re_θ civarında yumuşak açılış)
pub fn dn_dx(hk: f64, theta: f64, rt: f64) -> f64 {
    const DGR: f64 = 0.08;
    let hmi = 1.0 / (hk - 1.0);
    let grcrit = 2.492 * hmi.powf(0.43) + 0.7 * ((14.0 * hmi - 9.24).tanh() + 1.0);
    let gr = rt.log10();
    if gr < grcrit - DGR {
        return 0.0;
    }
    let rnorm = (gr - (grcrit - DGR)) / (2.0 * DGR);
    let rfac = if rnorm >= 1.0 { 1.0 } else { 3.0 * rnorm * rnorm - 2.0 * rnorm.powi(3) };
    let arg = 3.87 * hmi - 2.52;
    let dadr = 0.028 * (hk - 1.0) - 0.0345 * (-arg * arg).exp();
    let af = -0.05 + 2.7 * hmi - 5.5 * hmi * hmi + 3.0 * hmi.powi(3);
    af * dadr / theta * rfac
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Falkner–Skan benzerlik çözümleri (White, *Viscous Fluid Flow*, Tablo 4-1).
    /// Laminer bağıntılar bu değerlere uydurulmuştur:
    /// Blasius (β=0): H = 2.591, Re_θ·Cf/2 = 0.2205, H* = 1.5726
    /// Hiemenz (β=1): H = 2.216, Re_θ·Cf/2 = 0.3603 (θ·ue'/ν⁻½ ile)
    #[test]
    fn laminar_closures_match_falkner_skan() {
        let rt = 1000.0;
        // Blasius: θ = 0.664 x/√Re_x, Cf = 0.664/√Re_x ⇒ Re_θ·Cf/2 = 0.664²/2 = 0.2205
        let rcf = cf_lam(2.591, rt) * rt / 2.0;
        assert!((rcf - 0.2205).abs() < 0.01, "{rcf}");
        let hs = hs_lam(2.591);
        assert!((hs - 1.5726).abs() < 0.01, "{hs}");
    }

    #[test]
    fn turbulent_closures_reasonable() {
        // Re_θ = 1e4, H = 1.35 civarı düz levha: Cf ≈ 0.0026 (Coles)
        let cf = cf_turb(1.35, 1e4);
        assert!(cf > 0.0022 && cf < 0.0030, "{cf}");
        let hs = hs_turb(1.35, 1e4);
        assert!(hs > 1.70 && hs < 1.85, "{hs}");
    }

    #[test]
    fn amplification_zero_below_critical() {
        // Blasius kritik Re_θ ≈ 200 (Hk=2.59): altında büyüme yok
        assert_eq!(dn_dx(2.59, 1e-3, 150.0), 0.0);
        assert!(dn_dx(2.59, 1e-3, 1000.0) > 0.0);
    }
}
