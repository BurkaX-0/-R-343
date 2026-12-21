//! VLM doğrulaması: bağımsız uygulama (AeroSandbox 4.2.10 VortexLatticeMethod,
//! 40 açıklık × 12 veter paneli, kosinüs) ve ince profil kuramı.
use gr_core::airfoil::naca::{naca_with, ThicknessMode};
use gr_core::wing::{vlm::Vlm, Section, Wing};

fn s(y: f64, c: f64, off: f64, dih: f64, tw: f64) -> Section {
    Section { y, chord: c, offset: off, dihedral_deg: dih, twist_deg: tw, airfoil: None }
}

#[test]
fn lift_matches_aerosandbox() {
    // (kanat, α=5° CL, CD; AeroSandbox alanı / izdüşüm alanı)
    let cases = [
        (vec![s(0.0, 1.0, 0.0, 0.0, 0.0), s(3.0, 1.0, 0.0, 0.0, 0.0)], 0.369917, 0.0072815, 1.0),
        (vec![s(0.0, 1.0, 0.0, 0.0, 0.0), s(3.0, 0.5, 3.0 * 30f64.to_radians().tan(), 0.0, 0.0)], 0.383571, 0.0060762, 1.0),
        (vec![s(0.0, 1.0, 0.0, 5.0, 0.0), s(3.0, 0.5, 0.25, 5.0, -3.0)], 0.306125, 0.0039509, 4.5172 / 4.5),
    ];
    for (k, (secs, cl, cd, sr)) in cases.into_iter().enumerate() {
        let v = Vlm::new(&Wing::new("w", secs).unwrap(), 12, 40).unwrap();
        let r = v.solve(5.0);
        let (cl_ref, cd_ref) = (cl * sr, cd * sr);
        println!("durum {k}: CL {:.5}/{:.5} CDi {:.6}/{:.6}", r.cl, cl_ref, r.cdi, cd_ref);
        assert!((r.cl / cl_ref - 1.0).abs() < 0.003, "durum {k} CL");
        // CDi: biz Trefftz, AeroSandbox yakın alan; oklu kanatta %2 fark beklenir
        assert!((r.cdi / cd_ref - 1.0).abs() < 0.03, "durum {k} CDi");
    }
}

/// Kamburlu kanat: veter yönünde sıklaştıkça sıfır taşıma açısı ince profil
/// kuramına (NACA 4412: −4.15°) yakınsar; Cm AeroSandbox'la uyumlu.
#[test]
fn cambered_wing_zero_lift_and_moment() {
    let af = naca_with("4412", 200, false, ThicknessMode::Vertical).unwrap();
    let sec = |y: f64| Section { y, chord: 1.0, offset: 0.0, dihedral_deg: 0.0, twist_deg: 0.0, airfoil: Some(af.clone()) };
    let w = Wing::new("c", vec![sec(0.0), sec(5.0)]).unwrap();
    let mut v = Vlm::new(&w, 48, 16).unwrap();
    v.x_ref = 0.25;
    let (r1, r2) = (v.solve(-4.0), v.solve(4.0));
    let k = (r2.cl - r1.cl) / 8.0;
    let a0 = -4.0 - r1.cl / k;
    assert!((a0 + 4.15).abs() < 0.05, "α0L = {a0}");
    let mut v12 = Vlm::new(&w, 12, 40).unwrap();
    v12.x_ref = 0.25;
    // AeroSandbox (aynı 12×40 ağ) dCL/dα = 0.08511/°
    let k12 = (v12.solve(4.0).cl - v12.solve(-4.0).cl) / 8.0;
    assert!((k12 / 0.08511 - 1.0).abs() < 0.005, "CLα = {k12}");
    let cm = v12.solve(0.0).cm;
    assert!((cm / -0.10492 - 1.0).abs() < 0.02, "Cm = {cm}");
}
