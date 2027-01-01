//! Girdap kafesi yöntemi (VLM), halka girdaplar (Katz & Plotkin §12.3).
//! Halka ön kenarı panelin ¼ veterinde, kontrol noktası ¾ veterde; firar
//! kenarı halkasının arka kenarı yerine +x yönünde yarı sonsuz iz bacakları.
//! Kuvvetler: bağlı girdaplarda Kutta–Joukowski (serbest akım hızıyla,
//! doğrusal); indüklenmiş sürükleme Trefftz düzleminde.

use super::{Mesh, Wing, WingRef};
use crate::airfoil::panel::Lu;
use std::f64::consts::PI;

pub(super) type V3 = [f64; 3];

pub(super) fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(super) fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub(super) fn scale(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub(super) fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(super) fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub(super) fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// Birim şiddetli doğru parçası A→B'nin P'de indüklediği hız (Biot–Savart).
pub(super) fn segment(p: V3, a: V3, b: V3) -> V3 {
    let (r1, r2) = (sub(p, a), sub(p, b));
    let c = cross(r1, r2);
    let c2 = dot(c, c);
    let (n1, n2) = (norm(r1), norm(r2));
    let r0 = sub(b, a);
    if c2 < 1e-12 * dot(r0, r0) * dot(r0, r0) || n1 < 1e-12 || n2 < 1e-12 {
        return [0.0; 3];
    }
    let k = dot(r0, sub(scale(r1, 1.0 / n1), scale(r2, 1.0 / n2))) / (4.0 * PI * c2);
    scale(c, k)
}

/// A'dan `d` (birim) yönünde sonsuza giden yarı sonsuz birim girdap.
pub(super) fn semi_infinite(p: V3, a: V3, d: V3) -> V3 {
    let r = sub(p, a);
    let c = cross(d, r);
    let c2 = dot(c, c);
    let n = norm(r);
    if c2 < 1e-20 || n < 1e-12 {
        return [0.0; 3];
    }
    scale(c, (1.0 + dot(d, r) / n) / (4.0 * PI * c2))
}

#[derive(Debug, Clone)]
pub struct VlmResult {
    pub alpha_deg: f64,
    pub cl: f64,
    /// Trefftz düzlemi indüklenmiş sürükleme
    pub cdi: f64,
    /// Referans noktası etrafında yunuslama momenti (burun yukarı +)
    pub cm: f64,
    /// Trefftz düzleminden CL (çapraz kontrol)
    pub cl_trefftz: f64,
    /// Oswald verimi e = CL²/(π AR CDi)
    pub e: f64,
    /// Açıklık dağılımı (panel ortaları): y, yerel cl, cl·c/c_ref, indüklenmiş açı [°]
    pub span_y: Vec<f64>,
    pub span_cl: Vec<f64>,
    pub span_clc: Vec<f64>,
    pub span_ai_deg: Vec<f64>,
    /// Panel başına basınç farkı ΔCp (i·ns + j)
    pub dcp: Vec<f64>,
    pub beta_deg: f64,
    /// Yan kuvvet (sağa +), yuvarlanma (sağ kanat aşağı +), sapma (burun sağa +); gövde eksenleri, b ile
    pub cy: f64,
    pub c_roll: f64,
    pub cn: f64,
    /// Basınç merkezi x'i (Cm = 0 noktası)
    pub x_cp: f64,
    /// Eğilme momenti katsayısı M/(q·S·b), şerit merkezlerinde (dış taraftaki yükten)
    pub span_bending: Vec<f64>,
}

/// Bir kez kurulup birçok açıda çözülebilen VLM sistemi.
pub struct Vlm {
    pub mesh: Mesh,
    pub reference: WingRef,
    /// Moment referans noktası x (varsayılan: MAC'ın ¼'ü)
    pub x_ref: f64,
    ring: Vec<[V3; 4]>,
    ctrl: Vec<V3>,
    normal: Vec<V3>,
    area: Vec<f64>,
    lu: Lu,
    /// Yer düzlemi z = −h (kök hücum kenarının yüksekliği h); None: serbest
    pub ground_h: Option<f64>,
}

impl Vlm {
    pub fn new(w: &Wing, nc: usize, n_half: usize) -> Option<Vlm> {
        Self::with_ground(w, nc, n_half, None)
    }

    /// Yer etkisi: z = −h düzleminde ayna görüntüsü (ters işaretli halkalar).
    /// Düzlem gövde eksenlerinde yatay kabul edilir (küçük α).
    pub fn with_ground(w: &Wing, nc: usize, n_half: usize, ground_h: Option<f64>) -> Option<Vlm> {
        let m = super::mesh(w, nc, n_half);
        let reference = w.reference();
        let (nc, ns) = (m.nc, m.ns);
        // Halka köşeleri: her veter çizgisinde ¼ panel kaydırılmış
        let rp = |i: usize, j: usize| -> V3 {
            if i < nc {
                add(m.p(i, j), scale(sub(m.p(i + 1, j), m.p(i, j)), 0.25))
            } else {
                add(m.p(nc, j), scale(sub(m.p(nc, j), m.p(nc - 1, j)), 0.25))
            }
        };
        let np = nc * ns;
        let (mut ring, mut ctrl, mut normal, mut area) = (Vec::with_capacity(np), Vec::with_capacity(np), Vec::with_capacity(np), Vec::with_capacity(np));
        for i in 0..nc {
            for j in 0..ns {
                ring.push([rp(i, j), rp(i, j + 1), rp(i + 1, j + 1), rp(i + 1, j)]);
                let q = |jj: usize| add(m.p(i, jj), scale(sub(m.p(i + 1, jj), m.p(i, jj)), 0.75));
                ctrl.push(scale(add(q(j), q(j + 1)), 0.5));
                let n = cross(sub(m.p(i + 1, j + 1), m.p(i, j)), sub(m.p(i, j + 1), m.p(i + 1, j)));
                let l = norm(n);
                area.push(0.5 * l);
                normal.push(scale(n, 1.0 / l.max(1e-300)));
            }
        }
        let mirror = |q: V3, h: f64| [q[0], q[1], -2.0 * h - q[2]];
        let mut a = vec![0.0; np * np];
        for k in 0..np {
            let te = k / ns == nc - 1;
            let img = ground_h.map(|h| [mirror(ring[k][0], h), mirror(ring[k][1], h), mirror(ring[k][2], h), mirror(ring[k][3], h)]);
            for p in 0..np {
                let mut v = ring_velocity(&ring[k], te, ctrl[p]);
                if let Some(im) = &img {
                    v = sub(v, ring_velocity(im, te, ctrl[p]));
                }
                a[p * np + k] = dot(v, normal[p]);
            }
        }
        let lu = Lu::factor(a, np)?;
        let x_ref = reference.mac_x_le + 0.25 * reference.mac;
        Some(Vlm { mesh: m, reference, x_ref, ring, ctrl, normal, area, lu, ground_h })
    }

    pub fn solve(&self, alpha_deg: f64) -> VlmResult {
        self.solve_ab(alpha_deg, 0.0)
    }

    /// α ve yan kayma β (pozitif: rüzgâr sağdan; hava −y yönünde akar).
    pub fn solve_ab(&self, alpha_deg: f64, beta_deg: f64) -> VlmResult {
        let (nc, ns) = (self.mesh.nc, self.mesh.ns);
        let a = alpha_deg.to_radians();
        let b = beta_deg.to_radians();
        let vinf = [a.cos() * b.cos(), -b.sin(), a.sin() * b.cos()];
        let rhs: Vec<f64> = self.normal.iter().map(|n| -dot(vinf, *n)).collect();
        let g = self.lu.solve(rhs);
        let lift_dir = [-a.sin(), 0.0, a.cos()];
        let r = &self.reference;
        let q_s = 0.5 * r.area;
        let (mut lift, mut my) = (0.0, 0.0);
        let mut mom = [0.0; 3];
        let mut fside = 0.0;
        // Yan-yön büyüklükleri (CY, yuvarlanma, sapma) için yakın alan kuvveti:
        // bağlı parça ortasında toplam yerel hız (serbest akım + indüklenmiş)
        let mirror = |q: V3, h: f64| [q[0], q[1], -2.0 * h - q[2]];
        let np = nc * ns;
        let induced = |p: V3| -> V3 {
            let mut v = [0.0; 3];
            for k in 0..np {
                let te = k / ns == nc - 1;
                let mut u = ring_velocity(&self.ring[k], te, p);
                if let Some(h) = self.ground_h {
                    let r = &self.ring[k];
                    u = sub(u, ring_velocity(&[mirror(r[0], h), mirror(r[1], h), mirror(r[2], h), mirror(r[3], h)], te, p));
                }
                v = add(v, scale(u, g[k]));
            }
            v
        };
        let mut strip = vec![0.0; ns];
        let mut dcp = vec![0.0; nc * ns];
        for i in 0..nc {
            for j in 0..ns {
                let k = i * ns + j;
                let gnet = g[k] - if i > 0 { g[k - ns] } else { 0.0 };
                let [a0, a1, _, _] = self.ring[k];
                let l = sub(a1, a0);
                let f = scale(cross(vinf, l), gnet); // ρ = 1
                let fl = dot(f, lift_dir);
                lift += fl;
                strip[j] += fl;
                let mid = scale(add(a0, a1), 0.5);
                let rr = [mid[0] - self.x_ref, mid[1], mid[2]];
                my += cross(rr, f)[1];
                // β = 0'da yan-yön büyüklükleri simetriden sıfır: pahalı hesabı atla
                if beta_deg != 0.0 {
                    let fnf = scale(cross(add(vinf, induced(mid)), l), gnet);
                    let mm_ = cross(rr, fnf);
                    mom[0] += mm_[0];
                    mom[2] += mm_[2];
                    fside += fnf[1];
                }
                dcp[k] = dot(f, self.normal[k]) / (0.5 * self.area[k]);
            }
        }
        // Trefftz düzlemi: iz bacakları firar kenarı halka köşelerinde
        let te = |j: usize| self.ring[(nc - 1) * ns + j];
        let corner = |j: usize| if j < ns { te(j)[3] } else { te(ns - 1)[2] };
        let gte = |j: isize| if j < 0 || j >= ns as isize { 0.0 } else { g[(nc - 1) * ns + j as usize] };
        let gam: Vec<f64> = (0..=ns).map(|j| gte(j as isize - 1) - gte(j as isize)).collect();
        let (mut cdi_num, mut cl_t) = (0.0, 0.0);
        let mut ai = vec![0.0; ns];
        for j in 0..ns {
            let (c0, c1) = (corner(j), corner(j + 1));
            let (dy, dz) = (c1[1] - c0[1], c1[2] - c0[2]);
            let len = dy.hypot(dz);
            let (ny, nz) = (-dz / len, dy / len);
            // Değerlendirme noktası: açıklık istasyonları y = (b/2)·sin θ ile
            // dağıtıldığından θ-ortası (Multhopp karelemesi; eliptik yükte kesin).
            // y-ortası birinci mertebe hata verir (e ağ ile 1/n'de yakınsar).
            let semi = 0.5 * self.reference.span;
            let th = |y: f64| (y / semi).clamp(-1.0, 1.0).asin();
            let ym = semi * (0.5 * (th(c0[1]) + th(c1[1]))).sin();
            let f = if (c1[1] - c0[1]).abs() > 1e-15 { (ym - c0[1]) / (c1[1] - c0[1]) } else { 0.5 };
            let (my_, mz_) = (ym, c0[2] + f * (c1[2] - c0[2]));
            let (mut vy, mut vz) = (0.0, 0.0);
            for (k, &gk) in gam.iter().enumerate() {
                let ck = corner(k);
                let mut add_v = |cy: f64, cz: f64, g: f64| {
                    let (ry, rz) = (my_ - cy, mz_ - cz);
                    let r2 = ry * ry + rz * rz;
                    vy += -g * rz / (2.0 * PI * r2);
                    vz += g * ry / (2.0 * PI * r2);
                };
                add_v(ck[1], ck[2], gk);
                if let Some(h) = self.ground_h {
                    add_v(ck[1], -2.0 * h - ck[2], -gk);
                }
            }
            let w = -(vy * ny + vz * nz); // aşağı sapma (pozitif aşağı)
            let gj = gte(j as isize);
            cdi_num += 0.5 * gj * w * len;
            cl_t += gj * dy;
            ai[j] = w.atan().to_degrees();
        }
        let cl = lift / q_s;
        let cdi = cdi_num / q_s;
        let span_y: Vec<f64> = (0..ns).map(|j| 0.5 * (self.mesh.p(0, j)[1] + self.mesh.p(0, j + 1)[1])).collect();
        let width: Vec<f64> = (0..ns).map(|j| (self.mesh.p(0, j + 1)[1] - self.mesh.p(0, j)[1]).abs()).collect();
        let chord: Vec<f64> = (0..ns).map(|j| 0.5 * (self.mesh.chord_at[j] + self.mesh.chord_at[j + 1])).collect();
        let span_cl: Vec<f64> = (0..ns).map(|j| strip[j] / (0.5 * width[j] * chord[j].max(1e-12))).collect();
        let span_clc: Vec<f64> = (0..ns).map(|j| span_cl[j] * chord[j] / r.mac).collect();
        let semi_b = r.span;
        // Eğilme momenti: her şerit merkezinde dış taraftaki şerit kaldırmalarının momenti
        let span_bending: Vec<f64> = (0..ns)
            .map(|j| {
                let yj = span_y[j];
                (0..ns)
                    .filter(|&k| if yj >= 0.0 { span_y[k] > yj } else { span_y[k] < yj })
                    .map(|k| strip[k] * (span_y[k] - yj).abs())
                    .sum::<f64>()
                    / (q_s * semi_b)
            })
            .collect();
        let cmv = my / (q_s * r.mac);
        VlmResult {
            beta_deg,
            cy: fside / q_s,
            c_roll: -mom[0] / (q_s * r.span),
            cn: -mom[2] / (q_s * r.span),
            x_cp: if cl.abs() > 1e-9 { self.x_ref - cmv * r.mac / cl } else { f64::NAN },
            span_bending,
            alpha_deg,
            cl,
            cdi,
            cm: my / (q_s * r.mac),
            cl_trefftz: cl_t / q_s,
            e: if cdi > 1e-12 { cl * cl / (PI * r.aspect_ratio * cdi) } else { f64::NAN },
            span_y,
            span_cl,
            span_clc,
            span_ai_deg: ai,
            dcp,
        }
    }

    pub fn panel_count(&self) -> usize {
        self.ctrl.len()
    }

    /// Profil sürüklemesi (XFLR5'in VLM viskoz düzeltmesi gibi): her şeritte
    /// VLM yerel cl'si → polardan cd; cl > yerel Cl_max ise şerit stall'da.
    pub fn profile_drag(&self, w: &Wing, r: &VlmResult, sets: &[super::polars::PolarSet], speed: f64, nu: f64) -> ProfileDrag {
        let ns = self.mesh.ns;
        let mut out = ProfileDrag { cdv: 0.0, span_cd: vec![], span_cl_max: vec![], span_stalled: vec![], span_re: vec![], clipped: false };
        for j in 0..ns {
            let width = (self.mesh.p(0, j + 1)[1] - self.mesh.p(0, j)[1]).abs();
            let chord = 0.5 * (self.mesh.chord_at[j] + self.mesh.chord_at[j + 1]);
            let st = w.station(r.span_y[j]);
            let re = (speed * chord / nu).max(1.0);
            let c = super::polars::mix(sets[st.seg].at_cl(re, r.span_cl[j]), sets[st.seg + 1].at_cl(re, r.span_cl[j]), st.f);
            out.cdv += c.cd * chord * width;
            out.span_cd.push(c.cd);
            out.span_cl_max.push(c.cl_max);
            out.span_stalled.push(r.span_cl[j] > c.cl_max || r.span_cl[j] < c.cl_min);
            out.span_re.push(re);
            out.clipped |= c.clipped;
        }
        out.cdv /= self.reference.area;
        out
    }
}

#[derive(Debug, Clone)]
pub struct ProfileDrag {
    pub cdv: f64,
    pub span_cd: Vec<f64>,
    pub span_cl_max: Vec<f64>,
    pub span_stalled: Vec<bool>,
    pub span_re: Vec<f64>,
    /// yerel cl poların en küçük Cl'sinin altında (uca kenetlendi)
    pub clipped: bool,
}

/// Birim şiddetli halkanın (firar kenarı halkasında arka kenar yerine iz
/// bacakları) P'deki hızı. Köşe sırası: ön-sol, ön-sağ, arka-sağ, arka-sol.
pub(super) fn ring_velocity(r: &[V3; 4], te: bool, p: V3) -> V3 {
    let mut v = add(segment(p, r[0], r[1]), add(segment(p, r[1], r[2]), segment(p, r[3], r[0])));
    if te {
        let ex = [1.0, 0.0, 0.0];
        v = add(v, semi_infinite(p, r[2], ex));
        v = sub(v, semi_infinite(p, r[3], ex));
    } else {
        v = add(v, segment(p, r[2], r[3]));
    }
    v
}

/// `ring_velocity`, sonlu çekirdekli (Vatistas n = 2). Başka yüzeyin
/// girdapları için: iz bacakları kontrol noktasının dibinden geçince ayrık
/// girdabın tekil hızı yerine sürekli girdap tabakasınınkine yakın değer verir
/// (AVL de farklı bileşenler arasında çekirdek kullanır).
pub(super) fn ring_velocity_core(r: &[V3; 4], te: bool, p: V3) -> V3 {
    let w = sub(r[1], r[0]);
    let rc = CORE * w[1].hypot(w[2]);
    let rc4 = rc.powi(4);
    let damp = |d2: f64| d2 / (d2 * d2 + rc4).sqrt().max(1e-300);
    let seg = |a: V3, b: V3| -> V3 {
        let r0 = sub(b, a);
        let l2 = dot(r0, r0);
        if l2 < 1e-30 {
            return [0.0; 3];
        }
        let c = cross(sub(p, a), sub(p, b));
        scale(segment(p, a, b), damp(dot(c, c) / l2))
    };
    let mut v = add(seg(r[0], r[1]), add(seg(r[1], r[2]), seg(r[3], r[0])));
    if te {
        let ex = [1.0, 0.0, 0.0];
        let leg = |a: V3| {
            let c = cross(ex, sub(p, a));
            scale(semi_infinite(p, a, ex), damp(dot(c, c)))
        };
        v = add(v, sub(leg(r[2]), leg(r[3])));
    } else {
        v = add(v, seg(r[2], r[3]));
    }
    v
}

/// Çekirdek yarıçapı / halka açıklığı
pub(super) const CORE: f64 = 0.5;

#[cfg(test)]
mod tests {
    use super::super::{Section, Wing};
    use super::*;

    fn rect(ar: f64) -> Wing {
        let s = |y: f64| Section { y, chord: 1.0, offset: 0.0, dihedral_deg: 0.0, twist_deg: 0.0, airfoil: None };
        Wing::new("r", vec![s(0.0), s(ar / 2.0)]).unwrap()
    }

    /// Eliptik planform, yüksek AR: taşıma çizgisi kuramı CLα = 2π/(1+2/AR), e = 1
    #[test]
    fn elliptic_wing_matches_lifting_line() {
        let ar = 12.0;
        let semi = 1.0;
        let c0 = 4.0 * 2.0 * semi / (PI * ar);
        let n = 40;
        let secs: Vec<Section> = (0..=n)
            .map(|k| {
                let t = std::f64::consts::FRAC_PI_2 * k as f64 / n as f64;
                let y = semi * t.sin();
                let c = (c0 * t.cos()).max(1e-4 * c0);
                // çeyrek veter düz: hücum kenarı = −c/4
                Section { y, chord: c, offset: -0.25 * c, dihedral_deg: 0.0, twist_deg: 0.0, airfoil: None }
            })
            .collect();
        let w = Wing::new("e", secs).unwrap();
        let v = Vlm::new(&w, 6, 40).unwrap();
        let r = v.solve(4.0);
        let ar_m = v.reference.aspect_ratio;
        let cla = r.cl / 4f64.to_radians();
        let llt = 2.0 * PI / (1.0 + 2.0 / ar_m);
        // Kaldırma yüzeyi sonucu taşıma çizgisinden biraz düşük (~%2)
        assert!((cla / llt - 1.0).abs() < 0.04, "CLα {cla:.4} / LLT {llt:.4}");
        // Trefftz θ-ortası değerlendirmesi: eliptik yükte e = 1 (y-ortası 1.015 veriyordu)
        assert!((r.e - 1.0).abs() < 0.002, "e = {}", r.e);
        assert!((r.cl_trefftz / r.cl - 1.0).abs() < 0.02, "Trefftz {} / {}", r.cl_trefftz, r.cl);
    }

    #[test]
    fn profile_drag_constant_polar() {
        use super::super::polars::{PolarSet, PolarTable};
        let pts: Vec<(f64, f64, f64, f64)> = (-10..=10).map(|a| (a as f64, 0.1 * a as f64, 0.008, 0.0)).collect();
        let set = PolarSet::new(vec![PolarTable::from_points(1e6, &pts)]).unwrap();
        let w = rect(6.0);
        let v = Vlm::new(&w, 6, 16).unwrap();
        let r = v.solve(4.0);
        let p = v.profile_drag(&w, &r, &[set.clone(), set], 10.0, 1e-5);
        assert!((p.cdv - 0.008).abs() < 1e-9, "{}", p.cdv);
        assert!(!p.span_stalled.iter().any(|&s| s));
    }

    /// Yer etkisi: indüklenmiş sürükleme oranı McCormick bağıntısıyla
    /// CDi_yer/CDi_serbest ≈ 1 − exp(−2.48·(2h/b)^0.768) (±%10, deneysel bağıntı)
    #[test]
    fn ground_effect_reduces_induced_drag() {
        let w = rect(6.0);
        let free = Vlm::new(&w, 6, 20).unwrap().solve(4.0);
        for hb in [0.1, 0.3] {
            let g = Vlm::with_ground(&w, 6, 20, Some(hb * 6.0)).unwrap().solve(4.0);
            // aynı CL'de karşılaştır: CDi ∝ CL²
            let ratio = (g.cdi / (g.cl * g.cl)) / (free.cdi / (free.cl * free.cl));
            let mc = 1.0 - (-2.48 * (2.0 * hb).powf(0.768)).exp();
            eprintln!("h/b {hb}: oran {ratio:.3}, McCormick {mc:.3}, CL {:.4}/{:.4}", g.cl, free.cl);
            assert!((ratio / mc - 1.0).abs() < 0.10, "h/b {hb}: {ratio:.3} / {mc:.3}");
            assert!(g.cl > free.cl, "yer etkisi CL'yi artırmalı");
        }
    }

    /// Yan kayma: AeroSandbox VLM (α 5°, β 5°, 12×40): 10° dihedral Cl −0.01163,
    /// Cn −0.00156; 30° ok Cl −0.00396. (CY %8 farklı: iz yönü gövde ekseninde)
    #[test]
    fn sideslip_matches_aerosandbox() {
        let s = |y: f64, off: f64, dih: f64| Section { y, chord: 1.0, offset: off, dihedral_deg: dih, twist_deg: 0.0, airfoil: None };
        let mut v = Vlm::new(&Wing::new("d", vec![s(0.0, 0.0, 10.0), s(3.0, 0.0, 10.0)]).unwrap(), 12, 40).unwrap();
        v.x_ref = 0.25;
        let r = v.solve_ab(5.0, 5.0);
        assert!((r.c_roll / -0.01163 - 1.0).abs() < 0.02, "Cl {}", r.c_roll);
        assert!((r.cn / -0.00156 - 1.0).abs() < 0.05, "Cn {}", r.cn);
        let mut v = Vlm::new(&Wing::new("s", vec![s(0.0, 0.0, 0.0), s(3.0, 3.0 * 30f64.to_radians().tan(), 0.0)]).unwrap(), 12, 40).unwrap();
        v.x_ref = 0.25;
        assert!((v.solve_ab(5.0, 5.0).c_roll / -0.00396 - 1.0).abs() < 0.02);
        // β = 0: yan-yön büyüklükleri sıfır
        let r0 = v.solve(5.0);
        assert!(r0.cy == 0.0 && r0.c_roll == 0.0 && r0.cn == 0.0);
    }

    #[test]
    fn symmetric_flat_wing_zero_lift() {
        let v = Vlm::new(&rect(6.0), 4, 12).unwrap();
        let r = v.solve(0.0);
        assert!(r.cl.abs() < 1e-10 && r.cdi.abs() < 1e-10);
    }
}
