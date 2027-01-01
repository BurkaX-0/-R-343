//! Pervane modeli ↔ UIUC Propeller Data Site ölçümleri
//! (Brandt, Deters, Ananda, Dantsker, Selig; m-selig.ae.illinois.edu/props).
use gr_core::propulsion::prop::*;

fn csv(f: &str) -> Vec<Vec<f64>> {
    let p = format!("{}/tests/data/uiuc/{f}.csv", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(p).unwrap().lines().skip(1).map(|l| l.split(',').map(|v| v.parse().unwrap_or(f64::NAN)).collect()).collect()
}

/// (durağan CT ort. hata, durağan CP ort. hata, süpürme CT rms/0.1, CP rms/0.04)
fn errors(name: &str, d: f64, p: f64, fam: Family, rpm: u32) -> [f64; 4] {
    let q = Propeller::generic(name, d * 0.0254, p * 0.0254, 2, fam, 1.0);
    let air = Air { rho: 1.18, mu: 1.83e-5, a: 345.0 };
    let st = csv(&format!("{name}_static"));
    let (mut a, mut b) = (0.0, 0.0);
    for v in &st {
        let r = q.solve(0.0, v[0], &air);
        a += (r.ct / v[1] - 1.0).abs() / st.len() as f64;
        b += (r.cp / v[2] - 1.0).abs() / st.len() as f64;
    }
    let sw: Vec<_> = csv(&format!("{name}_J_{rpm}rpm")).into_iter().filter(|v| v[1] > 0.005).collect();
    let (mut c, mut e) = (0.0, 0.0);
    for v in &sw {
        let r = q.solve(v[0] * rpm as f64 / 60.0 * q.diameter, rpm as f64, &air);
        c += ((r.ct - v[1]) / 0.1).powi(2);
        e += ((r.cp - v[2]) / 0.04).powi(2);
    }
    let n = sw.len() as f64;
    [a, b, (c / n).sqrt(), (e / n).sqrt()]
}

#[test]
fn generic_blades_match_uiuc() {
    use Family::*;
    let mut bad = vec![];
    // Bu boyutlar ailede ölçülmüş ve kesitleri kendilerine uydurulmuştur; sınama
    // tablonun bozulmadığını denetler. Görülmemiş boyutta hata: `between_measured_sizes`
    // ve examples/prop_fit.rs (beş katlı çapraz doğrulama, 137 pervane:
    // durağan itki %5.7, güç %7.7; uçuşta %5.6 ve %7.6).
    for (n, d, p, f, rpm, lim) in [
        ("apce_10x5", 10.0, 5.0, Electric, 6005, 0.07),
        ("apce_10x7", 10.0, 7.0, Electric, 6015, 0.08),
        ("apce_9x4.5", 9.0, 4.5, Electric, 6018, 0.05),
        ("apce_11x5.5", 11.0, 5.5, Electric, 6000, 0.04),
        ("apcsf_10x4.7", 10.0, 4.7, SlowFly, 6023, 0.05),
        ("apcsf_11x4.7", 11.0, 4.7, SlowFly, 6004, 0.06),
    ] {
        let e = errors(n, d, p, f, rpm);
        println!("{n:14} CT0 %{:.1} CP0 %{:.1} süpürme CT {:.3} CP {:.3}", e[0] * 100.0, e[1] * 100.0, e[2], e[3]);
        if !e.iter().all(|v| *v < lim) {
            bad.push((n, e));
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn static_calibration_and_table() {
    let air = Air { rho: 1.18, mu: 1.83e-5, a: 345.0 };
    let mut q = Propeller::generic("x", 0.254, 0.127, 2, Family::Electric, 1.0);
    let r = q.solve(0.0, 6000.0, &air);
    q.calibrate(6000.0, r.thrust * 1.08, r.power * 1.15, &air).unwrap();
    let c = q.solve(0.0, 6000.0, &air);
    assert!((c.thrust / r.thrust - 1.08).abs() < 1e-3 && (c.power / r.power - 1.15).abs() < 1e-6);
    assert!(q.calibrate(6000.0, 500.0, 0.0, &air).is_none());
    q.table = Propeller::parse_table("J CT CP eta\n0.1 0.09 0.040 0.225\n0.3 0.07 0.038 0.55\n0.5 0.03 0.024 0.62\n");
    q.k_power = 1.0;
    let t = q.solve(0.2 * 100.0 * 0.254, 6000.0, &air);
    assert!((t.ct - 0.08).abs() < 1e-12 && (t.cp - 0.039).abs() < 1e-12);
    assert!(q.solve(0.0, 6000.0, &air).ct == 0.09);
}

/// Uçuşta (en iyi verime dek) ölçülmüş boyutlarda noktasal hata
#[test]
fn measured_sizes_in_flight() {
    use Family::*;
    let air = Air { rho: 1.18, mu: 1.83e-5, a: 345.0 };
    for (n, d, p, f, rpm, lim) in [("apce_9x4.5", 9.0, 4.5, Electric, 6018, 0.08), ("apce_11x5.5", 11.0, 5.5, Electric, 6000, 0.08), ("apcsf_11x4.7", 11.0, 4.7, SlowFly, 6004, 0.08)] {
        let q = Propeller::generic(n, d * 0.0254, p * 0.0254, 2, f, 1.0);
        let sw = csv(&format!("{n}_J_{rpm}rpm"));
        let top = sw.iter().max_by(|a, b| (a[0] * a[1] / a[2]).total_cmp(&(b[0] * b[1] / b[2]))).unwrap()[0];
        for v in sw.iter().filter(|v| v[0] <= top) {
            let r = q.solve(v[0] * rpm as f64 / 60.0 * q.diameter, rpm as f64, &air);
            assert!((r.ct / v[1] - 1.0).abs() < lim && (r.cp / v[2] - 1.0).abs() < lim, "{n} {v:?} {} {}", r.ct, r.cp);
        }
    }
}

/// CT ve CP, J ve devirle (kesitler tek tek tutunurken de) en çok birkaç yüzde
/// basamak yapar; rüzgâr değirmenine geçişte sürekli.
#[test]
fn coefficients_are_continuous() {
    let air = Air { rho: 1.225, mu: 1.79e-5, a: 340.3 };
    for fam in [Family::Electric, Family::SlowFly] {
        for b in [2, 4] {
            for pd in [0.3, 0.6, 1.0, 1.6] {
                let q = Propeller::generic("", 0.254, pd * 0.254, b, fam, 1.0);
                let p: Vec<PropPoint> = (0..=300).map(|k| q.solve(0.0075 * k as f64 * 100.0 * 0.254, 6000.0, &air)).collect();
                for w in p.windows(2) {
                    let (c, e) = ((w[1].ct - w[0].ct).abs(), (w[1].cp - w[0].cp).abs());
                    assert!(c < 0.02 && e < 0.02, "{fam:?} {b} {pd} J {}: {} {} / {} {}", w[1].j, w[0].ct, w[1].ct, w[0].cp, w[1].cp);
                }
                assert!(p[300].ct < 0.0 && p.iter().all(|r| r.ct.is_finite() && r.cp.is_finite()));
            }
        }
    }
}

#[test]
fn table_text_formats() {
    let uiuc = "  J         CT        CP        eta\n0.100 0.0900 0.0400 0.225\r\n0.300 0.0700 0.0380 0.553\n0.500 0.0300 0.0240 0.625\n";
    let t = Propeller::parse_table(uiuc).unwrap();
    assert_eq!(t, vec![[0.1, 0.09, 0.04], [0.3, 0.07, 0.038], [0.5, 0.03, 0.024]]);
    // Ondalık virgül
    assert_eq!(Propeller::parse_table("J CT CP\n0,1 0,09 0,04\n0,3 0,07 0,038\n0,5 0,03 0,024").unwrap(), t);
    assert_eq!(Propeller::parse_table("0,1;0,09;0,04\n0,3;0,07;0,038\n0,5;0,03;0,024").unwrap(), t);
    assert_eq!(Propeller::parse_table("0.1,0.09,0.04\n0.3,0.07,0.038\n0.5,0.03,0.024").unwrap(), t);
    // APC sütun düzeni: ilk sütun J değil, V
    let apc = "V J Pe Ct Cp\n0.0 0.1 0.0 0.09 0.04\n0.9 0.3 0.1 0.07 0.038\n1.8 0.5 0.2 0.03 0.024\n";
    assert_eq!(Propeller::parse_table(apc).unwrap(), t);
    assert!(Propeller::parse_table(&format!("{apc}{apc}")).is_none(), "çok devirli dosya karıştırılmamalı");
    assert!(Propeller::parse_table("RPM CT0 CP0\n2499 0.0893 0.0393\n2800 0.0925 0.0394\n3119 0.0936 0.0392").is_none());
    // Tablo sonunda ölçüm gürültüsü itkiyi J ile artırmasın
    let mut q = Propeller::generic("", 0.254, 0.127, 2, Family::Electric, 1.0);
    q.table = Propeller::parse_table("0 0.1 0.04\n0.4 0.05 0.03\n0.5 0.02 0.018\n0.52 0.021 0.018");
    let air = Air { rho: 1.225, mu: 1.79e-5, a: 340.3 };
    assert!(q.solve(1.8 * 100.0 * 0.254, 6000.0, &air).ct <= 0.021);
}

/// Momentum kuramının izin verdiğinden az güç bildiren ölçüm kabul edilmez
#[test]
fn impossible_calibration_is_rejected() {
    let air = Air { rho: 1.225, mu: 1.79e-5, a: 340.3 };
    let mut q = Propeller::generic("", 0.254, 0.127, 2, Family::Electric, 1.0);
    let r = q.solve(0.0, 6000.0, &air);
    assert!(q.calibrate(6000.0, 5.0, 1.0, &air).is_none());
    let s = q.solve(0.0, 6000.0, &air);
    assert!(s.thrust == r.thrust && s.power == r.power, "başarısız kalibrasyon pervaneyi değiştirmemeli");
}

/// Ölçülen iki boyutun arasında sonuç ani sıçramaz; bütün aileler geniş boyut
/// aralığında makul kalır (verim < 1, güç momentum sınırının üstünde).
#[test]
fn between_measured_sizes() {
    let air = Air { rho: 1.225, mu: 1.79e-5, a: 340.3 };
    for fam in Family::ALL {
        for d in [4.0, 8.0, 10.0, 13.0, 18.0, 28.0] {
            let mut last: Option<PropPoint> = None;
            for k in 0..=40 {
                let pd = 0.35 + 0.015 * k as f64;
                let q = Propeller::generic("", d * 0.0254, d * pd * 0.0254, 2, fam, 1.0);
                let rpm = 60000.0 / d;
                let s = q.solve(0.0, rpm, &air);
                let fm = s.ct.powf(1.5) / ((std::f64::consts::PI / 2.0).sqrt() * s.cp);
                assert!(s.ct > 0.02 && fm < 0.85 && fm > 0.2, "{fam:?} {d} {pd} CT {} FM {fm}", s.ct);
                let f = q.solve(0.5 * pd * rpm / 60.0 * q.diameter, rpm, &air);
                assert!(f.eta < 0.9, "{fam:?} {d} {pd} {}", f.eta);
                if let Some(l) = last {
                    assert!((s.ct / l.ct - 1.0).abs() < 0.13 && (s.cp / l.cp - 1.0).abs() < 0.16, "{fam:?} {d} {pd} {} {} / {} {}", l.ct, s.ct, l.cp, s.cp);
                }
                last = Some(s);
            }
        }
    }
    assert!(Propeller::is_measured(Family::Electric, 0.254, 0.127, 2) && !Propeller::is_measured(Family::Electric, 0.26, 0.127, 2));
}
