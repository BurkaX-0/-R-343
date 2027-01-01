use gr_core::airfoil::{db, viscous::ViscousOptions};
use gr_core::wing::polars::PolarTable;
fn main() {
    for id in ["e423", "s1223", "e387", "clarky", "sd7037", "fx63137", "mh60", "ag35", "naca2412", "e205", "s3021", "goe417a"] {
        let Some(e) = db::get(id) else { println!("{id} yok"); continue };
        for re in [5e4, 8e4, 2e5, 5e5] {
            let t = std::time::Instant::now();
            let p = PolarTable::build(&e.airfoil(), re, &ViscousOptions::new(re), &(-6..=18).map(|a| a as f64).collect::<Vec<_>>());
            match p { Some(p) => println!("{id:9} {re:.0e} n{} α {}…{} Clmax {:.3} {:.1}s", p.alpha.len(), p.alpha[0], p.alpha.last().unwrap(), p.cl.iter().cloned().fold(f64::MIN, f64::max), t.elapsed().as_secs_f64()), None => println!("{id:9} {re:.0e} YOK {:.1}s", t.elapsed().as_secs_f64()) }
        }
    }
}
