//! UIUC .dat klasöründen gömülü kütüphane dosyasını üretir:
//! cargo run --release -p gr-core --example db_build -- <klasör> crates/gr-core/data/uiuc.grdb
use gr_core::airfoil::{db, io::parse_dat};
fn main() {
    let mut a = std::env::args().skip(1);
    let (dir, out) = (a.next().unwrap(), a.next().unwrap());
    let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "dat")).collect();
    files.sort();
    let mut items = vec![];
    for p in files {
        let text = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
        let id = p.file_stem().unwrap().to_string_lossy().into_owned();
        match parse_dat(&text) {
            Ok(af) => {
                let mut title: String = af.name.split_whitespace().collect::<Vec<_>>().join(" ");
                if title == "Unnamed" { title = id.clone() }
                title = title.chars().take(100).collect();
                items.push((id, title, af));
            }
            Err(e) => eprintln!("atlandı {id}: {e}"),
        }
    }
    let blob = db::encode(&items);
    std::fs::write(&out, &blob).unwrap();
    println!("{} profil, {} bayt", items.len(), blob.len());
}
