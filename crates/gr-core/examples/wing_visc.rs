use gr_core::airfoil::{naca::naca, viscous::ViscousOptions};
use gr_core::wing::{llt, polars::{PolarSet, PolarTable}, vlm::Vlm, Section, Wing};
fn main() {
    let af = naca("2412", 200, false).unwrap();
    let t = std::time::Instant::now();
    let alphas: Vec<f64> = (-6..=18).map(|a| a as f64).collect();
    let base = ViscousOptions::new(1e6);
    let tabs: Vec<PolarTable> = [2e5, 4e5].iter().filter_map(|&re| PolarTable::build(&af, re, &base, &alphas)).collect();
    for tb in &tabs { let im = (0..tb.cl.len()).max_by(|&a,&b| tb.cl[a].total_cmp(&tb.cl[b])).unwrap(); println!("Re {:.0e}: {} nokta, Clmax {:.3} @ {}°, α aralığı {}..{}", tb.re, tb.alpha.len(), tb.cl[im], tb.alpha[im], tb.alpha[0], tb.alpha.last().unwrap()); }
    println!("polar süresi {:.1}s", t.elapsed().as_secs_f64());
    let set = PolarSet::new(tabs).unwrap();
    let s = |y: f64| Section { y, chord: 0.25, offset: 0.0, dihedral_deg: 0.0, twist_deg: 0.0, airfoil: Some(af.clone()) };
    let w = Wing::new("r", vec![s(0.0), s(1.0)]).unwrap();
    let sets = vec![set.clone(), set];
    let (speed, nu) = (20.0, 1.4607e-5);
    let v = Vlm::new(&w, 16, 20).unwrap();
    let xr = v.x_ref;
    let mut warm: Option<Vec<f64>> = None;
    for a in (-4..=16).step_by(2) {
        let a = a as f64;
        let l = llt::solve(&w, &sets, speed, nu, a, xr, &Default::default(), warm.as_deref());
        warm = Some(l.gamma.clone());
        let r = v.solve(a);
        let p = v.profile_drag(&w, &r, &sets, speed, nu);
        let nst = p.span_stalled.iter().filter(|&&q| q).count();
        println!("α={a:>4} LLT CL={:.4} CD={:.5} (i {:.5} v {:.5}) conv={} it={} stall={} | VLM CL={:.4} CD={:.5} stall-şerit={}", l.cl, l.cd, l.cdi, l.cdv, l.converged, l.iterations, l.span_stalled.iter().filter(|&&q| q).count(), r.cl, r.cdi + p.cdv, nst);
    }
}
