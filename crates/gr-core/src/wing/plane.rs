//! Çok yüzeyli uçak VLM'i: kanat, yatay kuyruk, dikey kuyruk tek denklem
//! sisteminde (karşılıklı etkileşim, kanat izinin kuyruğa aşağı sapması
//! dahil). Halka girdaplar ve izler `vlm.rs` ile aynı; iz bacakları
//! gövde eksenlerinde +x yönünde (XFLR5'in varsayılanı gibi).
//!
//! Kaynaklar: Katz & Plotkin, *Low-Speed Aerodynamics*, §12.3;
//! Etkin uzunluk ve nötr nokta tanımları: Etkin, *Dynamics of Flight*, §2.

use super::vlm::{add, cross, dot, norm, ring_velocity, ring_velocity_core, CORE, scale, sub, V3};
use super::{mesh, Wing, WingRef};
use crate::airfoil::panel::Lu;
use std::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Simetrik yüzey (kanat, yatay kuyruk): bölümler yarı açıklık boyunca, ayna tam açıklık
    Symmetric,
    /// Dikey kuyruk: tek taraflı, bölümlerin y'si yükseklik (+z) olur
    Fin,
}

/// Firar kenarı kumanda yüzeyi. İşaretler: irtifa dümeni/flap firar kenarı
/// aşağı pozitif; kanatçık pozitif → sağa yuvarlanma (sağ yukarı, sol aşağı);
/// istikamet dümeni firar kenarı sola pozitif (Y > 0, Cn < 0).
#[derive(Debug, Clone, Copy)]
pub struct Control {
    pub surface: usize,
    /// Menteşe konumu x/c
    pub hinge: f64,
    /// Yarı açıklık (dikey kuyrukta yükseklik) kesirleri
    pub eta0: f64,
    pub eta1: f64,
    pub antisymmetric: bool,
}

/// Uçuş durumu; hızlar boyutsuz: p·b/2V, q·c/2V, r·b/2V (gövde eksenleri).
#[derive(Debug, Clone, Default)]
pub struct State {
    pub alpha_deg: f64,
    pub beta_deg: f64,
    pub p: f64,
    pub q: f64,
    pub r: f64,
    /// Kumanda sapmaları [°], `Plane::controls` sırasında
    pub deflections: Vec<f64>,
}

#[derive(Debug, Clone, Copy)]
pub struct Strip {
    pub surface: usize,
    pub s: f64,
    pub chord: f64,
    pub width: f64,
    pub cl: f64,
}

#[derive(Debug, Clone)]
pub struct Surface {
    pub name: String,
    pub kind: Kind,
    pub wing: Wing,
    /// Kök hücum kenarının konumu [m]
    pub pos: V3,
    /// Montaj açısı (simetrik yüzeyde burun yukarı pozitif) [°]
    pub incidence_deg: f64,
}

struct Patch {
    nc: usize,
    ns: usize,
    /// Panel dizisinin başlangıcı
    start: usize,
    /// Firar kenarı halka köşeleri (j = 0..=ns), Trefftz için
    te: Vec<V3>,
    /// Firar kenarı köşelerinin yerel açıklık koordinatı (θ-ortası için)
    s_local: Vec<f64>,
    semi: f64,
    symmetric: bool,
}

pub struct Plane {
    pub surfaces: Vec<Surface>,
    /// Referans değerler: ilk yüzey (ana kanat)
    pub reference: WingRef,
    pub x_ref: f64,
    ring: Vec<[V3; 4]>,
    ctrl: Vec<V3>,
    normal: Vec<V3>,
    area: Vec<f64>,
    te_flag: Vec<bool>,
    owner: Vec<usize>,
    patches: Vec<Patch>,
    lu: Lu,
    /// Panellerin geriye bakan veter yönü teğeti
    tangent: Vec<V3>,
    controls: Vec<Control>,
    /// Kumanda başına, panel başına işaretli örtme oranı
    weights: Vec<Vec<f64>>,
    /// Gövdenin (Munk) moment eğimleri: (ΔCmα, ΔCnβ) [1/rad]
    pub body: (f64, f64),
    /// [kaynak · n + hedef]: yüzeyler arası etkide girdap çekirdeği kullanılsın mı
    cored: Vec<bool>,
}

#[derive(Debug, Clone)]
pub struct PlaneResult {
    pub alpha_deg: f64,
    pub beta_deg: f64,
    pub cl: f64,
    pub cdi: f64,
    pub cm: f64,
    pub cy: f64,
    pub c_roll: f64,
    pub cn: f64,
    pub e: f64,
    /// Yüzey başına kaldırma katsayısı katkısı (ana kanat alanına göre)
    pub surface_cl: Vec<f64>,
    /// Yüzey başına yunuslama momenti katkısı
    pub surface_cm: Vec<f64>,
    /// Panel başına ΔCp (3B görünüm)
    pub dcp: Vec<f64>,
    pub strips: Vec<Strip>,
    /// Halka şiddetleri / V∞
    pub gamma: Vec<f64>,
}

#[derive(Debug, Clone)]
pub struct Stability {
    /// 1/rad
    pub cl_alpha: f64,
    pub cm_alpha: f64,
    pub x_np: f64,
    /// (x_np − x_cg)/MAC
    pub static_margin: f64,
    pub cy_beta: f64,
    pub cl_beta: f64,
    pub cn_beta: f64,
}

