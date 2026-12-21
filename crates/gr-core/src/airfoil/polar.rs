//! Polar özeti: Cl_max ve stall, Cd_min, (Cl/Cd)_max, lift eğimi, sıfır taşıma açısı.

/// Yakınsamış bir polar noktası (α derece).
#[derive(Debug, Clone, Copy)]
pub struct Pt {
    pub alpha: f64,
    pub cl: f64,
    pub cd: f64,
    pub cm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub cl_max: f64,
    pub alpha_cl_max: f64,
    /// Cl_max'tan sonra Cl düşüyor mu (stall aralık içinde mi)
    pub stall_in_range: bool,
    pub cd_min: f64,
    pub cl_at_cd_min: f64,
    pub ld_max: f64,
    pub alpha_ld_max: f64,
    /// dCl/dα [1/°] doğrusal bölgeden en küçük kareler (≥3 nokta yoksa NaN)
    pub lift_slope: f64,
    /// Sıfır taşıma açısı [°]
    pub alpha_zero_lift: f64,
    /// Cl = 0'daki Cm (aralıkta varsa ara değer, yoksa NaN)
    pub cm0: f64,
}

pub fn summarize(pts: &[Pt]) -> Option<Summary> {
    let mut p: Vec<Pt> = pts.iter().copied().filter(|q| q.cl.is_finite() && q.cd > 0.0).collect();
    if p.len() < 2 {
        return None;
    }
    p.sort_by(|a, b| a.alpha.total_cmp(&b.alpha));
    let imax = (0..p.len()).max_by(|&a, &b| p[a].cl.total_cmp(&p[b].cl))?;
    let stall_in_range = p[imax + 1..].iter().any(|q| q.cl < p[imax].cl - 0.005);
    let icd = (0..p.len()).min_by(|&a, &b| p[a].cd.total_cmp(&p[b].cd))?;
    let ild = (0..p.len()).max_by(|&a, &b| (p[a].cl / p[a].cd).total_cmp(&(p[b].cl / p[b].cd)))?;
    // Doğrusal bölge: Cl_max açısından önce ve Cl ≤ 0.7·Cl_max (ya da negatif taraf
    // için Cl ≥ alt uçtaki sapmanın gerisinde): eğimi en dik orta kısımdan al.
    let cl_lim = 0.7 * p[imax].cl.max(0.0);
    let lin: Vec<&Pt> = p[..=imax].iter().filter(|q| q.cl <= cl_lim || p[imax].cl <= 0.0).collect();
    let lin: Vec<&Pt> = if lin.len() >= 3 { lin } else { p[..=imax].iter().collect() };
    let (slope, icpt) = if lin.len() >= 2 {
        let n = lin.len() as f64;
        let (sx, sy) = lin.iter().fold((0.0, 0.0), |(a, b), q| (a + q.alpha, b + q.cl));
        let (mx, my) = (sx / n, sy / n);
        let (sxy, sxx) = lin.iter().fold((0.0, 0.0), |(a, b), q| (a + (q.alpha - mx) * (q.cl - my), b + (q.alpha - mx).powi(2)));
        let s = sxy / sxx;
        (s, my - s * mx)
    } else {
        (f64::NAN, f64::NAN)
    };
    let cm0 = p
        .windows(2)
        .find(|w| w[0].cl <= 0.0 && w[1].cl >= 0.0 && w[1].cl > w[0].cl)
        .map(|w| w[0].cm + (0.0 - w[0].cl) / (w[1].cl - w[0].cl) * (w[1].cm - w[0].cm))
        .unwrap_or(f64::NAN);
    Some(Summary {
        cl_max: p[imax].cl,
        alpha_cl_max: p[imax].alpha,
        stall_in_range,
        cd_min: p[icd].cd,
        cl_at_cd_min: p[icd].cl,
        ld_max: p[ild].cl / p[ild].cd,
        alpha_ld_max: p[ild].alpha,
        lift_slope: slope,
        alpha_zero_lift: -icpt / slope,
        cm0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_polar() {
        // Cl = 0.11(α+2) doğrusal, 10°'den sonra düşüş; Cd = 0.006 + 0.0004 Cl²... min Cl=0'da
        let pts: Vec<Pt> = (-6..=16)
            .map(|a| {
                let a = a as f64;
                let cl = if a <= 10.0 { 0.11 * (a + 2.0) } else { 1.32 - 0.08 * (a - 10.0) };
                Pt { alpha: a, cl, cd: 0.006 + 0.01 * cl * cl, cm: -0.05 }
            })
            .collect();
        let s = summarize(&pts).unwrap();
        assert!((s.cl_max - 1.32).abs() < 1e-12 && s.alpha_cl_max == 10.0 && s.stall_in_range);
        assert!((s.lift_slope - 0.11).abs() < 1e-9, "{}", s.lift_slope);
        assert!((s.alpha_zero_lift + 2.0).abs() < 1e-9);
        assert!((s.cd_min - 0.006).abs() < 1e-12 && s.cl_at_cd_min.abs() < 1e-12);
        assert!((s.cm0 + 0.05).abs() < 1e-12);
        // (Cl/Cd)max: Cl/(0.006+0.01Cl²) en büyük Cl=√0.6≈0.775 civarı → α≈5
        assert!((s.alpha_ld_max - 5.0).abs() <= 1.0, "{}", s.alpha_ld_max);
        // Stall yok: son nokta en büyük Cl
        let s2 = summarize(&pts[..12]).unwrap();
        assert!(!s2.stall_in_range);
    }
}
