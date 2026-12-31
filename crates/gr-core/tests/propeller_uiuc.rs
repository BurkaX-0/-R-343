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
    // 11x5.5 ve 9x4.5 bağımsız sınama: yalnız çap × hatveyle güç hatası %16'ya
    // çıkabiliyor; arayüz bu yüzden ±%15 belirsizlik ve durağan kalibrasyon gösterir.
    // Kesit 10x5, 10x7 ve 10x4.7'ye uyduruldu; diğerleri bağımsız sınama
    for (n, d, p, f, rpm, lim) in [
        ("apce_10x5", 10.0, 5.0, Electric, 6005, 0.11),
        ("apce_10x7", 10.0, 7.0, Electric, 6015, 0.08),
        ("apce_9x4.5", 9.0, 4.5, Electric, 6018, 0.10),
        ("apce_11x5.5", 11.0, 5.5, Electric, 6000, 0.16),
        ("apcsf_10x4.7", 10.0, 4.7, SlowFly, 6023, 0.05),
        ("apcsf_11x4.7", 11.0, 4.7, SlowFly, 6004, 0.10),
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