/// Veter panellerinin kumanda ağırlıkları. Menteşenin gerisindeki paneller 1;
/// menteşenin böldüğü panelin ağırlığı, aynı ağın 2B ayrık çözümü ince profil
/// kuramının etkinliğini τ = (θ + sin θ)/π, cos θ = 2·x_h − 1 tam verecek
/// biçimde seçilir (düz veter oranı 10 panelde ~%6 düşük kalıyor).
fn hinge_weights(nc: usize, hinge: f64) -> Vec<f64> {
    let x: Vec<f64> = (0..=nc).map(|k| 0.5 * (1.0 - (PI * k as f64 / nc as f64).cos())).collect();
    let split = (0..nc).find(|&i| x[i + 1] > hinge).unwrap_or(nc - 1);
    let mut w: Vec<f64> = (0..nc).map(|i| if i > split { 1.0 } else { 0.0 }).collect();
    // Eşlenik çözüm: Aᵀ y = 1 → ∂Cl/∂W_i ∝ y_i
    let mut at = vec![0.0; nc * nc];
    for i in 0..nc {
        let xc = x[i] + 0.75 * (x[i + 1] - x[i]);
        for j in 0..nc {
            at[j * nc + i] = 1.0 / (xc - x[j] - 0.25 * (x[j + 1] - x[j]));
        }
    }
    let th = (2.0 * hinge - 1.0).clamp(-1.0, 1.0).acos();
    let tau = (th + th.sin()) / PI;
    w[split] = match Lu::factor(at, nc) {
        Some(lu) => {
            let y = lu.solve(vec![1.0; nc]);
            let (tot, aft): (f64, f64) = (y.iter().sum(), y[split + 1..].iter().sum());
            (tau * tot - aft) / y[split]
        }
        None => (x[split + 1] - hinge) / (x[split + 1] - x[split]),
    };
    w
}

fn rot_y(p: V3, a: f64) -> V3 {
    // Burun yukarı pozitif (hücum kenarı etrafında), burulma ile aynı işaret
    [p[0] * a.cos() + p[2] * a.sin(), p[1], -p[0] * a.sin() + p[2] * a.cos()]
}

