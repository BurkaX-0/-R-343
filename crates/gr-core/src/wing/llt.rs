//! Doğrusal olmayan taşıma çizgisi (XFLR5 yaklaşımı): her istasyonda etkin açı
//! = α + burulma − α_i; yerel Cl, Cd, Cm viskoz profil polarından; sirkülasyon
//! Γ = ½·c·cl (V=1) sönümlemeli yinelemeyle güncellenir. Firar bacakları
//! ¼ veter çizgisinden düz geriye (Prandtl modeli: ok ve dihedral ihmal);
//! XFLR5'te de LLT bu sınırla kullanılır.

use super::polars::{mix, Coef, PolarSet};
use super::Wing;
use std::f64::consts::PI;

#[derive(Debug, Clone, Copy)]
pub struct LltOptions {
    /// Yarı kanat istasyon sayısı (kosinüs dağılımı)
    pub n_half: usize,
    pub relax: f64,
    pub max_iter: usize,
    pub tol: f64,
}

impl Default for LltOptions {
    fn default() -> Self {
        LltOptions { n_half: 30, relax: 1.0, max_iter: 200, tol: 1e-9 }
    }
}

#[derive(Debug, Clone)]
pub struct LltResult {
    pub alpha_deg: f64,
    pub cl: f64,
    pub cdi: f64,
    /// Profil (viskoz) sürükleme
    pub cdv: f64,
    pub cd: f64,
    pub cm: f64,
    pub converged: bool,
    pub iterations: usize,
    /// Herhangi bir istasyonda etkin açı polar aralığı dışında
    pub clipped: bool,
    pub span_y: Vec<f64>,
    pub span_cl: Vec<f64>,
    pub span_cd: Vec<f64>,
    pub span_cl_max: Vec<f64>,
    pub span_ai_deg: Vec<f64>,
    pub span_stalled: Vec<bool>,
    pub span_re: Vec<f64>,
    /// Eğilme momenti katsayısı M/(q·S·b), istasyonlarda
    pub span_bending: Vec<f64>,
    /// Sirkülasyon (sonraki açıda başlangıç olarak)
    pub gamma: Vec<f64>,
}

