//! Kanat geometrisi (XFLR5 tanımına yakın): yarı kanat bölümleri, simetrik.
//! Eksenler: x akış yönünde (geriye), y sağ kanat, z yukarı.

pub mod dynamics;
pub mod fuselage;
pub mod llt;
pub mod plane;
pub mod polars;
pub mod vlm;

use crate::airfoil::{edit::camber_line, Airfoil};

/// Bölüm (kök → uç sıralı). `y` izdüşüm açıklık konumu, `offset` hücum
/// kenarının x'i, `dihedral` bu bölümden sonraki parçanın dihedral açısı,
/// `twist` burulma (pozitif = burun yukarı, hücum kenarı etrafında).
#[derive(Debug, Clone)]
pub struct Section {
    pub y: f64,
    pub chord: f64,
    pub offset: f64,
    pub dihedral_deg: f64,
    pub twist_deg: f64,
    pub airfoil: Option<Airfoil>,
}

/// Açıklık istasyonu: bölümler arası doğrusal ara değer
#[derive(Debug, Clone, Copy)]
pub struct Station {
    pub chord: f64,
    pub offset: f64,
    pub twist_deg: f64,
    /// bölüm aralığı (seg, seg+1) ve ağırlık
    pub seg: usize,
    pub f: f64,
}

#[derive(Debug, Clone)]
pub struct Wing {
    pub name: String,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WingError {
    TooFewSections,
    NotIncreasing,
    BadChord,
    /// İlk bölüm simetri düzleminde (y = 0) olmalı
    RootNotAtZero,
}

/// Kanat referans büyüklükleri
#[derive(Debug, Clone, Copy)]
pub struct WingRef {
    /// Planform (izdüşüm) alanı, tam kanat
    pub area: f64,
    /// İzdüşüm açıklığı
    pub span: f64,
    /// Ortalama aerodinamik veter
    pub mac: f64,
    /// MAC'ın hücum kenarı x'i ve açıklık konumu
    pub mac_x_le: f64,
    pub mac_y: f64,
    pub aspect_ratio: f64,
    /// Çeyrek veter ok açısı (alan ağırlıklı ortalama) [°]
    pub sweep_c4_deg: f64,
}

impl Wing {
    pub fn new(name: impl Into<String>, sections: Vec<Section>) -> Result<Self, WingError> {
        if sections.len() < 2 {
            return Err(WingError::TooFewSections);
        }
        if sections.windows(2).any(|w| w[1].y <= w[0].y) || sections[0].y < 0.0 {
            return Err(WingError::NotIncreasing);
        }
        // Ağ iki yarıyı y = 0'da birleştirir: kökü kaydırılmış kanat asimetrik olurdu
        if sections[0].y.abs() > 1e-9 * sections[sections.len() - 1].y {
            return Err(WingError::RootNotAtZero);
        }
        if sections.iter().any(|s| !(s.chord >= 0.0) || !s.chord.is_finite()) || sections[0].chord <= 0.0 {
            return Err(WingError::BadChord);
        }
        Ok(Wing { name: name.into(), sections })
    }

    /// Yamuk parçalarla tam (iki yarı) planform büyüklükleri.
    pub fn reference(&self) -> WingRef {
        let s = &self.sections;
        let (mut area, mut mac_num, mut xle_num, mut y_num, mut sweep_num) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for w in s.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            let dy = b.y - a.y;
            let (c1, c2) = (a.chord, b.chord);
            let sa = 0.5 * (c1 + c2) * dy;
            area += sa;
            // ∫c² dy, ∫c·x_le dy, ∫c·y dy (doğrusal c, x_le)
            mac_num += dy / 3.0 * (c1 * c1 + c1 * c2 + c2 * c2);
            xle_num += dy / 6.0 * (c1 * (2.0 * a.offset + b.offset) + c2 * (a.offset + 2.0 * b.offset));
            y_num += dy / 6.0 * (c1 * (2.0 * a.y + b.y) + c2 * (a.y + 2.0 * b.y));
            let dx_c4 = (b.offset + 0.25 * c2) - (a.offset + 0.25 * c1);
            sweep_num += sa * dx_c4.atan2(dy).to_degrees();
        }
        let span = 2.0 * s.last().unwrap().y;
        let full = 2.0 * area;
        WingRef {
            area: full,
            span,
            mac: mac_num / area,
            mac_x_le: xle_num / area,
            mac_y: y_num / area,
            aspect_ratio: span * span / full,
            sweep_c4_deg: sweep_num / area,
        }
    }

    /// |y|'deki istasyon: veter, HK x'i, burulma ve hangi iki bölüm arasında (k, k+1; ağırlık f).
    pub fn station(&self, y: f64) -> Station {
        let s = &self.sections;
        let ya = y.abs().min(s.last().unwrap().y);
        let k = (0..s.len() - 1).find(|&k| ya <= s[k + 1].y).unwrap_or(s.len() - 2);
        let f = ((ya - s[k].y) / (s[k + 1].y - s[k].y)).clamp(0.0, 1.0);
        let l = |a: f64, b: f64| a + f * (b - a);
        Station { chord: l(s[k].chord, s[k + 1].chord), offset: l(s[k].offset, s[k + 1].offset), twist_deg: l(s[k].twist_deg, s[k + 1].twist_deg), seg: k, f }
    }

    /// Bölüm hücum kenarı z'si (dihedral birikimi)
    fn z_le(&self) -> Vec<f64> {
        let mut z = vec![0.0];
        for w in self.sections.windows(2) {
            let last = *z.last().unwrap();
            z.push(last + (w[1].y - w[0].y) * w[0].dihedral_deg.to_radians().tan());
        }
        z
    }
}