impl Plane {
    pub fn new(surfaces: Vec<Surface>, nc: usize, n_half: usize) -> Option<Plane> {
        if surfaces.is_empty() {
            return None;
        }
        let reference = surfaces[0].wing.reference();
        // 1) Her yüzeyin dönüştürülmüş düğüm ızgarası
        struct Grid {
            nc: usize,
            ns: usize,
            pts: Vec<V3>,
            s_local: Vec<f64>,
            semi: f64,
            symmetric: bool,
        }
        let mut grids: Vec<Grid> = surfaces
            .iter()
            .map(|s| {
                let m = mesh(&s.wing, nc, n_half);
                let symmetric = s.kind == Kind::Symmetric;
                let j0 = if symmetric { 0 } else { m.ns / 2 };
                let ns = m.ns - j0;
                let inc = s.incidence_deg.to_radians();
                let tf = |q: V3| -> V3 {
                    let l = match s.kind {
                        Kind::Symmetric => rot_y(q, inc),
                        // x ekseni etrafında +90°: yerel y → +z, yerel z → −y
                        Kind::Fin => [q[0], -q[2], q[1]],
                    };
                    add(l, s.pos)
                };
                let mut pts = Vec::with_capacity((m.nc + 1) * (ns + 1));
                for i in 0..=m.nc {
                    for j in 0..=ns {
                        pts.push(tf(m.p(i, j0 + j)));
                    }
                }
                let s_local = (0..=ns).map(|j| m.p(0, j0 + j)[1]).collect();
                Grid { nc: m.nc, ns, pts, s_local, semi: s.wing.sections.last().unwrap().y, symmetric }
            })
            .collect();
        // 2) Birleşim: dikey kuyruk bir simetrik yüzeyin orta çizgisine
        // değiyor ya da onu kesiyorsa ağ o çizgiye oturtulur (kökte, uçta ya da
        // en yakın ara sırada). Aksi hâlde simetrik yüzeyin orta çizgisindeki
        // veter yönlü girdap, dikey kuyruğun kontrol noktalarının dibinden
        // geçer ve sonuç ağa göre işaret bile değiştirir.
        let centre: Vec<Option<Vec<V3>>> = grids
            .iter()
            .map(|g| g.symmetric.then(|| (0..=g.nc).map(|i| g.pts[i * (g.ns + 1) + g.ns / 2]).collect()))
            .collect();
        // Orta çizginin x'teki yüksekliği; önde hücum kenarı, geride iz (+x) yüksekliği
        let line_z = |l: &[V3], x: f64| -> f64 {
            let n = l.len() - 1;
            if x <= l[0][0] {
                return l[0][2];
            }
            for w in l.windows(2) {
                if x <= w[1][0] && w[1][0] > w[0][0] {
                    return w[0][2] + (x - w[0][0]) / (w[1][0] - w[0][0]) * (w[1][2] - w[0][2]);
                }
            }
            l[n][2]
        };
        // Birleşik (ağları oturan) yüzey çiftleri: aralarında çekirdek kullanılmaz
        let mut joined: Vec<(usize, usize)> = vec![];
        for gi in 0..grids.len() {
            if grids[gi].symmetric {
                continue;
            }
            let g = &mut grids[gi];
            let (w, nc, ns) = (g.ns + 1, g.nc, g.ns);
            let height = g.pts[ns][2] - g.pts[0][2];
            // Kenar sırası `j`yi (kök ya da uç) çizgiye taşır; kayma öbür kenara doğrusal azalır
            let mut used = [false; 2];
            let mut interior = false;
            for (hi, line) in centre.iter().enumerate() {
                let Some(line) = line else { continue };
                let (x0, x1) = (line[0][0], line[line.len() - 1][0]);
                let row = |g: &Grid, j: usize| -> Vec<V3> { (0..=nc).map(|i| g.pts[i * w + j]).collect() };
                let mut snapped = false;
                for (e, j) in [(0, 0), (1, ns)] {
                    let r = row(g, j);
                    let c = (r[nc][0] - r[0][0]).abs().max(1e-9);
                    let d: Vec<f64> = r.iter().map(|q| line_z(line, q[0]) - q[2]).collect();
                    let over: Vec<f64> = r.iter().zip(&d).filter(|(q, _)| q[0] >= x0 - 1e-9 && q[0] <= x1 + 1e-9).map(|(_, d)| *d).collect();
                    // Çizgi kuyruğun içinden geçiyorsa bir yerde yaklaşması yeter; dışındaysa
                    // ortalama uzaklığa bakılır (yalnız ucu yaklaşan eğik yüzey birleşmez)
                    let inside = |v: f64| if e == 0 { v >= 0.0 } else { v <= 0.0 };
                    let mean = over.iter().map(|v| v.abs()).sum::<f64>() / over.len().max(1) as f64;
                    let touch = !over.is_empty() && (mean < 0.1 * c || over.iter().any(|&v| inside(v) && v.abs() < 0.1 * c));
                    if used[e] || !touch || r.iter().any(|q| q[1].abs() > 1e-9) || d.iter().any(|v| v.abs() > 0.4 * height) {
                        continue;
                    }
                    // Orta çizgi düğümüne çok yakın düğüm doğrudan o düğüme taşınır
                    // (girdap uç noktaları çakışsın), değilse yalnız z
                    let dr: Vec<[f64; 2]> = r
                        .iter()
                        .zip(&d)
                        .map(|(q, &dz)| {
                            let near = line.iter().filter(|h| (h[0] - q[0]).abs() < 0.02 * c).min_by(|a, b| (a[0] - q[0]).abs().total_cmp(&(b[0] - q[0]).abs()));
                            near.map_or([0.0, dz], |h| [h[0] - q[0], h[2] - q[2]])
                        })
                        .collect();
                    for k in 0..=ns {
                        let t = (g.s_local[k] / g.semi).clamp(0.0, 1.0);
                        let f = if e == 0 { 1.0 - t } else { t };
                        for i in 0..=nc {
                            g.pts[i * w + k][0] += f * dr[i][0];
                            g.pts[i * w + k][2] += f * dr[i][1];
                        }
                    }
                    used[e] = true;
                    snapped = true;
                }
                if !snapped && !interior && ns >= 2 && height > 0.0 {
                    // Çizgi dikey kuyruğu içeriden kesiyor mu (her veter hattında)
                    let col = |g: &Grid, i: usize| -> Vec<V3> { (0..=ns).map(|j| g.pts[i * w + j]).collect() };
                    // Hattın z yüksekliğindeki noktası
                    let at_z = |c: &[V3], z: f64| -> V3 {
                        let k = (0..ns - 1).find(|&k| z <= c[k + 1][2]).unwrap_or(ns - 1);
                        add(c[k], scale(sub(c[k + 1], c[k]), (z - c[k][2]) / (c[k + 1][2] - c[k][2])))
                    };
                    let cols: Vec<Vec<V3>> = (0..=nc).map(|i| col(g, i)).collect();
                    let flat = cols.iter().flatten().all(|q| q[1].abs() < 1e-9) && cols.iter().all(|c| c.windows(2).all(|v| v[1][2] > v[0][2]));
                    let cut: Option<Vec<f64>> = if !flat { None } else {
                        cols.iter()
                            .map(|c| {
                                let mut z = line_z(line, c[0][0]);
                                for _ in 0..3 {
                                    if !(z > c[0][2] && z < c[ns][2]) {
                                        return None;
                                    }
                                    z = line_z(line, at_z(c, z)[0]);
                                }
                                (z > c[0][2] + 0.02 * height && z < c[ns][2] - 0.02 * height).then_some(z)
                            })
                            .collect()
                    };
                    let Some(cut) = cut else { continue };
                    if !(at_z(&cols[nc], cut[nc])[0] > x0 && at_z(&cols[0], cut[0])[0] < x1) {
                        continue; // yalnız iz kesiyor: çekirdek yeter
                    }
                    let miss = |j: usize| (0..=nc).map(|i| (cols[i][j][2] - cut[i]).abs()).sum::<f64>();
                    let m = (1..ns).min_by(|&a, &b| miss(a).total_cmp(&miss(b))).unwrap_or(1);
                    let mut s_new = vec![0.0; ns + 1];
                    for (i, c) in cols.iter().enumerate() {
                        let (zr, zm, zt) = (c[0][2], c[m][2], c[ns][2]);
                        for j in 0..=ns {
                            let z = if j <= m { zr + (c[j][2] - zr) / (zm - zr) * (cut[i] - zr) } else { zt - (zt - c[j][2]) / (zt - zm) * (zt - cut[i]) };
                            let k = (0..ns - 1).find(|&k| z <= c[k + 1][2]).unwrap_or(ns - 1);
                            let f = (z - c[k][2]) / (c[k + 1][2] - c[k][2]);
                            s_new[j] += (g.s_local[k] + f * (g.s_local[k + 1] - g.s_local[k])) / (nc + 1) as f64;
                            g.pts[i * w + j] = at_z(c, z);
                        }
                    }
                    g.s_local = s_new;
                    interior = true;
                    snapped = true;
                }
                if snapped {
                    joined.push((gi, hi));
                }
            }
        }
        // 3) Halkalar, kontrol noktaları
        let (mut ring, mut ctrl, mut normal, mut area, mut te_flag, mut owner) = (vec![], vec![], vec![], vec![], vec![], vec![]);
        let mut patches = vec![];
        for (si, gr) in grids.iter().enumerate() {
            let (nc, ns) = (gr.nc, gr.ns);
            let p = |i: usize, j: usize| gr.pts[i * (ns + 1) + j];
            let rp = |i: usize, j: usize| -> V3 {
                if i < nc {
                    add(p(i, j), scale(sub(p(i + 1, j), p(i, j)), 0.25))
                } else {
                    add(p(nc, j), scale(sub(p(nc, j), p(nc - 1, j)), 0.25))
                }
            };
            let start = ring.len();
            for i in 0..nc {
                for j in 0..ns {
                    ring.push([rp(i, j), rp(i, j + 1), rp(i + 1, j + 1), rp(i + 1, j)]);
                    let q = |jj: usize| add(p(i, jj), scale(sub(p(i + 1, jj), p(i, jj)), 0.75));
                    ctrl.push(scale(add(q(j), q(j + 1)), 0.5));
                    let n = cross(sub(p(i + 1, j + 1), p(i, j)), sub(p(i, j + 1), p(i + 1, j)));
                    let l = norm(n);
                    area.push(0.5 * l);
                    normal.push(scale(n, 1.0 / l.max(1e-300)));
                    te_flag.push(i == nc - 1);
                    owner.push(si);
                }
            }
            let te: Vec<V3> = (0..=ns).map(|j| rp(nc, j)).collect();
            patches.push(Patch { nc, ns, start, te, s_local: gr.s_local.clone(), semi: gr.semi, symmetric: gr.symmetric });
        }
        let np = ring.len();
        let mut a = vec![0.0; np * np];
        let ns_all = surfaces.len();
        let mut cored = vec![true; ns_all * ns_all];
        for i in 0..ns_all {
            cored[i * ns_all + i] = false;
        }
        for &(i, j) in &joined {
            cored[i * ns_all + j] = false;
            cored[j * ns_all + i] = false;
        }
        for k in 0..np {
            for p in 0..np {
                let v = if cored[owner[k] * ns_all + owner[p]] { ring_velocity_core(&ring[k], te_flag[k], ctrl[p]) } else { ring_velocity(&ring[k], te_flag[k], ctrl[p]) };
                a[p * np + k] = dot(v, normal[p]);
            }
        }
        let lu = Lu::factor(a, np)?;
        let x_ref = reference.mac_x_le + 0.25 * reference.mac;
        let tangent = ring
            .iter()
            .map(|r: &[V3; 4]| {
                let t = sub(add(r[3], r[2]), add(r[0], r[1]));
                scale(t, 1.0 / norm(t).max(1e-300))
            })
            .collect();
        Some(Plane { surfaces, reference, x_ref, ring, ctrl, normal, area, te_flag, owner, patches, lu, tangent, controls: vec![], weights: vec![], body: (0.0, 0.0), cored })
    }