/// `sets[i]`: i. bölüm profilinin polarları. `nu` = 1/(V·Re birimi): yerel
/// Re = V·c/ν. `x_ref` moment noktası. `warm`: önceki çözümün Γ'sı.
pub fn solve(w: &Wing, sets: &[PolarSet], speed: f64, nu: f64, alpha_deg: f64, x_ref: f64, o: &LltOptions, warm: Option<&[f64]>) -> LltResult {
    let r = w.reference();
    let semi = 0.5 * r.span;
    let n = 2 * o.n_half;
    let edge: Vec<f64> = (0..=n).map(|e| -semi * (PI * e as f64 / n as f64).cos()).collect();
    let yc: Vec<f64> = (0..n).map(|j| -semi * (PI * (j as f64 + 0.5) / n as f64).cos()).collect();
    let dy: Vec<f64> = (0..n).map(|j| edge[j + 1] - edge[j]).collect();
    let st: Vec<_> = yc.iter().map(|&y| w.station(y)).collect();
    let re: Vec<f64> = st.iter().map(|s| (speed * s.chord / nu).max(1.0)).collect();
    // Etki katsayıları: w_k/V = Σ_j Γ_j·K[k][j]
    let mut kmat = vec![0.0; n * n];
    for k in 0..n {
        for j in 0..n {
            kmat[k * n + j] = (1.0 / (edge[j + 1] - yc[k]) + 1.0 / (yc[k] - edge[j])) / (4.0 * PI);
        }
    }
    let coef = |j: usize, a_eff: f64| -> Coef {
        let s = st[j];
        mix(sets[s.seg].at_alpha(re[j], a_eff), sets[s.seg + 1].at_alpha(re[j], a_eff), s.f)
    };
    let mut g: Vec<f64> = match warm {
        Some(g0) if g0.len() == n => g0.to_vec(),
        // eliptik biçimli başlangıç (uçta Γ → 0; dar uç şeritlerinde aşırı aşağı sapmayı önler)
        _ => (0..n)
            .map(|j| {
                let shape = (1.0 - (yc[j] / semi).powi(2)).max(0.0).sqrt();
                0.5 * st[j].chord * coef(j, alpha_deg + st[j].twist_deg).cl * shape * r.aspect_ratio / (r.aspect_ratio + 2.0)
            })
            .collect(),
    };
    let wv = |g: &[f64], k: usize| -> f64 { (0..n).map(|j| kmat[k * n + j] * g[j]).sum::<f64>() };
    let ai = |g: &[f64], k: usize| -> f64 { wv(g, k).atan() };
    // Newton: F_k = Γ_k − ½c_k·cl_k(α_eff(Γ)); J = I + ½c_k·s_k·K_kj/(1+w_k²).
    // s_k: poların yerel eğimi [1/rad], stall sonrası negatif eğime karşı alt
    // sınırlı (yarı Newton; kök aynı, yakınsama kararlı). Basit sönümlemeli
    // yineleme dar uç şeritlerinde (K ~ 1/Δy) katı sistem yüzünden salınır.
    let (mut converged, mut it) = (false, 0);
    let s_floor = 0.5;
    while it < o.max_iter {
        it += 1;
        let mut f = vec![0.0; n];
        let mut jac = vec![0.0; n * n];
        for k in 0..n {
            let w_k = wv(&g, k);
            let a_eff = alpha_deg + st[k].twist_deg - w_k.atan().to_degrees();
            let c = coef(k, a_eff);
            f[k] = g[k] - 0.5 * st[k].chord * c.cl;
            let slope = (coef(k, a_eff + 0.25).cl - coef(k, a_eff - 0.25).cl) / 0.5f64.to_radians();
            let sk = slope.max(s_floor);
            for j in 0..n {
                jac[k * n + j] = 0.5 * st[k].chord * sk * kmat[k * n + j] / (1.0 + w_k * w_k);
            }
            jac[k * n + k] += 1.0;
        }
        let gmax = g.iter().fold(0.0f64, |m, v| m.max(v.abs())).max(1e-9);
        let res = f.iter().fold(0.0f64, |m, v| m.max(v.abs())) / gmax;
        if res < o.tol {
            converged = true;
            break;
        }
        let Some(lu) = crate::airfoil::panel::Lu::factor(jac, n) else { break };
        let d = lu.solve(f.iter().map(|v| -v).collect());
        // adım sınırı: Γ değişimi en büyük Γ'nın yarısını aşmasın
        let dmax = d.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        let lam = if dmax > 0.5 * gmax { 0.5 * gmax / dmax } else { 1.0 } * o.relax.max(0.05).min(1.0) / o.relax.max(0.05).min(1.0);
        for j in 0..n {
            g[j] += lam * d[j];
        }
    }
    // Sonuçlar
    let (mut cl, mut cdi, mut cdv, mut cm) = (0.0, 0.0, 0.0, 0.0);
    let mut out = LltResult {
        alpha_deg,
        cl: 0.0,
        cdi: 0.0,
        cdv: 0.0,
        cd: 0.0,
        cm: 0.0,
        converged,
        iterations: it,
        clipped: false,
        span_y: yc.clone(),
        span_cl: vec![],
        span_cd: vec![],
        span_cl_max: vec![],
        span_ai_deg: vec![],
        span_stalled: vec![],
        span_re: re.clone(),
        span_bending: vec![],
        gamma: g.clone(),
    };
    for j in 0..n {
        let a_i = ai(&g, j);
        let c = coef(j, alpha_deg + st[j].twist_deg - a_i.to_degrees());
        let ch = st[j].chord;
        cl += c.cl * ch * dy[j];
        cdi += c.cl * ch * a_i.sin() * dy[j];
        cdv += c.cd * ch * dy[j];
        let x_c4 = st[j].offset + 0.25 * ch;
        cm += (c.cm * ch * ch + c.cl * ch * (x_ref - x_c4)) * dy[j];
        out.clipped |= c.clipped;
        out.span_cl.push(c.cl);
        out.span_cd.push(c.cd);
        out.span_cl_max.push(c.cl_max);
        out.span_ai_deg.push(a_i.to_degrees());
        out.span_stalled.push(c.stalled);
    }
    // Eğilme momenti: dış taraftaki şerit kaldırmaları (cl·c·Δy, q ile boyutsuz)
    let lift: Vec<f64> = (0..n).map(|j| out.span_cl[j] * st[j].chord * dy[j]).collect();
    out.span_bending = (0..n)
        .map(|j| {
            (0..n)
                .filter(|&k| if yc[j] >= 0.0 { yc[k] > yc[j] } else { yc[k] < yc[j] })
                .map(|k| lift[k] * (yc[k] - yc[j]).abs())
                .sum::<f64>()
                / (r.area * r.span)
        })
        .collect();
    out.cl = cl / r.area;
    out.cdi = cdi / r.area;
    out.cdv = cdv / r.area;
    out.cd = out.cdi + out.cdv;
    out.cm = cm / (r.area * r.mac);
    out
}

