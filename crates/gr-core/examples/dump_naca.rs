// Kullanım: cargo run --example dump_naca -- 4415 closed 160
use gr_core::airfoil::{io::to_selig, naca::naca};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let closed = a.get(2).map(|s| s == "closed").unwrap_or(false);
    let n: usize = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(160);
    let f = naca(&a[1], 2000, closed).unwrap().repanel(n);
    print!("{}", to_selig(&f));
}