    /// Kumanda yüzeyi ekler. AVL'deki gibi geometri değişmez, menteşenin
    /// gerisindeki panellerin normali döndürülür; menteşenin böldüğü panel
    /// örtme oranıyla ağırlıklanır. Etki matrisi aynı kalır.
    pub fn add_control(&mut self, c: Control) {
        let mut w = vec![0.0; self.ring.len()];
        let pa = &self.patches[c.surface];
        let overlap = |a: f64, b: f64, lo: f64, hi: f64| ((b.min(hi) - a.max(lo)) / (b - a)).clamp(0.0, 1.0);
        let chord_w = hinge_weights(pa.nc, c.hinge);
        for i in 0..pa.nc {
            let wc = chord_w[i];
            for j in 0..pa.ns {
                let (a, b) = (pa.s_local[j] / pa.semi, pa.s_local[j + 1] / pa.semi);
                let (lo, hi) = (a.abs().min(b.abs()), a.abs().max(b.abs()));
                // Kanatçıkta sağ taraf firar kenarı yukarı; dikey kuyrukta yerel
                // "aşağı" +y olduğundan firar kenarı sola için işaret ters
                let sign = if !pa.symmetric || (c.antisymmetric && a + b > 0.0) { -1.0 } else { 1.0 };
                w[pa.start + i * pa.ns + j] = sign * wc * overlap(lo, hi, c.eta0, c.eta1);
            }
        }
        self.controls.push(c);
        self.weights.push(w);
    }

    pub fn panel_count(&self) -> usize {
        self.ring.len()
    }

    /// Panel köşeleri (3B görünüm için): halka değil, geometrik panel
    pub fn panel_quads(&self) -> Vec<[V3; 4]> {
        // Halka köşeleri ¼ panel kaydırılmış; çizim için yeterince yakın
        self.ring.clone()
    }

    pub fn solve(&self, alpha_deg: f64, beta_deg: f64) -> PlaneResult {
        self.solve_state(&State { alpha_deg, beta_deg, ..Default::default() })
    }