#[cfg(test)]
mod tests {
    use super::super::polars::PolarTable;
    use super::super::Section;
    use super::*;

    /// Doğrusal polar (Cl = 2πα, Cd = 0.01) ile eliptik kanat: Prandtl
    /// sonucu CL = 2πα/(1+2/AR), CDi = CL²/(πAR), CDv = 0.01.
    #[test]
    fn elliptic_linear_matches_prandtl() {
        let pts: Vec<(f64, f64, f64, f64)> = (-10..=10).map(|a| (a as f64, 2.0 * PI * (a as f64).to_radians(), 0.01, 0.0)).collect();
        let set = PolarSet::new(vec![PolarTable::from_points(1e6, &pts)]).unwrap();
        let (semi, ar) = (1.0, 8.0);
        let c0 = 8.0 * semi / (PI * ar);
        let nsec = 60;
        let secs: Vec<Section> = (0..=nsec)
            .map(|k| {
                let t = std::f64::consts::FRAC_PI_2 * k as f64 / nsec as f64;
                let c = (c0 * t.cos()).max(1e-5);
                Section { y: semi * t.sin(), chord: c, offset: -0.25 * c, dihedral_deg: 0.0, twist_deg: 0.0, airfoil: None }
            })
            .collect();
        let w = Wing::new("e", secs).unwrap();
        let sets = vec![set; nsec + 1];
        let r = solve(&w, &sets, 1.0, 1e-6, 4.0, 0.0, &LltOptions::default(), None);
        let arm = w.reference().aspect_ratio;
        let cl_th = 2.0 * PI * 4f64.to_radians() / (1.0 + 2.0 / arm);
        assert!(r.converged, "yakınsamadı");
        assert!((r.cl / cl_th - 1.0).abs() < 0.01, "CL {} / {cl_th}", r.cl);
        assert!((r.cdi / (r.cl * r.cl / (PI * arm)) - 1.0).abs() < 0.02, "CDi {}", r.cdi);
        assert!((r.cdv - 0.01).abs() < 2e-4, "CDv {}", r.cdv);
    }

    /// Dikdörtgen kanat, AR 8, Cl = 2πα: Glauert çözümü CLα = 2π/(1+2(1+τ)/AR),
    /// τ ≈ 0.17 → 4.86/rad; span verimi e ≈ 0.93–0.94 (δ ≈ 0.065).
    #[test]
    fn rectangular_matches_glauert() {
        let pts: Vec<(f64, f64, f64, f64)> = (-10..=10).map(|a| (a as f64, 2.0 * PI * (a as f64).to_radians(), 0.01, 0.0)).collect();
        let set = PolarSet::new(vec![PolarTable::from_points(1e6, &pts)]).unwrap();
        let s = |y: f64| Section { y, chord: 0.25, offset: 0.0, dihedral_deg: 0.0, twist_deg: 0.0, airfoil: None };
        let w = Wing::new("r", vec![s(0.0), s(1.0)]).unwrap();
        let r = solve(&w, &[set.clone(), set], 1.0, 1e-6, 4.0, 0.0, &LltOptions::default(), None);
        let cla = r.cl / 4f64.to_radians();
        let e = r.cl * r.cl / (PI * 8.0 * r.cdi);
        assert!(r.converged && r.iterations < 20, "it {}", r.iterations);
        assert!((cla / 4.86 - 1.0).abs() < 0.015, "CLα {cla}");
        assert!(e > 0.92 && e < 0.95, "e {e}");
    }
}
