//! Pala kesiti sabitlerinin UIUC Propeller Database ölçümlerine uydurulması.
//! Girdi: /tmp/uiuc/all.txt (P ad marka çap hatve / G r c β / S devir CT CP / J devir J CT CP)
//! Kullanım: prop_fit survey | fit
use gr_core::propulsion::prop::*;
use std::collections::BTreeMap;

#[derive(Clone)]
struct Item {
    name: String,
    brand: String,
    d: f64,
    p: f64,
    geom: Vec<Station>,
    /// (J, devir, CT, CP)
    pts: Vec<(f64, f64, f64, f64)>,
}
fn load() -> Vec<Item> {
    let mut v: Vec<Item> = vec![];
    for l in std::fs::read_to_string(std::env::var("PROPS").unwrap_or("/tmp/uiuc/all.txt".into())).unwrap().lines() {
        let f: Vec<&str> = l.split(' ').collect();
        let x = |i: usize| f[i].parse::<f64>().unwrap();
        match f[0] {
            "P" => v.push(Item { name: f[1].into(), brand: f[2].into(), d: x(3) * 0.0254, p: x(4) * 0.0254, geom: vec![], pts: vec![] }),
            "G" => v.last_mut().unwrap().geom.push(Station { r: x(1), c: x(2), beta: x(3) }),
            "S" => v.last_mut().unwrap().pts.push((0.0, x(1), x(2), x(3))),
            _ => v.last_mut().unwrap().pts.push((x(2), x(1), x(3), x(4))),
        }
    }
    v
}
const AIR: Air = Air { rho: 1.18, mu: 1.83e-5, a: 345.0 };
/// (durağan CT, CP; uçuş CT, CP) ortalama |göreli hata| ve işaretli ortalama; uçuş hataları durağan değere göre
fn err(q: &Propeller, it: &Item) -> ([f64; 4], [f64; 4]) {
    let (mut e, mut s, mut n) = ([0.0; 4], [0.0; 4], [0.0f64; 4]);
    let ct0 = it.pts.iter().map(|p| p.2).fold(0.0, f64::max);
    let cp0 = it.pts.iter().map(|p| p.3).fold(0.0, f64::max);
    for &(j, rpm, ct, cp) in &it.pts {
        let r = q.solve(j * rpm / 60.0 * q.diameter, rpm, &AIR);
        let k = if j == 0.0 { 0 } else { 2 };
        let (a, b) = if k == 0 { ((r.ct - ct) / ct, (r.cp - cp) / cp) } else { ((r.ct - ct) / ct0, (r.cp - cp) / cp0) };
        for (i, v) in [(k, a), (k + 1, b)] {
            e[i] += v.abs();
            s[i] += v;
            n[i] += 1.0;
        }
    }
    (std::array::from_fn(|i| e[i] / n[i].max(1.0)), std::array::from_fn(|i| s[i] / n[i].max(1.0)))
}
const R: [f64; 18] = [0.15, 0.2, 0.25, 0.3, 0.35, 0.4, 0.45, 0.5, 0.55, 0.6, 0.65, 0.7, 0.75, 0.8, 0.85, 0.9, 0.95, 1.0];
/// Her yarıçapta c/R ve Δβ: (ortalama, P/D eğimi), P/D₀ çevresinde
#[derive(Clone)]
struct Shape {
    pd0: f64,
    c: [(f64, f64); 18],
    b: [(f64, f64); 18],
}
fn interp(g: &[Station], r: f64) -> (f64, f64) {
    let i = g.partition_point(|q| q.r <= r).clamp(1, g.len() - 1);
    let t = ((r - g[i - 1].r) / (g[i].r - g[i - 1].r)).clamp(0.0, 1.0);
    (g[i - 1].c + t * (g[i].c - g[i - 1].c), g[i - 1].beta + t * (g[i].beta - g[i - 1].beta))
}
fn shape(items: &[&Item]) -> Shape {
    let pd: Vec<f64> = items.iter().map(|i| i.p / i.d).collect();
    let n = pd.len() as f64;
    let m = pd.iter().sum::<f64>() / n;
    // Az örnekte eğimi sıfıra çek (sırt düzenlileştirme)
    let var = pd.iter().map(|p| (p - m).powi(2)).sum::<f64>() + 0.02;
    let reg = |v: Vec<f64>| {
        let a = v.iter().sum::<f64>() / n;
        (a, pd.iter().zip(&v).map(|(p, v)| (p - m) * (v - a)).sum::<f64>() / var)
    };
    let nominal = |i: &Item, r: f64| (i.p / (std::f64::consts::PI * r * i.d)).atan().to_degrees();
    Shape { pd0: m, c: R.map(|r| reg(items.iter().map(|i| interp(&i.geom, r).0).collect())), b: R.map(|r| reg(items.iter().map(|i| interp(&i.geom, r).1 - nominal(i, r)).collect())) }
}
fn build(s: &Shape, d: f64, p: f64) -> Vec<Station> {
    let x = p / d - s.pd0;
    (0..18).map(|k| Station { r: R[k], c: (s.c[k].0 + x * s.c[k].1).max(0.01), beta: (p / (std::f64::consts::PI * R[k] * d)).atan().to_degrees() + s.b[k].0 + x * s.b[k].1 }).collect()
}
fn nm(f: &dyn Fn(&[f64]) -> f64, x0: &[f64], it: usize) -> (f64, Vec<f64>) {
    let n = x0.len();
    let mut s: Vec<(f64, Vec<f64>)> = (0..=n).map(|i| { let mut x = x0.to_vec(); if i > 0 { x[i - 1] = x[i - 1] * 1.12 + 0.01; } (f(&x), x) }).collect();
    for _ in 0..it {
        s.sort_by(|a, b| a.0.total_cmp(&b.0));
        let c: Vec<f64> = (0..n).map(|k| s[..n].iter().map(|q| q.1[k]).sum::<f64>() / n as f64).collect();
        let w = s[n].1.clone();
        let mv = |t: f64| { let x: Vec<f64> = (0..n).map(|k| c[k] + t * (w[k] - c[k])).collect(); (f(&x), x) };
        let r = mv(-1.0);
        if r.0 < s[0].0 { let e = mv(-2.0); s[n] = if e.0 < r.0 { e } else { r }; }
        else if r.0 < s[n - 1].0 { s[n] = r; }
        else { let k = mv(0.5); if k.0 < s[n].0 { s[n] = k; } else { let b = s[0].1.clone(); for q in s.iter_mut().skip(1) { q.1 = (0..n).map(|k| 0.5 * (q.1[k] + b[k])).collect(); q.0 = f(&q.1); } } }
    }
    s.sort_by(|a, b| a.0.total_cmp(&b.0));
    s[0].clone()
}
const N: usize = 9;
/// cl0, cla, cl_max, cd0, cd2, cl_cd0, re_exp, plate, re_cl
const X0: [f64; N] = [0.38, 6.0, 1.7, 0.023, 0.06, 0.5, 0.25, 3.0, 0.03];
/// Önsel genişlik: pervaneden pervaneye beklenen değişim
const SIG: [f64; N] = [0.12, 0.6, 0.2, 0.007, 0.025, 0.15, 0.12, 0.8, 0.04];
const LO: [f64; N] = [-0.2, 4.0, 0.9, 0.004, 0.0, 0.0, 0.0, 0.8, -0.05];
const HI: [f64; N] = [1.1, 8.0, 2.4, 0.07, 0.2, 1.0, 0.8, 5.0, 0.2];
fn section(x: &[f64]) -> Section {
    let c: [f64; N] = std::array::from_fn(|i| x[i].clamp(LO[i], HI[i]));
    Section { cl0: c[0], cla: c[1], cl_min: -0.7, cl_max: c[2], cd0: c[3], cd2: c[4], cl_cd0: c[5], re_ref: 7e4, re_exp: -c[6], delay: 0.0, plate: c[7], re_cl: c[8] }
}
fn blade(it: &Item, geom: Vec<Station>, x: &[f64]) -> Propeller {
    let mut q = Propeller::generic("", it.d, it.p, 2, Family::Electric, 1.0);
    q.stations = geom;
    q.section = section(x);
    q
}
fn fit_one(it: &Item, geom: &[Station], prior: &[f64], lam: f64) -> Vec<f64> {
    let f = |z: &[f64]| {
        let x: Vec<f64> = (0..N).map(|i| prior[i] + z[i] * SIG[i]).collect();
        let e = err(&blade(it, geom.to_vec(), &x), it).0;
        e.iter().map(|v| v * v + 0.02 * v).sum::<f64>() + lam * z.iter().map(|v| v * v).sum::<f64>()
            + (0..N).map(|i| ((LO[i] - x[i]).max(0.0) + (x[i] - HI[i]).max(0.0)) / SIG[i]).sum::<f64>()
    };
    let mut z = vec![0.0; N];
    for s in [0.5, -0.4] {
        let z0 = z.clone();
        let g = |d: &[f64]| f(&(0..N).map(|i| z0[i] + s * (d[i] - 1.0)).collect::<Vec<_>>());
        let d = nm_step(&g, 250);
        z = (0..N).map(|i| z0[i] + s * (d[i] - 1.0)).collect();
    }
    (0..N).map(|i| (prior[i] + z[i] * SIG[i]).clamp(LO[i], HI[i])).collect()
}
/// Başlangıç 1 vektörü, adım 1
fn nm_step(f: &dyn Fn(&[f64]) -> f64, it: usize) -> Vec<f64> {
    let g = |x: &[f64]| f(&x.iter().map(|v| 1.0 + (v - 1.0) / 0.13).collect::<Vec<_>>());
    nm(&g, &vec![1.0; N], it).1.iter().map(|v| 1.0 + (v - 1.0) / 0.13).collect()
}
fn weight(a: &Item, b: &Item, h: (f64, f64, f64)) -> f64 {
    let q = ((a.d / b.d).ln() / h.0).powi(2) + ((a.p / a.d - b.p / b.d) / h.1).powi(2);
    (-q).exp() / if h.2 > 0.0 { q / h.2 + 1e-4 } else { 1.0 }
}
struct Brand {
    shape: Shape,
    mean: Vec<f64>,
    fits: Vec<(Item, Vec<f64>)>,
}
fn train(items: &[&Item], fallback: &Shape) -> Brand {
    let g: Vec<&Item> = items.iter().copied().filter(|i| i.geom.len() > 5).collect();
    let shape = if g.is_empty() { fallback.clone() } else { shape(&g) };
    let mut mean = X0.to_vec();
    let mut fits = vec![];
    for (k, lam) in [0.0003, 0.0002, 0.0001].into_iter().enumerate() {
        fits = items.iter().map(|i| ((*i).clone(), fit_one(i, &build(&shape, i.d, i.p), &mean, lam))).collect();
        if k < 2 {
            mean = (0..N).map(|c| fits.iter().map(|f: &(Item, Vec<f64>)| f.1[c]).sum::<f64>() / fits.len() as f64).collect();
        }
    }
    Brand { shape, mean, fits }
}
fn predict(b: &Brand, it: &Item, h: (f64, f64, f64), w0: f64) -> Vec<f64> {
    let mut s = w0;
    let mut x: Vec<f64> = b.mean.iter().map(|v| v * w0).collect();
    for (q, f) in &b.fits {
        let w = weight(it, q, h);
        s += w;
        for c in 0..N { x[c] += w * f[c]; }
    }
    x.iter().map(|v| v / s).collect()
}
const KEEP: [&str; 19] = ["ance", "apc29ff", "apccf", "apce", "apcff", "apcsf", "apcsp", "grcp", "grcsp", "grsn", "gwsdd", "gwssf", "kavfk", "kyosho", "ma", "mae", "magf", "mas", "zin"];
fn fit() {
    let cv = std::env::args().nth(2).as_deref() == Some("cv");
    let all = load();
    let apce: Vec<&Item> = all.iter().filter(|i| i.brand == "apce" && i.geom.len() > 5).collect();
    let fb = shape(&apce);
    let mut jobs: Vec<(String, Vec<&Item>, Vec<&Item>)> = vec![];
    let only = std::env::args().nth(3);
    for b in KEEP.into_iter().filter(|b| only.as_deref().is_none_or(|o| o.split(',').any(|k| k == *b))) {
        let v: Vec<&Item> = all.iter().filter(|i| i.brand == b).collect();
        if !cv { jobs.push((b.into(), v.clone(), vec![])); }
        // Beş katlı çapraz doğrulama: biçim, kesit ve ağırlıklar sınanan pervaneyi görmez
        else if v.len() >= 4 {
            for k in 0..5.min(v.len()) {
                let (te, tr): (Vec<_>, Vec<_>) = v.iter().enumerate().partition(|(i, _)| i % 5.min(v.len()) == k);
                jobs.push((b.into(), tr.iter().map(|q| *q.1).collect(), te.iter().map(|q| *q.1).collect()));
            }
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out = std::sync::Mutex::new(vec![]);
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().unwrap().get() { s.spawn(|| loop {
        let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if k >= jobs.len() { break; }
        let b = train(&jobs[k].1, &fb);
        out.lock().unwrap().push((k, b));
    }); });
    let mut out = out.into_inner().unwrap();
    out.sort_by_key(|q| q.0);
    if !cv {
        for (k, b) in &out {
            let r = |v: f64, n: i32| (v * 10f64.powi(n)).round() / 10f64.powi(n);
            println!("B {} {}", jobs[*k].0, r(b.shape.pd0, 4));
            println!("C {}", b.shape.c.iter().map(|q| format!("{} {}", r(q.0, 4), r(q.1, 4))).collect::<Vec<_>>().join(" "));
            println!("T {}", b.shape.b.iter().map(|q| format!("{} {}", r(q.0, 2), r(q.1, 2))).collect::<Vec<_>>().join(" "));
            println!("M {}", b.mean.iter().map(|v| format!("{}", r(*v, 4))).collect::<Vec<_>>().join(" "));
            for (i, x) in &b.fits {
                let e = err(&blade(i, build(&b.shape, i.d, i.p), x), i).0.map(|v| r(v * 100.0, 1));
                println!("F {} {} {} # {} {:?}", r(i.d / 0.0254, 2), r(i.p / 0.0254, 2), x.iter().map(|v| format!("{}", r(*v, 4))).collect::<Vec<_>>().join(" "), i.name, e);
            }
        }
        return;
    }
    for h in [(0.15, 0.1, 0.0), (0.15, 0.2, 0.0), (0.3, 0.1, 0.0), (0.3, 0.2, 0.0), (0.5, 0.3, 0.0), (1e-3, 1e-3, 0.0), (0.3, 0.1, 1.0), (0.3, 0.2, 1.0), (0.3, 0.2, 0.2), (0.5, 0.3, 1.0), (0.5, 0.3, 0.2), (1.0, 0.3, 0.2)] {
        for w0 in [0.05, 0.3] {
            let mut per: BTreeMap<String, Vec<[f64; 4]>> = BTreeMap::new();
            for (k, b) in &out {
                for i in &jobs[*k].2 {
                    per.entry(jobs[*k].0.clone()).or_default().push(err(&blade(i, build(&b.shape, i.d, i.p), &predict(b, i, h, w0)), i).0);
                    if std::env::var("ALL").is_ok() && h == (0.3, 0.2, 1.0) && w0 == 0.3 { println!("{} {:?}", i.name, per[&jobs[*k].0].last().unwrap().map(|v| (v * 1000.0).round() / 10.0)); }
                }
            }
            let m = |v: Vec<[f64; 4]>| -> [f64; 4] { std::array::from_fn(|c| (v.iter().map(|q| q[c]).sum::<f64>() / v.len() as f64 * 1000.0).round() / 10.0) };
            println!("h {h:?} w0 {w0}: hepsi {:?} | {}", m(per.values().flatten().copied().collect()), per.iter().map(|(b, v)| format!("{b} {:?}", m(v.clone()))).collect::<Vec<_>>().join(" "));
        }
    }
}
fn family(b: &str) -> Family {
    let key = match b { "apce" => "electric", "apcsf" => "slowfly", k => k };
    Family::ALL.into_iter().find(|f| f.key() == key).unwrap_or(Family::Electric)
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("fit") {
        return fit();
    }
    let all = load();
    let mut by: BTreeMap<String, Vec<([f64; 4], [f64; 4], Option<([f64; 4], [f64; 4])>)>> = BTreeMap::new();
    for it in &all {
        let g = Propeller::generic("", it.d, it.p, 2, family(&it.brand), 1.0);
        let e = err(&g, it);
        let r = (it.geom.len() > 5).then(|| {
            let mut q = g.clone();
            q.stations = it.geom.clone();
            err(&q, it)
        });
        by.entry(it.brand.clone()).or_default().push((e.0, e.1, r));
        if std::env::args().nth(1).as_deref() == Some("all") {
            println!("{:16} {:?} {:?}", it.name, e.1.map(|v| (v * 100.0).round()), r.map(|r| r.1.map(|v| (v * 100.0).round())));
        }
    }
    println!("marka n | çap×hatve |hata|% [CT0 CP0 CTj CPj] işaretli | ölçülmüş geometriyle");
    for (b, v) in &by {
        let m = |f: &dyn Fn(&([f64; 4], [f64; 4], Option<([f64; 4], [f64; 4])>)) -> Option<[f64; 4]>| {
            let x: Vec<[f64; 4]> = v.iter().filter_map(|q| f(q)).collect();
            let a: [f64; 4] = std::array::from_fn(|i| (x.iter().map(|q| q[i]).sum::<f64>() / x.len().max(1) as f64 * 100.0).round());
            format!("{a:?}")
        };
        println!("{b:8} {:2} | {} {} | {} {}", v.len(), m(&|q| Some(q.0)), m(&|q| Some(q.1)), m(&|q| q.2.map(|r| r.0)), m(&|q| q.2.map(|r| r.1)));
    }
}