    pub fn solve_state(&self, st: &State) -> PlaneResult {
        let (alpha_deg, beta_deg) = (st.alpha_deg, st.beta_deg);
        let a = alpha_deg.to_radians();
        let b = beta_deg.to_radians();
        let vinf = [a.cos() * b.cos(), -b.sin(), a.sin() * b.cos()];
        // Gövde (x ileri, z aşağı) → geometri (x geri, z yukarı): (−p, q, −r).
        // Noktadaki hava hızı: V∞ − ω × (r − r_cg)
        let om = [-2.0 * st.p / self.reference.span, 2.0 * st.q / self.reference.mac, -2.0 * st.r / self.reference.span];
        let onset = |p: V3| sub(vinf, cross(om, [p[0] - self.x_ref, p[1], p[2]]));
        let lateral = beta_deg != 0.0
            || st.p != 0.0
            || st.r != 0.0
            || self.controls.iter().zip(&st.deflections).any(|(c, d)| *d != 0.0 && (c.antisymmetric || !self.patches[c.surface].symmetric));
        let rhs: Vec<f64> = (0..self.normal.len())
            .map(|k| {
                let mut n = self.normal[k];
                for (w, d) in self.weights.iter().zip(&st.deflections) {
                    if w[k] != 0.0 && *d != 0.0 {
                        let (sd, cd) = (d.to_radians() * w[k].signum()).sin_cos();
                        let t = add(scale(self.normal[k], cd - 1.0), scale(self.tangent[k], sd));
                        n = add(n, scale(t, w[k].abs()));
                    }
                }
                -dot(onset(self.ctrl[k]), n)
            })
            .collect();
        let g = self.lu.solve(rhs);
        let np = g.len();
        let lift_dir = [-a.sin(), 0.0, a.cos()];
        let r = &self.reference;
        let q_s = 0.5 * r.area;
        let ns_s = self.surfaces.len();
        let (mut surf_l, mut surf_m) = (vec![0.0; ns_s], vec![0.0; ns_s]);
        let mut mom = [0.0; 3];
        let mut fside = 0.0;
        let mut dcp = vec![0.0; np];
        let induced = |p: V3, on: usize| -> V3 {
            let mut v = [0.0; 3];
            for k in 0..np {
                let u = if self.cored[self.owner[k] * ns_s + on] { ring_velocity_core(&self.ring[k], self.te_flag[k], p) } else { ring_velocity(&self.ring[k], self.te_flag[k], p) };
                v = add(v, scale(u, g[k]));
            }
            v
        };
        let mut strips = vec![];
        for pa in &self.patches {
            let mut sf = vec![[0.0; 3]; pa.ns];
            for i in 0..pa.nc {
                for j in 0..pa.ns {
                    let k = pa.start + i * pa.ns + j;
                    let gnet = g[k] - if i > 0 { g[k - pa.ns] } else { 0.0 };
                    let [a0, a1, _, _] = self.ring[k];
                    let l = sub(a1, a0);
                    let mid = scale(add(a0, a1), 0.5);
                    let v0 = onset(mid);
                    let f = scale(cross(v0, l), gnet);
                    sf[j] = add(sf[j], f);
                    let rr = [mid[0] - self.x_ref, mid[1], mid[2]];
                    surf_l[self.owner[k]] += dot(f, lift_dir);
                    surf_m[self.owner[k]] += cross(rr, f)[1];
                    // Yan-yön: simetri bozulmuşsa yakın alan (yerel toplam hız) kuvveti
                    let fl = if lateral { scale(cross(add(v0, induced(mid, self.owner[k])), l), gnet) } else { f };
                    let mm = cross(rr, fl);
                    mom[0] += mm[0];
                    mom[2] += mm[2];
                    fside += fl[1];
                    dcp[k] = dot(f, self.normal[k]) / (0.5 * self.area[k]);
                }
            }
            // Şerit cl'si: çeyrek veter yöresindeki normal doğrultusunda
            for j in 0..pa.ns {
                let area: f64 = (0..pa.nc).map(|i| self.area[pa.start + i * pa.ns + j]).sum();
                let (c0, c1) = (pa.te[j], pa.te[j + 1]);
                let width = (c1[1] - c0[1]).hypot(c1[2] - c0[2]).max(1e-12);
                let n = scale(cross(vinf, sub(c1, c0)), 1.0 / norm(cross(vinf, sub(c1, c0))).max(1e-300));
                strips.push(Strip { surface: self.owner[pa.start], s: 0.5 * (pa.s_local[j] + pa.s_local[j + 1]), chord: area / width, width, cl: dot(sf[j], n) / (0.5 * area) });
            }
        }
        // Trefftz düzlemi: tüm yüzeylerin iz bacakları birlikte
        struct Leg {
            y: f64,
            z: f64,
            g: f64,
            on: usize,
            rc4: f64,
        }
        let mut legs = vec![];
        for pa in &self.patches {
            let gte = |j: isize| if j < 0 || j >= pa.ns as isize { 0.0 } else { g[pa.start + (pa.nc - 1) * pa.ns + j as usize] };
            for j in 0..=pa.ns {
                let gap = |a: V3, b: V3| (a[1] - b[1]).hypot(a[2] - b[2]);
                let w = if j > 0 { gap(pa.te[j], pa.te[j - 1]) } else { 0.0 }.max(if j < pa.ns { gap(pa.te[j], pa.te[j + 1]) } else { 0.0 });
                legs.push(Leg { y: pa.te[j][1], z: pa.te[j][2], g: gte(j as isize - 1) - gte(j as isize), on: self.owner[pa.start], rc4: (CORE * w).powi(4) });
            }
        }
        let mut cdi_num = 0.0;
        for pa in &self.patches {
            for j in 0..pa.ns {
                let (c0, c1) = (pa.te[j], pa.te[j + 1]);
                let (dy, dz) = (c1[1] - c0[1], c1[2] - c0[2]);
                let len = dy.hypot(dz);
                if len < 1e-14 {
                    continue;
                }
                let (ny, nz) = (-dz / len, dy / len);
                // θ-ortası (istasyonlar y = semi·sin θ): Multhopp karelemesi
                let (s0, s1) = (pa.s_local[j], pa.s_local[j + 1]);
                let th = |s: f64| (s / pa.semi).clamp(-1.0, 1.0).asin();
                let sm = pa.semi * (0.5 * (th(s0) + th(s1))).sin();
                let f = if (s1 - s0).abs() > 1e-15 { (sm - s0) / (s1 - s0) } else { 0.5 };
                let (py, pz) = (c0[1] + f * dy, c0[2] + f * dz);
                let (mut vy, mut vz) = (0.0, 0.0);
                let mut cross_w = 0.0;
                for lg in &legs {
                    // Başka yüzeyin izi: şerit boyunca ortalama (çekirdekli girdapta
                    // tam integral). Aynı düzlemde farklı aralıklı izlerde tek
                    // noktadaki değer CDi'yi ağa göre ±%20 oynatıyordu.
                    if self.cored[lg.on * ns_s + self.owner[pa.start]] {
                        let r4 = |c: V3| ((c[1] - lg.y).powi(2) + (c[2] - lg.z).powi(2)).powi(2) + lg.rc4;
                        cross_w += lg.g / (8.0 * PI * len) * (r4(c1) / r4(c0)).ln();
                        continue;
                    }
                    let (ry, rz) = (py - lg.y, pz - lg.z);
                    let r2 = ry * ry + rz * rz;
                    if r2 < 1e-20 {
                        continue;
                    }
                    vy += -lg.g * rz / (2.0 * PI * r2);
                    vz += lg.g * ry / (2.0 * PI * r2);
                }
                let w = -(vy * ny + vz * nz + cross_w);
                let gj = g[pa.start + (pa.nc - 1) * pa.ns + j];
                cdi_num += 0.5 * gj * w * len;
            }
            let _ = pa.symmetric;
        }
        let cl: f64 = surf_l.iter().sum::<f64>() / q_s;
        let cdi = cdi_num / q_s;
        PlaneResult {
            alpha_deg,
            beta_deg,
            cl,
            cdi,
            cm: surf_m.iter().sum::<f64>() / (q_s * r.mac) + self.body.0 * a,
            cy: fside / q_s,
            c_roll: -mom[0] / (q_s * r.span),
            cn: -mom[2] / (q_s * r.span) + self.body.1 * b,
            e: if cdi > 1e-12 { cl * cl / (PI * r.aspect_ratio * cdi) } else { f64::NAN },
            surface_cl: surf_l.iter().map(|v| v / q_s).collect(),
            surface_cm: surf_m.iter().map(|v| v / (q_s * r.mac)).collect(),
            dcp,
            strips,
            gamma: g,
        }
    }