/// Kamburlu yüzey ağı: nokta[i][j], i = 0..=nc (hücum→firar kenarı),
/// j = 0..=ns (sol uç → sağ uç). Kontrol noktası ve normaller VLM'de.
#[derive(Debug, Clone)]
pub struct Mesh {
    pub nc: usize,
    pub ns: usize,
    pub pts: Vec<[f64; 3]>,
    /// Her açıklık istasyonunun veteri (yük dağılımı için)
    pub chord_at: Vec<f64>,
}

impl Mesh {
    pub fn p(&self, i: usize, j: usize) -> [f64; 3] {
        self.pts[i * (self.ns + 1) + j]
    }
}

/// `n_half`: yarı kanattaki açıklık paneli sayısı (uca doğru sıklaşan
/// sinüs dağılımı, bölüm sınırları tam düğüm). `nc`: veter boyunca
/// kosinüs dağılımlı panel sayısı.
pub fn mesh(w: &Wing, nc: usize, n_half: usize) -> Mesh {
    let s = &w.sections;
    let semi = s.last().unwrap().y;
    let zle = w.z_le();
    let xs: Vec<f64> = (0..=nc).map(|i| 0.5 * (1.0 - (std::f64::consts::PI * i as f64 / nc as f64).cos())).collect();
    let cambers: Vec<Vec<f64>> = s
        .iter()
        .map(|sec| sec.airfoil.as_ref().map(|a| camber_line(a, &xs)).unwrap_or_else(|| vec![0.0; nc + 1]))
        .collect();
    // Yarı kanat istasyonları: θ = asin(y/semi) uniform her parçada
    let mut st: Vec<(usize, f64)> = vec![(0, 0.0)]; // (parça, kesir)
    for k in 0..s.len() - 1 {
        let (ta, tb) = ((s[k].y / semi).clamp(0.0, 1.0).asin(), (s[k + 1].y / semi).clamp(0.0, 1.0).asin());
        let n = ((n_half as f64 * (tb - ta) / std::f64::consts::FRAC_PI_2).round() as usize).max(1);
        for q in 1..=n {
            let t = ta + (tb - ta) * q as f64 / n as f64;
            let y = semi * t.sin();
            let f = ((y - s[k].y) / (s[k + 1].y - s[k].y)).clamp(0.0, 1.0);
            st.push((k, f));
        }
    }
    // Her istasyonda bölüm özelliklerinin doğrusal ara değeri ve noktalar
    let station = |k: usize, f: f64| -> (f64, Vec<[f64; 3]>) {
        let (a, b) = (&s[k], &s[k + 1]);
        let lerp = |p: f64, q: f64| p + f * (q - p);
        let (c, xle, y, z, tw) = (lerp(a.chord, b.chord), lerp(a.offset, b.offset), lerp(a.y, b.y), lerp(zle[k], zle[k + 1]), lerp(a.twist_deg, b.twist_deg).to_radians());
        let pts = (0..=nc)
            .map(|i| {
                let (px, pz) = (xs[i] * c, lerp(cambers[k][i], cambers[k + 1][i]) * c);
                // burulma: hücum kenarı etrafında, pozitif burun yukarı
                [xle + px * tw.cos() + pz * tw.sin(), y, z - px * tw.sin() + pz * tw.cos()]
            })
            .collect();
        (c, pts)
    };
    let half: Vec<(f64, Vec<[f64; 3]>)> = st.iter().map(|&(k, f)| station(k, f)).collect();
    // Tam kanat: sol uç (y<0) → sağ uç
    let mut cols: Vec<(f64, Vec<[f64; 3]>)> = half.iter().rev().map(|(c, p)| (*c, p.iter().map(|q| [q[0], -q[1], q[2]]).collect())).collect();
    cols.extend(half.into_iter().skip(1));
    let ns = cols.len() - 1;
    let mut pts = vec![[0.0; 3]; (nc + 1) * (ns + 1)];
    for (j, (_, col)) in cols.iter().enumerate() {
        for i in 0..=nc {
            pts[i * (ns + 1) + j] = col[i];
        }
    }
    Mesh { nc, ns, pts, chord_at: cols.iter().map(|c| c.0).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sec(y: f64, chord: f64, offset: f64) -> Section {
        Section { y, chord, offset, dihedral_deg: 0.0, twist_deg: 0.0, airfoil: None }
    }

    #[test]
    fn root_must_be_at_symmetry_plane() {
        assert_eq!(Wing::new("t", vec![sec(0.1, 1.0, 0.0), sec(2.0, 0.5, 0.0)]).unwrap_err(), WingError::RootNotAtZero);
    }

    #[test]
    fn trapezoid_reference_values() {
        // Yamuk kanat: kök 1, uç 0.5, yarı açıklık 2, ok yok
        let w = Wing::new("t", vec![sec(0.0, 1.0, 0.0), sec(2.0, 0.5, 0.125)]).unwrap();
        let r = w.reference();
        assert!((r.area - 3.0).abs() < 1e-12);
        assert!((r.span - 4.0).abs() < 1e-12);
        // MAC = 2/3 c_r (1+λ+λ²)/(1+λ) = 2/3·1.75/1.5 = 0.7778
        assert!((r.mac - 0.777_777_777_8).abs() < 1e-9, "{}", r.mac);
        // MAC konumu y = b/6 (1+2λ)/(1+λ) = 4/6·2/1.5 = 0.8889
        assert!((r.mac_y - 0.888_888_888_9).abs() < 1e-9, "{}", r.mac_y);
        assert!(r.sweep_c4_deg.abs() < 1e-9);
        let m = mesh(&w, 4, 8);
        assert_eq!(m.ns, 16);
        assert!((m.p(0, 0)[1] + 2.0).abs() < 1e-12 && (m.p(0, 16)[1] - 2.0).abs() < 1e-12);
    }
}
