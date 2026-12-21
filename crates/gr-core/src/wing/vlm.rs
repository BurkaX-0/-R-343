//! Girdap kafesi yöntemi (VLM), halka girdaplar (Katz & Plotkin §12.3).
//! Halka ön kenarı panelin ¼ veterinde, kontrol noktası ¾ veterde; firar
//! kenarı halkasının arka kenarı yerine +x yönünde yarı sonsuz iz bacakları.
//! Kuvvetler: bağlı girdaplarda Kutta–Joukowski (serbest akım hızıyla,
//! doğrusal); indüklenmiş sürükleme Trefftz düzleminde.

use super::{Mesh, Wing, WingRef};
use crate::airfoil::panel::Lu;
use std::f64::consts::PI;

type V3 = [f64; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// Birim şiddetli doğru parçası A→B'nin P'de indüklediği hız (Biot–Savart).
fn segment(p: V3, a: V3, b: V3) -> V3 {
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
fn semi_infinite(p: V3, a: V3, d: V3) -> V3 {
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
}

impl Vlm {
    pub fn new(w: &Wing, nc: usize, n_half: usize) -> Option<Vlm> {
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
        let mut a = vec![0.0; np * np];
        for k in 0..np {
            let te = k / ns == nc - 1;
            for p in 0..np {
                a[p * np + k] = dot(ring_velocity(&ring[k], te, ctrl[p]), normal[p]);
            }
        }
        let lu = Lu::factor(a, np)?;
        let x_ref = reference.mac_x_le + 0.25 * reference.mac;
        Some(Vlm { mesh: m, reference, x_ref, ring, ctrl, normal, area, lu })
    }

    pub fn solve(&self, alpha_deg: f64) -> VlmResult {
        let (nc, ns) = (self.mesh.nc, self.mesh.ns);
        let a = alpha_deg.to_radians();
        let vinf = [a.cos(), 0.0, a.sin()];
        let rhs: Vec<f64> = self.normal.iter().map(|n| -dot(vinf, *n)).collect();
        let g = self.lu.solve(rhs);
        let lift_dir = [-a.sin(), 0.0, a.cos()];
        let r = &self.reference;
        let q_s = 0.5 * r.area;
        let (mut lift, mut my) = (0.0, 0.0);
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
                let (ry, rz) = (my_ - ck[1], mz_ - ck[2]);
                let r2 = ry * ry + rz * rz;
                vy += -gk * rz / (2.0 * PI * r2);
                vz += gk * ry / (2.0 * PI * r2);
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
        VlmResult {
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
        let mut out = ProfileDrag { cdv: 0.0, span_cd: vec![], span_cl_max: vec![], span_stalled: vec![], clipped: false };
        for j in 0..ns {
            let width = (self.mesh.p(0, j + 1)[1] - self.mesh.p(0, j)[1]).abs();
            let chord = 0.5 * (self.mesh.chord_at[j] + self.mesh.chord_at[j + 1]);
            let st = w.station(r.span_y[j]);
            let re = (speed * chord / nu).max(1.0);
            let c = super::polars::mix(sets[st.seg].at_cl(re, r.span_cl[j]), sets[st.seg + 1].at_cl(re, r.span_cl[j]), st.f);
            out.cdv += c.cd * chord * width;
            out.span_cd.push(c.cd);
            out.span_cl_max.push(c.cl_max);
            out.span_stalled.push(r.span_cl[j] > c.cl_max);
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
    /// yerel cl poların en küçük Cl'sinin altında (uca kenetlendi)
    pub clipped: bool,
}

/// Birim şiddetli halkanın (firar kenarı halkasında arka kenar yerine iz
/// bacakları) P'deki hızı. Köşe sırası: ön-sol, ön-sağ, arka-sağ, arka-sol.
fn ring_velocity(r: &[V3; 4], te: bool, p: V3) -> V3 {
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

    #[test]
    fn symmetric_flat_wing_zero_lift() {
        let v = Vlm::new(&rect(6.0), 4, 12).unwrap();
        let r = v.solve(0.0);
        assert!(r.cl.abs() < 1e-10 && r.cdi.abs() < 1e-10);
    }
}