    /// Panel merkezinin kendi hücum kenarına uzaklığı [m]: levha
    /// bağıntılarıyla yerel ısı taşınımı kestirimi için.
    pub fn panel_run(&self) -> Vec<f64> {
        let mut out = vec![0.0; self.ring.len()];
        for pa in &self.patches {
            for j in 0..pa.ns {
                let mut run = 0.0;
                for i in 0..pa.nc {
                    let r = &self.ring[pa.start + i * pa.ns + j];
                    let l = 0.5 * (norm(sub(r[3], r[0])) + norm(sub(r[2], r[1])));
                    out[pa.start + i * pa.ns + j] = run + 0.5 * l;
                    run += l;
                }
            }
        }
        out
    }

    /// Uçağın çevresinde akış çizgileri. Tohumlar ana kanadın hücum kenarının
    /// önünde, açıklık boyunca, kanadın biraz üstünde ve altında. Girdap
    /// çekirdeği: ana kanat veterinin %2'si (halkalara çok yaklaşan nokta için).
    pub fn streamlines(&self, r: &PlaneResult, n: usize, beta_deg: f64) -> Vec<Vec<V3>> {
        let (a, b) = (r.alpha_deg.to_radians(), beta_deg.to_radians());
        let vinf = [a.cos() * b.cos(), -b.sin(), a.sin() * b.cos()];
        let mac = self.reference.mac;
        let core = 0.02 * mac;
        let vel = |p: V3| -> V3 {
            let mut v = vinf;
            for (k, ring) in self.ring.iter().enumerate() {
                v = add(v, scale(ring_velocity(ring, self.te_flag[k], p), r.gamma[k]));
            }
            // Çekirdek içindeki tekil değerleri sınırla
            let d = sub(v, vinf);
            let m = norm(d);
            if m > 1.0 { add(vinf, scale(d, 1.0 / m)) } else { v }
        };
        let x_max = self.ring.iter().flatten().map(|q| q[0]).fold(f64::NEG_INFINITY, f64::max) + 1.5 * mac;
        let wing = &self.patches[0];
        let lead = |s: f64| -> V3 {
            // Hücum kenarı noktası (açıklık kesri s ∈ [−1, 1])
            let y = s * wing.semi;
            let j = (0..wing.ns).min_by(|&p, &q| (0.5 * (wing.s_local[p] + wing.s_local[p + 1]) - y).abs().total_cmp(&(0.5 * (wing.s_local[q] + wing.s_local[q + 1]) - y).abs())).unwrap_or(0);
            let c = &self.ring[wing.start + j];
            let (y0, y1) = (wing.s_local[j], wing.s_local[j + 1]);
            let t = ((y - y0) / (y1 - y0)).clamp(-2.0, 3.0);
            add(c[0], scale(sub(c[1], c[0]), t))
        };
        let h = 0.12 * mac;
        let half = n.clamp(2, 60);
        let mut out = vec![];
        for side in [1.0, -1.0] {
            for k in 0..half {
                let s = 1.03 * (2.0 * (k as f64 + 0.5) / half as f64 - 1.0);
                let l = lead(s);
                let mut p = [l[0] - 0.6 * mac, l[1], l[2] - 0.6 * mac * a.tan() + side * (0.05 * mac + core)];
                let mut line = vec![p];
                for _ in 0..400 {
                    let v1 = vel(p);
                    let m = add(p, scale(v1, 0.5 * h / norm(v1).max(1e-6)));
                    let v2 = vel(m);
                    p = add(p, scale(v2, h / norm(v2).max(1e-6)));
                    if !p.iter().all(|c| c.is_finite()) {
                        break;
                    }
                    line.push(p);
                    if p[0] > x_max {
                        break;
                    }
                }
                out.push(line);
            }
        }
        out
    }

    /// Profil sürüklemesi (ana kanat alanına göre) ve yerel Cl max'ı aşan
    /// şerit sayısı. `sets[yüzey][bölüm]`: profil polarları.
    pub fn profile_drag(&self, r: &PlaneResult, sets: &[Vec<super::polars::PolarSet>], speed: f64, nu: f64) -> (f64, usize) {
        let (mut d, mut stalled) = (0.0, 0);
        for q in &r.strips {
            let st = self.surfaces[q.surface].wing.station(q.s);
            let re = (speed * q.chord / nu).max(1.0);
            let t = &sets[q.surface];
            let c = super::polars::mix(t[st.seg].at_cl(re, q.cl), t[st.seg + 1].at_cl(re, q.cl), st.f);
            d += c.cd * q.chord * q.width;
            stalled += (q.cl > c.cl_max || q.cl < c.cl_min) as usize;
        }
        (d / self.reference.area, stalled)
    }

    /// Kritik kesit yöntemiyle kanat CL_max: ana kanatta ilk şeridin yerel
    /// Cl_max'a ulaştığı uçak CL'si (α −10…25° arasında ikiye bölme).
    /// `elevator` verilirse her α'da Cm = 0 yapan sapmayla (en çok ±35°):
    /// kuyruğun denge yükü CL_max'ı değiştirir.
    pub fn cl_max_critical(&self, sets: &[super::polars::PolarSet], speed: f64, nu: f64, elevator: Option<usize>) -> Option<(f64, f64)> {
        let stalled = |al: f64| {
            let mut r = self.solve(al, 0.0);
            if let Some(k) = elevator {
                let at = |d: f64| {
                    let mut v = vec![0.0; self.controls.len()];
                    v[k] = d;
                    self.solve_state(&State { alpha_deg: al, deflections: v, ..Default::default() })
                };
                // Cm sapmayla neredeyse doğrusal: iki kiriş adımı yeter
                let (mut d0, mut c0, mut d1) = (0.0, r.cm, 5.0);
                for _ in 0..2 {
                    let c1 = at(d1).cm;
                    if (c1 - c0).abs() < 1e-12 {
                        break;
                    }
                    let d2 = (d1 - c1 * (d1 - d0) / (c1 - c0)).clamp(-35.0, 35.0);
                    (d0, c0, d1) = (d1, c1, d2);
                }
                r = at(d1);
            }
            let over = r.strips.iter().filter(|q| q.surface == 0).any(|q| {
                let st = self.surfaces[0].wing.station(q.s);
                let re = (speed * q.chord / nu).max(1.0);
                let c = super::polars::mix(sets[st.seg].at_cl(re, q.cl), sets[st.seg + 1].at_cl(re, q.cl), st.f);
                q.cl > c.cl_max
            });
            (over, r.cl)
        };
        let (mut a, mut b) = (-10.0, 25.0);
        if stalled(a).0 || !stalled(b).0 {
            return None;
        }
        for _ in 0..14 {
            let c = 0.5 * (a + b);
            if stalled(c).0 { b = c } else { a = c }
        }
        Some((a, stalled(a).1))
    }

    /// Verilen CL'de Cm = 0: (α, sapma) [°]. Newton; `ctl`: denge kumandası.
    pub fn trim(&self, cl: f64, ctl: usize) -> Option<(f64, f64)> {
        let mut defl = vec![0.0; self.controls.len()];
        let mut al = 0.0;
        for _ in 0..12 {
            let f = |al: f64, d: f64| {
                let mut v = defl.clone();
                v[ctl] = d;
                let r = self.solve_state(&State { alpha_deg: al, deflections: v, ..Default::default() });
                (r.cl - cl, r.cm)
            };
            let d = defl[ctl];
            let (r0, ra, rd) = (f(al, d), f(al + 0.1, d), f(al, d + 0.1));
            let (a11, a21) = ((ra.0 - r0.0) / 0.1, (ra.1 - r0.1) / 0.1);
            let (a12, a22) = ((rd.0 - r0.0) / 0.1, (rd.1 - r0.1) / 0.1);
            let det = a11 * a22 - a12 * a21;
            if det.abs() < 1e-14 {
                return None;
            }
            let (da, dd) = (-(a22 * r0.0 - a12 * r0.1) / det, -(a11 * r0.1 - a21 * r0.0) / det);
            al += da;
            defl[ctl] += dd;
            if !(al.abs() < 60.0 && defl[ctl].abs() < 90.0) {
                return None;
            }
            if da.abs() + dd.abs() < 1e-9 {
                return Some((al, defl[ctl]));
            }
        }
        None
    }

    /// Statik kararlılık türevleri, α noktasında merkezi farklarla
    /// (VLM doğrusal olduğundan adım boyu sonucu değiştirmez).
    pub fn stability(&self, alpha_deg: f64) -> Stability {
        let (da, db) = (0.5, 1.0);
        let (p, m) = (self.solve(alpha_deg + da, 0.0), self.solve(alpha_deg - da, 0.0));
        let k = 180.0 / PI / (2.0 * da);
        let cl_alpha = (p.cl - m.cl) * k;
        let cm_alpha = (p.cm - m.cm) * k;
        let x_np = self.x_ref - cm_alpha / cl_alpha * self.reference.mac;
        let (bp, bm) = (self.solve(alpha_deg, db), self.solve(alpha_deg, -db));
        let kb = 180.0 / PI / (2.0 * db);
        Stability {
            cl_alpha,
            cm_alpha,
            x_np,
            static_margin: (x_np - self.x_ref) / self.reference.mac,
            cy_beta: (bp.cy - bm.cy) * kb,
            cl_beta: (bp.c_roll - bm.c_roll) * kb,
            cn_beta: (bp.cn - bm.cn) * kb,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::vlm::Vlm;
    use super::super::Section;
    use super::*;

    fn rect(semi: f64, c: f64) -> Wing {
        let s = |y| Section { y, chord: c, offset: 0.0, dihedral_deg: 0.0, twist_deg: 0.0, airfoil: None };
        Wing::new("r", vec![s(0.0), s(semi)]).unwrap()
    }

    #[test]
    fn single_surface_matches_wing_vlm() {
        let w = rect(3.0, 1.0);
        let pl = Plane::new(vec![Surface { name: "w".into(), kind: Kind::Symmetric, wing: w.clone(), pos: [0.0; 3], incidence_deg: 0.0 }], 6, 16).unwrap();
        let v = Vlm::new(&w, 6, 16).unwrap();
        let (a, b) = (pl.solve(5.0, 0.0), v.solve(5.0));
        assert!((a.cl - b.cl).abs() < 1e-10 && (a.cdi - b.cdi).abs() < 1e-10 && (a.cm - b.cm).abs() < 1e-10, "{} {} / {} {}", a.cl, b.cl, a.cdi, b.cdi);
    }

    #[test]
    fn incidence_equals_alpha_shift() {
        let w = rect(3.0, 1.0);
        let mk = |inc| Plane::new(vec![Surface { name: "w".into(), kind: Kind::Symmetric, wing: w.clone(), pos: [0.0; 3], incidence_deg: inc }], 6, 12).unwrap();
        let (a, b) = (mk(2.0).solve(3.0, 0.0), mk(0.0).solve(5.0, 0.0));
        // Gövde eksenleri farklı (kuvvet yönü α'ya göre) ama CL aynı olmalı
        assert!((a.cl - b.cl).abs() < 2e-3 * b.cl, "{} {}", a.cl, b.cl);
    }

    #[test]
    fn tail_is_stabilizing_and_fin_gives_weathercock() {
        let wing = Surface { name: "w".into(), kind: Kind::Symmetric, wing: rect(1.0, 0.25), pos: [0.0; 3], incidence_deg: 0.0 };
        let ht = Surface { name: "h".into(), kind: Kind::Symmetric, wing: rect(0.3, 0.15), pos: [0.9, 0.0, 0.05], incidence_deg: -2.0 };
        let vt = Surface { name: "v".into(), kind: Kind::Fin, wing: rect(0.18, 0.15), pos: [0.9, 0.0, 0.05], incidence_deg: 0.0 };
        let wing_only = Plane::new(vec![wing.clone()], 8, 16).unwrap();
        let full = Plane::new(vec![wing, ht, vt], 8, 16).unwrap();
        let (s0, s1) = (wing_only.stability(2.0), full.stability(2.0));
        assert!(s1.x_np > s0.x_np + 0.1 * full.reference.mac, "{} {}", s0.x_np, s1.x_np);
        assert!(s1.cm_alpha < 0.0 && s1.cn_beta > 0.0 && s1.cy_beta < 0.0, "{s1:?}");
    }

    /// Kaldıran kanadın ardında: uçlarda girdap sarımı (sağ uçta dıştan yukarı,
    /// içte aşağı), ortada aşağı yıkama.
    #[test]
    fn streamlines_show_downwash_and_tip_vortex() {
        let pl = Plane::new(vec![Surface { name: "w".into(), kind: Kind::Symmetric, wing: rect(1.0, 0.25), pos: [0.0; 3], incidence_deg: 0.0 }], 6, 12).unwrap();
        let r = pl.solve(6.0, 0.0);
        let l = pl.streamlines(&r, 8, 0.0);
        assert_eq!(l.len(), 16);
        let slope = |q: &Vec<V3>| {
            let n = q.len();
            (q[n - 1][2] - q[n - 6][2]) / (q[n - 1][0] - q[n - 6][0])
        };
        // Orta çizgiler serbest akıma göre aşağı sapar
        assert!(slope(&l[3]) < 6f64.to_radians().tan() - 0.01, "{}", slope(&l[3]));
        // Uçta: üstteki çizgi içeri, alttaki dışarı kayar
        let (up, lo) = (&l[7], &l[15]);
        // Firar kenarı hizasında (x = c) açıklık yönü kayma
        let at = |q: &Vec<V3>| q.iter().find(|p| p[0] > 0.25).unwrap()[1] - q[0][1];
        assert!(at(up) < 0.0 && at(lo) > 0.0, "{} {}", at(up), at(lo));
        let run = pl.panel_run();
        assert!(run[0] < run[pl.patches[0].ns] && run.iter().all(|v| *v > 0.0 && *v < 0.3));
    }
}
